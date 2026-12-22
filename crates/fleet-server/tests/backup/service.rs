//! The backups' service: when one is due, naming by the clock, pruning
//! (ADR-0022, S3, S4, R1).

use core::time::Duration;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use fleet_core::backup::BackupPolicy;
use fleet_core::system::Clock;
use fleet_server::app::backup::BackupService;
use fleet_server::config::BackupConfig;
use fleet_server::infra::sqlite::DatabaseOptions;
use fleet_server::infra::sqlite::backup::BackupError;
use fleet_testkit::system::ManualClock;
use tokio_util::sync::CancellationToken;

use super::fixtures::{Setup, at, names, setup};

const HOUR: Duration = Duration::from_hours(1);

fn service(setup: &Setup, clock: &Arc<ManualClock>, keep: u32) -> BackupService {
    service_with_keys(setup, clock, keep, Vec::new())
}

fn service_with_keys(
    setup: &Setup,
    clock: &Arc<ManualClock>,
    keep: u32,
    key_files: Vec<PathBuf>,
) -> BackupService {
    BackupService::new(
        Arc::clone(clock) as _,
        setup.database.clone(),
        BackupConfig {
            dir: setup.backups.clone(),
            policy: BackupPolicy::try_new(24, keep).unwrap(),
        },
        key_files,
        DatabaseOptions::default(),
    )
}

#[tokio::test]
async fn a_backup_is_due_without_one_then_once_a_day() {
    let setup = setup().await;
    let clock = Arc::new(ManualClock::new(at("2027-01-15T08:00:00Z")));
    let backups = service(&setup, &clock, 14);

    let at_first = backups.is_due().await.unwrap();
    backups.take(&CancellationToken::new()).await.unwrap();
    let right_after = backups.is_due().await.unwrap();
    clock.advance(Duration::from_secs(24 * 3600 - 1));
    let a_second_short = backups.is_due().await.unwrap();
    clock.advance(Duration::from_secs(1));
    let a_day_on = backups.is_due().await.unwrap();

    assert!(at_first);
    assert!(!right_after);
    assert!(!a_second_short);
    assert!(a_day_on);
}

#[tokio::test]
async fn a_backup_is_named_for_the_clocks_second() {
    let setup = setup().await;
    let clock = Arc::new(ManualClock::new(at("2027-01-15T08:00:42.500Z")));

    let taken = service(&setup, &clock, 14)
        .take(&CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(
        taken.written.file,
        setup.backups.join("afkfleet-backup-20270115T080042Z.db")
    );
    assert_eq!(taken.pruned, 0);
    assert!(taken.prune_failed.is_none());
}

#[tokio::test]
async fn pruning_keeps_the_newest_backups() {
    let setup = setup().await;
    let clock = Arc::new(ManualClock::new(at("2027-01-13T08:00:00Z")));
    let backups = service(&setup, &clock, 2);

    let mut pruned = Vec::new();
    for _ in 0..3 {
        pruned.push(
            backups
                .take(&CancellationToken::new())
                .await
                .unwrap()
                .pruned,
        );
        clock.advance(24 * HOUR);
    }

    assert_eq!(pruned, [0, 0, 1]);
    assert_eq!(
        names(&setup.backups),
        [
            "afkfleet-backup-20270114T080000Z.db",
            "afkfleet-backup-20270115T080000Z.db",
        ]
    );
}

#[tokio::test]
async fn a_leftover_partial_goes_once_a_day_old_and_a_fresh_one_stays() {
    let setup = setup().await;
    let clock = Arc::new(ManualClock::new(at("2027-01-15T08:00:00Z")));
    for file in [
        ".afkfleet-backup-20270114T070000Z.db.partial",
        ".afkfleet-backup-20270115T070000Z.db.partial",
    ] {
        std::fs::write(setup.backups.join(file), "").unwrap();
    }

    service(&setup, &clock, 14)
        .take(&CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(
        names(&setup.backups),
        [
            ".afkfleet-backup-20270115T070000Z.db.partial",
            "afkfleet-backup-20270115T080000Z.db",
        ]
    );
}

/// SQLite's journal beside a temporary file, left by a crash, goes as its
/// temporary file does: once a day old, never a fresh one.
#[tokio::test]
async fn a_leftover_journal_goes_once_a_day_old_and_a_fresh_one_stays() {
    let setup = setup().await;
    let clock = Arc::new(ManualClock::new(at("2027-01-15T08:00:00Z")));
    for file in [
        ".afkfleet-backup-20270114T070000Z.db.partial-journal",
        ".afkfleet-backup-20270115T070000Z.db.partial-journal",
    ] {
        std::fs::write(setup.backups.join(file), "").unwrap();
    }

    service(&setup, &clock, 14)
        .take(&CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(
        names(&setup.backups),
        [
            ".afkfleet-backup-20270115T070000Z.db.partial-journal",
            "afkfleet-backup-20270115T080000Z.db",
        ]
    );
}

/// A clock set back: a backup dated beyond the slack doesn't count, so one
/// is due; neither is pruned for the other, since pruning never takes a
/// backup newer than the one just written.
#[tokio::test]
async fn a_backup_dated_ahead_of_the_clock_doesnt_count() {
    let setup = setup().await;
    let clock = Arc::new(ManualClock::new(at("2027-01-15T08:00:00Z")));
    std::fs::write(
        setup.backups.join("afkfleet-backup-20270115T100000Z.db"),
        "",
    )
    .unwrap();
    let backups = service(&setup, &clock, 1);

    let due = backups.is_due().await.unwrap();
    let taken = backups.take(&CancellationToken::new()).await.unwrap();

    assert!(due);
    assert_eq!(taken.pruned, 0);
    assert_eq!(
        names(&setup.backups),
        [
            "afkfleet-backup-20270115T080000Z.db",
            "afkfleet-backup-20270115T100000Z.db",
        ]
    );
}

/// `serve` and the `backup` command share the folder: whichever writes
/// first, the one that writes the older name never deletes the newer one,
/// even with one backup kept.
#[tokio::test]
async fn two_processes_never_prune_each_others_newer_backup() {
    let setup = setup().await;
    let earlier = Arc::new(ManualClock::new(at("2027-01-15T08:00:00Z")));
    let later = Arc::new(ManualClock::new(at("2027-01-15T08:00:05Z")));

    // The later name is written first; the earlier one's prune sees it.
    let later_first = service(&setup, &later, 1)
        .take(&CancellationToken::new())
        .await
        .unwrap();
    let earlier_second = service(&setup, &earlier, 1)
        .take(&CancellationToken::new())
        .await
        .unwrap();

    assert_eq!((later_first.pruned, earlier_second.pruned), (0, 0));
    assert_eq!(
        names(&setup.backups),
        [
            "afkfleet-backup-20270115T080000Z.db",
            "afkfleet-backup-20270115T080005Z.db",
        ]
    );

    // The next backup, newer than both, prunes to one.
    later.advance(24 * HOUR);
    let next = service(&setup, &later, 1)
        .take(&CancellationToken::new())
        .await
        .unwrap();

    assert_eq!(next.pruned, 2);
    assert_eq!(
        names(&setup.backups),
        ["afkfleet-backup-20270116T080005Z.db"]
    );
}

/// A clock that reads each of its times once, in order, and then keeps the
/// last: what a backup sees that waits for the next second.
#[derive(Debug)]
struct Readings(Mutex<Vec<DateTime<Utc>>>);

impl Readings {
    fn of(times: &[&str]) -> Arc<Self> {
        let mut readings: Vec<_> = times.iter().map(|time| at(time)).collect();
        readings.reverse();
        Arc::new(Self(Mutex::new(readings)))
    }
}

impl Clock for Readings {
    fn now(&self) -> DateTime<Utc> {
        let mut readings = self.0.lock().unwrap();
        if readings.len() > 1 {
            readings.pop().unwrap()
        } else {
            *readings.last().unwrap()
        }
    }
}

fn service_at(setup: &Setup, clock: Arc<dyn Clock>) -> BackupService {
    BackupService::new(
        clock,
        setup.database.clone(),
        BackupConfig {
            dir: setup.backups.clone(),
            policy: BackupPolicy::try_new(24, 14).unwrap(),
        },
        Vec::new(),
        DatabaseOptions::default(),
    )
}

/// How long a backup that waits for the next second may take here: the
/// tests' clocks leave it 10 ms to wait.
const A_WAIT: Duration = Duration::from_secs(30);

/// `serve`'s schedule and the `backup` command share the folder, and a name
/// holds one second: the one that comes second in it waits for the next.
#[tokio::test]
async fn a_backup_whose_second_is_taken_is_written_at_the_next_second() {
    let setup = setup().await;
    let first = Arc::new(ManualClock::new(at("2027-01-15T08:00:42.100Z")));
    service(&setup, &first, 14)
        .take(&CancellationToken::new())
        .await
        .unwrap();
    let earlier = std::fs::read(setup.backups.join("afkfleet-backup-20270115T080042Z.db")).unwrap();
    let clock = Readings::of(&["2027-01-15T08:00:42.990Z", "2027-01-15T08:00:43.000Z"]);

    let taken = tokio::time::timeout(
        A_WAIT,
        service_at(&setup, clock).take(&CancellationToken::new()),
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(
        taken.written.file,
        setup.backups.join("afkfleet-backup-20270115T080043Z.db")
    );
    assert_eq!(
        names(&setup.backups),
        [
            "afkfleet-backup-20270115T080042Z.db",
            "afkfleet-backup-20270115T080043Z.db",
        ]
    );
    assert_eq!(
        std::fs::read(setup.backups.join("afkfleet-backup-20270115T080042Z.db")).unwrap(),
        earlier
    );
}

/// The other writer hasn't finished yet: its temporary file is there.
#[tokio::test]
async fn a_backup_whose_second_is_being_written_is_written_at_the_next_second() {
    let setup = setup().await;
    let partial = setup
        .backups
        .join(".afkfleet-backup-20270115T080042Z.db.partial");
    std::fs::write(&partial, "another writer's").unwrap();
    let clock = Readings::of(&["2027-01-15T08:00:42.990Z", "2027-01-15T08:00:43.000Z"]);

    let taken = tokio::time::timeout(
        A_WAIT,
        service_at(&setup, clock).take(&CancellationToken::new()),
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(
        taken.written.file,
        setup.backups.join("afkfleet-backup-20270115T080043Z.db")
    );
    assert_eq!(
        std::fs::read_to_string(&partial).unwrap(),
        "another writer's"
    );
}

/// One wait, never a loop: a second name that is taken too is the error.
#[tokio::test]
async fn a_backup_whose_next_second_is_taken_too_is_refused() {
    let setup = setup().await;
    for second in ["42", "43"] {
        let file = setup
            .backups
            .join(format!("afkfleet-backup-20270115T0800{second}Z.db"));
        std::fs::write(file, "an earlier backup").unwrap();
    }
    let clock = Readings::of(&["2027-01-15T08:00:42.990Z", "2027-01-15T08:00:43.000Z"]);

    let result = tokio::time::timeout(
        A_WAIT,
        service_at(&setup, clock).take(&CancellationToken::new()),
    )
    .await
    .unwrap();

    assert!(
        matches!(
            &result,
            Err(BackupError::Taken { file })
                if *file == setup.backups.join("afkfleet-backup-20270115T080043Z.db")
        ),
        "{result:?}"
    );
    assert_eq!(
        names(&setup.backups),
        [
            "afkfleet-backup-20270115T080042Z.db",
            "afkfleet-backup-20270115T080043Z.db",
        ]
    );
}

/// A clock that reads no later second after the wait (it was set back, or
/// stood still) names no new backup: the first refusal is the answer, and no
/// backup is named for a second before the one that was asked for.
#[tokio::test]
async fn a_backup_whose_second_is_taken_and_whose_clock_went_back_is_refused() {
    let setup = setup().await;
    let file = setup.backups.join("afkfleet-backup-20270115T080042Z.db");
    std::fs::write(&file, "an earlier backup").unwrap();
    let clock = Readings::of(&["2027-01-15T08:00:42.990Z", "2027-01-15T08:00:41.500Z"]);

    let result = tokio::time::timeout(
        A_WAIT,
        service_at(&setup, clock).take(&CancellationToken::new()),
    )
    .await
    .unwrap();

    assert!(
        matches!(&result, Err(BackupError::Taken { file: taken }) if *taken == file),
        "{result:?}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "an earlier backup");
    assert_eq!(
        names(&setup.backups),
        ["afkfleet-backup-20270115T080042Z.db"]
    );
}

#[tokio::test]
async fn a_clock_past_year_9999_names_no_backup() {
    let setup = setup().await;
    let clock = Arc::new(ManualClock::new(at("9999-12-31T23:59:59Z")));
    clock.advance(Duration::from_secs(1));

    let result = service(&setup, &clock, 14)
        .take(&CancellationToken::new())
        .await;

    assert!(matches!(result, Err(BackupError::Unnamed)));
    assert_eq!(names(&setup.backups), [] as [&str; 0]);
}

#[tokio::test]
async fn the_check_refuses_a_folder_holding_a_key_file() {
    let setup = setup().await;
    let clock = Arc::new(ManualClock::new(at("2027-01-15T08:00:00Z")));
    let key = setup.backups.join("ca.key");

    let clean = service(&setup, &clock, 14).check().await;
    let holding = service_with_keys(&setup, &clock, 14, vec![key])
        .check()
        .await;

    assert!(clean.is_ok());
    assert!(matches!(holding, Err(BackupError::HoldsKey { .. })));
}

#[tokio::test]
async fn the_check_refuses_a_missing_folder() {
    let setup = setup().await;
    let clock = Arc::new(ManualClock::new(at("2027-01-15T08:00:00Z")));
    std::fs::remove_dir(&setup.backups).unwrap();

    let result = service(&setup, &clock, 14).check().await;

    assert!(matches!(result, Err(BackupError::MissingFolder { .. })));
}

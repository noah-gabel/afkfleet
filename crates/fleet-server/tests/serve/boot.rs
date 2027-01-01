//! `serve::run` in-process (Plan.md P6.11 and Phase 6's Definition of Done,
//! ADR-0015): the wiring `serve` runs, on a listener the test binds itself.
//! Real time, since the database runs on sqlx's worker threads (CLAUDE.md).

use core::num::NonZeroU32;
use core::time::Duration;

use fleet_server::cli::healthcheck::{self, HttpResponse};
use fleet_server::cli::serve::{self, Exit};
use fleet_server::config::Rate;
use fleet_server::infra::sqlite::{self, DatabaseOptions, MIGRATOR};
use fleet_startup::signals::Signal;

use chrono::DateTime;
use fleet_core::account::AccountStatus;
use fleet_core::audit::{AuditAction, AuditOutcome};
use fleet_core::authz::Role;
use fleet_core::backup::BackupPolicy;
use fleet_core::id::{AccountId, ModeId, UserId};
use fleet_core::placement::BedrockServers;
use fleet_core::value::{Gamertag, McUsername, Username, Xuid};
use fleet_server::config::{BackupConfig, BedrockConfig, ServerConfig};
use fleet_server::ports::accounts::{AccountCredential, McAccount};
use fleet_server::ports::audit::NewAuditEntry;
use fleet_server::ports::store::Store as _;
use fleet_server::ports::users::{NewUser, PasswordHash};
use secrecy::SecretString;

use crate::support::{
    ChannelSignals, capture, listener, server_config, server_config_without_database, test_dir,
    vault_keys,
};

#[tokio::test]
async fn a_missing_database_folder_fails_the_start_before_listening() {
    let dir = test_dir("boot_missing_folder");
    let (listener, address) = listener().await;
    let mut config = server_config(&dir, address, false);
    config.database.path = dir.join("no-such-folder").join("afkfleet.db");
    let (logs, _guard) = capture();

    let keys = vault_keys(&config);
    let exit = serve::run(
        &config,
        listener,
        None,
        None,
        ChannelSignals::silent(),
        keys,
    )
    .await;

    assert_eq!(exit, Exit::StartupFailed);
    assert_eq!(exit.code(), 1);
    let lines = logs.json_lines().unwrap();
    let failed = logs.lines_with("the server can't start").unwrap();
    assert_eq!(failed.len(), 1, "{}", logs.text());
    assert_eq!(failed[0]["level"], "ERROR");
    let error = failed[0]["error"].as_str().unwrap();
    assert!(
        error.starts_with("the database can't be opened: the database's folder "),
        "{error}"
    );
    assert!(
        lines
            .iter()
            .all(|line| line["message"] != "the server is listening"),
        "{}",
        logs.text()
    );
}

/// The longest the boot test waits for anything.
const PATIENCE: Duration = Duration::from_secs(30);

/// Outside dev mode `serve` never creates its database (Plan.md P13.5,
/// ADR-0033): a data volume that isn't mounted would otherwise start an empty
/// fleet, which refuses every agent and knows no user. The error names the
/// file and the folder the volume belongs at.
#[tokio::test]
async fn a_missing_database_fails_the_start_outside_dev_mode_and_nothing_is_created() {
    let dir = test_dir("boot_missing_database");
    let (listener, address) = listener().await;
    let config = server_config_without_database(&dir, address, false);
    let (logs, _guard) = capture();

    let keys = vault_keys(&config);
    let exit = tokio::time::timeout(
        PATIENCE,
        serve::run(
            &config,
            listener,
            None,
            None,
            ChannelSignals::silent(),
            keys,
        ),
    )
    .await;

    assert_eq!(
        exit.ok(),
        Some(Exit::StartupFailed),
        "the server started on a database it created"
    );
    let failed = logs.lines_with("the server can't start").unwrap();
    assert_eq!(failed.len(), 1, "{}", logs.text());
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(
        failed[0]["error"].as_str().unwrap(),
        format!(
            "the database can't be opened: the database {} doesn't exist, and this command never creates one: on a first install, `afkfleet-server migrate` creates it (`setup.sh init` runs it); on a server that ran before, the volume that holds it isn't mounted at {}",
            config.database.path.display(),
            dir.display()
        )
    );
    assert!(
        logs.json_lines()
            .unwrap()
            .iter()
            .all(|line| line["message"] != "the server is listening"),
        "{}",
        logs.text()
    );
    assert!(!config.database.path.exists(), "nothing was created");
}

/// Dev mode keeps creating it, so `just dev-server` needs no step before.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn in_dev_mode_a_missing_database_is_created_at_the_start() {
    let dir = test_dir("boot_dev_creates");
    let (listener, address) = listener().await;
    let config = server_config_without_database(&dir, address, true);
    let (sender, signals) = ChannelSignals::new();
    let keys = vault_keys(&config);
    let server = tokio::spawn({
        let config = config.clone();
        async move { serve::run(&config, listener, None, None, signals, keys).await }
    });

    let ready = healthcheck::get(address, "/health/ready", PATIENCE)
        .await
        .unwrap();
    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .expect("the server should stop within its deadline")
        .unwrap();

    assert_eq!(ready.status, 200);
    assert_eq!(exit, Exit::Stopped);
    assert!(config.database.path.exists());
}

/// An existing file is migrated forward at the start, as after an update:
/// here the empty file `migrate` leaves when it's stopped right after
/// creating it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_existing_database_is_migrated_at_the_start_outside_dev_mode() {
    let dir = test_dir("boot_migrates_existing");
    let (listener, address) = listener().await;
    let config = server_config_without_database(&dir, address, false);
    std::fs::write(&config.database.path, b"").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(
            &config.database.path,
            std::fs::Permissions::from_mode(0o600),
        )
        .unwrap();
    }
    let (sender, signals) = ChannelSignals::new();
    let keys = vault_keys(&config);
    let server = tokio::spawn({
        let config = config.clone();
        async move { serve::run(&config, listener, None, None, signals, keys).await }
    });

    let ready = healthcheck::get(address, "/health/ready", PATIENCE)
        .await
        .unwrap();
    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .expect("the server should stop within its deadline")
        .unwrap();

    assert_eq!(ready.status, 200);
    assert_eq!(exit, Exit::Stopped);
    let database = sqlite::open_migrated(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    database.close().await;
}

/// Phase 6's Definition of Done: the app boots in-process on a fresh
/// temporary database, with the wiring `serve` uses, passes both health
/// checks over a real connection, and stops cleanly on a signal.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_app_boots_on_a_fresh_database_passes_the_health_checks_and_stops_cleanly() {
    let dir = test_dir("boot_dod");
    let (listener, address) = listener().await;
    let config = server_config(&dir, address, false);
    let (sender, signals) = ChannelSignals::new();
    let keys = vault_keys(&config);
    let server = tokio::spawn({
        let config = config.clone();
        async move { serve::run(&config, listener, None, None, signals, keys).await }
    });

    for path in ["/health/live", "/health/ready"] {
        let answer = healthcheck::get(address, path, PATIENCE).await.unwrap();
        assert_eq!(
            answer,
            HttpResponse {
                status: 200,
                body: Vec::new()
            },
            "{path}"
        );
    }
    let health = healthcheck::check(&config.http).await;
    assert!(health.is_healthy(), "{health}");

    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .expect("the server should stop within its deadline")
        .unwrap();

    assert_eq!(exit, Exit::Stopped);
    assert!(!dir.join("afkfleet.db-wal").exists(), "closed cleanly");
    let database = sqlite::open(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let applied: i64 = sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: i64" FROM _sqlx_migrations WHERE success"#
    )
    .fetch_one(database.read_pool())
    .await
    .unwrap();
    assert_eq!(usize::try_from(applied).unwrap(), MIGRATOR.iter().count());
    database.close().await;
}

/// P7.10's one real-socket test (ADR-0016): requests over real connections
/// reach the per-IP limit with their peer's address. `oneshot` tests set the
/// address themselves, so only a real connection proves `serve` provides it
/// (`into_make_service_with_connect_info`): without it, every request would
/// be a 500, and the limit would never refuse one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn requests_over_real_connections_reach_the_per_ip_limit_with_their_address() {
    let dir = test_dir("boot_per_ip");
    let (listener, address) = listener().await;
    let mut config = server_config(&dir, address, false);
    let one = NonZeroU32::MIN;
    config.rate_limits.per_ip = Rate::per_second(one, one.saturating_add(1));
    let (sender, signals) = ChannelSignals::new();
    let keys = vault_keys(&config);
    let server = tokio::spawn({
        let config = config.clone();
        async move { serve::run(&config, listener, None, None, signals, keys).await }
    });

    let mut statuses = Vec::new();
    // A burst of 2 refilled once a second: the third of these quick
    // requests is refused, unless each took a second.
    for _ in 0..20 {
        let answer = healthcheck::get(address, "/health/live", PATIENCE)
            .await
            .unwrap();
        statuses.push(answer.status);
        if answer.status != 200 {
            break;
        }
    }

    assert_eq!(statuses.first(), Some(&200), "{statuses:?}");
    assert_eq!(statuses.last(), Some(&429), "{statuses:?}");
    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .expect("the server should stop within its deadline")
        .unwrap();
    assert_eq!(exit, Exit::Stopped);
}

// --- Offline accounts kept with the switch off (P9.7) ---------------------------

/// What the start logs about them.
const KEPT_OFFLINE: &str = "offline accounts are kept while [accounts] allow_offline is off; no bot may use them until it's on again";

/// Adds `offline` offline accounts to the database `config` names,
/// migrating it first, then closes it.
async fn keep_offline_accounts(config: &ServerConfig, offline: u8) {
    keep_accounts(config, offline, 0).await;
}

/// [`keep_offline_accounts`], with `bedrock` Bedrock accounts beside them.
async fn keep_accounts(config: &ServerConfig, offline: u8, bedrock: u8) {
    let database = sqlite::open(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let at = DateTime::from_timestamp_millis(1_800_000_000_000).unwrap();
    let owner = UserId::new_v7(at, [1; 10]).unwrap();
    let mut tx = database.write().await.unwrap();
    tx.users()
        .insert(&NewUser {
            id: owner,
            username: Username::try_from("user1").unwrap(),
            password_hash: PasswordHash::new(SecretString::from(
                "$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$aGFzaGhhc2g",
            ))
            .unwrap(),
            role: Role::Member,
            created_at: at,
        })
        .await
        .unwrap();
    for n in 1..=offline {
        tx.accounts()
            .insert(&McAccount {
                id: AccountId::new_v7(at, [n; 10]).unwrap(),
                owner,
                name: format!("OffBot{n}").parse::<McUsername>().unwrap().into(),
                created_at: at,
                credential: AccountCredential::Offline,
            })
            .await
            .unwrap();
    }
    for n in 1..=bedrock {
        tx.accounts()
            .insert(&McAccount {
                id: AccountId::new_v7(at, [100 + n; 10]).unwrap(),
                owner,
                name: Gamertag::try_from(format!("Afk Bot#{n}").as_str())
                    .unwrap()
                    .into(),
                created_at: at,
                credential: AccountCredential::Bedrock {
                    xuid: Xuid::try_from(2_535_285_000_000_000 + u64::from(n)).unwrap(),
                    sign_in_envelope: vec![n; 64],
                    status: AccountStatus::Active,
                },
            })
            .await
            .unwrap();
    }
    tx.commit(NewAuditEntry::new(
        at,
        AuditAction::try_from("test.boot_setup").unwrap(),
        AuditOutcome::Success,
    ))
    .await
    .unwrap();
    database.close().await;
}

/// Starts `config`'s server, stops it at once, and returns what it logged
/// about kept offline accounts.
async fn kept_offline_lines(config: &ServerConfig) -> Vec<serde_json::Value> {
    let (listener, _) = listener().await;
    let (logs, _guard) = capture();
    let (sender, signals) = ChannelSignals::new();
    sender.send(Signal::Terminate).await.unwrap();

    let exit = tokio::time::timeout(
        PATIENCE,
        serve::run(config, listener, None, None, signals, vault_keys(config)),
    )
    .await
    .unwrap();

    assert_eq!(exit, Exit::Stopped, "{}", logs.text());
    logs.lines_with(KEPT_OFFLINE).unwrap()
}

#[tokio::test]
async fn a_start_warns_once_about_offline_accounts_kept_while_they_are_off() {
    let dir = test_dir("boot_offline_kept");
    let (_, address) = listener().await;
    let config = server_config(&dir, address, false);
    keep_offline_accounts(&config, 2).await;

    let lines = kept_offline_lines(&config).await;

    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["level"], "WARN");
    assert_eq!(lines[0]["offline_accounts"], 2);
}

#[tokio::test]
async fn no_warning_while_offline_accounts_are_allowed_or_none_is_kept() {
    let on = test_dir("boot_offline_on");
    let (_, address) = listener().await;
    let mut allowed = server_config(&on, address, false);
    allowed.accounts.allow_offline = true;
    keep_offline_accounts(&allowed, 1).await;
    let none = test_dir("boot_offline_none");
    let off = server_config(&none, address, false);
    keep_offline_accounts(&off, 0).await;

    assert_eq!(kept_offline_lines(&allowed).await.len(), 0);
    assert_eq!(kept_offline_lines(&off).await.len(), 0);
}

// --- Bedrock accounts and their switch (P18.56) ---------------------------------

/// What the start logs about Bedrock accounts kept with the switch off.
const KEPT_BEDROCK: &str = "Bedrock accounts are kept while [bedrock] enabled is off; no bot may use them until it's on again";

/// What the start logs while the switch is on and no server is listed.
const BEDROCK_NOWHERE: &str = "[bedrock] is on, but servers is empty: a Bedrock bot has nowhere to play until the host's owner lists a server there";

/// Starts `config`'s server, stops it at once, and returns every line of its
/// log that names Bedrock.
async fn bedrock_lines(config: &ServerConfig) -> Vec<serde_json::Value> {
    let (listener, _) = listener().await;
    let (logs, _guard) = capture();
    let (sender, signals) = ChannelSignals::new();
    sender.send(Signal::Terminate).await.unwrap();

    let exit = tokio::time::timeout(
        PATIENCE,
        serve::run(config, listener, None, None, signals, vault_keys(config)),
    )
    .await
    .unwrap();

    assert_eq!(exit, Exit::Stopped, "{}", logs.text());
    let mut lines = logs.json_lines().unwrap();
    lines.retain(|line| line.to_string().to_lowercase().contains("bedrock"));
    lines
}

/// `[bedrock]` turned on for `servers`.
fn bedrock_on(servers: &[&str]) -> BedrockConfig {
    BedrockConfig {
        enabled: true,
        servers: BedrockServers::try_new(servers).unwrap(),
    }
}

#[tokio::test]
async fn a_start_warns_once_about_bedrock_accounts_kept_while_they_are_off() {
    let dir = test_dir("boot_bedrock_kept");
    let (_, address) = listener().await;
    let config = server_config(&dir, address, false);
    keep_accounts(&config, 1, 2).await;

    let lines = bedrock_lines(&config).await;

    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["level"], "WARN");
    assert_eq!(lines[0]["message"], KEPT_BEDROCK);
    assert_eq!(lines[0]["bedrock_accounts"], 2);
}

#[tokio::test]
async fn a_start_warns_when_bedrock_is_on_without_a_server() {
    let dir = test_dir("boot_bedrock_nowhere");
    let (_, address) = listener().await;
    let mut config = server_config(&dir, address, false);
    config.bedrock = bedrock_on(&[]);
    keep_accounts(&config, 0, 1).await;

    let lines = bedrock_lines(&config).await;

    let nowhere: Vec<_> = lines
        .iter()
        .filter(|line| line["message"] == BEDROCK_NOWHERE)
        .collect();
    assert_eq!(nowhere.len(), 1, "{lines:?}");
    assert_eq!(nowhere[0]["level"], "WARN");
}

/// Off without an account the start says nothing of it, as a release
/// without it did.
#[tokio::test]
async fn a_start_says_nothing_of_bedrock_while_its_off_and_no_account_is_kept() {
    let dir = test_dir("boot_bedrock_off");
    let (_, address) = listener().await;
    let config = server_config(&dir, address, false);
    keep_accounts(&config, 1, 0).await;

    let lines = bedrock_lines(&config).await;

    assert_eq!(lines, Vec::<serde_json::Value>::new());
}

// --- Backups (P12.3) ------------------------------------------------------------

/// What a start outside dev mode logs when backups are off (ADR-0022, S4).
const BACKUPS_OFF: &str =
    "backups are off: set [database] backup_dir, and copy its backups off this host";

/// Starts `config`'s server, stops it at once, and returns what it logged
/// about backups being off.
async fn backups_off_lines(config: &ServerConfig) -> Vec<serde_json::Value> {
    let (listener, _) = listener().await;
    let (logs, _guard) = capture();
    let (sender, signals) = ChannelSignals::new();
    sender.send(Signal::Terminate).await.unwrap();

    let exit = tokio::time::timeout(
        PATIENCE,
        serve::run(config, listener, None, None, signals, vault_keys(config)),
    )
    .await
    .unwrap();

    assert_eq!(exit, Exit::Stopped, "{}", logs.text());
    logs.lines_with(BACKUPS_OFF).unwrap()
}

#[tokio::test]
async fn a_start_outside_dev_mode_warns_once_that_backups_are_off() {
    let dir = test_dir("boot_backups_off");
    let (_, address) = listener().await;
    let config = server_config(&dir, address, false);

    let lines = backups_off_lines(&config).await;

    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["level"], "WARN");
}

#[tokio::test]
async fn a_dev_mode_start_says_nothing_about_backups() {
    let dir = test_dir("boot_backups_dev");
    let (_, address) = listener().await;
    let config = server_config(&dir, address, true);

    let lines = backups_off_lines(&config).await;

    assert_eq!(lines.len(), 0);
}

#[tokio::test]
async fn a_start_with_backups_into_a_folder_that_isnt_there_fails() {
    let dir = test_dir("boot_backups_missing");
    let (listener, address) = listener().await;
    let mut config = server_config(&dir, address, false);
    config.database.backups = Some(BackupConfig {
        dir: dir.join("no-backups-here"),
        policy: BackupPolicy::default(),
    });
    let (logs, _guard) = capture();

    let keys = vault_keys(&config);
    // Bounded: a start that wrongly goes on would wait for a signal forever.
    let exit = tokio::time::timeout(
        PATIENCE,
        serve::run(
            &config,
            listener,
            None,
            None,
            ChannelSignals::silent(),
            keys,
        ),
    )
    .await
    .expect("the start ended");

    assert_eq!(exit, Exit::StartupFailed);
    let failed = logs.lines_with("the server can't start").unwrap();
    assert_eq!(failed.len(), 1);
    let error = failed[0]["error"].as_str().unwrap();
    assert!(error.starts_with("the backups' folder can't be used: the backups' folder "));
    assert!(error.ends_with("no-backups-here doesn't exist"), "{error}");
    assert!(!dir.join("no-backups-here").exists());
}

/// The release after 0.2.1 removed the stopgap `enter_minecart` (ADR-0034;
/// ADR-0046, C5). A stored mode that still holds it can't be read any more,
/// so the server refuses to start and names each such mode, before it
/// listens: the runbook has them converted on the release before.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stored_mode_with_enter_minecart_stops_the_start_and_names_each_one() {
    let dir = test_dir("boot_retired_action");
    let (listener, address) = listener().await;
    let config = server_config(&dir, address, false);
    let database = sqlite::open(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let at_start = r#"{"steps":[{"action":{"type":"enter_minecart"},"schedule":{"type":"at_start"},"probability":100}]}"#;
    let swing = r#"{"steps":[{"action":{"type":"swing_arm"},"schedule":{"type":"every","interval_ms":20000,"jitter_ms":0},"probability":100}]}"#;
    let owner = add_user(&database).await;
    let zeta = add_stored_mode(&database, 2, owner, "Zeta cart", at_start).await;
    add_stored_mode(&database, 3, owner, "Swing", swing).await;
    let back_in = add_stored_mode(&database, 4, owner, "Back in", at_start).await;
    database.close().await;
    let (logs, _guard) = capture();

    let keys = vault_keys(&config);
    // Bounded: a start that wrongly goes on would wait for a signal forever.
    let exit = tokio::time::timeout(
        PATIENCE,
        serve::run(
            &config,
            listener,
            None,
            None,
            ChannelSignals::silent(),
            keys,
        ),
    )
    .await
    .expect("the start ended");

    assert_eq!(exit, Exit::StartupFailed);
    let failed = logs.lines_with("the server can't start").unwrap();
    assert_eq!(failed.len(), 1, "{}", logs.text());
    assert_eq!(failed[0]["level"], "ERROR");
    assert_eq!(
        failed[0]["error"].as_str().unwrap(),
        format!(
            "2 stored modes still hold enter_minecart, which this release removed: \"Back in\" ({back_in}), \"Zeta cart\" ({zeta}); convert each to a script on the release before this one, then update again (docs/runbook.md, \"Updating\")"
        )
    );
    assert!(
        logs.json_lines()
            .unwrap()
            .iter()
            .all(|line| line["message"] != "the server is listening"),
        "{}",
        logs.text()
    );
}

/// A Member in the database behind `database`.
async fn add_user(database: &sqlite::Database) -> UserId {
    let at = DateTime::from_timestamp_millis(1_800_000_000_000).unwrap();
    let id = UserId::new_v7(at, [1; 10]).unwrap();
    let text = id.to_string();
    sqlx::query!(
        "INSERT INTO users (id, username, password_hash, role, disabled, created_at, password_changed_at)
         VALUES (?, 'user1', '$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$aGFzaGhhc2g', 'member', 0, '2027-01-15T08:00:00.000Z', '2027-01-15T08:00:00.000Z')",
        text
    )
    .execute(database.write_pool())
    .await
    .unwrap();
    id
}

/// Mode `n` of `owner`, named `name`, stored as `json` whatever it holds: a
/// mode no API of this release would take.
async fn add_stored_mode(
    database: &sqlite::Database,
    n: u8,
    owner: UserId,
    name: &str,
    json: &str,
) -> ModeId {
    let at = DateTime::from_timestamp_millis(1_800_000_000_000 + i64::from(n) * 60_000).unwrap();
    let id = ModeId::new_v7(at, [n; 10]).unwrap();
    let text = id.to_string();
    let owner = owner.to_string();
    sqlx::query!(
        "INSERT INTO modes (id, owner_user_id, name, visibility, definition_json, version, created_at, updated_at)
         VALUES (?, ?, ?, 'private', ?, 1, '2027-01-15T08:00:00.000Z', '2027-01-15T08:00:00.000Z')",
        text,
        owner,
        name,
        json
    )
    .execute(database.write_pool())
    .await
    .unwrap();
    id
}

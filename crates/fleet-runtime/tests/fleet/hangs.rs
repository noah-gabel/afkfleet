//! What's noted of the bots' hangs outlives the fleet (Plan.md P18.49): an
//! agent that starts again hands its new fleet the notes of the last one.
//!
//! The tests keep the notes themselves, in place of the agent's file: a new
//! fleet gets exactly what the last one's keeper was handed.

use core::time::Duration;
use std::collections::BTreeMap;

use fleet_core::bot::{
    BotNotification, BotSnapshot, BotState, DesiredRunState, FailReason, HangNote, PauseReason,
    StickyState,
};
use fleet_core::disconnect::ConflictKind;
use fleet_core::id::BotId;
use fleet_core::mc::SessionEvent;
use fleet_runtime::{FleetEventKind, HangKeeper, HangNotes};
use fleet_testkit::mc::SessionController;
use rstest::rstest;

use crate::harness::{
    BOT, Harness, OTHER, Setup, advance, anchor, emit, id, ms, running, secs, settle, spec,
    step_seconds, stopped,
};

const KEPT_HANGING: BotState = BotState::Failed {
    reason: FailReason::ConnectionHung,
};

type Notes = BTreeMap<BotId, HangNote>;

/// A fleet that starts with `notes`, and whoever keeps them. Every fleet
/// starts at the same moment by the wall clock, [`anchor`].
async fn fleet(notes: Notes) -> (Harness, HangKeeper) {
    let mut setup = Setup::new();
    setup.hangs = HangNotes::new(&notes, anchor());
    let keeper = setup.hangs.keeper();
    (setup.start().await, keeper)
}

/// Takes what is to be kept, if there's anything, and says it is.
async fn kept(keeper: &mut HangKeeper) -> Option<Notes> {
    let unkept = tokio::time::timeout(ms(1), keeper.changed()).await.ok()?;
    keeper.done(&unkept);
    settle().await;
    Some(unkept.notes().clone())
}

/// `controller`'s session hangs until the watchdog gives it up.
async fn hang(controller: &SessionController) {
    controller.freeze_ticks();
    step_seconds(30).await;
}

/// Bot `bot`'s session `index` joins.
async fn joined(fleet: &Harness, bot: &str, index: usize) -> SessionController {
    let controller = fleet.session(index).await;
    emit(&controller, SessionEvent::Joined);
    settle().await;
    assert!(matches!(fleet.state(bot).await, BotState::Online { .. }));
    controller
}

/// How many hangs are noted of the test's bot.
fn count(notes: &Notes) -> usize {
    notes.get(&id(BOT)).map_or(0, |note| note.times().count())
}

/// `notes` as a fleet reads them that starts `later` than the one they were
/// made in.
fn read_later(notes: &Notes, later: Duration) -> Notes {
    let moved = |note: &HangNote| HangNote::at(note.times().map(|hang| hang - later));
    notes
        .iter()
        .map(|(&bot, note)| (bot, moved(note)))
        .collect()
}

/// `count` hangs, the last one `ago` before the fleet starts and each of the
/// others a minute earlier.
fn hung(count: u32, ago: Duration) -> HangNote {
    HangNote::at((0..count).map(|earlier| anchor() - ago - secs(60) * earlier))
}

/// The agent ends after each hang without a word, as if it was killed: the
/// next fleet knows only what was handed to the keeper.
#[tokio::test(start_paused = true)]
async fn a_bot_that_hangs_once_in_each_fleet_stops_at_its_third() {
    let mut notes = Notes::new();
    for hangs in 1..=2 {
        let (fleet, mut keeper) = fleet(notes).await;
        fleet.apply(running(BOT, "AfkBot1")).await;
        let controller = joined(&fleet, BOT, 0).await;

        hang(&controller).await;
        notes = kept(&mut keeper).await.expect("the hang is noted");

        assert_eq!(count(&notes), hangs);
        notes = read_later(&notes, secs(60));
        fleet.task.abort();
    }
    let (fleet, mut keeper) = fleet(notes).await;
    fleet.apply(running(BOT, "AfkBot1")).await;
    let controller = joined(&fleet, BOT, 0).await;

    hang(&controller).await;
    notes = kept(&mut keeper).await.expect("the hang is noted");
    assert_eq!(count(&notes), 3);
    assert_eq!(fleet.state(BOT).await, KEPT_HANGING);
    fleet.task.abort();

    // And it stays stopped in the next one, as long as that runs.
    let (fleet, _keeper) = self::fleet(read_later(&notes, secs(60))).await;
    fleet.apply(running(BOT, "AfkBot1")).await;
    advance(secs(2 * 3_600)).await;
    assert_eq!(fleet.state(BOT).await, KEPT_HANGING);
    assert_eq!(fleet.fake.session_count(), 0);
}

/// Two hangs that are still young when the bot starts, and over when its
/// next one comes.
#[tokio::test(start_paused = true)]
async fn hangs_older_than_an_hour_dont_count_in_the_next_fleet_either() {
    let (fleet, mut keeper) = fleet(Notes::from([(id(BOT), hung(2, secs(3_520)))])).await;
    fleet.apply(running(BOT, "AfkBot1")).await;
    let controller = joined(&fleet, BOT, 0).await;

    step_seconds(60).await;
    hang(&controller).await;

    let notes = kept(&mut keeper).await.expect("the hang is noted");
    assert_eq!(count(&notes), 1);
    assert!(matches!(fleet.state(BOT).await, BotState::Backoff { .. }));
}

/// Three hangs were noted, and since then nothing: the bot was reset where
/// the note couldn't be written, or the agent didn't run. An old note stops
/// no bot.
#[rstest]
#[case::the_oldest_is_over(secs(3_481), 2)]
#[case::they_are_all_over(secs(7_200), 0)]
#[tokio::test(start_paused = true)]
async fn an_old_note_fails_no_bot(#[case] ago: Duration, #[case] left: usize) {
    let (fleet, mut keeper) = fleet(Notes::from([(id(BOT), hung(3, ago))])).await;
    let notes = kept(&mut keeper).await.expect("the old ones are dropped");
    assert_eq!(count(&notes), left);

    fleet.apply(running(BOT, "AfkBot1")).await;

    joined(&fleet, BOT, 0).await;
}

/// The clock went back a day between two runs: a noted hang counts for an
/// hour more, and no longer, whether or not the bot hangs in between.
#[tokio::test(start_paused = true)]
async fn hangs_noted_in_the_future_are_over_an_hour_after_the_start() {
    let ahead = HangNote::at([anchor() + secs(86_400), anchor() + secs(86_460)]);
    let (fleet, mut keeper) = fleet(Notes::from([(id(BOT), ahead)])).await;
    let notes = kept(&mut keeper).await.expect("they are put right");
    assert_eq!(
        notes,
        Notes::from([(id(BOT), HangNote::at([anchor(), anchor()]))])
    );
    fleet.apply(running(BOT, "AfkBot1")).await;
    let controller = joined(&fleet, BOT, 0).await;

    step_seconds(3_571).await;
    hang(&controller).await;

    let notes = kept(&mut keeper).await.expect("the hang is noted");
    assert_eq!(count(&notes), 1);
    assert!(matches!(fleet.state(BOT).await, BotState::Backoff { .. }));
}

/// What the agent knows of a hang is written before the bot's session is
/// torn down, which is what may end the agent, and before anyone is told.
#[tokio::test(start_paused = true)]
async fn nothing_is_told_or_done_about_a_hang_until_its_note_is_kept() {
    let (mut fleet, mut keeper) = fleet(Notes::new()).await;
    let controller = fleet.online(BOT, "AfkBot1", 0).await;
    fleet.drain();

    hang(&controller).await;

    assert!(matches!(fleet.state(BOT).await, BotState::Online { .. }));
    assert_eq!(fleet.drain(), []);
    assert!(!controller.is_torn_down());

    assert!(kept(&mut keeper).await.is_some());

    assert!(matches!(fleet.state(BOT).await, BotState::Backoff { .. }));
    assert!(controller.is_torn_down());
}

/// A disk that doesn't answer holds a bot back for two seconds, not for good.
#[tokio::test(start_paused = true)]
async fn a_bot_goes_on_when_its_note_cant_be_kept() {
    let (fleet, _keeper) = fleet(Notes::new()).await;
    let controller = fleet.online(BOT, "AfkBot1", 0).await;

    hang(&controller).await;
    advance(secs(2)).await;

    assert!(matches!(fleet.state(BOT).await, BotState::Backoff { .. }));
    assert!(controller.is_torn_down());
}

/// The agent shuts down, which stops every bot: no new start for any of them.
#[tokio::test(start_paused = true)]
async fn a_fleet_that_shuts_down_keeps_its_notes() {
    let (fleet, mut keeper) = fleet(Notes::new()).await;
    let controller = fleet.online(BOT, "AfkBot1", 0).await;
    hang(&controller).await;
    let notes = kept(&mut keeper).await.expect("the hang is noted");
    advance(secs(60)).await;
    joined(&fleet, BOT, 1).await;

    fleet.fleet.shutdown(secs(10)).await.unwrap();

    assert_eq!(count(&notes), 1);
    assert_eq!(kept(&mut keeper).await, None, "nothing changed since");
}

/// Whoever gave the bot knew nothing of its end, so it's told; and as long as
/// the agent runs only a reset starts it, with no hang behind it.
#[tokio::test(start_paused = true)]
async fn a_bot_noted_with_three_hangs_is_reported_and_starts_at_its_reset() {
    let (mut fleet, mut keeper) = fleet(Notes::from([(id(BOT), hung(3, secs(60)))])).await;

    fleet.apply(running(BOT, "AfkBot1")).await;
    advance(secs(3_600)).await;

    assert_eq!(fleet.fake.session_count(), 0);
    assert!(matches!(
        &fleet.kinds_of(BOT)[..],
        [
            FleetEventKind::StateChanged(BotSnapshot {
                state: KEPT_HANGING,
                ..
            }),
            FleetEventKind::Alert(BotNotification::Failed {
                reason: FailReason::ConnectionHung
            }),
        ]
    ));

    fleet.fleet.reset(id(BOT)).await.unwrap();
    settle().await;

    assert_eq!(kept(&mut keeper).await, Some(Notes::new()));
    assert_eq!(fleet.fake.session_count(), 1);
}

/// The server's word on a bot that paused goes before the agent's own notes.
#[tokio::test(start_paused = true)]
async fn a_bot_given_as_paused_is_paused_whatever_is_noted() {
    let paused = PauseReason::Conflict {
        kind: ConflictKind::DuplicateLogin,
    };
    let (fleet, _keeper) = fleet(Notes::from([(id(BOT), hung(3, secs(60)))])).await;

    fleet
        .fleet
        .apply(running(BOT, "AfkBot1"), Some(StickyState::Paused(paused)))
        .await
        .unwrap();
    settle().await;

    assert_eq!(fleet.state(BOT).await, BotState::Paused { reason: paused });
}

/// A bot that isn't to run starts none, and when someone starts it later,
/// its earlier hangs are over.
#[tokio::test(start_paused = true)]
async fn a_bot_that_was_stopped_begins_without_its_noted_hangs() {
    let (fleet, mut keeper) = fleet(Notes::from([(id(BOT), hung(2, secs(60)))])).await;
    fleet.apply(stopped(BOT, "AfkBot1")).await;
    assert_eq!(fleet.state(BOT).await, BotState::Stopped);
    assert_eq!(kept(&mut keeper).await, None);

    fleet.apply(running(BOT, "AfkBot1")).await;

    assert_eq!(kept(&mut keeper).await, Some(Notes::new()));
}

/// Whoever gets the bot next, or the same agent later, starts it anew.
#[rstest]
#[case::a_running_bot(hung(2, secs(60)), DesiredRunState::Running)]
#[case::a_stopped_bot(hung(2, secs(60)), DesiredRunState::Stopped)]
#[case::a_failed_bot(hung(3, secs(60)), DesiredRunState::Running)]
#[tokio::test(start_paused = true)]
async fn a_removed_bot_is_forgotten_and_no_other(
    #[case] note: HangNote,
    #[case] desired: DesiredRunState,
) {
    let (fleet, mut keeper) = fleet(Notes::from([(id(BOT), note), (id(OTHER), note)])).await;
    fleet.apply(spec(BOT, "AfkBot1", desired)).await;
    fleet.apply(spec(OTHER, "AfkBot2", desired)).await;

    fleet.remove(BOT).await;

    assert_eq!(
        kept(&mut keeper).await,
        Some(Notes::from([(id(OTHER), note)]))
    );
}

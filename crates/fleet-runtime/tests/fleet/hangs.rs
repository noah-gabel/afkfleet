//! What's noted of the bots' hangs outlives the fleet (Plan.md P18.49): an
//! agent that starts again hands its new fleet the notes of the last one.
//!
//! The tests keep the notes themselves, in place of the agent's file: a new
//! fleet gets exactly what the last one's keeper was handed.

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
    BOT, Harness, OTHER, Setup, advance, emit, id, ms, running, secs, settle, spec, step_seconds,
    stopped,
};

const KEPT_HANGING: BotState = BotState::Failed {
    reason: FailReason::ConnectionHung,
};

type Notes = BTreeMap<BotId, HangNote>;

/// A fleet that starts with `notes`, and whoever keeps them.
async fn fleet(notes: Notes) -> (Harness, HangKeeper) {
    let mut setup = Setup::new();
    setup.hangs = HangNotes::new(notes);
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

/// How many hangs `note` goes on with.
fn count(note: Option<&HangNote>) -> usize {
    match note {
        Some(HangNote::GoesOn(hangs)) => hangs.times().count(),
        other => panic!("{other:?} goes on with none"),
    }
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

        assert_eq!(count(notes.get(&id(BOT))), hangs);
        fleet.task.abort();
    }
    let (fleet, mut keeper) = fleet(notes).await;
    fleet.apply(running(BOT, "AfkBot1")).await;
    let controller = joined(&fleet, BOT, 0).await;

    hang(&controller).await;
    notes = kept(&mut keeper).await.expect("the hang is noted");
    assert_eq!(notes, Notes::from([(id(BOT), HangNote::Stopped)]));
    assert_eq!(fleet.state(BOT).await, KEPT_HANGING);
    fleet.task.abort();

    // And it stays stopped in the next one.
    let (fleet, _keeper) = self::fleet(notes).await;
    fleet.apply(running(BOT, "AfkBot1")).await;
    advance(secs(2 * 3_600)).await;
    assert_eq!(fleet.state(BOT).await, KEPT_HANGING);
    assert_eq!(fleet.fake.session_count(), 0);
}

/// An hour later the earlier hangs are over, also in another fleet: the
/// tests' clocks all start at the same moment, so the notes are moved back
/// instead.
#[tokio::test(start_paused = true)]
async fn hangs_older_than_an_hour_dont_count_in_the_next_fleet_either() {
    let (first, mut keeper) = fleet(Notes::new()).await;
    first.apply(running(BOT, "AfkBot1")).await;
    let controller = joined(&first, BOT, 0).await;
    hang(&controller).await;
    let hung = kept(&mut keeper).await.expect("the hang is noted");
    first.task.abort();
    let Some(HangNote::GoesOn(hangs)) = hung.get(&id(BOT)) else {
        panic!("{hung:?}");
    };
    let long_ago = hangs
        .times()
        .flat_map(|hang| [hang - secs(3_600), hang - secs(3_601)]);
    let notes = Notes::from([(
        id(BOT),
        HangNote::GoesOn(fleet_core::bot::Hangs::at(long_ago)),
    )]);
    let (fleet, mut keeper) = fleet(notes).await;
    fleet.apply(running(BOT, "AfkBot1")).await;
    let controller = joined(&fleet, BOT, 0).await;

    // 1 s after the first fleet's hang, by the clock both start anew.
    advance(secs(1)).await;
    hang(&controller).await;

    let notes = kept(&mut keeper).await.expect("the hang is noted");
    assert_eq!(count(notes.get(&id(BOT))), 1);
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

    assert_eq!(count(notes.get(&id(BOT))), 1);
    assert_eq!(kept(&mut keeper).await, None, "nothing changed since");
}

/// Whoever gave the bot knew nothing of its end, so it's told; and only a
/// reset starts it, with no hang behind it.
#[tokio::test(start_paused = true)]
async fn a_bot_noted_as_stopped_is_reported_and_starts_at_its_reset() {
    let (mut fleet, mut keeper) = fleet(Notes::from([(id(BOT), HangNote::Stopped)])).await;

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
    let (fleet, _keeper) = fleet(Notes::from([(id(BOT), HangNote::Stopped)])).await;

    fleet
        .fleet
        .apply(running(BOT, "AfkBot1"), Some(StickyState::Paused(paused)))
        .await
        .unwrap();
    settle().await;

    assert_eq!(fleet.state(BOT).await, BotState::Paused { reason: paused });
}

fn two_hangs() -> HangNote {
    HangNote::GoesOn(fleet_core::bot::Hangs::at([
        crate::harness::anchor(),
        crate::harness::anchor(),
    ]))
}

/// A bot that isn't to run starts none, and when someone starts it later,
/// its earlier hangs are over.
#[tokio::test(start_paused = true)]
async fn a_bot_that_was_stopped_begins_without_its_noted_hangs() {
    let (fleet, mut keeper) = fleet(Notes::from([(id(BOT), two_hangs())])).await;
    fleet.apply(stopped(BOT, "AfkBot1")).await;
    assert_eq!(fleet.state(BOT).await, BotState::Stopped);
    assert_eq!(kept(&mut keeper).await, None);

    fleet.apply(running(BOT, "AfkBot1")).await;

    assert_eq!(kept(&mut keeper).await, Some(Notes::new()));
}

/// Whoever gets the bot next, or the same agent later, starts it anew.
#[rstest]
#[case::a_running_bot(two_hangs(), DesiredRunState::Running)]
#[case::a_stopped_bot(two_hangs(), DesiredRunState::Stopped)]
#[case::a_failed_bot(HangNote::Stopped, DesiredRunState::Running)]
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

//! A watch of a bot's live view (Plan.md P18.9; ADR-0076), against fleet-testkit's fake sessions
//! on paused time: what a watch's first message is, how a change gets through, what a slow taker,
//! a lost message, a failing session and another watch make of it, and when nothing is asked.

use core::time::Duration;

use fleet_core::disconnect::DisconnectReason;
use fleet_core::live_view::caps::{BURST, BYTES_A_SECOND, PICTURE_EVERY};
use fleet_core::live_view::{Block, Draft, Fate, Radius, Seen, Standing, StateId, Ticket, Viewer};
use fleet_core::mc::{SessionError, SessionEvent};
use fleet_core::script::BlockPosition;
use fleet_runtime::{FleetError, VIEW_PACE, ViewNews, ViewWatch};
use fleet_testkit::mc::{FakeWorld, SessionController, fake_state_name};
use tokio::time::Instant;

use crate::harness::{
    BOT, Harness, OTHER, Setup, advance, bedrock, emit, id, ms, running, secs, settle, stopped,
};

/// Long enough for a picture of a small world, and for a change.
const A_MOMENT: Duration = secs(2);

/// How long a session keeps its encoder for a bot nobody asks for, and a little.
const FORGOTTEN: Duration = ms(10_100);

/// A block in the open, on the ground beside the bot.
const SPOT: BlockPosition = BlockPosition { x: 3, y: 64, z: 2 };

const fn rock(kind: u16) -> Block {
    Block::State(StateId(kind))
}

/// The world with a rock of `kind` at [`SPOT`].
fn world(kind: u16) -> FakeWorld {
    FakeWorld::default().with(SPOT, rock(kind))
}

const fn radius() -> Radius {
    Radius::One
}

/// A watch and the viewer behind it, which takes every message whole.
struct Follower {
    watch: ViewWatch,
    viewer: Viewer,
    /// Every message's place, and `None` for every [`ViewNews::Nothing`].
    told: Vec<Option<u32>>,
}

impl Follower {
    async fn of(harness: &Harness) -> Self {
        Self {
            watch: harness.fleet.watch_view(id(BOT), radius()).await.unwrap(),
            viewer: Viewer::new(),
            told: Vec::new(),
        }
    }

    /// The next news, if any comes within `within`.
    async fn next(&mut self, within: Duration) -> Option<ViewNews> {
        (tokio::time::timeout(within, self.watch.next()).await.ok())
            .map(|news| news.expect("the watch has ended"))
    }

    /// The next message, which is taken and left open.
    async fn takes(&mut self) -> Draft {
        match self.next(A_MOMENT).await {
            Some(ViewNews::Message(draft)) => draft,
            other => panic!("no message: {other:?}"),
        }
    }

    /// Shows everything that comes within `time`.
    async fn follows(&mut self, time: Duration) {
        let end = Instant::now() + time;
        while let Some(news) = self.next(end - Instant::now()).await {
            match news {
                ViewNews::Message(draft) => {
                    self.told.push(Some(draft.place()));
                    self.viewer.take(draft.bytes()).unwrap();
                    self.watch.sent(draft.ticket(), draft.bytes().len() / 2);
                }
                ViewNews::Nothing => {
                    self.told.push(None);
                    self.viewer = Viewer::new();
                }
            }
        }
    }

    /// Whether the watch has ended, without waiting.
    async fn has_ended(&mut self) -> bool {
        settle().await;
        let next = tokio::time::timeout(Duration::ZERO, self.watch.next()).await;
        matches!(next, Ok(None))
    }

    /// What the viewer shows at [`SPOT`].
    fn sees(&self) -> String {
        match self.viewer.block(SPOT) {
            Seen::Missing => "missing".to_owned(),
            Seen::Hidden => "hidden".to_owned(),
            Seen::Air => "air".to_owned(),
            Seen::Block(name) => name.as_str().to_owned(),
        }
    }
}

/// An online bot in `world`.
async fn online(harness: &Harness, world: FakeWorld) -> SessionController {
    let controller = harness.online(BOT, "AfkBot1", 0).await;
    controller.show_world(world);
    controller
}

/// The numbers the session's encoder went by, each once, in order.
fn numbers(controller: &SessionController) -> Vec<u64> {
    let mut numbers: Vec<u64> = (controller.asks().iter()).map(|ask| ask.watch).collect();
    numbers.dedup();
    numbers
}

/// How often the session was asked for a picture from its beginning.
fn pictures_asked_for(controller: &SessionController) -> usize {
    controller.asks().iter().filter(|ask| ask.anew).count()
}

/// What the session was told became of its messages.
fn fates(controller: &SessionController) -> Vec<(Ticket, Fate)> {
    (controller.asks().into_iter())
        .flat_map(|ask| ask.fates)
        .collect()
}

/// The messages the session was told are lost.
fn void(controller: &SessionController) -> Vec<Ticket> {
    (fates(controller).into_iter())
        .filter(|(_, fate)| *fate == Fate::Lost)
        .map(|(ticket, _)| ticket)
        .collect()
}

// --- A picture and its changes ---

#[tokio::test(start_paused = true)]
async fn a_watch_shows_the_world_and_what_changes_in_it() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;

    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;
    let before = (follower.viewer.is_whole(), follower.sees());
    controller.show_world(world(3));
    follower.follows(A_MOMENT).await;

    assert_eq!(before, (true, fake_state_name(StateId(2))));
    assert_eq!(follower.sees(), fake_state_name(StateId(3)));
    let places: Vec<u32> = follower.told.iter().map(|place| place.unwrap()).collect();
    let in_order: Vec<u32> = (0..).take(places.len()).collect();
    assert_eq!(places, in_order);
}

#[tokio::test(start_paused = true)]
async fn whatever_went_out_is_said_to_the_session_once() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;

    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;

    let fates = fates(&controller);
    assert_eq!(fates.len(), follower.told.len());
    assert!(fates.iter().all(|(_, fate)| *fate == Fate::Sent));
    let mut tickets: Vec<Ticket> = Vec::new();
    for (ticket, _) in fates {
        assert!(!tickets.contains(&ticket));
        tickets.push(ticket);
    }
}

/// Nobody takes the message that waits: what changes meanwhile is in the next one, and nothing is
/// asked for it.
#[tokio::test(start_paused = true)]
async fn a_message_nobody_took_holds_up_the_next() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;

    controller.show_world(world(3));
    advance(secs(1)).await;
    let asks = controller.asks().len();
    controller.show_world(world(4));
    advance(secs(3)).await;
    let meanwhile = controller.asks().len() - asks;
    follower.follows(A_MOMENT).await;

    assert!(meanwhile <= 1, "{meanwhile} asks");
    assert_eq!(follower.sees(), fake_state_name(StateId(4)));
}

/// What was made behind a lost message doesn't go out either.
#[tokio::test(start_paused = true)]
async fn what_is_lost_is_told_again_and_so_is_what_waited_behind_it() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;

    let first = follower.takes().await;
    advance(ms(100)).await;
    follower.watch.lost(first.ticket());
    follower.follows(A_MOMENT).await;

    assert_eq!(first.place(), 0);
    assert_eq!(follower.told.first(), Some(&Some(0)));
    assert!(follower.viewer.is_whole());
    assert_eq!(follower.sees(), fake_state_name(StateId(2)));
    assert_eq!(void(&controller).len(), 2);
}

/// A look that runs while a message is lost knows nothing of that: what it makes stands behind
/// the lost one, and a viewer that got it would stand still.
#[tokio::test(start_paused = true)]
async fn what_a_look_makes_while_a_message_is_lost_is_told_again_from_there() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;
    follower.told.clear();
    controller.delay_view(ms(300));
    controller.show_world(world(3));

    let lost = follower.takes().await;
    advance(ms(100)).await;
    let asks = controller.asks().len();
    follower.watch.lost(lost.ticket());
    settle().await;
    assert_eq!(controller.asks().len(), asks, "the look still runs");
    follower.follows(secs(3)).await;

    assert_eq!(follower.told.first(), Some(&Some(lost.place())));
    assert_eq!(follower.viewer.standing(), Standing::Following);
    assert_eq!(follower.sees(), fake_state_name(StateId(3)));
    assert_eq!(void(&controller).len(), 2);
}

/// What begins a picture stands behind nothing, so it goes out whatever was lost meanwhile.
#[tokio::test(start_paused = true)]
async fn a_picture_that_begins_while_a_message_is_lost_is_told() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(PICTURE_EVERY).await;
    follower.told.clear();
    controller.delay_view(ms(300));
    controller.show_world(world(3));
    advance(secs(1)).await;

    // While the message waits, so the look behind it asks for the picture.
    follower.watch.anew();
    let lost = follower.takes().await;
    advance(ms(100)).await;
    follower.watch.lost(lost.ticket());
    follower.follows(secs(5)).await;

    assert_ne!(lost.place(), 0);
    assert_eq!(follower.told.first(), Some(&Some(0)));
    assert!(follower.viewer.is_whole());
    assert_eq!(follower.sees(), fake_state_name(StateId(3)));
    assert_eq!(void(&controller), [lost.ticket()]);
}

/// Somebody who comes later gets a picture from its beginning, and the first viewer goes on.
#[tokio::test(start_paused = true)]
async fn a_picture_asked_for_begins_on_the_same_watch() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;
    let before = follower.told.len();

    follower.watch.anew();
    follower.follows(PICTURE_EVERY + PICTURE_EVERY).await;

    let after = follower.told.split_off(before);
    assert!(after.contains(&Some(0)), "{after:?}");
    assert!(follower.viewer.is_whole());
    assert_eq!(
        pictures_asked_for(&controller),
        2,
        "the watch's first, and this one"
    );
}

// --- Nothing is asked for a bot nobody watches ---

#[tokio::test(start_paused = true)]
async fn a_bot_nobody_watches_is_never_asked_for_its_view() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;

    advance(secs(10)).await;

    assert_eq!(controller.asks(), []);
}

#[tokio::test(start_paused = true)]
async fn a_watch_that_was_dropped_is_no_longer_asked_for() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;

    drop(follower);
    settle().await;
    let asks = controller.asks().len();
    advance(secs(10)).await;

    assert!(asks > 0);
    assert_eq!(controller.asks().len(), asks);
}

#[tokio::test(start_paused = true)]
async fn a_session_is_asked_at_its_pace() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;
    let before = controller.asks().len();

    follower.follows(secs(2)).await;

    let asks = u32::try_from(controller.asks().len() - before).unwrap();
    let paced = u32::try_from(secs(2).as_millis() / VIEW_PACE.as_millis()).unwrap();
    assert!((paced - 4..=paced + 15).contains(&asks), "{asks} asks");
}

// --- Another watch ---

/// Its picture begins anew on the same encoder, and nothing of the one before it gets to it.
#[tokio::test(start_paused = true)]
async fn a_watch_ends_the_one_before_it_and_begins_with_a_picture() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut before = Follower::of(&harness).await;
    before.follows(A_MOMENT).await;
    controller.show_world(world(3));
    let open = before.takes().await.ticket();

    let mut follower = Follower::of(&harness).await;
    controller.show_world(world(4));
    follower.follows(PICTURE_EVERY + A_MOMENT).await;

    // Whoever still holds the one before can ask for nothing.
    before.watch.anew();
    follower.follows(A_MOMENT).await;

    assert!(before.has_ended().await);
    assert_eq!(pictures_asked_for(&controller), 2, "each watch's first");
    assert_eq!(follower.told.first(), Some(&Some(0)));
    assert!(!follower.told.contains(&None), "{:?}", follower.told);
    assert!(follower.viewer.is_whole());
    assert_eq!(follower.sees(), fake_state_name(StateId(4)));
    assert_eq!(numbers(&controller).len(), 1);
    assert!(fates(&controller).contains(&(open, Fate::Lost)));
}

/// A message on its way to a watch that's replaced meanwhile.
#[tokio::test(start_paused = true)]
async fn a_message_made_for_the_watch_before_is_lost() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    controller.delay_view(ms(300));
    let before = Follower::of(&harness).await;
    advance(ms(100)).await;

    let mut follower = Follower::of(&harness).await;
    drop(before);
    follower.follows(secs(5)).await;

    assert_eq!(fates(&controller).first().unwrap().1, Fate::Lost);
    assert_eq!(follower.told.first(), Some(&Some(0)));
    assert!(follower.viewer.is_whole());
}

/// The session has let go of its encoder by then, so the next one goes by another number.
#[tokio::test(start_paused = true)]
async fn a_watch_long_after_the_last_one_has_an_encoder_of_its_own() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut before = Follower::of(&harness).await;
    before.follows(A_MOMENT).await;
    drop(before);

    advance(FORGOTTEN).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;

    assert_eq!(numbers(&controller).len(), 2);
    assert_eq!(follower.told.first(), Some(&Some(0)));
    assert!(!follower.told.contains(&None), "{:?}", follower.told);
}

/// Nobody took a message for so long that the session has let go of its encoder.
#[tokio::test(start_paused = true)]
async fn a_picture_nobody_took_for_long_begins_anew() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;
    controller.show_world(world(3));
    advance(secs(1)).await;

    advance(FORGOTTEN).await;
    follower.told.clear();
    follower.follows(A_MOMENT).await;

    assert_eq!(follower.told.get(1..3), Some(&[None, Some(0)][..]));
    assert_eq!(numbers(&controller).len(), 2);
    assert_eq!(follower.sees(), fake_state_name(StateId(3)));
}

// --- What a bot may send ---

/// What was sent counts for the bot and not for its watch: another one doesn't get around it.
#[tokio::test(start_paused = true)]
async fn a_bot_that_sent_too_much_waits_whoever_watches_it() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut before = Follower::of(&harness).await;
    let first = before.takes().await;
    let too_much = usize::try_from(BURST + 3 * BYTES_A_SECOND).unwrap();

    before.watch.sent(first.ticket(), too_much);
    settle().await;
    let asks = controller.asks().len();
    let mut follower = Follower::of(&harness).await;
    follower.follows(secs(2)).await;
    let meanwhile = controller.asks().len() - asks;
    follower.follows(secs(6)).await;

    assert!(meanwhile <= 1, "{meanwhile} asks");
    assert!(follower.viewer.is_whole());
}

// --- A watch over the bot's life ---

#[tokio::test(start_paused = true)]
async fn a_watch_outlives_its_session_with_nothing_at_its_end_and_a_picture_in_the_next() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;
    follower.told.clear();

    let ended = SessionEvent::Disconnected(DisconnectReason::ConnectionClosed);
    emit(&controller, ended);
    follower.follows(secs(3)).await;
    let at_the_end = core::mem::take(&mut follower.told);
    let next = (tokio::time::timeout(secs(20), harness.fake.session(1)).await).unwrap();
    emit(&next, SessionEvent::Joined);
    next.show_world(world(3));
    follower.follows(A_MOMENT).await;

    assert_eq!(at_the_end, [None]);
    assert_eq!(follower.told.first(), Some(&Some(0)));
    assert_eq!(follower.sees(), fake_state_name(StateId(3)));
    assert_ne!(numbers(&controller), numbers(&next));
}

/// What a failing look made can't be known, so the picture is void and begins on another number.
#[tokio::test(start_paused = true)]
async fn a_look_that_fails_is_told_once_and_a_picture_follows() {
    let harness = Setup::new().start().await;
    let controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;
    follower.told.clear();

    controller.fail_view(SessionError::TimedOut);
    controller.show_world(world(3));
    follower.follows(secs(3)).await;
    let while_failing = core::mem::take(&mut follower.told);
    controller.succeed_view();
    follower.follows(A_MOMENT).await;

    assert_eq!(while_failing, [None]);
    assert_eq!(follower.told.first(), Some(&Some(0)));
    assert_eq!(follower.sees(), fake_state_name(StateId(3)));
}

#[tokio::test(start_paused = true)]
async fn a_bot_without_a_session_has_nothing_around_it_at_once() {
    let harness = Setup::new().start().await;
    harness.apply(stopped(BOT, "AfkBot1")).await;

    let mut follower = Follower::of(&harness).await;
    follower.follows(Duration::ZERO).await;
    follower.follows(secs(30)).await;

    assert_eq!(follower.told, [None]);
}

/// A session that ends before its first answer has told nothing either.
#[tokio::test(start_paused = true)]
async fn a_session_that_ends_before_its_first_message_says_nothing_is_known() {
    let harness = Setup::new().start().await;
    harness.apply(running(BOT, "AfkBot1")).await;
    let controller = harness.session(0).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(secs(1)).await;
    let before = follower.told.len();

    let ended = SessionEvent::Disconnected(DisconnectReason::ConnectionClosed);
    emit(&controller, ended);
    follower.follows(secs(1)).await;

    assert_eq!(before, 0);
    assert_eq!(follower.told, [None]);
}

#[tokio::test(start_paused = true)]
async fn removing_the_bot_ends_its_view() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;

    harness.remove(BOT).await;

    assert!(follower.has_ended().await);
}

#[tokio::test(start_paused = true)]
async fn the_fleets_shutdown_ends_every_view() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;
    follower.follows(A_MOMENT).await;

    let _report = harness.fleet.shutdown(secs(5)).await.unwrap();

    assert!(follower.has_ended().await);
}

#[tokio::test(start_paused = true)]
async fn a_bot_the_fleet_doesnt_hold_has_no_view() {
    let harness = Setup::new().start().await;

    let answer = harness.fleet.watch_view(id(OTHER), radius()).await;

    assert_eq!(answer.unwrap_err(), FleetError::UnknownBot);
}

/// The server asks for none, and the runtime gives none either (ADR-0067).
#[tokio::test(start_paused = true)]
async fn a_bedrock_bot_has_no_view_and_its_session_is_never_asked() {
    let harness = Setup::new().start().await;
    let login = crate::bedrock::login(Some("AfkBot1"));
    harness.credentials.push_answer(Ok(login.into()));
    harness.apply(bedrock(running(BOT, "AfkBot1"))).await;
    let controller = harness.session(0).await;
    controller.show_world(world(2));
    emit(&controller, SessionEvent::Joined);
    settle().await;

    let answer = harness.fleet.watch_view(id(BOT), radius()).await;
    advance(FORGOTTEN).await;

    assert_eq!(answer.unwrap_err(), FleetError::NoLiveView);
    assert_eq!(controller.asks().len(), 0);
}

#[tokio::test(start_paused = true)]
async fn debug_output_names_nothing_of_a_picture() {
    let harness = Setup::new().start().await;
    let _controller = online(&harness, world(2)).await;
    let mut follower = Follower::of(&harness).await;

    let draft = follower.takes().await;
    let printed = format!("{:?} {:?}", follower.watch, ViewNews::Message(draft));

    assert!(!printed.contains("rock"), "{printed}");
    assert!(!printed.contains('['), "{printed}");
}

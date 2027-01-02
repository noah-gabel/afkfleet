//! The service over made-up streams: who gets a place, what the agents are
//! asked for and when, what ends a view, and who is named. What one bot's
//! viewers are sent is [`super::bot`]'s own tests', and the real streams are
//! `tests/grpc_control/views.rs`'s.

use std::sync::PoisonError;

use fleet_core::id::{AgentId, SessionId};
use fleet_core::system::Clock;
use fleet_proto::control::{ViewLacks, ViewSupport};
use fleet_testkit::system::{ManualClock, SeededRandom};
use rstest::rstest;
use secrecy::ExposeSecret as _;
use tokio::sync::broadcast::Receiver;

use super::*;
use crate::app::events::BusEvent;
use crate::infra::crypto::tokens::Sha256Tokens;

const START: chrono::DateTime<chrono::Utc> = chrono::DateTime::UNIX_EPOCH;

const BOT: u8 = 1;
const ANOTHER: u8 = 2;

fn bot(n: u8) -> BotId {
    BotId::new_v7(START, [n; 10]).unwrap()
}

/// Person `user` in their session `session`, for `of`.
fn holder(user: u8, session: u8, of: u8) -> Holder {
    Holder {
        user: UserId::new_v7(START, [user; 10]).unwrap(),
        session: SessionId::new_v7(START, [session; 10]).unwrap(),
        bot: bot(of),
    }
}

/// A stream of `agent` that holds a bot, whose hello said `level` and
/// `at_once`.
fn stream(agent: u8, level: u32, at_once: u32) -> ViewSource {
    ViewSource {
        agent: AgentId::new_v7(START, [agent; 10]).unwrap(),
        generation: 1,
        placement: 1,
        support: ViewSupport { level, at_once },
    }
}

/// The streams, as the service asks them.
#[derive(Debug, Default)]
struct MadeUp(Mutex<Streams>);

#[derive(Debug, Default)]
struct Streams {
    sources: HashMap<BotId, ViewSource>,
    told: Vec<(BotId, Option<u64>)>,
    busy: bool,
    /// How often somebody looked where bots run.
    looked: usize,
}

impl MadeUp {
    fn lock(&self) -> MutexGuard<'_, Streams> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ViewAgents for MadeUp {
    fn view_sources(&self, bots: &[BotId]) -> HashMap<BotId, ViewSource> {
        let mut streams = self.lock();
        streams.looked += 1;
        bots.iter()
            .filter_map(|bot| Some((*bot, *streams.sources.get(bot)?)))
            .collect()
    }

    fn watch_view(
        &self,
        source: &ViewSource,
        bot: BotId,
        ask: Option<ViewAsk>,
    ) -> Result<(), WatchRefused> {
        let mut streams = self.lock();
        if streams.sources.get(&bot) != Some(source) {
            return Err(WatchRefused::NotHeld);
        }
        assert!(source.support.level >= VIEWS_LEVEL, "{source:?}");
        if streams.busy {
            return Err(WatchRefused::Busy);
        }
        streams.told.push((bot, ask.map(|ask| ask.get().get())));
        Ok(())
    }
}

struct World {
    clock: ManualClock,
    streams: Arc<MadeUp>,
    views: LiveViewService,
    bus: Receiver<Arc<BusEvent>>,
}

impl World {
    fn new() -> Self {
        Self::bounded(LiveViewConfig::default())
    }

    fn bounded(bounds: LiveViewConfig) -> Self {
        let clock = ManualClock::new(START);
        let streams = Arc::new(MadeUp::default());
        let bus = EventBus::new();
        let heard = bus.subscribe();
        let views = LiveViewService::new(
            Arc::new(clock.clone()),
            Arc::new(Sha256Tokens::new(Arc::new(SeededRandom::new(7)))),
            Arc::clone(&streams) as Arc<dyn ViewAgents>,
            bus,
            bounds,
        );
        Self {
            clock,
            streams,
            views,
            bus: heard,
        }
    }

    /// The bot `of` runs on `source` from now on, or nowhere.
    fn runs(&self, of: u8, source: Option<ViewSource>) {
        {
            let mut streams = self.streams.lock();
            match source {
                Some(source) => streams.sources.insert(bot(of), source),
                None => streams.sources.remove(&bot(of)),
            };
        }
        self.views.keeper().moved(&[bot(of)]);
    }

    /// A ticket for `holder`, or why there's none.
    fn ticket(&self, holder: Holder, take_over: bool) -> Result<SecretString, LiveViewRefusal> {
        match self.views.reserve(holder, Edition::Java, take_over) {
            Ok(reserved) => Ok(reserved.ticket),
            Err(ReserveError::Refused(why)) => Err(why),
            Err(ReserveError::Mint(error)) => panic!("{error}"),
        }
    }

    fn open(&self, holder: Holder, ticket: &SecretString) -> LiveViewSeat {
        self.views.open(ticket.expose_secret(), holder).unwrap()
    }

    /// `holder` watches.
    fn watch(&self, holder: Holder) -> LiveViewSeat {
        let ticket = self.ticket(holder, false).unwrap();
        self.open(holder, &ticket)
    }

    /// What the agents were told since the last look.
    fn told(&self) -> Vec<(BotId, Option<u64>)> {
        core::mem::take(&mut self.streams.lock().told)
    }

    /// The bots whose watchers changed since the last look.
    fn news(&mut self) -> Vec<BotId> {
        let mut bots = Vec::new();
        while let Ok(event) = self.bus.try_recv() {
            match *event {
                BusEvent::Watchers(bot) => bots.push(bot),
                _ => panic!("{event:?}"),
            }
        }
        bots
    }

    /// `secs` later, and the sweep ran.
    fn later(&self, secs: u64) {
        self.clock.advance(Duration::from_secs(secs));
        self.views.sweep();
    }

    /// The agent's stream `source` says how `of`'s view stands, and then
    /// begins a picture that says `text`.
    fn begins(&self, source: ViewSource, of: u8, text: &str) {
        let keeper = self.views.keeper();
        keeper.status(
            source,
            ViewStatus {
                bot_id: bot(of),
                no_picture: true,
                lacks: ViewLacks::Nothing,
            },
        );
        keeper.part(
            source,
            ViewPart {
                bot_id: bot(of),
                data: text.as_bytes().to_vec(),
                begins_picture: true,
                ends_message: true,
            },
        );
    }
}

/// Everything there is for `seat`: each message as its text.
fn messages(seat: &mut LiveViewSeat) -> Vec<String> {
    let mut messages = Vec::new();
    while let Some(frame) = seat.make().unwrap() {
        if let Frame::Message(bytes) = frame {
            messages.push(String::from_utf8(bytes.as_ref().to_vec()).unwrap());
        }
    }
    messages
}

#[test]
fn an_agent_is_asked_once_somebodys_socket_is_open_and_hears_when_nobody_watches() {
    let world = World::new();
    let source = stream(1, 1, 4);
    world.runs(BOT, Some(source));
    let who = holder(1, 1, BOT);

    let ticket = world.ticket(who, false).unwrap();
    assert_eq!(world.told(), [], "a ticket alone watches nothing");

    let mut seat = world.open(who, &ticket);
    assert_eq!(world.told(), [(bot(BOT), Some(1))]);
    world.begins(source, BOT, "one");
    assert_eq!(messages(&mut seat), ["one"]);

    drop(seat);
    assert_eq!(world.told(), [(bot(BOT), None)]);
}

/// Each of them costs everybody a new picture, so they're asked for together.
#[test]
fn whoever_joins_costs_one_ask_in_five_seconds() {
    let world = World::new();
    let source = stream(1, 1, 4);
    world.runs(BOT, Some(source));
    let mut first = world.watch(holder(1, 1, BOT));
    world.begins(source, BOT, "one");
    messages(&mut first);
    world.told();

    let mut others = [
        world.watch(holder(2, 2, BOT)),
        world.watch(holder(3, 3, BOT)),
    ];
    world.later(4);
    assert_eq!(world.told(), [], "the last ask was 4 s ago");

    world.later(1);
    assert_eq!(world.told(), [(bot(BOT), Some(2))]);
    world.begins(source, BOT, "two");
    assert_eq!(messages(&mut first), ["two"]);
    for other in &mut others {
        assert_eq!(messages(other), ["two"]);
    }
}

/// Opening and closing again and again doesn't make an agent begin a picture
/// each time.
#[test]
fn whoever_opens_again_at_once_waits_for_the_next_ask() {
    let world = World::new();
    world.runs(BOT, Some(stream(1, 1, 4)));
    drop(world.watch(holder(1, 1, BOT)));
    assert_eq!(world.told(), [(bot(BOT), Some(1)), (bot(BOT), None)]);

    let _seat = world.watch(holder(1, 1, BOT));
    world.later(4);
    assert_eq!(world.told(), []);
    world.later(1);
    assert_eq!(world.told(), [(bot(BOT), Some(2))]);
}

#[test]
fn an_asks_number_rises_over_every_bot_and_stream() {
    let world = World::new();
    world.runs(BOT, Some(stream(1, 1, 4)));
    world.runs(ANOTHER, Some(stream(2, 1, 4)));

    let _seats = [
        world.watch(holder(1, 1, BOT)),
        world.watch(holder(2, 2, ANOTHER)),
    ];
    // Another stream is asked at once, whatever the one before it was.
    world.runs(BOT, Some(stream(3, 1, 4)));

    assert_eq!(
        world.told(),
        [
            (bot(BOT), Some(1)),
            (bot(ANOTHER), Some(2)),
            (bot(BOT), Some(3))
        ]
    );
}

#[test]
fn a_stream_without_room_is_told_later() {
    let world = World::new();
    world.runs(BOT, Some(stream(1, 1, 4)));
    world.streams.lock().busy = true;

    let seat = world.watch(holder(1, 1, BOT));
    world.later(1);
    assert_eq!(world.told(), []);
    world.streams.lock().busy = false;
    world.later(1);
    assert_eq!(world.told(), [(bot(BOT), Some(1))]);

    world.streams.lock().busy = true;
    drop(seat);
    world.later(1);
    assert_eq!(world.told(), []);
    world.streams.lock().busy = false;
    world.later(1);
    assert_eq!(world.told(), [(bot(BOT), None)]);
    world.later(60);
    assert_eq!(world.told(), [], "once is enough");
}

/// An agent that had no room to hear that nobody watches one bot any more isn't
/// full for good: the next bot's view waits until it has heard it.
#[test]
fn a_bot_waits_for_an_agent_that_has_still_to_let_another_one_go() {
    let world = World::new();
    world.runs(BOT, Some(stream(1, 1, 1)));
    world.runs(ANOTHER, Some(stream(1, 1, 1)));
    let first = world.watch(holder(1, 1, BOT));
    world.told();
    world.streams.lock().busy = true;
    drop(first);

    let mut seat = world.watch(holder(2, 2, ANOTHER));
    assert!(seat.make().is_ok(), "it isn't over");
    world.streams.lock().busy = false;
    // The sweep looks the bots over in no order.
    world.later(1);
    world.later(1);

    assert_eq!(world.told(), [(bot(BOT), None), (bot(ANOTHER), Some(2))]);
    assert!(seat.make().is_ok());
}

/// Whoever asks without an end costs nobody else a look at the streams.
#[test]
fn an_ask_too_many_looks_nowhere() {
    let world = World::new();
    world.runs(BOT, Some(stream(1, 1, 4)));
    let seat = world.watch(holder(1, 1, BOT));
    for _ in 0..fleet_api_types::live_view::LIVE_VIEW_ASKS_A_MINUTE {
        let before = world.streams.lock().looked;
        seat.ask();
        assert_eq!(world.streams.lock().looked, before + 1);
    }

    let before = world.streams.lock().looked;
    seat.ask();

    assert_eq!(world.streams.lock().looked, before);
}

#[test]
fn a_bedrock_bot_has_no_view_whatever_its_agent_can() {
    let world = World::new();
    world.runs(BOT, Some(stream(1, 0, 0)));

    let refused = world
        .views
        .reserve(holder(1, 1, BOT), Edition::Bedrock, false);

    assert!(matches!(
        refused,
        Err(ReserveError::Refused(LiveViewRefusal::Bedrock))
    ));
}

/// Every agent of a release so far.
#[test]
fn an_agent_that_says_level_0_is_sent_nothing_and_each_request_ends_there() {
    let world = World::new();
    world.runs(BOT, Some(stream(1, 0, 0)));

    for take_over in [false, true] {
        assert_eq!(
            world.ticket(holder(1, 1, BOT), take_over).unwrap_err(),
            LiveViewRefusal::AgentTooOld
        );
    }

    assert_eq!(world.told(), []);
    assert_eq!(world.views.inner.state().places.count(), (0, 0));
}

#[test]
fn a_second_view_is_refused_elsewhere_until_its_person_takes_over() {
    let world = World::new();
    world.runs(BOT, Some(stream(1, 1, 4)));
    world.runs(ANOTHER, Some(stream(1, 1, 4)));
    let mut first = world.watch(holder(1, 1, BOT));
    world.told();

    for of in [BOT, ANOTHER] {
        assert_eq!(
            world.ticket(holder(1, 2, of), false).unwrap_err(),
            LiveViewRefusal::Elsewhere
        );
        assert_eq!(first.make().map(|_| ()), Ok(()), "a refusal ends nothing");
    }

    let there = holder(1, 2, ANOTHER);
    let ticket = world.ticket(there, true).unwrap();
    assert_eq!(first.make(), Err(LiveViewClose::TakenOver));
    assert_eq!(world.told(), [(bot(BOT), None)]);
    let second = world.open(there, &ticket);
    // What the first one's socket still does changes nothing of the second's.
    drop(first);
    assert_eq!(world.told(), [(bot(ANOTHER), Some(2))]);
    assert_eq!(world.views.inner.state().places.count(), (0, 1));
    drop(second);
}

/// The server hasn't noticed yet that the connection is gone.
#[test]
fn a_session_takes_its_own_place_back_and_is_never_elsewhere() {
    let world = World::new();
    world.runs(BOT, Some(stream(1, 1, 4)));
    let who = holder(1, 1, BOT);
    let mut lost = world.watch(who);

    let ticket = world.ticket(who, false).unwrap();

    assert_eq!(lost.make(), Err(LiveViewClose::TakenOver));
    let mut seat = world.open(who, &ticket);
    drop(lost);
    assert_eq!(seat.make().map(|_| ()), Ok(()));
}

#[test]
fn as_many_bots_as_an_agent_sends_at_once_and_one_more_is_refused() {
    let world = World::new();
    for of in 1..=3 {
        world.runs(of, Some(stream(1, 1, 2)));
    }
    world.runs(4, Some(stream(2, 1, 2)));
    let _seats = [
        world.watch(holder(1, 1, 1)),
        world.watch(holder(2, 2, 2)),
        // Another viewer of a watched bot is none more for its agent.
        world.watch(holder(3, 3, 2)),
    ];

    assert_eq!(
        world.ticket(holder(4, 4, 3), false).unwrap_err(),
        LiveViewRefusal::MachineFull
    );
    // Another agent has room, and so has this one for whoever leaves a bot.
    assert!(world.ticket(holder(4, 4, 4), false).is_ok());
    assert!(world.ticket(holder(1, 1, 3), false).is_ok());
}

/// A ticket is a place already: two people can't both be promised the last
/// one.
#[test]
fn a_ticket_nobody_used_yet_counts_and_is_over_after_30_seconds() {
    let world = World::new();
    world.runs(1, Some(stream(1, 1, 1)));
    world.runs(2, Some(stream(1, 1, 1)));
    let ticket = world.ticket(holder(1, 1, 1), false).unwrap();

    let refused = || world.ticket(holder(2, 2, 2), false).map(|_| ());
    assert_eq!(refused(), Err(LiveViewRefusal::MachineFull));
    world.clock.advance(Duration::from_secs(29));
    assert_eq!(refused(), Err(LiveViewRefusal::MachineFull));
    world.clock.advance(Duration::from_secs(1));
    assert_eq!(refused(), Ok(()));

    let late = world
        .views
        .open(ticket.expose_secret(), holder(1, 1, 1))
        .map(|_| ());
    assert_eq!(late, Err(ViewTicketRefusal::Unknown));
}

#[test]
fn a_bot_that_runs_nowhere_is_waited_for() {
    let world = World::new();
    let who = holder(1, 1, BOT);
    let mut seat = world.watch(who);
    assert_eq!(world.told(), []);
    assert!(matches!(
        seat.make(),
        Ok(Some(Frame::Stands(Standing {
            no_picture: true,
            lacks: ViewLacks::Nothing
        })))
    ));
    assert_eq!(seat.make(), Ok(None));

    let source = stream(1, 1, 4);
    world.runs(BOT, Some(source));
    assert_eq!(world.told(), [(bot(BOT), Some(1))]);
    world.begins(source, BOT, "one");
    assert_eq!(messages(&mut seat), ["one"]);

    // It stops, and starts again in another placement.
    world.runs(BOT, None);
    assert!(matches!(seat.make(), Ok(Some(Frame::Stands(_)))));
    let again = ViewSource {
        placement: 2,
        ..source
    };
    world.runs(BOT, Some(again));
    assert_eq!(world.told(), [(bot(BOT), Some(2))]);
    world.begins(source, BOT, "late");
    world.begins(again, BOT, "two");
    assert_eq!(messages(&mut seat), ["two"]);
}

#[rstest]
#[case::an_old_agent(stream(2, 0, 0), LiveViewClose::AgentTooOld)]
#[case::an_agent_without_room(stream(1, 1, 1), LiveViewClose::MachineFull)]
#[test]
fn a_bot_that_moves_where_no_view_comes_from_ends_every_one_of_its(
    #[case] to: ViewSource,
    #[case] why: LiveViewClose,
) {
    let world = World::new();
    world.runs(ANOTHER, Some(stream(1, 1, 1)));
    world.runs(BOT, Some(stream(3, 1, 1)));
    let mut stays = world.watch(holder(9, 9, ANOTHER));
    let mut seats = [
        world.watch(holder(1, 1, BOT)),
        world.watch(holder(2, 2, BOT)),
    ];
    world.told();

    world.runs(BOT, Some(to));

    for seat in &mut seats {
        assert_eq!(seat.make(), Err(why));
    }
    assert_eq!(stays.make().map(|_| ()), Ok(()));
    assert_eq!(world.told(), [], "nothing goes to where no view comes from");
    // Their places are free, though both sockets still stand.
    assert_eq!(world.views.inner.state().places.count(), (0, 1));
}

/// One viewer who never reads holds up neither the other nor the agent.
#[test]
fn a_viewer_who_reads_nothing_costs_the_others_nothing() {
    let world = World::new();
    let source = stream(1, 1, 4);
    world.runs(BOT, Some(source));
    let mut reads = world.watch(holder(1, 1, BOT));
    let _never = world.watch(holder(2, 2, BOT));

    for n in 0..200 {
        world.clock.advance(Duration::from_secs(2));
        let text = format!("{n}{}", "x".repeat(64 * 1024));
        world.begins(source, BOT, &text);
        assert_eq!(messages(&mut reads), [text]);
    }
}

#[test]
fn a_viewer_is_named_from_their_first_picture_until_they_leave() {
    let mut world = World::new();
    world.runs(BOT, Some(stream(1, 1, 4)));
    let who = holder(1, 1, BOT);
    let mut seat = world.watch(who);
    assert_eq!(world.views.watchers(bot(BOT)), [], "nothing was shown yet");
    assert_eq!(world.news(), []);

    seat.shows();
    seat.shows();
    assert_eq!(world.views.watchers(bot(BOT)), [who.user]);
    assert_eq!(world.news(), [bot(BOT)], "once");

    seat.gone();
    drop(seat);
    assert_eq!(world.views.watchers(bot(BOT)), []);
    assert_eq!(world.news(), [bot(BOT)]);
}

#[test]
fn a_viewer_whose_connection_was_lost_stays_named_for_ten_seconds() {
    let mut world = World::new();
    world.runs(BOT, Some(stream(1, 1, 4)));
    let who = holder(1, 1, BOT);
    let mut seat = world.watch(who);
    seat.shows();
    world.news();

    // Lost, and back with a picture: the owner reads the same line.
    drop(seat);
    world.later(9);
    let mut seat = world.watch(who);
    seat.shows();
    world.later(60);
    assert_eq!(world.views.watchers(bot(BOT)), [who.user]);
    assert_eq!(world.news(), []);

    drop(seat);
    world.later(9);
    assert_eq!(world.views.watchers(bot(BOT)), [who.user]);
    world.later(1);
    assert_eq!(world.views.watchers(bot(BOT)), []);
    assert_eq!(world.news(), [bot(BOT)]);
}

#[rstest]
#[case::the_same_bot(BOT, true)]
#[case::another_one(ANOTHER, false)]
fn whoever_opens_a_view_elsewhere_stays_named_only_where_they_go(
    #[case] to: u8,
    #[case] named: bool,
) {
    let mut world = World::new();
    let mut first = world.watch(holder(1, 1, BOT));
    first.shows();
    world.news();

    world.ticket(holder(1, 2, to), true).unwrap();

    assert_eq!(!world.views.watchers(bot(BOT)).is_empty(), named);
    assert_eq!(!world.news().is_empty(), !named);
    // And the one that was ended names nobody any more.
    first.shows();
    world.later(11);
    first.shows();
    assert_eq!(world.views.watchers(bot(BOT)), []);
}

#[tokio::test]
async fn a_view_the_service_ends_wakes_its_socket() {
    let world = World::new();
    let first = world.watch(holder(1, 1, BOT));
    world.ticket(holder(1, 2, BOT), true).unwrap();

    assert_eq!(first.ended().await, LiveViewClose::TakenOver);
}

#[tokio::test]
async fn what_came_while_nobody_waited_wakes_at_once() {
    let world = World::new();
    let source = stream(1, 1, 4);
    world.runs(BOT, Some(source));
    let mut seat = world.watch(holder(1, 1, BOT));
    messages(&mut seat);

    world.begins(source, BOT, "one");

    seat.woken().await;
    assert_eq!(messages(&mut seat), ["one"]);
}

/// A picture, a name or a place has no way into a line.
#[test]
fn what_it_prints_are_counts() {
    let world = World::new();
    let who = holder(0xab, 0xcd, BOT);
    let seat = world.watch(who);
    world.ticket(holder(2, 2, BOT), false).unwrap();

    assert_eq!(
        format!("{:?}", world.views),
        "LiveViewService { reserved: 1, open: 1, bots: 1, .. }"
    );
    assert_eq!(
        format!("{seat:?}"),
        format!("LiveViewSeat {{ holder: {who:?}, number: 1, .. }}")
    );
}

#[test]
fn a_clock_that_goes_back_gives_no_place_for_ever() {
    let world = World::new();
    world.runs(1, Some(stream(1, 1, 1)));
    world.runs(2, Some(stream(1, 1, 1)));
    world.ticket(holder(1, 1, 1), false).unwrap();

    world.clock.set(fleet_core::time::sub(
        world.clock.now(),
        Duration::from_hours(1),
    ));
    world.later(0);
    world.later(30);

    assert!(world.ticket(holder(2, 2, 2), false).is_ok());
}

//! The bots' live facts on the server (Plan.md P18.7; ADR-0063, F1, F6,
//! F8): the leases, what the agents are asked for, the facts kept, and what
//! a socket is owed of them. Over the real registry, with streams the test
//! holds; no database and no socket.

// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use core::num::NonZeroU32;
use core::time::Duration;
use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use fleet_api_types::facts::FACTS_EVENT_MAX_WEIGHT;
use fleet_core::auth::SessionTimes;
use fleet_core::authz::{Actor, Role};
use fleet_core::id::{AgentId, BotId, RequestId, SessionId, UserId};
use fleet_core::live::{
    FASTEST, Food, Health, LiveFacts, LiveItem, LivePart, LiveParts, LiveSlot, LiveUpdate, Place,
    SlotValue, Vitals,
};
use fleet_core::mode::HotbarSlot;
use fleet_core::pki::CertFingerprint;
use fleet_core::placement::Runs;
use fleet_core::script::Position;
use fleet_core::script::menu::{Item, ItemData};
use fleet_core::value::{AgentCapacity, AgentName};
use fleet_proto::control::{AgentMessage, BotFacts, ServerMessage, WatchFacts};
use fleet_server::app::auth::SocketSession;
use fleet_server::app::live_facts::{
    ASK_AGAIN, FactsFeed, LEASE, LEASES_PER_USER, LiveFactsService, TOLD_BURST, WatchError,
    WatchedFacts,
};
use fleet_server::grpc::registry::{
    Activation, AgentRegistry, Halt, Hold, HoldEntry, Lease, Verdict,
};
use fleet_server::ports::agent_connections::{Admitted, StreamEnd};
use fleet_testkit::log_capture;
use fleet_testkit::system::ManualClock;
use proptest::prelude::*;
use rstest::rstest;
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;
use tracing::Level;

const T0: &str = "2027-01-15T08:00:00Z";

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn agent(n: u8) -> AgentId {
    AgentId::new_v7(at(T0), [n; 10]).unwrap()
}

fn bot(n: u8) -> BotId {
    BotId::new_v7(at(T0), [n; 10]).unwrap()
}

/// Session `n` of user `user`.
fn session(user: u8, n: u8) -> SocketSession {
    SocketSession {
        actor: Actor {
            id: UserId::new_v7(at(T0), [user; 10]).unwrap(),
            role: Role::Member,
        },
        session_id: SessionId::new_v7(at(T0), [n; 10]).unwrap(),
        times: SessionTimes {
            created_at: at(T0),
            refreshed_at: at(T0),
        },
    }
}

const VITALS: [LivePart; 1] = [LivePart::Vitals];
const INVENTORY: [LivePart; 1] = [LivePart::Inventory];

fn parts(parts: impl IntoIterator<Item = LivePart>) -> LiveParts {
    LiveParts::of(parts)
}

fn vitals(health: f32) -> Vitals {
    Vitals {
        health: Some(Health::try_new(health).unwrap()),
        max_health: None,
        food: Some(Food::try_new(20).unwrap()),
    }
}

fn place(x: f64) -> Place {
    Place::try_new(
        Position::try_new(x, 64.0, 0.5).unwrap(),
        90.0,
        0.0,
        "minecraft:overworld".parse().unwrap(),
    )
    .unwrap()
}

fn slot(index: u16) -> LiveSlot {
    LiveSlot::try_new(index).unwrap()
}

fn held(index: u8) -> HotbarSlot {
    HotbarSlot::try_from(index).unwrap()
}

fn dirt(count: u32) -> LiveItem {
    LiveItem::new(
        Item::new(
            "minecraft:dirt".parse().unwrap(),
            NonZeroU32::new(count).unwrap(),
            ItemData::new(Vec::new()),
        ),
        None,
    )
}

/// A stack with as much lore as an item keeps, so one a piece.
fn heavy(count: u32) -> LiveItem {
    LiveItem::new(
        Item::new(
            "minecraft:dirt".parse().unwrap(),
            NonZeroU32::new(count).unwrap(),
            ItemData::new(Vec::new()),
        )
        .with_lore(vec!["𝕏".repeat(128); 16]),
        None,
    )
}

/// A whole inventory: slot 0 of the hotbar in the hand, and `item` in every
/// slot.
fn inventory(item: &LiveItem) -> LiveFacts {
    LiveFacts::new().with_known_slots(
        held(0),
        LiveSlot::all().map(|slot| (slot, SlotValue::Item(item.clone()))),
    )
}

/// The slots a server says nothing of while a container is open: the armor
/// and the offhand (F4).
fn worn() -> [LiveSlot; 5] {
    [5, 6, 7, 8, 45].map(slot)
}

/// `update` with `slots` not known any more.
fn unknown(update: LiveUpdate, slots: impl IntoIterator<Item = LiveSlot>) -> LiveUpdate {
    slots.into_iter().fold(update, |update, slot| {
        update.with_slot(slot, SlotValue::NotKnown)
    })
}

/// `facts` as they're known beside an open container.
fn beside_a_container(facts: &LiveFacts) -> LiveFacts {
    let mut beside = facts.clone();
    beside.apply(&unknown(LiveUpdate::default(), worn()));
    beside
}

/// What a viewer who sees the bot and doesn't manage it may have of it.
fn without_place(_: BotId) -> LiveParts {
    parts([LivePart::Vitals, LivePart::Inventory])
}

/// The service over the registry it's told by, on a clock the test moves.
struct Rig {
    clock: ManualClock,
    registry: AgentRegistry,
    facts: LiveFactsService,
}

/// An agent's live stream, whose queue the test reads.
struct Stream {
    lease: Lease,
    queued: mpsc::Receiver<fleet_proto::generated::ServerMessage>,
    _ended: oneshot::Receiver<StreamEnd>,
}

impl Stream {
    /// The watches it was sent since the last look, and nothing else.
    fn watches(&mut self) -> Vec<(BotId, LiveParts)> {
        core::iter::from_fn(|| self.queued.try_recv().ok())
            .map(|message| match ServerMessage::try_from(message).unwrap() {
                ServerMessage::WatchFacts(WatchFacts { bot_id, parts }) => (bot_id, parts),
                other => panic!("not a watch: {other:?}"),
            })
            .collect()
    }
}

impl Rig {
    fn new() -> Self {
        let rig = Self::deaf();
        rig.registry.keep_facts_in(&rig.facts.keeper());
        rig
    }

    /// One whose registry tells the service nothing.
    fn deaf() -> Self {
        let clock = ManualClock::new(at(T0));
        let registry = AgentRegistry::new(Arc::new(clock.clone()));
        let facts = LiveFactsService::new(Arc::new(clock.clone()), Arc::new(registry.clone()));
        Self {
            clock,
            registry,
            facts,
        }
    }

    /// Agent `n`'s live stream at the facts level `level`, holding `bots`.
    fn stream_at(&self, n: u8, level: u32, bots: &[u8]) -> Stream {
        let lease = self
            .registry
            .claim(&Admitted {
                request: RequestId::new_v7(at(T0), [n; 10]).unwrap(),
                agent: agent(n),
                name: AgentName::try_from(format!("agent-{n}").as_str()).unwrap(),
                fingerprint: CertFingerprint::from_digest([n; 32]),
                not_after: at(T0) + TimeDelta::days(60),
                peer: None,
            })
            .unwrap();
        let (queue, mut queued) = mpsc::channel(64);
        let ended = self
            .registry
            .activate(
                &lease,
                Activation {
                    queue,
                    halt: Halt::default(),
                    connected_at: at(T0),
                    capacity: AgentCapacity::try_from(10_u32).unwrap(),
                    runs: Runs {
                        script_api: 1,
                        translator: false,
                    },
                    facts: level,
                    views: fleet_proto::control::ViewSupport::NONE,
                    taken: fleet_server::grpc::registry::TakenBytes::default(),
                    running: Vec::new(),
                    welcome: fleet_proto::generated::ServerMessage::default(),
                },
            )
            .unwrap();
        queued.try_recv().unwrap();
        self.registry
            .settle(
                lease.agent(),
                lease.generation(),
                bots.iter()
                    .map(|n| (bot(*n), entry(Hold::Assigned)))
                    .collect(),
                ServerMessage::Reconcile(Vec::new()),
            )
            .unwrap();
        queued.try_recv().unwrap();
        Stream {
            lease,
            queued,
            _ended: ended,
        }
    }

    fn stream(&self, n: u8, bots: &[u8]) -> Stream {
        self.stream_at(n, 1, bots)
    }

    /// Holds bot `n` as `hold` on `stream`, without a message.
    fn hold(&self, stream: &Stream, n: u8, hold: Hold) {
        self.registry
            .hold_and_send(
                stream.lease.agent(),
                stream.lease.generation(),
                bot(n),
                entry(hold),
                None,
            )
            .unwrap();
    }

    /// `stream` says `update` of bot `n`, as a message on the wire does.
    fn tell(&self, stream: &Stream, n: u8, update: LiveUpdate) {
        let facts = BotFacts {
            bot_id: bot(n),
            update,
        };
        let (verdict, _) = self
            .registry
            .admit(&stream.lease, &AgentMessage::Facts(facts.clone()));
        if let Verdict::Facts(source) = verdict {
            self.registry.tell_facts(source, facts);
        }
    }

    /// The same, 250 ms after the last one.
    fn tell_next(&self, stream: &Stream, n: u8, update: LiveUpdate) {
        self.clock.advance(FASTEST);
        self.tell(stream, n, update);
    }

    fn watch(&self, session: SocketSession, bots: &[(u8, LiveParts)]) -> Vec<WatchedFacts> {
        let bots: Vec<_> = bots.iter().map(|(n, parts)| (bot(*n), *parts)).collect();
        self.facts.watch(session, &bots).unwrap()
    }

    /// What a watch of `named` of bot `n` is answered with, as facts: always
    /// whole.
    fn known(&self, session: SocketSession, n: u8, named: LiveParts) -> LiveFacts {
        let answer = self.watch(session, &[(n, named)]);
        assert_eq!(answer.len(), 1);
        let known = applied([&answer[0].facts]);
        assert_eq!(answer[0].facts, known.whole(named));
        known
    }
}

fn entry(hold: Hold) -> HoldEntry {
    HoldEntry {
        hold,
        since: at(T0),
        sent: None,
        stopping: None,
    }
}

/// What a viewer who knew nothing knows after `updates`.
fn applied<'a>(updates: impl IntoIterator<Item = &'a LiveUpdate>) -> LiveFacts {
    let mut facts = LiveFacts::new();
    for update in updates {
        facts.apply(update);
    }
    facts
}

/// The next frame `feed` has due at `now`, for a viewer who may have it all.
fn take(feed: &mut FactsFeed, now: Instant) -> Option<(BotId, LiveUpdate)> {
    feed.take(now, |_| LiveParts::ALL)
}

/// Every frame `feed` has due, without a wait: its gap is none.
fn frames(feed: &mut FactsFeed) -> Vec<(BotId, LiveUpdate)> {
    core::iter::from_fn(|| take(feed, Instant::now())).collect()
}

// --- What the agents are asked for ---------------------------------------------------------

#[test]
fn a_first_watch_asks_the_stream_that_holds_the_bot() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1, 2]);

    let answer = rig.watch(
        session(1, 1),
        &[
            (2, parts(VITALS)),
            (1, parts([LivePart::Place, LivePart::Vitals])),
        ],
    );

    let mut asked = stream.watches();
    asked.sort_unstable_by_key(|(bot, _)| *bot);
    assert_eq!(
        asked,
        [
            (bot(1), parts([LivePart::Place, LivePart::Vitals])),
            (bot(2), parts(VITALS)),
        ]
    );
    let answered = |n, named| WatchedFacts {
        bot: bot(n),
        agent_too_old: false,
        facts: LiveUpdate::forgetting(parts(named)),
    };
    assert_eq!(
        answer,
        [
            answered(2, vec![LivePart::Vitals]),
            answered(1, vec![LivePart::Vitals, LivePart::Place]),
        ],
        "in the request's order, and nothing is known yet"
    );
}

#[test]
fn a_second_viewer_is_given_the_whole_state_without_the_agent_being_asked_again() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    let close = parts([LivePart::Vitals, LivePart::Inventory]);
    rig.watch(session(1, 1), &[(1, close)]);
    let whole = inventory(&dirt(3)).with_vitals(vitals(7.0));
    rig.tell(&stream, 1, whole.whole(close));
    assert_eq!(stream.watches().len(), 1);

    let second = rig.known(session(2, 2), 1, close);
    let vitals_alone = rig.known(session(3, 3), 1, parts(VITALS));

    assert_eq!(second, whole);
    assert_eq!(vitals_alone, whole.only(parts(VITALS)), "only what's named");
    assert_eq!(stream.watches(), []);
}

#[test]
fn an_agent_is_asked_for_every_part_some_viewer_watches_and_no_other() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);

    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    let first = stream.watches();
    rig.watch(session(2, 2), &[(1, parts(INVENTORY))]);
    let both = stream.watches();
    rig.watch(session(2, 2), &[]);
    let one_again = stream.watches();

    assert_eq!(first, [(bot(1), parts(VITALS))]);
    assert_eq!(
        both,
        [(bot(1), parts([LivePart::Vitals, LivePart::Inventory]))]
    );
    assert_eq!(one_again, [(bot(1), parts(VITALS))]);
}

#[test]
fn a_part_nobody_watches_any_more_is_forgotten() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let close = parts([LivePart::Vitals, LivePart::Inventory]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    rig.watch(session(2, 2), &[(1, close)]);
    let whole = inventory(&dirt(3)).with_vitals(vitals(7.0));
    rig.tell(&stream, 1, whole.whole(close));

    rig.watch(session(2, 2), &[]);

    assert_eq!(
        rig.known(session(3, 3), 1, close),
        whole.only(parts(VITALS))
    );
}

#[test]
fn a_request_replaces_the_sessions_whole_watch() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1, 2]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    let _first = stream.watches();

    rig.watch(session(1, 1), &[(2, parts(VITALS))]);

    let mut asked = stream.watches();
    asked.sort_unstable_by_key(|(bot, _)| *bot);
    assert_eq!(asked, [(bot(1), LiveParts::NONE), (bot(2), parts(VITALS))]);
}

// --- The lease -----------------------------------------------------------------------------

#[test]
fn a_watch_renewed_in_time_goes_on_and_asks_nothing() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    rig.tell(&stream, 1, LiveUpdate::default().with_vitals(vitals(7.0)));
    let _first = stream.watches();

    for _ in 0..6 {
        rig.clock.advance(Duration::from_secs(10));
        rig.facts.sweep();
        assert_eq!(
            rig.known(session(1, 1), 1, parts(VITALS)).vitals(),
            Some(vitals(7.0))
        );
    }

    assert_eq!(stream.watches(), []);
}

#[test]
fn a_lease_that_isnt_renewed_ends_and_the_facts_are_forgotten() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    rig.tell(&stream, 1, LiveUpdate::default().with_vitals(vitals(7.0)));
    let _first = stream.watches();

    rig.clock
        .advance(LEASE.checked_sub(Duration::from_millis(1)).unwrap());
    rig.facts.sweep();
    let before_its_end = stream.watches();
    rig.clock.advance(Duration::from_millis(1));
    rig.facts.sweep();
    let at_its_end = stream.watches();

    assert_eq!(before_its_end, []);
    assert_eq!(at_its_end, [(bot(1), LiveParts::NONE)]);
    assert_eq!(
        rig.known(session(2, 2), 1, parts(VITALS)),
        LiveFacts::new(),
        "nobody watched, so nothing was kept"
    );
}

/// A clock that's set back must not keep a page's watch alive for the hours
/// it went back.
#[test]
fn a_lease_ends_when_the_clock_is_set_far_back() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    let _first = stream.watches();

    rig.clock.set(at("2027-01-15T07:00:00Z"));
    rig.facts.sweep();

    assert_eq!(stream.watches(), [(bot(1), LiveParts::NONE)]);
}

#[test]
fn an_empty_request_ends_the_watch() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    let _first = stream.watches();

    let answer = rig.watch(session(1, 1), &[]);

    assert_eq!(answer, []);
    assert_eq!(stream.watches(), [(bot(1), LiveParts::NONE)]);
}

#[test]
fn a_user_has_at_most_10_leases_and_one_more_changes_nothing() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1, 2]);
    for n in 0..LEASES_PER_USER {
        rig.watch(session(1, u8::try_from(n).unwrap()), &[(1, parts(VITALS))]);
        rig.clock.advance(Duration::from_secs(1));
    }
    let _first = stream.watches();

    let one_more = rig.facts.watch(session(1, 99), &[(bot(2), parts(VITALS))]);
    let ending_none = rig.facts.watch(session(1, 99), &[]);
    let renewed = rig.facts.watch(session(1, 3), &[(bot(1), parts(VITALS))]);
    let another_user = rig.facts.watch(session(2, 100), &[(bot(1), parts(VITALS))]);

    assert_eq!(
        one_more,
        Err(WatchError::TooManyWatches {
            // The first was made 10 s ago.
            retry_after: Duration::from_secs(20),
        })
    );
    assert!(ending_none.is_ok());
    assert!(renewed.is_ok());
    assert!(another_user.is_ok());
    assert_eq!(stream.watches(), [], "bot 2 is watched by nobody");
}

// --- Where the facts come from --------------------------------------------------------------

/// An agent of the last release has no `facts` in its hello (F5).
#[test]
fn an_agent_from_before_live_facts_is_never_sent_a_watch_and_its_bots_say_so() {
    let rig = Rig::new();
    let mut stream = rig.stream_at(1, 0, &[1]);

    let answer = rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    rig.facts.sweep();
    rig.tell(&stream, 1, LiveUpdate::default().with_vitals(vitals(7.0)));
    let renewed = rig.watch(session(1, 1), &[(1, parts(VITALS))]);

    assert!(answer[0].agent_too_old && renewed[0].agent_too_old);
    let nothing = LiveUpdate::forgetting(parts(VITALS));
    assert_eq!(renewed[0].facts, nothing, "it was never asked");
    assert_eq!(stream.watches(), []);
}

#[test]
fn a_bot_no_agent_holds_is_asked_for_once_one_does() {
    let rig = Rig::new();
    let answer = rig.watch(session(1, 1), &[(1, parts(VITALS))]);

    let mut stream = rig.stream(1, &[1]);

    assert!(!answer[0].agent_too_old, "its facts come once it's placed");
    assert_eq!(stream.watches(), [(bot(1), parts(VITALS))]);
}

#[test]
fn a_stream_that_ends_takes_its_facts_with_it_and_the_next_is_asked_again() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    let mut feed = rig.facts.feed(session(1, 1).session_id, Duration::ZERO);
    rig.tell(&stream, 1, LiveUpdate::default().with_vitals(vitals(7.0)));
    let _told = frames(&mut feed);

    drop(stream);
    let told = frames(&mut feed);
    let known = rig.known(session(1, 1), 1, parts(VITALS));
    let mut back = rig.stream(1, &[1]);

    assert_eq!(told, [(bot(1), LiveUpdate::forgetting(parts(VITALS)))]);
    assert_eq!(known, LiveFacts::new());
    assert_eq!(back.watches(), [(bot(1), parts(VITALS))]);
}

/// The agent's watch ended with the `Unassign` (F8), though the stream is
/// the same.
#[test]
fn a_bot_let_go_and_given_back_is_asked_for_again() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    rig.tell(&stream, 1, LiveUpdate::default().with_vitals(vitals(7.0)));
    let _first = stream.watches();

    rig.hold(&stream, 1, Hold::Releasing);
    let let_go = rig.known(session(1, 1), 1, parts(VITALS));
    rig.hold(&stream, 1, Hold::Assigned);

    assert_eq!(let_go, LiveFacts::new());
    assert_eq!(stream.watches(), [(bot(1), parts(VITALS))]);
}

/// The hints are only hints: what one that never came would have changed,
/// the next look at everything does.
#[test]
fn a_sweep_makes_up_for_a_hint_that_never_came() {
    let rig = Rig::deaf();
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    let mut stream = rig.stream(1, &[1]);
    let before = stream.watches();

    rig.facts.sweep();

    assert_eq!(before, []);
    assert_eq!(stream.watches(), [(bot(1), parts(VITALS))]);
}

/// More bots than a stream of the rig has room to be asked about at once.
fn crowd() -> Vec<u8> {
    (1..=40).collect()
}

/// The one of them asked about last: the bots go in their IDs' order, and
/// an ID starts with its number's low digit.
const LATE: u8 = 31;

/// `parts` of each of the crowd, in the order they're asked for.
fn of_the_crowd(parts: LiveParts) -> Vec<(BotId, LiveParts)> {
    let mut every: Vec<_> = crowd().into_iter().map(|n| (bot(n), parts)).collect();
    every.sort_unstable_by_key(|(bot, _)| *bot);
    every
}

/// A person with many bots can't fill an agent's queue with their watch,
/// which would end its stream: what has no room now is asked later.
#[test]
fn watches_an_agents_queue_has_no_room_for_go_out_later() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &crowd());
    let watch: Vec<_> = crowd().into_iter().map(|n| (n, parts(VITALS))).collect();

    rig.watch(session(1, 1), &watch);
    let at_once = stream.watches();
    rig.facts.sweep();
    let mut heard = at_once.clone();
    heard.extend(stream.watches());
    heard.sort_unstable_by_key(|(bot, _)| *bot);
    rig.facts.sweep();

    assert_eq!(at_once.len(), 32, "half the queue");
    assert_eq!(heard, of_the_crowd(parts(VITALS)));
    assert_eq!(stream.watches(), [], "each one once");
}

/// An agent that had no room to hear that nobody watches hears it later, and
/// what it says until then is kept by nobody.
#[test]
fn an_agent_with_no_room_for_a_watchs_end_hears_it_later() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &crowd());
    let watch: Vec<_> = crowd().into_iter().map(|n| (n, parts(VITALS))).collect();
    rig.watch(session(1, 1), &watch);
    let _first = stream.watches();
    rig.facts.sweep();
    let _rest = stream.watches();

    rig.watch(session(1, 1), &[]);
    let at_once = stream.watches();
    rig.tell(
        &stream,
        LATE,
        LiveUpdate::default().with_vitals(vitals(7.0)),
    );
    let kept = rig.known(session(2, 2), LATE, parts(VITALS));
    rig.watch(session(2, 2), &[]);
    rig.facts.sweep();
    let mut heard = at_once.clone();
    heard.extend(stream.watches());
    heard.sort_unstable_by_key(|(bot, _)| *bot);

    assert_eq!(at_once.len(), 32);
    assert!(!at_once.contains(&(bot(LATE), LiveParts::NONE)));
    assert_eq!(kept, LiveFacts::new());
    assert_eq!(heard, of_the_crowd(LiveParts::NONE));
}

/// The agent never heard that nobody watched, so it has no reason to tell
/// again what the server forgot meanwhile: it's asked anew.
#[test]
fn a_bot_watched_again_before_its_agent_heard_of_the_end_is_asked_anew() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &crowd());
    let watch: Vec<_> = crowd().into_iter().map(|n| (n, parts(VITALS))).collect();
    rig.watch(session(1, 1), &watch);
    let _first = stream.watches();
    rig.facts.sweep();
    let _rest = stream.watches();
    rig.tell(
        &stream,
        LATE,
        LiveUpdate::default().with_vitals(vitals(7.0)),
    );

    rig.watch(session(1, 1), &[]);
    let known = rig.known(session(1, 1), LATE, parts(VITALS));
    let ends = stream.watches();
    rig.clock.advance(ASK_AGAIN);
    rig.facts.sweep();

    assert!(!ends.contains(&(bot(LATE), LiveParts::NONE)));
    assert_eq!(known, LiveFacts::new());
    assert!(
        stream.watches().contains(&(bot(LATE), parts(VITALS))),
        "never asked anew"
    );
}

/// Whatever an agent says unasked (F8): a bot nobody watches, and a part
/// nobody does.
#[test]
fn facts_nobody_asked_for_go_nowhere() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1, 2]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    let all = inventory(&dirt(3))
        .with_vitals(vitals(7.0))
        .with_place(place(1.0));

    rig.tell(&stream, 2, all.whole(LiveParts::ALL));
    rig.tell(&stream, 1, all.whole(LiveParts::ALL));

    assert_eq!(
        rig.known(session(2, 2), 2, LiveParts::ALL),
        LiveFacts::new()
    );
    assert_eq!(
        rig.known(session(1, 1), 1, LiveParts::ALL),
        all.only(parts(VITALS))
    );
}

// --- Every message is what it says (F8) ----------------------------------------------------

/// A second viewer's watch makes the bot tell everything anew, in pieces,
/// while its armor and offhand aren't known. The first viewer hears only what
/// differs, and nothing is forgotten.
#[test]
fn a_second_watch_while_slots_arent_known_tells_the_first_viewer_only_what_differs() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let first = session(1, 1);
    rig.watch(first, &[(1, parts(INVENTORY))]);
    let before = beside_a_container(&inventory(&heavy(1)));
    for piece in before.whole(parts(INVENTORY)).split() {
        rig.tell_next(&stream, 1, piece);
    }
    let mut feed = rig.facts.feed(first.session_id, Duration::ZERO);
    let mut seen = applied(frames(&mut feed).iter().map(|(_, update)| update));
    assert_eq!(seen, before);

    // The second viewer asks for the vitals too, so everything is told anew.
    let more = parts([LivePart::Vitals, LivePart::Inventory]);
    let second = rig.known(session(2, 2), 1, more);
    let changes = LiveUpdate::default()
        .with_held(held(4))
        .with_slot(slot(8), SlotValue::Item(heavy(1)))
        .with_slot(slot(40), SlotValue::Empty)
        .with_slot(slot(44), SlotValue::NotKnown);
    let mut after = before.clone().with_vitals(vitals(7.0));
    after.apply(&changes);
    let pieces = after.whole(more).split();
    let count = pieces.len();
    let mut told = LiveUpdate::default();
    for piece in pieces {
        rig.tell_next(&stream, 1, piece);
        for (_, update) in frames(&mut feed) {
            seen.apply(&update);
            told.merge(update);
        }
    }

    assert_eq!(second, before, "what's known, whole");
    assert!(count > 1, "{count} pieces");
    assert_eq!(told, changes);
    assert_eq!(seen, after.only(parts(INVENTORY)));
    assert_eq!(rig.known(session(2, 2), 1, more), after);
}

/// The bot left its world and is in the next one before the message went
/// out, right after a watch or long after it: what the message forgets is
/// forgotten, and only what it tells is known.
#[rstest]
#[case::right_after_a_watch(Duration::ZERO)]
#[case::long_after_it(Duration::from_secs(20))]
fn an_inventory_forgotten_and_told_in_part_is_known_in_that_part(#[case] since: Duration) {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    let close = parts(INVENTORY);
    rig.watch(watcher, &[(1, close)]);
    rig.tell(&stream, 1, inventory(&dirt(3)).whole(close));
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let _open = frames(&mut feed);
    rig.watch(session(2, 2), &[(1, LiveParts::ALL)]);
    rig.clock.advance(since);

    let update = LiveUpdate::forgetting(close)
        .with_held(held(2))
        .with_slot(slot(5), SlotValue::Item(dirt(9)));
    rig.tell_next(&stream, 1, update.clone());

    let now = LiveFacts::new().with_known_slots(held(2), [(slot(5), SlotValue::Item(dirt(9)))]);
    assert_eq!(rig.known(session(3, 3), 1, close), now);
    let mut seen = inventory(&dirt(3));
    for (_, frame) in frames(&mut feed) {
        seen.apply(&frame);
    }
    assert_eq!(seen, now);
}

/// A bot opens a container and closes it: five slots stop being known, and
/// are known again. Nothing else of the inventory is told for it.
#[test]
fn slots_that_stop_being_known_are_told_alone_and_so_are_they_when_they_come_back() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    let close = parts(INVENTORY);
    rig.watch(watcher, &[(1, close)]);
    let whole = inventory(&dirt(3));
    rig.tell(&stream, 1, whole.whole(close));
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let _open = frames(&mut feed);
    let beside = beside_a_container(&whole);

    rig.tell_next(&stream, 1, whole.diff(&beside, close));
    let opened = frames(&mut feed);
    let meanwhile = rig.known(session(2, 2), 1, close);
    rig.tell_next(&stream, 1, beside.diff(&whole, close));
    let closed = frames(&mut feed);

    assert_eq!(
        opened,
        [(bot(1), unknown(LiveUpdate::default(), worn()))],
        "not known, and nothing else said"
    );
    assert_eq!(meanwhile, beside);
    let back = worn()
        .into_iter()
        .fold(LiveUpdate::default(), |back, slot| {
            back.with_slot(slot, SlotValue::Item(dirt(3)))
        });
    assert_eq!(closed, [(bot(1), back)]);
    assert_eq!(rig.known(session(2, 2), 1, close), whole);
}

/// Slots without the held one aren't known (F2): the first piece of an
/// answer was lost, say. No viewer is told of them, so they aren't kept
/// either, or they'd count as told once the held slot comes.
#[test]
fn slots_told_without_the_held_one_are_neither_known_nor_kept() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    let close = parts(INVENTORY);
    rig.watch(watcher, &[(1, close)]);
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let mut seen = applied(frames(&mut feed).iter().map(|(_, update)| update));

    let alone = LiveUpdate::default().with_slot(slot(9), SlotValue::Item(dirt(3)));
    rig.tell_next(&stream, 1, alone);
    let early = frames(&mut feed);
    rig.tell_next(&stream, 1, LiveUpdate::default().with_held(held(0)));
    for (_, frame) in frames(&mut feed) {
        seen.apply(&frame);
    }

    assert_eq!(early, []);
    let known = rig.known(watcher, 1, close);
    assert_eq!(known, LiveFacts::new().with_known_slots(held(0), []));
    assert_eq!(seen, known, "the viewer was never told of it");
}

/// The bot left its world: nothing of it is told anew.
#[test]
fn a_part_the_bot_no_longer_knows_is_forgotten_at_once() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, LiveParts::ALL)]);
    let whole = inventory(&dirt(3))
        .with_vitals(vitals(7.0))
        .with_place(place(1.0));
    rig.tell(&stream, 1, whole.whole(LiveParts::ALL));
    let mut feed = rig.facts.feed(session(1, 1).session_id, Duration::ZERO);
    let _whole = frames(&mut feed);

    rig.tell_next(&stream, 1, LiveUpdate::forgetting(LiveParts::ALL));

    assert_eq!(
        frames(&mut feed),
        [(bot(1), LiveUpdate::forgetting(LiveParts::ALL))]
    );
    assert_eq!(
        rig.known(session(1, 1), 1, LiveParts::ALL),
        LiveFacts::new()
    );
}

// --- How fast an agent may tell -------------------------------------------------------------

#[test]
fn an_agent_at_the_contracts_pace_loses_nothing_even_when_4_s_of_it_come_together() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    let _first = stream.watches();
    let health = |n: u32| f32::from(u8::try_from(n % 20).unwrap());

    for n in 0..100 {
        rig.tell_next(
            &stream,
            1,
            LiveUpdate::default().with_vitals(vitals(health(n))),
        );
    }
    rig.clock.advance(FASTEST * TOLD_BURST);
    for n in 0..TOLD_BURST {
        rig.tell(
            &stream,
            1,
            LiveUpdate::default().with_vitals(vitals(health(n))),
        );
    }

    assert_eq!(
        rig.known(session(1, 1), 1, parts(VITALS)).vitals(),
        Some(vitals(health(TOLD_BURST - 1)))
    );
    assert_eq!(stream.watches(), []);
}

/// What's lost is said: the parts it was about are no longer known, and the
/// agent is asked for them again, at most once in 5 s.
#[test]
fn facts_told_too_fast_are_forgotten_and_asked_for_again_at_most_once_in_5_s() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    let watched = parts([LivePart::Vitals, LivePart::Place]);
    rig.watch(session(1, 1), &[(1, watched)]);
    let _first = stream.watches();
    let flood = || {
        rig.tell(&stream, 1, LiveUpdate::default().with_place(place(1.0)));
        for n in 0..200_u8 {
            let health = f32::from(n % 20);
            rig.tell(
                &stream,
                1,
                LiveUpdate::default().with_vitals(vitals(health)),
            );
        }
    };

    flood();
    let at_once = rig.known(session(1, 1), 1, watched);
    rig.facts.sweep();
    let asked_at_once = stream.queued.len();
    rig.clock.advance(ASK_AGAIN);
    rig.facts.sweep();
    rig.facts.sweep();

    assert_eq!(
        at_once,
        LiveFacts::new().with_place(place(1.0)),
        "the vitals were lost, the place wasn't"
    );
    assert_eq!(asked_at_once, 0);
    assert_eq!(stream.watches(), [(bot(1), watched)]);
}

/// Once what's lost is said, the rest of a flood does nothing at all: the
/// line each loss leaves is there once, not once a message.
#[test]
fn a_flood_of_facts_is_dealt_with_once() {
    log_capture::install().unwrap();
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);

    for n in 0..200_u8 {
        let health = vitals(f32::from(n % 20));
        rig.tell(&stream, 1, LiveUpdate::default().with_vitals(health));
    }

    let lines = log_capture::count_at("fleet_server::app::live_facts", Level::DEBUG, "too fast");
    assert_eq!(lines, 1);
}

/// Only what somebody watches can be lost: an agent that's too fast with
/// anything else is no reason to ask it for anything.
#[test]
fn what_nobody_watches_is_no_loss_however_fast_it_is_told() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    rig.tell(&stream, 1, LiveUpdate::default().with_vitals(vitals(7.0)));
    let _first = stream.watches();

    for n in 0..200 {
        let place = place(f64::from(n));
        rig.tell(&stream, 1, LiveUpdate::default().with_place(place));
    }
    rig.clock.advance(ASK_AGAIN);
    rig.facts.sweep();

    assert_eq!(stream.watches(), [], "nothing was lost");
    assert_eq!(
        rig.known(session(1, 1), 1, parts(VITALS)).vitals(),
        Some(vitals(7.0))
    );
}

/// The gap before facts are asked for again is counted from a time kept
/// from before: a clock set back since must not stretch it.
#[test]
fn lost_facts_are_asked_for_again_though_the_clock_was_set_back() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    for _ in 0..=TOLD_BURST {
        rig.tell(&stream, 1, LiveUpdate::default().with_vitals(vitals(7.0)));
    }
    rig.facts.sweep();
    let _first = stream.watches();

    // Less than the lease is long, so the watch itself goes on.
    rig.clock.set(at("2027-01-15T07:59:40Z"));
    rig.facts.sweep();
    let set_back = stream.watches();
    rig.facts.sweep();

    assert_eq!(set_back, [(bot(1), parts(VITALS))]);
    assert_eq!(stream.watches(), [], "once");
}

// --- What a socket is owed ------------------------------------------------------------------

#[test]
fn a_socket_is_owed_every_change_merged_and_one_frame_a_bot_in_its_gap() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1, 2]);
    let watcher = session(1, 1);
    rig.watch(watcher, &[(1, parts(VITALS)), (2, parts(VITALS))]);
    let mut feed = rig.facts.feed(watcher.session_id, FASTEST);
    let _open = frames(&mut feed);
    let begun = Instant::now() + FASTEST;
    assert_eq!(feed.due(begun), None);
    let healthy = |health: f32| LiveUpdate::default().with_vitals(vitals(health));

    rig.tell_next(&stream, 1, healthy(9.0));
    let first = take(&mut feed, begun);
    for health in [8.0, 7.0, 6.0] {
        rig.tell_next(&stream, 1, healthy(health));
    }
    let within = begun + Duration::from_millis(249);
    let too_soon = (take(&mut feed, within), feed.due(within));
    rig.tell_next(&stream, 2, healthy(3.0));
    let another_bot = take(&mut feed, within);
    let merged = take(&mut feed, begun + FASTEST);

    assert_eq!(first, Some((bot(1), healthy(9.0))));
    assert_eq!(too_soon, (None, Some(begun + FASTEST)));
    assert_eq!(another_bot, Some((bot(2), healthy(3.0))));
    assert_eq!(merged, Some((bot(1), healthy(6.0))));
    assert_eq!(feed.due(begun + FASTEST), None);
}

/// A viewer whose last frame said 8 must hear of 10 again, whatever they
/// were told before.
#[test]
fn a_value_that_comes_back_is_still_said() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    rig.watch(watcher, &[(1, parts(VITALS))]);
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let _open = frames(&mut feed);
    let healthy = |health: f32| LiveUpdate::default().with_vitals(vitals(health));
    rig.tell_next(&stream, 1, healthy(10.0));
    rig.tell_next(&stream, 1, healthy(8.0));
    let taken = frames(&mut feed);

    rig.tell_next(&stream, 1, healthy(10.0));
    // The page renews while that frame waits: the answer says 10 too, but
    // the frame that says 8 may still be on its way behind it.
    let answered = rig.known(watcher, 1, parts(VITALS));

    assert_eq!(taken, [(bot(1), healthy(8.0))]);
    assert_eq!(answered.vitals(), Some(vitals(10.0)));
    assert_eq!(frames(&mut feed), [(bot(1), healthy(10.0))]);
}

#[test]
fn a_heavy_update_goes_out_in_pieces_in_order_and_a_change_meanwhile_joins_them() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    rig.watch(watcher, &[(1, parts(INVENTORY))]);
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let whole = inventory(&heavy(1));
    for piece in whole.whole(parts(INVENTORY)).split() {
        rig.tell_next(&stream, 1, piece);
    }

    let (_, first) = take(&mut feed, Instant::now()).unwrap();
    rig.tell_next(
        &stream,
        1,
        LiveUpdate::default()
            .with_slot(slot(5), SlotValue::Empty)
            .with_slot(slot(45), SlotValue::Item(dirt(1))),
    );
    let rest = frames(&mut feed);

    assert!(rest.len() > 1, "{} more", rest.len());
    let updates: Vec<&LiveUpdate> = core::iter::once(&first)
        .chain(rest.iter().map(|(_, update)| update))
        .collect();
    for update in &updates {
        assert!(update.weight() <= FACTS_EVENT_MAX_WEIGHT);
    }
    let seen = applied(updates);
    assert_eq!(seen, rig.known(watcher, 1, parts(INVENTORY)));
    assert_eq!(seen.slot(slot(5)), &SlotValue::Empty);
    assert_eq!(seen.slot(slot(45)), &SlotValue::Item(dirt(1)));
}

#[test]
fn the_bot_whose_last_frame_is_the_longest_ago_goes_first() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1, 2, 3]);
    let watcher = session(1, 1);
    let all = [(1, parts(VITALS)), (2, parts(VITALS)), (3, parts(VITALS))];
    rig.watch(watcher, &all);
    let mut feed = rig.facts.feed(watcher.session_id, FASTEST);
    let begun = Instant::now();
    let mut order = Vec::new();

    // A socket so slow that one frame goes out while every bot changes.
    for turn in 0..6_u8 {
        for n in [1, 2, 3] {
            let health = vitals(f32::from(turn + 1));
            rig.tell_next(&stream, n, LiveUpdate::default().with_vitals(health));
        }
        let now = begun + FASTEST * 2 * u32::from(turn);
        order.push(take(&mut feed, now).unwrap().0);
    }

    assert_eq!(order, [1, 2, 3, 1, 2, 3].map(bot));
}

#[test]
fn a_socket_that_opens_on_a_live_watch_is_owed_all_that_is_known_of_it() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    let close = parts([LivePart::Vitals, LivePart::Place]);
    rig.watch(watcher, &[(1, close)]);
    rig.tell(&stream, 1, LiveUpdate::default().with_vitals(vitals(7.0)));

    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);

    assert_eq!(
        frames(&mut feed),
        [(
            bot(1),
            LiveUpdate::forgetting(parts([LivePart::Place])).with_vitals(vitals(7.0))
        )],
        "the place isn't known now, whatever an earlier socket said"
    );
}

#[test]
fn a_watch_that_changes_says_nothing_forgotten_and_keeps_what_is_owed_of_the_rest() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1, 2]);
    let watcher = session(1, 1);
    let wide = parts([LivePart::Vitals, LivePart::Place]);
    rig.watch(watcher, &[(1, wide), (2, parts(VITALS))]);
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let _open = frames(&mut feed);
    let both = LiveUpdate::default()
        .with_vitals(vitals(7.0))
        .with_place(place(1.0));
    rig.tell(&stream, 1, both.clone());
    rig.tell(&stream, 2, both);

    rig.watch(watcher, &[(1, parts(VITALS))]);
    let narrower = frames(&mut feed);
    rig.watch(watcher, &[]);
    let ended = frames(&mut feed);

    assert_eq!(
        narrower,
        [(bot(1), LiveUpdate::default().with_vitals(vitals(7.0)))]
    );
    assert_eq!(ended, []);
}

#[test]
fn a_lease_that_ends_says_nothing_forgotten() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    rig.watch(watcher, &[(1, parts(VITALS))]);
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let _open = frames(&mut feed);
    rig.tell(&stream, 1, LiveUpdate::default().with_vitals(vitals(7.0)));

    rig.clock.advance(LEASE);
    rig.facts.sweep();

    assert_eq!(frames(&mut feed), []);
}

#[test]
fn a_socket_is_owed_only_its_own_sessions_parts() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    rig.watch(session(1, 1), &[(1, parts(VITALS))]);
    rig.watch(session(1, 2), &[(1, parts([LivePart::Place]))]);
    let mut vitals_alone = rig.facts.feed(session(1, 1).session_id, Duration::ZERO);
    let mut none = rig.facts.feed(session(1, 3).session_id, Duration::ZERO);
    let _open = frames(&mut vitals_alone);

    rig.tell(
        &stream,
        1,
        LiveUpdate::default()
            .with_vitals(vitals(7.0))
            .with_place(place(1.0)),
    );

    assert_eq!(
        frames(&mut vitals_alone),
        [(bot(1), LiveUpdate::default().with_vitals(vitals(7.0)))]
    );
    assert_eq!(frames(&mut none), []);
}

/// What a revoke does to the watch: the other viewer's goes on.
#[test]
fn a_bot_its_viewer_may_no_longer_see_leaves_their_watch_alone() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    let revoked = session(1, 1);
    let other = session(2, 2);
    rig.watch(revoked, &[(1, LiveParts::ALL)]);
    rig.watch(other, &[(1, parts(VITALS))]);
    let mut theirs = rig.facts.feed(revoked.session_id, Duration::ZERO);
    let mut others = rig.facts.feed(other.session_id, Duration::ZERO);
    let _open = (frames(&mut theirs), frames(&mut others));
    let _asked = stream.watches();
    let told = LiveUpdate::default().with_vitals(vitals(7.0));
    rig.tell(&stream, 1, told.clone());

    theirs.judge(|_| LiveParts::NONE);
    let asked = stream.watches();
    let after = LiveUpdate::default().with_vitals(vitals(6.0));
    rig.tell_next(&stream, 1, after.clone());

    assert_eq!(frames(&mut theirs), []);
    assert_eq!(frames(&mut others), [(bot(1), after)]);
    assert_eq!(
        asked,
        [(bot(1), parts(VITALS))],
        "only what's still watched"
    );
}

// --- What a viewer may have (F6) ------------------------------------------------------------

/// A viewer who doesn't manage the bot any more loses its place and nothing
/// else: at every socket of the session, at once, and the agent is asked for
/// it no more.
#[test]
fn a_viewer_who_loses_the_place_hears_so_at_once_and_goes_on_without_it() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1, 2]);
    let watcher = session(1, 1);
    let open = parts([LivePart::Vitals, LivePart::Place]);
    rig.watch(watcher, &[(1, open), (2, parts(VITALS))]);
    rig.watch(session(2, 2), &[(1, parts(VITALS))]);
    let told = |health: f32, x: f64| {
        LiveUpdate::default()
            .with_vitals(vitals(health))
            .with_place(place(x))
    };
    rig.tell_next(&stream, 1, told(9.0, 1.0));
    let _asked = stream.watches();
    let begun = Instant::now();
    let mut sockets = [
        rig.facts.feed(watcher.session_id, FASTEST),
        rig.facts.feed(watcher.session_id, FASTEST),
    ];
    for feed in &mut sockets {
        while take(feed, begun).is_some() {}
    }

    // Both wait for the gap's end when the grant is lowered.
    rig.tell_next(&stream, 1, told(8.0, 2.0));
    sockets[0].judge(without_place);
    let asked = stream.watches();
    let lost = sockets
        .each_mut()
        .map(|feed| (feed.take(begun, without_place), feed.due(begun)));
    rig.tell_next(&stream, 1, told(7.0, 3.0));
    let later = begun + FASTEST;
    let after = sockets
        .each_mut()
        .map(|feed| feed.take(later, without_place));

    assert_eq!(asked, [(bot(1), parts(VITALS))]);
    let forgotten = LiveUpdate::forgetting(parts([LivePart::Place])).with_vitals(vitals(8.0));
    for (frame, due) in lost {
        assert_eq!(frame, Some((bot(1), forgotten.clone())));
        assert_eq!(due, None);
    }
    for frame in after {
        assert_eq!(
            frame,
            Some((bot(1), LiveUpdate::default().with_vitals(vitals(7.0))))
        );
    }
}

/// The rights are judged where a frame is taken, whoever looked before: what
/// waits holds a place, and the frame doesn't.
#[test]
fn a_frame_holds_only_what_its_viewer_may_have_when_its_taken() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1, 2]);
    let watcher = session(1, 1);
    rig.watch(watcher, &[(1, LiveParts::ALL), (2, parts(VITALS))]);
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let _open = frames(&mut feed);
    let _asked = stream.watches();
    let told = LiveUpdate::default().with_vitals(vitals(9.0));
    rig.tell(&stream, 1, told.clone().with_place(place(1.0)));
    rig.tell(&stream, 2, told.clone());

    // Of bot 2 they may have nothing any more.
    let may = |of: BotId| {
        if of == bot(1) {
            without_place(of)
        } else {
            LiveParts::NONE
        }
    };
    let now = Instant::now();
    let taken = [
        feed.take(now, may),
        feed.take(now, may),
        feed.take(now, may),
    ];

    let mut frame = LiveUpdate::forgetting(parts([LivePart::Place]));
    frame.merge(told);
    assert_eq!(taken, [Some((bot(1), frame)), None, None]);
    assert_eq!(feed.due(now), None);
    assert_eq!(
        stream.watches(),
        [(bot(1), without_place(bot(1))), (bot(2), LiveParts::NONE)]
    );
}

/// A viewer who watched nothing but the place hears that it's gone too,
/// though the bot leaves their watch with it.
#[test]
fn a_viewer_who_watched_only_the_place_hears_that_its_gone() {
    let rig = Rig::new();
    let mut stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    let place_alone = parts([LivePart::Place]);
    rig.watch(watcher, &[(1, place_alone)]);
    rig.tell(&stream, 1, LiveUpdate::default().with_place(place(1.0)));
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let _open = frames(&mut feed);
    let _asked = stream.watches();

    feed.judge(without_place);
    let now = Instant::now();
    let taken = [feed.take(now, without_place), feed.take(now, without_place)];

    assert_eq!(
        taken,
        [Some((bot(1), LiveUpdate::forgetting(place_alone))), None]
    );
    assert_eq!(stream.watches(), [(bot(1), LiveParts::NONE)]);
}

/// Neither does a frame that says so wait for a bot they don't see any more
/// by then: `bot_removed` is all they hear.
#[test]
fn a_place_lost_with_the_bot_is_no_frame() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    rig.watch(watcher, &[(1, parts([LivePart::Place]))]);
    rig.tell(&stream, 1, LiveUpdate::default().with_place(place(1.0)));
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let _open = frames(&mut feed);

    feed.judge(without_place);
    let now = Instant::now();
    let taken = feed.take(now, |_| LiveParts::NONE);

    assert_eq!(taken, None);
    assert_eq!(feed.due(now), None);
}

/// Manage is taken and given back while the socket sends nothing. The page's
/// new watch is answered with the place, and what waited since the loss
/// must not take it away again.
#[test]
fn a_part_given_back_and_watched_anew_isnt_undone_by_what_waited() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    rig.watch(watcher, &[(1, LiveParts::ALL)]);
    // The other one goes on, so the server goes on knowing.
    rig.watch(session(2, 2), &[(1, LiveParts::ALL)]);
    rig.tell(&stream, 1, LiveUpdate::default().with_place(place(1.0)));
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let _open = frames(&mut feed);

    feed.judge(without_place);
    let mut seen = rig.known(watcher, 1, LiveParts::ALL);
    let answered = seen.clone();
    for (_, frame) in frames(&mut feed) {
        seen.apply(&frame);
    }

    assert_eq!(answered.place(), Some(&place(1.0)));
    assert_eq!(seen, answered);
}

#[tokio::test(start_paused = true)]
async fn a_change_wakes_the_socket_that_waits() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    rig.watch(watcher, &[(1, parts(VITALS))]);
    let mut feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let bound = Duration::from_secs(5);
    let _open = tokio::time::timeout(bound, feed.woken()).await;
    let _taken = frames(&mut feed);
    let asleep = tokio::time::timeout(bound, feed.woken()).await;

    // Owed before the wait starts, so nothing falls between a look and it.
    rig.tell(&stream, 1, LiveUpdate::default().with_vitals(vitals(7.0)));
    let woken = tokio::time::timeout(bound, feed.woken()).await;

    assert!(asleep.is_err(), "nothing changed");
    assert!(woken.is_ok());
}

/// Coordinates and an item's text are in no log, at any level: not through
/// a `Debug` either.
#[test]
fn no_debug_output_holds_a_fact() {
    let rig = Rig::new();
    let stream = rig.stream(1, &[1]);
    let watcher = session(1, 1);
    rig.watch(watcher, &[(1, LiveParts::ALL)]);
    let feed = rig.facts.feed(watcher.session_id, Duration::ZERO);
    let whole = inventory(&dirt(3))
        .with_vitals(vitals(7.0))
        .with_place(place(12_345.5));
    rig.tell(&stream, 1, whole.whole(LiveParts::ALL));
    let answered = rig.watch(watcher, &[(1, LiveParts::ALL)]);

    let printed = format!("{:?} {feed:?} {answered:?}", rig.facts);

    assert!(!answered[0].facts.is_empty());
    assert!(
        printed.starts_with("LiveFactsService { leases: 1, bots: 1, feeds: 1, .. } FactsFeed"),
        "{printed}"
    );
    assert!(!printed.contains("12345"), "{printed}");
    assert!(!printed.contains("dirt"), "{printed}");
}

// --- The rule of it all --------------------------------------------------------------------

/// One thing that happens to a watched bot, its agent and its one viewer.
#[derive(Debug, Clone)]
enum Step {
    /// The bot is like this now.
    World(Box<LiveFacts>),
    /// It left its world.
    Leave,
    /// The agent reads the watches it was sent.
    Hear,
    /// The agent sends the next piece of what it has to say.
    Say,
    /// The socket sends one frame.
    Frame,
    /// The page sends its watch again, for these parts, of which it may have
    /// no place while its user doesn't manage the bot.
    Renew(LiveParts),
    /// The page's user manages the bot from now on, or only sees it.
    Manage(bool),
    /// Another viewer comes for these parts, or goes.
    Other(LiveParts),
    /// The server looks everything over.
    Sweep,
}

/// An agent as F8 describes it: one update for each bot, merged until it's
/// sent, in pieces.
#[derive(Default)]
struct Honest {
    world: LiveFacts,
    asked: LiveParts,
    /// What it said, or has yet to say.
    said: LiveFacts,
    owed: LiveUpdate,
}

impl Honest {
    fn change(&mut self, world: LiveFacts) {
        let now = world.only(self.asked);
        self.owed.merge(self.said.diff(&now, self.asked));
        self.said = now;
        self.world = world;
    }

    fn hear(&mut self, asked: LiveParts) {
        self.asked = asked;
        self.said = self.world.only(asked);
        self.owed = self.said.whole(asked);
    }

    /// Its next message, about a third of a whole inventory.
    fn say(&mut self) -> Option<LiveUpdate> {
        let mut pieces = core::mem::take(&mut self.owed).split_at(1000).into_iter();
        let first = pieces.next()?;
        for piece in pieces {
            self.owed.merge(piece);
        }
        Some(first)
    }
}

/// A bot that knows some of its slots: its armor and its offhand come and go
/// with every container it opens, and any other may.
fn some_facts() -> impl Strategy<Value = LiveFacts> {
    let some_slot = || {
        prop_oneof![
            1 => Just(SlotValue::NotKnown),
            1 => Just(SlotValue::Empty),
            2 => (1_u32..4).prop_map(|count| SlotValue::Item(dirt(count))),
        ]
    };
    let slots = prop::collection::vec(some_slot(), 4);
    (0_u8..20, 0_u8..4, any::<bool>(), slots).prop_map(|(health, x, container, some)| {
        let whole = LiveFacts::new()
            .with_known_slots(
                held(x),
                LiveSlot::all().map(|slot| {
                    let value = match slot.get() {
                        5 => some.first(),
                        20 => some.get(1),
                        36 => some.get(2),
                        45 => some.get(3),
                        _ => None,
                    };
                    (slot, value.cloned().unwrap_or(SlotValue::Item(dirt(1))))
                }),
            )
            .with_vitals(vitals(f32::from(health)))
            .with_place(place(f64::from(x)));
        if container {
            beside_a_container(&whole)
        } else {
            whole
        }
    })
}

/// What the page's user may have of the bot, by whether they manage it.
fn may(manages: bool) -> LiveParts {
    if manages {
        LiveParts::ALL
    } else {
        without_place(bot(1))
    }
}

fn some_parts() -> impl Strategy<Value = LiveParts> {
    prop::collection::vec(prop::sample::select(LivePart::ALL.to_vec()), 1..=3).prop_map(parts)
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => some_facts().prop_map(|facts| Step::World(Box::new(facts))),
        1 => Just(Step::Leave),
        3 => Just(Step::Hear),
        6 => Just(Step::Say),
        3 => Just(Step::Frame),
        2 => some_parts().prop_map(Step::Renew),
        1 => any::<bool>().prop_map(Step::Manage),
        1 => some_parts().prop_map(Step::Other),
        1 => Just(Step::Other(LiveParts::NONE)),
        1 => Just(Step::Sweep),
    ]
}

proptest! {
    /// Whatever happens in between, a page that takes its last answer and
    /// then every frame in turn holds what the bot is like, once everybody
    /// said what they had to: each slot as it is, empty or not known, and the
    /// place only while its user manages the bot. No answer and no frame
    /// holds a place while they don't.
    #[test]
    fn a_page_ends_up_with_what_the_bot_is_like(steps in prop::collection::vec(step(), 1..60)) {
        let rig = Rig::new();
        let mut stream = rig.stream(1, &[1]);
        let mut agent = Honest::default();
        let page = session(1, 1);
        let mut manages = true;
        let mut watched = LiveParts::ALL;
        let mut seen = rig.known(page, 1, watched);
        let mut feed = rig.facts.feed(page.session_id, Duration::ZERO);

        for step in steps {
            match step {
                Step::World(facts) => agent.change(*facts),
                Step::Leave => agent.change(LiveFacts::new()),
                Step::Hear => {
                    for (_, asked) in stream.watches() {
                        agent.hear(asked);
                    }
                }
                Step::Say => {
                    if let Some(update) = agent.say() {
                        rig.tell_next(&stream, 1, update);
                    }
                }
                Step::Frame => {
                    if let Some((_, frame)) = feed.take(Instant::now(), |_| may(manages)) {
                        prop_assert!(manages || frame.place().is_none());
                        seen.apply(&frame);
                    }
                }
                Step::Renew(wanted) => {
                    let wanted = parts(wanted.iter().filter(|part| may(manages).contains(*part)));
                    if !wanted.is_empty() {
                        watched = wanted;
                        seen = rig.known(page, 1, watched);
                    }
                }
                Step::Manage(now) => {
                    manages = now;
                    feed.judge(|_| may(manages));
                    // What was lost comes back only with a new watch.
                    watched = parts(watched.iter().filter(|part| may(manages).contains(*part)));
                }
                Step::Other(wanted) => {
                    let wanted = (!wanted.is_empty()).then_some((1, wanted));
                    rig.watch(session(2, 2), wanted.as_slice());
                }
                Step::Sweep => rig.facts.sweep(),
            }
        }
        for (_, asked) in stream.watches() {
            agent.hear(asked);
        }
        while let Some(update) = agent.say() {
            rig.tell_next(&stream, 1, update);
        }
        while let Some((_, frame)) = feed.take(Instant::now(), |_| may(manages)) {
            prop_assert!(manages || frame.place().is_none());
            let unwatched = frame.forgotten().iter().find(|part| !watched.contains(*part));
            prop_assert!(unwatched.is_none_or(|part| part == LivePart::Place));
            seen.apply(&frame);
        }

        prop_assert_eq!(seen, agent.world.only(watched));
    }
}

//! A bot's live facts at the registry (Plan.md P18.7; ADR-0063, F5, F7,
//! F8): which stream a watch goes to, where a bot's facts come from, which
//! facts pass, and when whoever keeps them is told that a bot moved.

use fleet_core::live::{Food, Health, LivePart, LiveUpdate, Vitals};
use fleet_proto::control::{BotFacts, ViewLacks, ViewMessage, ViewStatus, WatchFacts};
use rstest::rstest;

use super::*;

/// Keeps what the registry tells it.
#[derive(Debug, Default)]
struct Heard {
    moved: StdMutex<Vec<Vec<BotId>>>,
    told: StdMutex<Vec<(FactsSource, BotId, LiveUpdate)>>,
}

impl Heard {
    fn moved(&self) -> Vec<Vec<BotId>> {
        core::mem::take(&mut *self.moved.lock().unwrap())
    }
}

impl FactsKeeper for Heard {
    fn moved(&self, bots: &[BotId]) {
        self.moved.lock().unwrap().push(bots.to_vec());
    }

    fn told(&self, source: FactsSource, bot: BotId, update: LiveUpdate) {
        self.told.lock().unwrap().push((source, bot, update));
    }
}

/// A registry that tells `Heard` of the facts, which the test keeps alive.
fn keeping() -> (AgentRegistry, Arc<Heard>) {
    let (registry, _) = registry();
    let heard = Arc::new(Heard::default());
    let keeper: Arc<dyn FactsKeeper> = Arc::clone(&heard) as Arc<dyn FactsKeeper>;
    registry.keep_facts_in(&keeper);
    (registry, heard)
}

/// Agent 1's live stream whose hello named the facts level `facts`, holding
/// `holds`, its queue `depth` deep and emptied.
fn live_at(
    registry: &AgentRegistry,
    facts: u32,
    depth: usize,
    holds: &[(u8, Hold)],
) -> (
    Lease,
    mpsc::Receiver<wire::ServerMessage>,
    oneshot::Receiver<StreamEnd>,
) {
    let lease = registry.claim(&admitted(1)).unwrap();
    let (queue, mut queued) = mpsc::channel(depth);
    let ended = registry
        .activate(
            &lease,
            Activation {
                facts,
                ..activation(queue, Vec::new())
            },
        )
        .unwrap();
    let _welcome = queued.try_recv().unwrap();
    settle(registry, &lease, holds);
    let _reconcile = queued.try_recv().unwrap();
    (lease, queued, ended)
}

fn vitals_and_place() -> LiveParts {
    LiveParts::of([LivePart::Vitals, LivePart::Place])
}

/// The next message queued for the agent, which must be a watch.
fn next(queued: &mut mpsc::Receiver<wire::ServerMessage>) -> Option<WatchFacts> {
    match ServerMessage::try_from(queued.try_recv().ok()?).unwrap() {
        ServerMessage::WatchFacts(watch) => Some(watch),
        other => panic!("not a watch: {other:?}"),
    }
}

/// Facts of `bot`: 7 points of health and 3 of food.
fn facts(bot: BotId) -> BotFacts {
    BotFacts {
        bot_id: bot,
        update: LiveUpdate::default().with_vitals(Vitals {
            health: Some(Health::try_new(7.0).unwrap()),
            max_health: None,
            food: Some(Food::try_new(3).unwrap()),
        }),
    }
}

/// Where bot `n`'s facts come from now.
fn source(registry: &AgentRegistry, n: u8) -> Option<FactsSource> {
    registry.facts_sources(&[bot(n)]).remove(&bot(n))
}

/// Holds bot `n` as `hold` on `lease`'s stream, with `message` first.
fn hold(registry: &AgentRegistry, lease: &Lease, n: u8, hold: Hold, message: ServerMessage) {
    registry
        .hold_and_send(
            lease.agent,
            lease.generation,
            bot(n),
            entry(hold, None),
            Some(message),
        )
        .unwrap();
}

fn spec(n: u8) -> BotSpec {
    super::scripted_spec(n)
}

fn assign(n: u8) -> ServerMessage {
    ServerMessage::Assign(Assignment {
        spec: spec(n),
        restore: None,
    })
}

#[test]
fn a_watch_goes_to_the_stream_that_holds_the_bot_assigned() {
    let (registry, _heard) = keeping();
    let (lease, mut queued, _ended) = live_at(&registry, 1, 8, &[(1, Hold::Assigned)]);

    let sent = registry.watch_facts(agent(1), lease.generation, bot(1), vitals_and_place());
    let ended = registry.watch_facts(agent(1), lease.generation, bot(1), LiveParts::NONE);

    assert_eq!((sent, ended), (Ok(()), Ok(())));
    assert_eq!(
        next(&mut queued),
        Some(WatchFacts {
            bot_id: bot(1),
            parts: vitals_and_place(),
        })
    );
    assert_eq!(
        next(&mut queued),
        Some(WatchFacts {
            bot_id: bot(1),
            parts: LiveParts::NONE,
        })
    );
}

/// An agent of the last release has no `facts` in its hello, and would end
/// its stream at a message it can't read (F5).
#[test]
fn a_stream_from_before_live_facts_is_never_sent_a_watch() {
    let (registry, _heard) = keeping();
    let (lease, mut queued, mut ended) = live_at(&registry, 0, 8, &[(1, Hold::Assigned)]);

    let sent = registry.watch_facts(agent(1), lease.generation, bot(1), vitals_and_place());

    assert_eq!(sent, Err(WatchRefused::AgentTooOld));
    assert_eq!(next(&mut queued), None);
    assert!(ended.try_recv().is_err(), "the stream lives on");
}

/// Which stream isn't sent a watch, and why.
#[derive(Debug, Clone, Copy)]
enum Off {
    AnotherGeneration,
    AnotherAgent,
    Ended,
    Freed,
    NotHeld,
    Releasing,
}

#[rstest]
#[case::another_generation(Off::AnotherGeneration, WatchRefused::NotConnected)]
#[case::another_agent(Off::AnotherAgent, WatchRefused::NotConnected)]
#[case::an_ended_stream(Off::Ended, WatchRefused::NotConnected)]
#[case::a_stream_that_is_gone(Off::Freed, WatchRefused::NotConnected)]
#[case::a_bot_it_doesnt_hold(Off::NotHeld, WatchRefused::NotHeld)]
#[case::a_bot_it_lets_go(Off::Releasing, WatchRefused::NotHeld)]
fn a_watch_goes_nowhere_else(#[case] off: Off, #[case] refused: WatchRefused) {
    let (registry, _heard) = keeping();
    let held = match off {
        Off::NotHeld => vec![],
        Off::Releasing => vec![(1, Hold::Releasing)],
        _ => vec![(1, Hold::Assigned)],
    };
    let (lease, mut queued, _ended) = live_at(&registry, 1, 8, &held);
    let generation = lease.generation;
    let (to, generation) = match off {
        Off::AnotherGeneration => (agent(1), generation + 1),
        Off::AnotherAgent => (agent(2), generation),
        _ => (agent(1), generation),
    };
    let _lease = match off {
        Off::Ended => {
            assert!(registry.end(agent(1), StreamEnd::Disabled));
            Some(lease)
        }
        Off::Freed => {
            drop(lease);
            None
        }
        _ => Some(lease),
    };

    let sent = registry.watch_facts(to, generation, bot(1), vitals_and_place());

    assert_eq!(sent, Err(refused));
    assert_eq!(next(&mut queued), None);
}

#[test]
fn a_watch_leaves_half_the_queue_free_and_never_ends_the_stream() {
    let (registry, _heard) = keeping();
    let (lease, mut queued, mut ended) = live_at(&registry, 1, 4, &[(1, Hold::Assigned)]);
    let watch = || registry.watch_facts(agent(1), lease.generation, bot(1), vitals_and_place());

    let first = [watch(), watch()];
    let third = [watch(), watch(), watch()];
    let _one_went = next(&mut queued);
    let after = watch();

    assert_eq!(first, [Ok(()); 2]);
    assert_eq!(third, [Err(WatchRefused::Busy); 3]);
    assert_eq!(after, Ok(()));
    assert_eq!(ended.try_recv(), Err(oneshot::error::TryRecvError::Empty));
}

#[test]
fn a_bots_facts_come_from_the_live_stream_that_holds_it_assigned() {
    let (registry, _heard) = keeping();
    let (lease, _queued, _ended) = live_at(
        &registry,
        1,
        8,
        &[(1, Hold::Assigned), (2, Hold::Releasing)],
    );

    let sources = registry.facts_sources(&[bot(1), bot(2), bot(3)]);

    assert_eq!(sources.len(), 1, "{sources:?}");
    let source = sources[&bot(1)];
    assert_eq!(
        (source.agent, source.generation, source.level),
        (agent(1), lease.generation, 1)
    );
    assert!(registry.end(agent(1), StreamEnd::Disabled));
    assert_eq!(registry.facts_sources(&[bot(1)]), HashMap::new(), "ended");
}

#[test]
fn a_source_says_the_level_its_hello_named() {
    let (registry, _heard) = keeping();
    let (_lease, _queued, _ended) = live_at(&registry, 0, 8, &[(1, Hold::Assigned)]);

    assert_eq!(source(&registry, 1).map(|source| source.level), Some(0));
}

/// A watch doesn't survive an `Unassign` followed by an `Assign` (F8), so
/// the bot's facts have another source then, though the stream is the same;
/// a changed spec leaves it.
#[test]
fn a_bot_let_go_and_given_back_has_another_source_on_the_same_stream() {
    let (registry, _heard) = keeping();
    let (lease, _queued, _ended) = live_at(&registry, 1, 8, &[(1, Hold::Assigned)]);
    let first = source(&registry, 1).unwrap();

    hold(
        &registry,
        &lease,
        1,
        Hold::Assigned,
        ServerMessage::Update(spec(1)),
    );
    let updated = source(&registry, 1).unwrap();
    hold(&registry, &lease, 1, Hold::Releasing, unassign(1));
    let released = source(&registry, 1);
    hold(&registry, &lease, 1, Hold::Assigned, assign(1));
    let again = source(&registry, 1).unwrap();

    assert_eq!(updated, first);
    assert_eq!(released, None);
    assert_eq!(
        (again.agent, again.generation),
        (first.agent, first.generation)
    );
    assert_ne!(again.placement, first.placement);
}

#[test]
fn facts_of_a_bot_the_stream_holds_assigned_pass_with_their_source() {
    let (registry, heard) = keeping();
    let (lease, _queued, _ended) = live_at(&registry, 1, 8, &[(1, Hold::Assigned)]);
    let from = source(&registry, 1).unwrap();

    let (verdict, _) = registry.admit(&lease, &AgentMessage::Facts(facts(bot(1))));
    registry.tell_facts(from, facts(bot(1)));

    assert_eq!(verdict, Verdict::Facts(from));
    assert_eq!(
        *heard.told.lock().unwrap(),
        [(from, bot(1), facts(bot(1)).update)]
    );
}

/// Nobody can ask for a live view yet (ADR-0081). What an agent says of one
/// unasked goes nowhere and ends nothing, even of a bot its stream holds.
#[test]
fn a_live_view_nobody_asked_for_goes_nowhere_and_never_ends_the_stream() {
    let (registry, heard) = keeping();
    let (lease, _queued, mut ended) = live_at(&registry, 1, 8, &[(1, Hold::Assigned)]);
    let part = ViewMessage::try_new(vec![1, 2, 3], true)
        .unwrap()
        .parts(bot(1))
        .next()
        .unwrap();
    let status = ViewStatus {
        bot_id: bot(1),
        no_picture: true,
        lacks: ViewLacks::Unreadable,
    };

    let verdicts = [
        registry.admit(&lease, &AgentMessage::ViewPart(part)).0,
        registry.admit(&lease, &AgentMessage::ViewStatus(status)).0,
    ];

    assert_eq!(verdicts, [Verdict::Pass, Verdict::Pass]);
    assert!(heard.told.lock().unwrap().is_empty());
    assert!(ended.try_recv().is_err(), "the stream goes on");
}

/// One can be on its way when a watch or an assignment ends (F8): it goes
/// nowhere, ends nothing, and isn't counted as a report an agent had no
/// business sending.
#[test]
fn facts_of_any_other_bot_go_nowhere_and_never_end_the_stream() {
    let (registry, _heard) = keeping();
    let (lease, _queued, mut ended) = live_at(
        &registry,
        1,
        8,
        &[(1, Hold::Assigned), (2, Hold::Releasing)],
    );

    let releasing = registry
        .admit(&lease, &AgentMessage::Facts(facts(bot(2))))
        .0;
    let unknown = registry
        .admit(&lease, &AgentMessage::Facts(facts(bot(3))))
        .0;
    let running = ended.try_recv().is_err();
    assert!(registry.end(agent(1), StreamEnd::Disabled));
    let after_the_end = registry
        .admit(&lease, &AgentMessage::Facts(facts(bot(1))))
        .0;

    assert_eq!(
        [releasing, unknown, after_the_end],
        [Verdict::Pass, Verdict::Pass, Verdict::Pass]
    );
    assert!(running, "the stream lives on");
    assert_eq!(registry.take_refused_reports(), []);
}

#[test]
fn the_keeper_is_told_of_every_bot_placed_or_let_go_and_of_a_streams_end() {
    let (registry, heard) = keeping();
    let (lease, _queued, _ended) = live_at(
        &registry,
        1,
        16,
        &[(1, Hold::Assigned), (2, Hold::Releasing)],
    );
    let settled = heard.moved();

    hold(&registry, &lease, 3, Hold::Assigned, assign(3));
    let assigned = heard.moved();
    hold(
        &registry,
        &lease,
        3,
        Hold::Assigned,
        ServerMessage::Update(spec(3)),
    );
    let updated = heard.moved();
    hold(&registry, &lease, 1, Hold::Releasing, unassign(1));
    let released = heard.moved();
    let _held = lease.free();
    let freed = heard.moved();

    assert_eq!(settled, [vec![bot(1)]]);
    assert_eq!(assigned, [vec![bot(3)]]);
    assert_eq!(updated, Vec::<Vec<BotId>>::new(), "a watch outlives a spec");
    assert_eq!(released, [vec![bot(1)]]);
    assert_eq!(freed, [vec![bot(3)]]);
}

#[test]
fn a_dropped_lease_tells_the_keeper_as_a_freed_one_does() {
    let (registry, heard) = keeping();
    let (lease, _queued, _ended) = live_at(&registry, 1, 8, &[(1, Hold::Assigned)]);
    let _settled = heard.moved();

    drop(lease);

    assert_eq!(heard.moved(), [vec![bot(1)]]);
}

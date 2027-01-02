//! A bot's live view at the registry (Plan.md P18.9; ADR-0081): which stream a
//! watch goes to, and never one whose hello says it has no views; whose parts
//! pass; and how many bytes an agent is told were taken.

use core::future::poll_fn;
use core::task::Poll;

use fleet_proto::control::{
    VIEWS_LEVEL, ViewAsk, ViewLacks, ViewMessage, ViewPart, ViewStatus, ViewTaken, WatchView,
};
use rstest::rstest;

use super::*;
use crate::ports::live_view::{ViewAgents as _, ViewKeeper, ViewSource};

/// What an agent that can send the views of two bots says.
const VIEWS: ViewSupport = ViewSupport {
    level: VIEWS_LEVEL,
    at_once: 2,
};

/// Keeps what the registry tells it.
#[derive(Debug, Default)]
struct Heard {
    moved: StdMutex<Vec<Vec<BotId>>>,
    parts: StdMutex<Vec<(ViewSource, ViewPart)>>,
    statuses: StdMutex<Vec<(ViewSource, ViewStatus)>>,
}

impl ViewKeeper for Heard {
    fn moved(&self, bots: &[BotId]) {
        self.moved.lock().unwrap().push(bots.to_vec());
    }

    fn part(&self, source: ViewSource, part: ViewPart) {
        self.parts.lock().unwrap().push((source, part));
    }

    fn status(&self, source: ViewSource, status: ViewStatus) {
        self.statuses.lock().unwrap().push((source, status));
    }
}

/// A registry that tells `Heard` of the views, which the test keeps alive.
fn keeping() -> (AgentRegistry, Arc<Heard>) {
    let (registry, _) = registry();
    let heard = Arc::new(Heard::default());
    let keeper: Arc<dyn ViewKeeper> = Arc::clone(&heard) as Arc<dyn ViewKeeper>;
    registry.keep_views_in(&keeper);
    (registry, heard)
}

/// Agent 1's live stream.
struct Stream {
    lease: Lease,
    queued: mpsc::Receiver<wire::ServerMessage>,
    ended: oneshot::Receiver<StreamEnd>,
    /// What its answers tell of the bytes taken.
    taken: TakenBytes,
}

impl Stream {
    /// One whose hello said `views`, holding `holds`, its queue `depth` deep
    /// and emptied.
    fn open(
        registry: &AgentRegistry,
        views: ViewSupport,
        depth: usize,
        holds: &[(u8, Hold)],
    ) -> Self {
        let lease = registry.claim(&admitted(1)).unwrap();
        let (queue, mut queued) = mpsc::channel(depth);
        let taken = TakenBytes::default();
        let ended = registry
            .activate(
                &lease,
                Activation {
                    views,
                    taken: taken.clone(),
                    ..activation(queue, Vec::new())
                },
            )
            .unwrap();
        let _welcome = queued.try_recv().unwrap();
        settle(registry, &lease, holds);
        let _reconcile = queued.try_recv().unwrap();
        Self {
            lease,
            queued,
            ended,
            taken,
        }
    }

    /// The next message queued for the agent, which must be a watch.
    fn next(&mut self) -> Option<WatchView> {
        match ServerMessage::try_from(self.queued.try_recv().ok()?).unwrap() {
            ServerMessage::WatchView(watch) => Some(watch),
            other => panic!("not a watch: {other:?}"),
        }
    }

    fn lives(&mut self) -> bool {
        self.ended.try_recv() == Err(oneshot::error::TryRecvError::Empty)
    }

    /// The count its agent is told now, if it's a newer one.
    async fn told(&self) -> Option<u64> {
        poll_fn(|cx| {
            Poll::Ready(match self.taken.poll_newer(cx) {
                Poll::Ready(ViewTaken { bytes }) => Some(bytes),
                Poll::Pending => None,
            })
        })
        .await
    }
}

/// A part of `bot`'s view with `len` bytes.
fn part(bot: BotId, len: usize) -> ViewPart {
    ViewMessage::try_new(vec![7; len], true)
        .unwrap()
        .parts(bot)
        .next()
        .unwrap()
}

fn status(bot: BotId) -> ViewStatus {
    ViewStatus {
        bot_id: bot,
        no_picture: true,
        lacks: ViewLacks::Unreadable,
    }
}

/// Where bot `n`'s view comes from now.
fn source(registry: &AgentRegistry, n: u8) -> Option<ViewSource> {
    registry.view_sources(&[bot(n)]).remove(&bot(n))
}

#[test]
fn a_watch_goes_to_the_stream_that_holds_the_bot_assigned() {
    let (registry, _heard) = keeping();
    let mut stream = Stream::open(&registry, VIEWS, 8, &[(1, Hold::Assigned)]);
    let from = source(&registry, 1).unwrap();

    let sent = registry.watch_view(&from, bot(1), Some(ViewAsk::FIRST));
    let ended = registry.watch_view(&from, bot(1), None);

    assert_eq!(from.agent, agent(1));
    assert_eq!(from.support, VIEWS);
    assert_eq!((sent, ended), (Ok(()), Ok(())));
    for ask in [Some(ViewAsk::FIRST), None] {
        assert_eq!(
            stream.next(),
            Some(WatchView {
                bot_id: bot(1),
                ask
            })
        );
    }
}

/// An agent from before the live view would end its stream, with every bot's,
/// at a message it can't read (ADR-0081, W6).
#[rstest]
#[case::no_views(ViewSupport::NONE)]
#[case::no_level_but_a_number(ViewSupport { level: 0, at_once: 2 })]
#[tokio::test]
async fn a_stream_without_views_is_never_sent_a_thing_of_them(#[case] views: ViewSupport) {
    let (registry, heard) = keeping();
    let mut stream = Stream::open(&registry, views, 8, &[(1, Hold::Assigned)]);
    let from = source(&registry, 1).unwrap();

    let asked = registry.watch_view(&from, bot(1), Some(ViewAsk::FIRST));
    let ended = registry.watch_view(&from, bot(1), None);
    let verdicts = [
        AgentMessage::ViewPart(part(bot(1), 100)),
        AgentMessage::ViewStatus(status(bot(1))),
    ]
    .map(|message| registry.admit(&stream.lease, &message).0);

    assert_eq!(asked, Err(WatchRefused::AgentTooOld));
    assert_eq!(ended, Err(WatchRefused::AgentTooOld));
    assert_eq!(stream.next(), None);
    assert_eq!(verdicts, [Verdict::Pass, Verdict::Pass]);
    assert_eq!(stream.told().await, None, "no count either");
    assert!(heard.parts.lock().unwrap().is_empty());
    assert!(stream.lives());
    assert_eq!(registry.take_refused_reports(), []);
}

/// Which stream isn't sent a watch, and why.
#[derive(Debug, Clone, Copy)]
enum Off {
    AnotherGeneration,
    AnotherAgent,
    AnotherPlacement,
    Ended,
    Freed,
    Releasing,
}

#[rstest]
#[case::another_generation(Off::AnotherGeneration, WatchRefused::NotConnected)]
#[case::another_agent(Off::AnotherAgent, WatchRefused::NotConnected)]
#[case::a_bot_let_go_and_given_back(Off::AnotherPlacement, WatchRefused::NotHeld)]
#[case::an_ended_stream(Off::Ended, WatchRefused::NotConnected)]
#[case::a_stream_that_is_gone(Off::Freed, WatchRefused::NotConnected)]
#[case::a_bot_it_lets_go(Off::Releasing, WatchRefused::NotHeld)]
fn a_watch_goes_nowhere_else(#[case] off: Off, #[case] refused: WatchRefused) {
    let (registry, _heard) = keeping();
    let mut stream = Stream::open(&registry, VIEWS, 8, &[(1, Hold::Assigned)]);
    let mut from = source(&registry, 1).unwrap();
    let mut freed = None;
    match off {
        Off::AnotherGeneration => from.generation += 1,
        Off::AnotherAgent => from.agent = agent(2),
        Off::AnotherPlacement => from.placement += 1,
        Off::Ended => assert!(registry.end(agent(1), StreamEnd::Disabled)),
        Off::Freed => freed = Some(stream.lease.free()),
        Off::Releasing => {
            registry
                .hold_and_send(
                    agent(1),
                    from.generation,
                    bot(1),
                    entry(Hold::Releasing, None),
                    Some(unassign(1)),
                )
                .unwrap();
            let _unassign = stream.queued.try_recv().unwrap();
        }
    }

    let sent = registry.watch_view(&from, bot(1), Some(ViewAsk::FIRST));

    assert_eq!(sent, Err(refused));
    assert!(stream.queued.try_recv().is_err());
    drop(freed);
}

/// Somebody who opens and closes views all day can't fill the queue, which
/// would end the stream.
#[test]
fn a_watch_leaves_half_the_queue_free_and_never_ends_the_stream() {
    let (registry, _heard) = keeping();
    let mut stream = Stream::open(&registry, VIEWS, 4, &[(1, Hold::Assigned)]);
    let from = source(&registry, 1).unwrap();
    let watch = || registry.watch_view(&from, bot(1), Some(ViewAsk::FIRST));

    let first = [watch(), watch()];
    let third = [watch(), watch(), watch()];
    let _one_went = stream.next();
    let after = watch();

    assert_eq!(first, [Ok(()); 2]);
    assert_eq!(third, [Err(WatchRefused::Busy); 3]);
    assert_eq!(after, Ok(()));
    assert!(stream.lives());
}

#[test]
fn a_view_comes_from_the_live_stream_that_holds_the_bot_assigned() {
    let (registry, _heard) = keeping();
    let stream = Stream::open(
        &registry,
        VIEWS,
        8,
        &[(1, Hold::Assigned), (2, Hold::Releasing)],
    );

    let sources = registry.view_sources(&[bot(1), bot(2), bot(3)]);

    assert_eq!(sources.len(), 1, "{sources:?}");
    assert_eq!(sources[&bot(1)].generation, stream.lease.generation);
    assert!(registry.end(agent(1), StreamEnd::Disabled));
    assert_eq!(registry.view_sources(&[bot(1)]), HashMap::new(), "ended");
}

#[test]
fn what_a_stream_tells_of_its_bots_view_passes_with_its_source() {
    let (registry, heard) = keeping();
    let stream = Stream::open(&registry, VIEWS, 8, &[(1, Hold::Assigned)]);
    let from = source(&registry, 1).unwrap();

    for message in [
        AgentMessage::ViewPart(part(bot(1), 3)),
        AgentMessage::ViewStatus(status(bot(1))),
    ] {
        assert_eq!(
            registry.admit(&stream.lease, &message).0,
            Verdict::View(from)
        );
        registry.tell_view(from, message);
    }

    assert_eq!(*heard.parts.lock().unwrap(), [(from, part(bot(1), 3))]);
    assert_eq!(*heard.statuses.lock().unwrap(), [(from, status(bot(1)))]);
}

/// One can be on its way when a watch or an assignment ends. It goes nowhere,
/// ends nothing, and isn't counted against the agent. Its bytes are: else the
/// agent would wait for them for good (ADR-0081, W3).
#[tokio::test]
async fn a_view_of_any_other_bot_goes_nowhere_and_its_bytes_count() {
    let (registry, _heard) = keeping();
    let mut stream = Stream::open(
        &registry,
        VIEWS,
        8,
        &[(1, Hold::Assigned), (2, Hold::Releasing)],
    );
    let verdict = |message| registry.admit(&stream.lease, &message).0;

    let others = [
        verdict(AgentMessage::ViewPart(part(bot(2), 10))),
        verdict(AgentMessage::ViewPart(part(bot(3), 200))),
        verdict(AgentMessage::ViewStatus(status(bot(2)))),
    ];

    assert_eq!(others, [Verdict::Pass, Verdict::Pass, Verdict::Pass]);
    assert_eq!(stream.told().await, Some(210));
    assert!(stream.lives());
    assert_eq!(registry.take_refused_reports(), []);
}

#[tokio::test]
async fn the_newest_count_is_told_once_and_alone() {
    let (registry, _heard) = keeping();
    let stream = Stream::open(&registry, VIEWS, 8, &[(1, Hold::Assigned)]);
    let take = |len| {
        let _ = registry.admit(&stream.lease, &AgentMessage::ViewPart(part(bot(1), len)));
    };

    assert_eq!(stream.told().await, None, "nothing was taken");
    take(1000);
    take(24);
    take(1);
    assert_eq!(stream.told().await, Some(1025));
    assert_eq!(stream.told().await, None, "once");
    take(5);
    assert_eq!(stream.told().await, Some(1030));
    assert_eq!(stream.queued.len(), 0, "never in the queue");
}

#[test]
fn the_keeper_is_told_of_every_bot_placed_or_let_go_and_of_a_streams_end() {
    let (registry, heard) = keeping();
    let moved = || core::mem::take(&mut *heard.moved.lock().unwrap());
    let stream = Stream::open(&registry, VIEWS, 8, &[(1, Hold::Assigned)]);
    let settled = moved();

    registry
        .hold_and_send(
            agent(1),
            stream.lease.generation,
            bot(1),
            entry(Hold::Releasing, None),
            Some(unassign(1)),
        )
        .unwrap();
    let released = moved();
    registry
        .hold_and_send(
            agent(1),
            stream.lease.generation,
            bot(3),
            entry(Hold::Assigned, None),
            Some(ServerMessage::Assign(Assignment {
                spec: scripted_spec(3),
                restore: None,
            })),
        )
        .unwrap();
    let assigned = moved();
    drop(stream.lease);

    assert_eq!(settled, [vec![bot(1)]]);
    assert_eq!(released, [vec![bot(1)]]);
    assert_eq!(assigned, [vec![bot(3)]]);
    assert_eq!(moved(), [vec![bot(3)]]);
}

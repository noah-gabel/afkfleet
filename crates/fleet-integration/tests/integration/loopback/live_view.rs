//! A bot's live view over the whole path (Plan.md P18.9; ADR-0081): the real
//! server behind its own listener, and fleet-client as the app uses it.
//!
//! No agent of this release sends one: its hello names level 0, so every
//! request ends in `agent_too_old`, which the real managed agent shows here.
//! What one will send comes from a stream made up in the server's registry, so
//! that the client is held against the server's own route, and not only
//! against the front its own tests put in its place.

use core::time::Duration;
use std::io::Write as _;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use fleet_api_types::accounts::GrantLevel;
use fleet_api_types::live_view::{LiveViewLacks, LiveViewRefusal};
use fleet_client::{ClientError, LiveView, MemoryStore, ViewEnd, ViewOpening, ViewUpdate};
use fleet_core::id::{AgentId, BotId, RequestId};
use fleet_core::placement::Runs;
use fleet_core::system::Clock as _;
use fleet_core::value::{AgentCapacity, AgentName};
use fleet_proto::control::{
    AgentMessage, ServerMessage, VIEWS_LEVEL, ViewLacks, ViewMessage, ViewStatus, ViewSupport,
    WatchView,
};
use fleet_proto::generated;
use fleet_server::app::live_view::ASK_EVERY;
use fleet_server::grpc::registry::{Activation, AgentRegistry, Halt, Lease, TakenBytes, Verdict};
use fleet_server::ports::agent_connections::{Admitted, StreamEnd};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

use crate::harness::agent::{Agent, RunOptions};
use crate::harness::client::Member;
use crate::harness::logs::PATIENCE;
use crate::harness::server::{Limits, ServerOptions};
use crate::harness::world::World;

/// What an agent is that sends views: a stream in the server's registry, with
/// nobody behind it.
struct Viewing {
    registry: AgentRegistry,
    lease: Lease,
    queued: mpsc::Receiver<generated::ServerMessage>,
    _ended: oneshot::Receiver<StreamEnd>,
}

impl Viewing {
    /// `enrolled`'s stream, whose hello names [`VIEWS_LEVEL`] and one view at
    /// once.
    async fn connect(world: &World, enrolled: &Agent) -> Self {
        let registry = world.server.registry().clone();
        let certs = world.server.certs(enrolled.id).await;
        let now = world.server.clock().now();
        let lease = registry
            .claim(&Admitted {
                request: RequestId::new_v7(now, [7; 10]).unwrap(),
                agent: enrolled.id,
                name: AgentName::try_from(enrolled.name.as_str()).unwrap(),
                fingerprint: certs[0].fingerprint,
                not_after: certs[0].not_after,
                peer: None,
            })
            .unwrap();
        let (queue, queued) = mpsc::channel(256);
        let ended = registry
            .activate(
                &lease,
                Activation {
                    queue,
                    halt: Halt::default(),
                    connected_at: now,
                    capacity: AgentCapacity::try_from(1_u32).unwrap(),
                    runs: Runs {
                        script_api: 1,
                        translator: false,
                    },
                    facts: 1,
                    views: ViewSupport {
                        level: VIEWS_LEVEL,
                        at_once: 1,
                    },
                    taken: TakenBytes::default(),
                    running: Vec::new(),
                    welcome: generated::ServerMessage::default(),
                },
            )
            .unwrap();
        Self {
            registry,
            lease,
            queued,
            _ended: ended,
        }
    }

    /// The next word about a view that the server sends this agent: of which
    /// bot, and the ask's number, or that nobody watches any more.
    async fn asked(&mut self) -> (BotId, Option<u64>) {
        let asking = async {
            loop {
                let message = self.queued.recv().await.expect("the stream lives");
                // The made-up welcome has nothing in it, so it doesn't read.
                if let Ok(ServerMessage::WatchView(WatchView { bot_id, ask })) =
                    ServerMessage::try_from(message)
                {
                    return (bot_id, ask.map(|ask| ask.get().get()));
                }
            }
        };
        timeout(PATIENCE, asking).await.expect("a word in time")
    }

    /// Says how `bot`'s view stands.
    fn stands(&self, bot: BotId, no_picture: bool, lacks: ViewLacks) {
        self.says(AgentMessage::ViewStatus(ViewStatus {
            bot_id: bot,
            no_picture,
            lacks,
        }));
    }

    /// Sends `text` as a message of `bot`'s view, deflated as an agent does.
    fn sends(&self, bot: BotId, text: &[u8], begins_picture: bool) {
        let mut deflating = ZlibEncoder::new(Vec::new(), Compression::new(6));
        deflating.write_all(text).unwrap();
        let message = ViewMessage::try_new(deflating.finish().unwrap(), begins_picture).unwrap();
        for part in message.parts(bot) {
            self.says(AgentMessage::ViewPart(part));
        }
    }

    fn says(&self, message: AgentMessage) {
        let (verdict, _) = self.registry.admit(&self.lease, &message);
        let Verdict::View(source) = verdict else {
            panic!("it didn't pass: {verdict:?}");
        };
        self.registry.tell_view(source, message);
    }

    /// The stream ends, as when its agent's connection breaks.
    fn leaves(self) -> AgentId {
        self.lease.agent()
    }
}

/// The view that `answer` opened.
fn opened(answer: Result<ViewOpening<MemoryStore>, ClientError>) -> LiveView<MemoryStore> {
    match answer.unwrap() {
        ViewOpening::Opened(view) => view,
        ViewOpening::Refused(why) => panic!("refused: {why:?}"),
    }
}

/// Why `answer` opened no view.
fn refused(answer: Result<ViewOpening<MemoryStore>, ClientError>) -> Option<LiveViewRefusal> {
    match answer.unwrap() {
        ViewOpening::Refused(why) => why.known(),
        ViewOpening::Opened(_) => panic!("opened"),
    }
}

/// What `view` says next, within [`PATIENCE`].
async fn next(view: &mut LiveView<MemoryStore>) -> Result<ViewUpdate, ViewEnd> {
    timeout(PATIENCE, view.recv())
        .await
        .expect("a word in time")
}

/// Asserts that `update` is a status that says `no_picture`, with nothing
/// missing.
fn is_status(update: Result<ViewUpdate, ViewEnd>, no_picture: bool) {
    match update {
        Ok(ViewUpdate::Status(status)) => {
            assert_eq!(status.no_picture, no_picture, "{status:?}");
            assert_eq!(status.lacks.known(), Some(LiveViewLacks::Nothing));
        }
        other => panic!("no status: {other:?}"),
    }
}

/// The message `update` is.
fn message(update: Result<ViewUpdate, ViewEnd>) -> Vec<u8> {
    match update {
        Ok(ViewUpdate::Message(message)) => message.into_bytes(),
        other => panic!("no message: {other:?}"),
    }
}

/// The agent of this release: a request about its bot ends there, and a view
/// that waited for the bot ends once it runs on that agent. Nothing of a view
/// reaches the agent, whose stream lives on.
#[tokio::test]
async fn the_agent_of_this_release_ends_every_view_in_agent_too_old() {
    let world = World::new(ServerOptions::default()).await;
    let mut agent = world.agent("agent-a").await;
    agent.start(&world.ledger, RunOptions::capacity(1));
    let bot = world.owner.bot("AfkBot1").await;
    let mut waiting = opened(world.owner.view(bot, false).await);
    let first = next(&mut waiting).await;

    world.owner.start(bot).await;
    let generation = world.online(&agent, bot, 0).await;
    let moved = next(&mut waiting).await;
    let asked = world.owner.view(bot, false).await;
    let asked_again = world.owner.view(bot, true).await;

    is_status(first, true);
    assert!(
        matches!(&moved, Err(ViewEnd::Refused(why)) if why.known() == Some(LiveViewRefusal::AgentTooOld)),
        "{moved:?}"
    );
    assert_eq!(refused(asked), Some(LiveViewRefusal::AgentTooOld));
    assert_eq!(refused(asked_again), Some(LiveViewRefusal::AgentTooOld));
    assert_eq!(
        world.held(&agent, bot).map(|(stream, _)| stream),
        Some(generation),
        "the same stream holds it still"
    );
    world.end(vec![agent]).await;
}

/// The whole way of a picture: the place, the ticket and the socket are the
/// server's own. The view waits for its bot, shows it, asks for another
/// picture, outlives an agent that goes away, and ends with its viewer's right.
#[tokio::test]
async fn a_picture_goes_the_whole_way_and_ends_with_its_viewers_right() {
    // A second user's logins would spend the address's login limit.
    let world = World::new(ServerOptions {
        limits: Limits::LoadSetup,
        ..ServerOptions::default()
    })
    .await;
    let bot = world.owner.bot("AfkBot1").await;
    let member = Member::join(&world.server, &world.owner, "afkmember").await;
    let hidden = member.view(bot, false).await;
    world
        .owner
        .grant(bot, &member.name, GrantLevel::Manage)
        .await;
    let mut view = opened(member.view(bot, false).await);
    let waits = next(&mut view).await;
    let enrolled = world.agent("agent-a").await;
    let mut agent = Viewing::connect(&world, &enrolled).await;
    world.owner.start(bot).await;
    let asked = agent.asked().await;

    // A picture, larger than one part and deflated: whole and inflated here.
    let large: Vec<u8> = (0..60_000_u32)
        .flat_map(|n| n.wrapping_mul(2_654_435_761).to_be_bytes())
        .collect();
    agent.stands(bot, false, ViewLacks::Nothing);
    agent.sends(bot, &large, true);
    let begins = message(next(&mut view).await);
    agent.sends(bot, b"goes on", false);
    let goes_on = message(next(&mut view).await);

    // "I need a picture". Its agent hears so once in 5 s on the server's
    // clock, so this one is for serve's sweep to pass on.
    view.ask_for_picture();
    // The view sends it while it's read.
    let nothing_yet = timeout(Duration::from_millis(500), view.recv()).await;
    let too_soon = agent.queued.try_recv().is_ok();
    world.server.clock().advance(ASK_EVERY);
    let (of, newer) = agent.asked().await;
    agent.sends(bot, b"another", true);
    let another = message(next(&mut view).await);

    // The bot's owner takes the right away: nothing sent behind that is read.
    world.owner.revoke(bot, &member.name).await;
    agent.sends(bot, b"late", false);
    let ended = next(&mut view).await;
    let nobody = agent.asked().await;
    let _gone = agent.leaves();

    assert!(
        matches!(&hidden, Err(ClientError::Api(failure)) if failure.status == 404),
        "{hidden:?}"
    );
    is_status(waits, true);
    assert_eq!(asked.0, bot);
    assert!(asked.1.is_some(), "a picture, of the first watch");
    assert_eq!(begins, large);
    assert_eq!(goes_on, b"goes on");
    assert!(nothing_yet.is_err(), "{nothing_yet:?}");
    assert!(!too_soon, "its agent was asked a moment ago");
    assert_eq!(of, bot);
    assert!(newer > asked.1, "{newer:?} after {:?}", asked.1);
    assert_eq!(another, b"another");
    assert!(matches!(ended, Err(ViewEnd::NotAllowed)), "{ended:?}");
    assert_eq!(nobody, (bot, None), "its agent hears that nobody watches");
    world.end(vec![enrolled]).await;
}

//! serve runs the sweep over who watches the bots' live facts (Plan.md
//! P18.7; ADR-0063, F6): a watch nobody renews ends, and the agent that sends
//! the facts hears so. In real time, bounded by [`PATIENCE`]; the lease runs
//! out on the test's own clock.

use core::time::Duration;
use std::sync::Arc;

use axum::Router;
use chrono::{DateTime, TimeDelta, Utc};
use fleet_api_types::facts::WATCH_LEASE_SECS;
use fleet_core::auth::{SessionPolicy, SessionTimes};
use fleet_core::authz::{Actor, Role};
use fleet_core::id::{AgentId, BotId, RequestId, SessionId, UserId};
use fleet_core::live::{LivePart, LiveParts};
use fleet_core::pki::CertFingerprint;
use fleet_core::placement::Runs;
use fleet_core::value::{AgentCapacity, AgentName};
use fleet_proto::control::{ServerMessage, WatchFacts};
use fleet_proto::generated as wire;
use fleet_server::app::auth::{SocketSession, TokenService};
use fleet_server::app::events::LiveRights;
use fleet_server::app::live_facts::{LiveFactsService, LiveFactsSweep};
use fleet_server::cli::serve::{self, Exit, ShutdownTimeouts};
use fleet_server::config::DatabaseConfig;
use fleet_server::grpc::registry::{Activation, AgentRegistry, Halt, Hold, HoldEntry};
use fleet_server::infra::crypto::tokens::Sha256Tokens;
use fleet_server::infra::sqlite::{self, DatabaseOptions};
use fleet_server::ports::agent_connections::Admitted;
use fleet_startup::signals::Signal;
use fleet_testkit::system::{ManualClock, SeededRandom};
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::support::{ChannelSignals, app_of, listener};

/// The longest the test waits for anything.
const PATIENCE: Duration = Duration::from_secs(30);

fn now() -> DateTime<Utc> {
    DateTime::from_timestamp_millis(1_800_000_000_000).unwrap()
}

/// The next watch in `queued`, in time.
async fn watch(queued: &mut mpsc::Receiver<wire::ServerMessage>) -> (BotId, LiveParts) {
    loop {
        let message = timeout(PATIENCE, queued.recv())
            .await
            .expect("a message in time")
            .expect("the stream lives");
        // The welcome, which is the test's own empty one, is none.
        if let Ok(ServerMessage::WatchFacts(WatchFacts { bot_id, parts })) =
            ServerMessage::try_from(message)
        {
            return (bot_id, parts);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_watch_nobody_renews_ends_while_serve_runs() {
    let dir = tempfile::tempdir().unwrap();
    let database = sqlite::open(
        &DatabaseConfig {
            path: dir.path().join("afkfleet.db"),
            backups: None,
        },
        DatabaseOptions::default(),
    )
    .await
    .unwrap();
    let clock = ManualClock::new(now());
    let registry = AgentRegistry::new(Arc::new(clock.clone()));
    let facts = LiveFactsService::new(Arc::new(clock.clone()), Arc::new(registry.clone()));
    let bot = BotId::new_v7(now(), [1; 10]).unwrap();
    let agent = AgentId::new_v7(now(), [1; 10]).unwrap();
    let lease = registry
        .claim(&Admitted {
            request: RequestId::new_v7(now(), [1; 10]).unwrap(),
            agent,
            name: AgentName::try_from("agent-1").unwrap(),
            fingerprint: CertFingerprint::from_digest([1; 32]),
            not_after: now() + TimeDelta::days(60),
            peer: None,
        })
        .unwrap();
    let (queue, mut queued) = mpsc::channel(8);
    let _ended = registry
        .activate(
            &lease,
            Activation {
                queue,
                halt: Halt::default(),
                connected_at: now(),
                capacity: AgentCapacity::try_from(5_u32).unwrap(),
                runs: Runs {
                    script_api: 1,
                    translator: false,
                },
                facts: 1,
                views: fleet_proto::control::ViewSupport::NONE,
                taken: fleet_server::grpc::registry::TakenBytes::default(),
                running: Vec::new(),
                welcome: wire::ServerMessage::default(),
            },
        )
        .unwrap();
    let held = HoldEntry {
        hold: Hold::Assigned,
        since: now(),
        sent: None,
        stopping: None,
    };
    registry
        .settle(
            agent,
            lease.generation(),
            [(bot, held)].into(),
            ServerMessage::Reconcile(Vec::new()),
        )
        .unwrap();
    let session = SocketSession {
        actor: Actor {
            id: UserId::new_v7(now(), [1; 10]).unwrap(),
            role: Role::Member,
        },
        session_id: SessionId::new_v7(now(), [1; 10]).unwrap(),
        times: SessionTimes {
            created_at: now(),
            refreshed_at: now(),
        },
    };
    let vitals = LiveParts::of([LivePart::Vitals]);
    facts.watch(session, &[(bot, vitals)]).unwrap();
    assert_eq!(watch(&mut queued).await, (bot, vitals));
    clock.advance(Duration::from_secs(u64::from(WATCH_LEASE_SECS) + 1));
    let tokens = TokenService::new(
        Arc::new(clock),
        Arc::new(SeededRandom::new(11)),
        Arc::new(database.clone()),
        Arc::new(Sha256Tokens::new(Arc::new(SeededRandom::new(12)))),
        SessionPolicy::default(),
    );
    let mut app = app_of(Router::new(), &database);
    app.facts = LiveFactsSweep::new(facts, tokens, LiveRights::new(Arc::new(database.clone())));
    let (listener, _address) = listener().await;
    let (sender, signals) = ChannelSignals::new();

    let server = tokio::spawn({
        let database = database.clone();
        let timeouts = ShutdownTimeouts {
            drain: Duration::from_secs(15),
            close: Duration::from_secs(5),
        };
        async move { serve::serve(listener, None, None, app, &database, signals, timeouts).await }
    });
    let ended = watch(&mut queued).await;
    sender.send(Signal::Terminate).await.unwrap();
    let exit = timeout(PATIENCE, server).await.unwrap().unwrap();

    assert_eq!(ended, (bot, LiveParts::NONE));
    assert_eq!(exit, Exit::Stopped);
}

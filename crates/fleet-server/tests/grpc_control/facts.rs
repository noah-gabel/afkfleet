//! A bot's live facts over the port (Plan.md P18.7; ADR-0063, F5, F8): a
//! watch goes down the stream that holds the bot, and what the agent says of
//! it comes back to whoever watches.

use std::sync::Arc;

use fleet_core::auth::SessionTimes;
use fleet_core::authz::{Actor, Role};
use fleet_core::id::{BotId, SessionId, UserId};
use fleet_core::live::{Food, Health, LivePart, LiveParts, LiveUpdate, Vitals};
use fleet_core::system::Clock as _;
use fleet_proto::control::{AgentMessage, BotFacts, ServerMessage, WatchFacts};
use fleet_proto::generated as wire;
use fleet_server::app::auth::SocketSession;
use fleet_server::app::live_facts::LiveFactsService;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::support::{Port, Settings, barrier, hello, start};

/// A session of anyone's.
fn session(port: &Port) -> SocketSession {
    let now = port.clock.now();
    SocketSession {
        actor: Actor {
            id: UserId::new_v7(now, [1; 10]).unwrap(),
            role: Role::Member,
        },
        session_id: SessionId::new_v7(now, [1; 10]).unwrap(),
        times: SessionTimes {
            created_at: now,
            refreshed_at: now,
        },
    }
}

/// `bot`'s `health` half hearts, as its agent sends them.
fn told(bot: BotId, health: f32) -> wire::AgentMessage {
    wire::AgentMessage::try_from(AgentMessage::Facts(BotFacts {
        bot_id: bot,
        update: vitals(health),
    }))
    .unwrap()
}

fn vitals(health: f32) -> LiveUpdate {
    LiveUpdate::default().with_vitals(Vitals {
        health: Some(Health::try_new(health).unwrap()),
        max_health: None,
        food: Some(Food::try_new(20).unwrap()),
    })
}

#[sqlx::test(migrations = false)]
async fn a_watch_goes_down_the_bots_stream_and_its_facts_come_back(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let port = start(options, Settings::reconciling()).await;
    let facts = LiveFactsService::new(
        Arc::new(port.clock.clone()),
        Arc::new(port.registry.clone()),
    );
    port.registry.keep_facts_in(&facts.keeper());
    let agent = port.enroll(1, "agent-1").await;
    let bot = port.bot(1).await;
    let mut call = port.open(&agent).await.unwrap();
    let mut hello = hello(&agent.name);
    if let Some(wire::agent_message::Msg::Hello(hello)) = &mut hello.msg {
        hello.facts = 1;
    }
    call.send(hello).await;
    call.welcome().await;
    assert_eq!(call.reconciled().await.len(), 1);
    let watch = [(bot, LiveParts::of([LivePart::Vitals]))];

    let first = facts.watch(session(&port), &watch).unwrap();
    let asked = call.next().await.unwrap();
    call.send(told(bot, 9.5)).await;
    call.send(barrier()).await;
    let handled = call.next().await.unwrap();
    let second = facts.watch(session(&port), &watch).unwrap();

    assert_eq!(
        first[0].facts,
        LiveUpdate::forgetting(watch[0].1),
        "nothing is known yet"
    );
    assert!(!first[0].agent_too_old);
    let Some(ServerMessage::WatchFacts(WatchFacts { bot_id, parts })) = asked else {
        panic!("not a watch: {asked:?}");
    };
    assert_eq!((bot_id, parts), watch[0]);
    assert!(
        matches!(handled, Some(ServerMessage::SessionDenied(_))),
        "the stream goes on: {handled:?}"
    );
    assert_eq!(second[0].facts, vitals(9.5));
    port.stop().await;
}

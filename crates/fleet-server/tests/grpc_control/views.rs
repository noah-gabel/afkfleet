//! A bot's live view over the port (Plan.md P18.9; ADR-0081): the watch goes
//! down the stream that holds the bot, the picture comes back to whoever
//! watches, and the agent hears how many bytes were taken.

use std::sync::Arc;

use fleet_core::account::Edition;
use fleet_core::id::{BotId, SessionId, UserId};
use fleet_core::system::Clock as _;
use fleet_proto::control::{
    AgentMessage, ServerMessage, VIEW_PART_MAX_BYTES, VIEWS_LEVEL, ViewLacks, ViewPart, ViewStatus,
    WatchView,
};
use fleet_proto::generated as wire;
use fleet_server::app::events::EventBus;
use fleet_server::app::live_view::{Frame, Holder, LiveViewSeat, LiveViewService};
use fleet_server::config::LiveViewConfig;
use fleet_server::infra::crypto::tokens::Sha256Tokens;
use fleet_testkit::system::SeededRandom;
use secrecy::ExposeSecret as _;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::support::{Call, Port, Settings, barrier, hello, start};

/// The live views over `port`'s streams.
fn views(port: &Port) -> LiveViewService {
    let views = LiveViewService::new(
        Arc::new(port.clock.clone()),
        Arc::new(Sha256Tokens::new(Arc::new(SeededRandom::new(7)))),
        Arc::new(port.registry.clone()),
        EventBus::new(),
        LiveViewConfig::default(),
    );
    port.registry.keep_views_in(&views.keeper());
    views
}

/// Somebody watches `bot`.
fn watch(port: &Port, views: &LiveViewService, bot: BotId) -> LiveViewSeat {
    let now = port.clock.now();
    let holder = Holder {
        user: UserId::new_v7(now, [1; 10]).unwrap(),
        session: SessionId::new_v7(now, [1; 10]).unwrap(),
        bot,
    };
    let reserved = views.reserve(holder, Edition::Java, false).unwrap();
    views.open(reserved.ticket.expose_secret(), holder).unwrap()
}

async fn send(call: &Call, message: AgentMessage) {
    call.send(wire::AgentMessage::try_from(message).unwrap())
        .await;
}

/// Waits until the server said that it took `bytes`. The newest count may
/// stand for those before it, and none goes back.
async fn taken(call: &mut Call, bytes: usize) {
    let bytes = u64::try_from(bytes).unwrap();
    let mut last = 0;
    while last < bytes {
        let Some(ServerMessage::ViewTaken(taken)) = call.next().await.unwrap() else {
            panic!("not a count behind {last}");
        };
        assert!(taken.bytes > last && taken.bytes <= bytes, "{taken:?}");
        last = taken.bytes;
    }
}

/// An honest agent: 64 KiB on the way, and the rest once the server named them
/// as taken.
#[sqlx::test(migrations = false)]
async fn a_view_is_asked_down_the_bots_stream_and_comes_back_past_64_kib(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let port = start(options, Settings::reconciling()).await;
    let views = views(&port);
    let agent = port.enroll(1, "agent-1").await;
    let bot = port.bot(1).await;
    let mut call = port.open(&agent).await.unwrap();
    let mut hello = hello(&agent.name);
    if let Some(wire::agent_message::Msg::Hello(hello)) = &mut hello.msg {
        hello.views = VIEWS_LEVEL;
        hello.views_at_once = 4;
    }
    call.send(hello).await;
    call.welcome().await;
    assert_eq!(call.reconciled().await.len(), 1);

    let mut seat = watch(&port, &views, bot);
    let asked = call.next().await.unwrap();
    let status = ViewStatus {
        bot_id: bot,
        no_picture: true,
        lacks: ViewLacks::Nothing,
    };
    send(&call, AgentMessage::ViewStatus(status)).await;
    let picture: Vec<u8> = (0..=u8::MAX)
        .cycle()
        .take(6 * VIEW_PART_MAX_BYTES)
        .collect();
    for (n, data) in picture.chunks(VIEW_PART_MAX_BYTES).enumerate() {
        if n == 4 {
            taken(&mut call, 4 * VIEW_PART_MAX_BYTES).await;
        }
        let part = ViewPart {
            bot_id: bot,
            data: data.to_vec(),
            begins_picture: n == 0,
            ends_message: n == 5,
        };
        send(&call, AgentMessage::ViewPart(part)).await;
    }
    let mut rest = 0;
    while rest < picture.len() {
        let Some(ServerMessage::ViewTaken(taken)) = call.next().await.unwrap() else {
            panic!("not a count behind {rest}");
        };
        rest = usize::try_from(taken.bytes).unwrap();
    }
    call.send(barrier()).await;
    let handled = call.next().await.unwrap();
    let stands = seat.make().unwrap();
    let shown = seat.make().unwrap();
    drop(seat);
    let left = call.next().await.unwrap();

    let Some(ServerMessage::WatchView(WatchView { bot_id, ask })) = asked else {
        panic!("not a watch: {asked:?}");
    };
    assert_eq!((bot_id, ask.map(|ask| ask.get().get())), (bot, Some(1)));
    assert_eq!(rest, picture.len(), "every byte counts once");
    assert!(
        matches!(handled, Some(ServerMessage::SessionDenied(_))),
        "the stream goes on: {handled:?}"
    );
    assert!(matches!(stands, Some(Frame::Stands(_))), "{stands:?}");
    let Some(Frame::Message(bytes)) = shown else {
        panic!("no picture: {shown:?}");
    };
    assert!(bytes.as_ref() == picture, "it came whole");
    let Some(ServerMessage::WatchView(WatchView { bot_id, ask: None })) = left else {
        panic!("not the watch's end: {left:?}");
    };
    assert_eq!(bot_id, bot);
    port.stop().await;
}

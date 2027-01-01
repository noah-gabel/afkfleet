//! What a live view's socket sends, what it takes from its client, and how it
//! ends for a reason that isn't the viewer's rights (ADR-0081).

use core::time::Duration;

use fleet_api_types::live_view::{LIVE_VIEW_ASKS_A_MINUTE, LiveViewClose};
use fleet_proto::control::{VIEW_MESSAGE_MAX_BYTES, VIEWS_LEVEL, ViewLacks, ViewSupport};
use fleet_server::app::live_view::ASK_EVERY;
use fleet_server::http::ws::SocketTimings;
use futures_util::SinkExt as _;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::io::AsyncReadExt as _;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::{Bytes, Message};

use super::super::super::support::{Options, setup, setup_with};
use super::super::bots::watched;
use super::super::{PATIENCE, Served};
use super::{VIEWS, asks, closed, message, next, open, stands, until, watching};

/// A message of `len` bytes, no two of them the same within a part.
fn bytes(len: usize, seed: usize) -> Vec<u8> {
    (0..len)
        .map(|at| u8::try_from((at * 31 + at / 251 + seed) % 256).unwrap())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn what_an_agent_sends_goes_out_byte_for_byte_up_to_the_largest_message(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let stream = setup.holding_views(1, VIEWS, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &watched.manager, watched.bot).await;
    let sent = [
        bytes(1, 7),
        bytes(16 * 1024, 1),
        bytes(16 * 1024 + 1, 2),
        bytes(VIEW_MESSAGE_MAX_BYTES, 3),
    ];

    setup.view_begins(&stream, watched.bot, &sent[0]);
    for data in &sent[1..] {
        setup.view_sends(&stream, watched.bot, data, false);
    }

    for data in &sent {
        assert_eq!(next(&mut socket).await, message(data), "{}", data.len());
    }
}

/// The newest status alone: what its picture lacks is told beside it, and that
/// it no longer holds before the next one begins.
#[sqlx::test(migrations = false)]
async fn a_status_goes_out_when_what_was_told_no_longer_holds(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let (bot, stream) = (watched.bot, setup.holding_views(1, VIEWS, &[watched.bot]));
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &watched.manager, bot).await;
    setup.view_begins(&stream, bot, b"one");
    assert_eq!(next(&mut socket).await, message(b"one"));

    setup.view_stands(&stream, bot, false, ViewLacks::Unreadable);
    assert_eq!(next(&mut socket).await, stands(false, "unreadable"));
    setup.view_stands(&stream, bot, true, ViewLacks::Nothing);
    assert_eq!(next(&mut socket).await, stands(true, "nothing"));
    setup.view_sends(&stream, bot, b"of the one before", false);
    setup.view_sends(&stream, bot, b"two", true);
    assert_eq!(next(&mut socket).await, message(b"two"));
}

/// The one thing a client may say. More of them than are heard end nothing, and
/// the agent is asked at its own pace.
#[sqlx::test(migrations = false)]
async fn an_ask_for_a_picture_reaches_the_agent_and_too_many_do_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let mut stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &watched.manager, bot).await;
    setup.view_begins(&stream, bot, b"one");
    assert_eq!(next(&mut socket).await, message(b"one"));
    assert_eq!(asks(&mut stream), [(bot, Some(1))]);

    setup.clock.advance(ASK_EVERY);
    for _ in 0..=LIVE_VIEW_ASKS_A_MINUTE * 2 {
        socket
            .send(Message::Text(r#"{"ask":"picture"}"#.into()))
            .await
            .unwrap();
    }
    let mut asked = Vec::new();
    until(async || {
        asked.extend(asks(&mut stream));
        !asked.is_empty()
    })
    .await;
    setup.view_sends(&stream, bot, b"two", true);

    assert_eq!(next(&mut socket).await, message(b"two"));
    asked.extend(asks(&mut stream));
    assert_eq!(asked, [(bot, Some(2))]);
}

#[sqlx::test(migrations = false)]
async fn a_frame_the_server_doesnt_take_ends_the_view_with_1008(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let _stream = setup.holding_views(1, VIEWS, &[watched.bot]);
    let served = Served::start(&setup).await;
    let padded = |len: usize| {
        let ask = r#"{"ask":"picture"}"#;
        Message::Text(format!("{ask}{}", " ".repeat(len - ask.len())).into())
    };

    let mut ends = Vec::new();
    for (case, frame) in [
        ("another text", Message::Text("hello".into())),
        ("another ask", Message::Text(r#"{"ask":"place"}"#.into())),
        (
            "more than the ask",
            Message::Text(r#"{"ask":"picture","of":1}"#.into()),
        ),
        ("binary", Message::Binary(Bytes::from_static(b"\x00\x01"))),
        ("a ping", Message::Ping(Bytes::new())),
        ("a pong nobody asked for", Message::Pong(Bytes::new())),
        ("one byte too long", padded(126)),
    ] {
        let mut socket = watching(&setup, &served, &watched.manager, watched.bot).await;
        socket.send(frame).await.unwrap();
        ends.push((case, next(&mut socket).await));
    }
    let mut socket = watching(&setup, &served, &watched.manager, watched.bot).await;
    socket.send(padded(125)).await.unwrap();
    socket.send(Message::Text("end".into())).await.unwrap();
    ends.push(("behind the longest ask", next(&mut socket).await));

    for (case, end) in ends {
        assert_eq!(end, closed(LiveViewClose::RefusedFrame), "{case}");
    }
}

/// Its pings and its idle timeout are the live events' (ADR-0020, S31).
#[sqlx::test(migrations = false)]
async fn a_client_that_answers_no_ping_is_closed_with_4000_and_its_place_is_free(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with(
        options,
        Options {
            sockets: SocketTimings {
                ping_interval: Duration::from_millis(100),
                idle_timeout: Duration::from_millis(300),
                close_timeout: Duration::from_millis(200),
                ..SocketTimings::default()
            },
            ..Options::default()
        },
    )
    .await;
    let watched = watched(&setup).await;
    let (session, token) = setup.session_of(watched.manager.id).await;
    let elsewhere = super::Person {
        id: watched.manager.id,
        session,
        token,
    };
    let served = Served::start(&setup).await;
    let socket = watching(&setup, &served, &watched.manager, watched.bot).await;

    // Read raw: tungstenite would answer every ping.
    let mut raw = Vec::new();
    timeout(PATIENCE, socket.into_inner().read_to_end(&mut raw))
        .await
        .expect("the server ended the connection in time")
        .unwrap();

    let close = LiveViewClose::Idle;
    let reason = close.reason().as_bytes();
    let mut end = vec![0x88, u8::try_from(2 + reason.len()).unwrap()];
    end.extend(close.code().to_be_bytes());
    end.extend(reason);
    assert!(raw.ends_with(&end), "{raw:?}");
    assert!(raw.len() > end.len(), "pings came before it");
    assert_eq!(setup.view_refused(&elsewhere, watched.bot).await, None);
}

/// A view lives as long as the access token it was opened with, as a live
/// events socket does.
#[sqlx::test(migrations = false)]
async fn a_view_ends_with_its_access_token(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let served = Served::start(&setup).await;
    setup
        .clock
        .advance(Duration::from_mins(15) - Duration::from_millis(300));

    let mut socket = watching(&setup, &served, &watched.manager, watched.bot).await;

    assert_eq!(
        next(&mut socket).await,
        closed(LiveViewClose::Unauthenticated)
    );
}

#[sqlx::test(migrations = false)]
async fn a_view_ends_with_1001_when_the_server_stops(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let mut stream = setup.holding_views(1, VIEWS, &[watched.bot]);
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &watched.manager, watched.bot).await;
    assert_eq!(asks(&mut stream), [(watched.bot, Some(1))]);

    let (end, ()) = tokio::join!(next(&mut socket), async {
        timeout(PATIENCE, setup.live_events.sockets().shutdown())
            .await
            .unwrap();
    });

    assert_eq!(end, closed(LiveViewClose::ShuttingDown));
    assert_eq!(setup.live_events.sockets().open(), 0);
    assert_eq!(asks(&mut stream), [(watched.bot, None)]);
}

/// A client that closes, or whose connection ends, frees its place, and the
/// agent hears that nobody watches any more.
#[sqlx::test(migrations = false)]
async fn a_view_its_client_ends_frees_its_place_and_its_agent(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let mut stream = setup.holding_views(1, VIEWS, &[bot]);
    let (session, token) = setup.session_of(watched.manager.id).await;
    let elsewhere = super::Person {
        id: watched.manager.id,
        session,
        token,
    };
    let served = Served::start(&setup).await;

    for says_so in [true, false] {
        let mut socket = watching(&setup, &served, &watched.manager, bot).await;
        let asked = asks(&mut stream);
        assert!(
            matches!(asked.as_slice(), [(_, Some(_))]),
            "{says_so}: {asked:?}"
        );
        assert!(setup.view_refused(&elsewhere, bot).await.is_some());

        if says_so {
            socket.close(None).await.unwrap();
        }
        drop(socket);
        let mut told = Vec::new();
        until(async || {
            told.extend(asks(&mut stream));
            !told.is_empty()
        })
        .await;

        assert_eq!(told, [(bot, None)], "{says_so}");
        setup.clock.advance(ASK_EVERY);
        setup.live_events.views().sweep();
    }
    assert_eq!(setup.view_refused(&elsewhere, bot).await, None);
}

/// A bot that runs nowhere is no refusal: the view waits for it. What it waits
/// for decides then: an agent from before the live view ends it, as no release
/// answers it by halves, and so does one that has no room.
#[sqlx::test(migrations = false)]
async fn a_view_that_waits_ends_where_its_bot_comes_to_an_agent_that_cant_send_it(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let served = Served::start(&setup).await;
    let no_room = ViewSupport {
        level: VIEWS_LEVEL,
        at_once: 0,
    };

    for (n, views, close) in [
        (1, ViewSupport::NONE, LiveViewClose::AgentTooOld),
        (2, no_room, LiveViewClose::MachineFull),
    ] {
        let mut socket = watching(&setup, &served, &watched.manager, watched.bot).await;
        let mut stream = setup.holding_views(n, views, &[watched.bot]);

        assert_eq!(next(&mut socket).await, closed(close));
        assert_eq!(asks(&mut stream), [], "{views:?}");
    }
}

/// The bot's agent goes, and another one has it: what was shown no longer
/// holds, the new agent is asked, and the view goes on with its picture.
#[sqlx::test(migrations = false)]
async fn a_view_goes_on_where_its_bot_moves_to(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let first = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let mut socket = watching(&setup, &served, &watched.manager, bot).await;
    setup.view_begins(&first, bot, b"here");
    assert_eq!(next(&mut socket).await, message(b"here"));

    drop(first);
    assert_eq!(next(&mut socket).await, stands(true, "nothing"));
    let mut second = setup.holding_views(2, VIEWS, &[bot]);
    assert_eq!(asks(&mut second), [(bot, Some(2))]);
    setup.view_begins(&second, bot, b"there");

    assert_eq!(next(&mut socket).await, message(b"there"));
}

/// Two people watch one bot: one watch at its agent, and both get the same.
#[sqlx::test(migrations = false)]
async fn two_viewers_share_one_watch(_pool: SqlitePoolOptions, options: SqliteConnectOptions) {
    let setup = setup(options).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let mut stream = setup.holding_views(1, VIEWS, &[bot]);
    let served = Served::start(&setup).await;
    let mut first = watching(&setup, &served, &watched.manager, bot).await;
    let ticket = setup.view_ticket(&watched.admin, bot).await;
    let mut second = open(&served, &watched.admin, bot, &ticket).await.unwrap();
    assert_eq!(next(&mut second).await, super::WAITS);

    setup.view_begins(&stream, bot, b"for both");

    assert_eq!(next(&mut first).await, message(b"for both"));
    assert_eq!(next(&mut second).await, message(b"for both"));
    assert_eq!(asks(&mut stream), [(bot, Some(1))]);
}

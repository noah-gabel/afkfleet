//! A client that doesn't read (ADR-0081, W4): it's closed once one frame took
//! too long, and until then it holds up neither another viewer, nor the
//! agent's stream, nor a stop, and its place is free as soon as it may not
//! watch any more.

use core::time::Duration;

use fleet_api_types::live_view::LiveViewClose;
use fleet_server::config::LiveViewConfig;
use fleet_server::http::ws::SocketTimings;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::time::{Instant, timeout};
use tokio_tungstenite::WebSocketStream;

use super::super::super::support::{Options, Person, Setup, setup_with};
use super::super::bots::watched;
use super::super::{PATIENCE, Peeking, Piped, Served};
use super::{Frame, VIEWS, WAITS, closed, message, next, path, until, watching};

/// The app whose sockets give a send `patience`, with room for `viewers`.
async fn held_by_its_client(
    options: SqliteConnectOptions,
    patience: Duration,
    viewers: u32,
) -> Setup {
    setup_with(
        options,
        Options {
            sockets: SocketTimings {
                send_timeout: patience,
                ..SocketTimings::default()
            },
            views: LiveViewConfig::try_new(16, viewers).unwrap(),
            ..Options::default()
        },
    )
    .await
}

/// `by`'s view of `bot` through a pipe of a few bytes: whatever the server
/// sends waits until the test reads it. Its first frame is on its way.
async fn stuck(
    setup: &Setup,
    piped: &Piped,
    by: &Person,
    bot: fleet_core::id::BotId,
) -> WebSocketStream<Peeking> {
    let ticket = setup.view_ticket(by, bot).await;
    let mut socket = piped.open_at(&path(bot), &by.token, &ticket).await;
    socket.get_mut().written().await;
    socket
}

#[sqlx::test(migrations = false)]
async fn a_client_that_doesnt_read_is_closed_with_4002_and_costs_the_others_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = held_by_its_client(options, Duration::from_millis(500), 32).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let (served, piped) = (Served::start(&setup).await, Piped::start(&setup));
    let mut other = watching(&setup, &served, &watched.admin, bot).await;

    let mut socket = stuck(&setup, &piped, &watched.manager, bot).await;
    setup.view_begins(&stream, bot, b"begins");
    assert_eq!(next(&mut other).await, message(b"begins"));
    for n in 0..20_u8 {
        setup.view_sends(&stream, bot, &[n; 1000], false);
        assert_eq!(next(&mut other).await, message(&[n; 1000]));
    }
    until(async || setup.live_events.sockets().open() == 1).await;
    // Its connection is gone with what was on its way.
    let end = next(&mut socket).await;
    setup.view_sends(&stream, bot, b"goes on", false);

    assert_eq!(end, Frame::Ended);
    assert_eq!(next(&mut other).await, message(b"goes on"));
}

/// Its close code too, for a client that reads again within the close bound.
#[sqlx::test(migrations = false)]
async fn a_client_that_reads_too_late_reads_why(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with(
        options,
        Options {
            sockets: SocketTimings {
                send_timeout: Duration::from_millis(200),
                close_timeout: PATIENCE,
                ..SocketTimings::default()
            },
            ..Options::default()
        },
    )
    .await;
    let watched = watched(&setup).await;
    let _stream = setup.holding_views(1, VIEWS, &[watched.bot]);
    let piped = Piped::start(&setup);
    let mut socket = stuck(&setup, &piped, &watched.manager, watched.bot).await;
    // Its place is free before the close's handshake.
    until(async || format!("{:?}", setup.live_events.views()).contains("open: 0")).await;

    assert_eq!(next(&mut socket).await, WAITS);
    assert_eq!(next(&mut socket).await, closed(LiveViewClose::TooSlow));
}

/// The one frame on its way is all a client gets late. Behind it, it goes on
/// where the newest picture begins.
#[sqlx::test(migrations = false)]
async fn a_slow_viewer_goes_on_at_the_newest_picture(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = held_by_its_client(options, Duration::from_mins(10), 32).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let stream = setup.holding_views(1, VIEWS, &[bot]);
    let piped = Piped::start(&setup);
    let mut socket = stuck(&setup, &piped, &watched.manager, bot).await;

    setup.view_begins(&stream, bot, b"one");
    setup.view_sends(&stream, bot, b"of one", false);
    setup.view_stands(&stream, bot, true, fleet_proto::control::ViewLacks::Nothing);
    setup.view_sends(&stream, bot, b"two", true);
    setup.view_sends(&stream, bot, b"of two", false);

    assert_eq!(next(&mut socket).await, WAITS);
    assert_eq!(next(&mut socket).await, message(b"two"));
    assert_eq!(next(&mut socket).await, message(b"of two"));
}

#[sqlx::test(migrations = false)]
async fn a_stop_waits_for_no_client_that_doesnt_read(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    // Only the stop may end the send.
    let setup = held_by_its_client(options, Duration::from_mins(10), 32).await;
    let watched = watched(&setup).await;
    let _stream = setup.holding_views(1, VIEWS, &[watched.bot]);
    let piped = Piped::start(&setup);
    let _socket = stuck(&setup, &piped, &watched.manager, watched.bot).await;

    let started = Instant::now();
    let stopped = timeout(PATIENCE, setup.live_events.sockets().shutdown()).await;

    assert!(stopped.is_ok(), "the stop ends a stuck send");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

/// While a send is stuck, the view is still judged at every commit and still
/// ended by another: a client that reads nothing can't keep its place.
#[sqlx::test(migrations = false)]
async fn a_client_that_doesnt_read_loses_its_place_with_its_rights_and_to_its_person(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = held_by_its_client(options, Duration::from_mins(10), 1).await;
    let watched = watched(&setup).await;
    let bot = watched.bot;
    let _stream = setup.holding_views(1, VIEWS, &[bot]);
    let (served, piped) = (Served::start(&setup).await, Piped::start(&setup));
    let (session, token) = setup.session_of(watched.manager.id).await;
    let elsewhere = Person {
        id: watched.manager.id,
        session,
        token,
    };

    let _stuck = stuck(&setup, &piped, &watched.manager, bot).await;
    assert_eq!(
        setup.view_refused(&watched.admin, bot).await,
        Some("machine_full".into())
    );
    let taken = setup.ask_view(&elsewhere, bot, true).await;
    assert!(taken.body["ticket"].is_string(), "{}", taken.text);
    let ticket = taken.secret("ticket");
    let _stuck_too = piped.open_at(&path(bot), &elsewhere.token, &ticket).await;
    assert_eq!(
        setup.view_refused(&watched.admin, bot).await,
        Some("machine_full".into())
    );

    setup.revoke(watched.account, watched.manager.id).await;
    until(async || setup.view_refused(&watched.admin, bot).await.is_none()).await;
    let _admins = watching(&setup, &served, &watched.admin, bot).await;
}

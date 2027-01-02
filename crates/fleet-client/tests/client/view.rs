//! fleet-client's live view (Plan.md P18.9; ADR-0081) over real connections,
//! against the in-process server with [`ViewFront`] before it: a picture's
//! way, the ask for a new one, the way back after the access token's end, a
//! logout ending it at once; and neither its `Debug` nor any log line, at any
//! level, shows a ticket, a token or what the bot sees. What each end and
//! each close code does is in the unit tests.

use core::time::Duration;
use std::sync::Arc;

use fleet_api_types::live_view::{LiveViewAskKind, LiveViewClose, LiveViewRefusal};
use fleet_api_types::{BotId, ErrorCode};
use fleet_client::{
    Client, ClientConfig, ClientError, LiveView, MemoryStore, Trust, ViewEnd, ViewOpening,
    ViewUpdate,
};
use fleet_testkit::log_capture;
use tokio::time::timeout;

use crate::support::{OWNER, Server, is_api};
use crate::view_front::{Answer, AskedFor, Held, ViewFront, ViewSocket};

const BOT: &str = "01900000-0000-7000-8000-000000000001";

/// The longest a test waits for the socket.
const PATIENCE: Duration = Duration::from_secs(30);

/// A server with its front, and the Owner logged in through that.
async fn server() -> (Server, ViewFront, Client<MemoryStore>) {
    let server = Server::start().await;
    let front = ViewFront::start(&server.url).await;
    let client = Client::new(
        ClientConfig {
            server: front.url.clone(),
            trust: Trust::System,
        },
        MemoryStore::new(),
    )
    .unwrap();
    server.first_login(&client, OWNER).await;
    (server, front, client)
}

async fn opening(
    client: &Client<MemoryStore>,
    take_over: bool,
) -> Result<ViewOpening<MemoryStore>, ClientError> {
    let bot: BotId = BOT.parse().unwrap();
    timeout(PATIENCE, client.open_live_view(bot, take_over))
        .await
        .expect("an answer in time")
}

/// The next update of `view`, within [`PATIENCE`].
async fn next(view: &mut LiveView<MemoryStore>) -> Result<ViewUpdate, ViewEnd> {
    timeout(PATIENCE, view.recv())
        .await
        .expect("an update in time")
}

/// A view whose first status was read, and the server's end of its socket.
async fn live(
    client: &Client<MemoryStore>,
    front: &mut ViewFront,
) -> (LiveView<MemoryStore>, ViewSocket) {
    let ViewOpening::Opened(mut view) = opening(client, false).await.unwrap() else {
        panic!("refused");
    };
    let socket = connected(&mut view, front).await;
    (view, socket)
}

/// Waits until `view` has connected and read its first status.
async fn connected(view: &mut LiveView<MemoryStore>, front: &mut ViewFront) -> ViewSocket {
    let greeting = async {
        let mut socket = front.socket().await;
        socket.status(true).await;
        socket
    };
    let (socket, first) = tokio::join!(greeting, next(view));
    assert!(matches!(first, Ok(ViewUpdate::Status(_))), "{first:?}");
    socket
}

/// The message `update` is.
fn bytes(update: Result<ViewUpdate, ViewEnd>) -> Vec<u8> {
    match update {
        Ok(ViewUpdate::Message(message)) => message.into_bytes(),
        other => panic!("no message: {other:?}"),
    }
}

#[tokio::test]
async fn a_picture_comes_and_another_is_asked_for() {
    let (server, mut front, client) = server().await;
    let (mut view, mut socket) = live(&client, &mut front).await;

    assert!(socket.message(b"the first").await);
    let first = next(&mut view).await;
    view.ask_for_picture();
    let asked = async {
        let ask = socket.ask().await;
        assert!(socket.message(b"the second").await);
        ask
    };
    let (ask, second) = tokio::join!(asked, next(&mut view));
    let (end, goodbye) = tokio::join!(view.close(), socket.gone());

    assert_eq!(bytes(first), b"the first");
    assert_eq!(ask.map(|ask| ask.ask), Some(LiveViewAskKind::Picture));
    assert_eq!(bytes(second), b"the second");
    assert_eq!(end, ViewEnd::Closed);
    assert_eq!(goodbye, Some(1000));
    server.stop().await;
}

#[tokio::test]
async fn an_opening_says_why_there_is_none() {
    let (server, front, client) = server().await;
    front.answer(Answer::Refused(LiveViewRefusal::Elsewhere));
    front.answer(Answer::Error(404, ErrorCode::NotFound));

    let refused = opening(&client, false).await.unwrap();
    let gone = opening(&client, true).await.unwrap_err();

    assert!(
        matches!(&refused, ViewOpening::Refused(why) if why.known() == Some(LiveViewRefusal::Elsewhere)),
        "{refused:?}"
    );
    assert!(is_api(&gone, 404, ErrorCode::NotFound), "{gone:?}");
    let asked = |take_over| AskedFor {
        bot: BOT.to_owned(),
        take_over,
    };
    assert_eq!(front.asked(), [asked(false), asked(true)]);
    assert!(!front.has_socket());
    server.stop().await;
}

#[tokio::test]
async fn a_logout_ends_the_view_and_its_socket() {
    let (server, mut front, client) = server().await;
    let (mut view, socket) = live(&client, &mut front).await;

    let (logout, end, goodbye) = tokio::join!(client.logout(), next(&mut view), socket.gone());

    logout.unwrap();
    assert_eq!(end, Err(ViewEnd::NoSession));
    assert_eq!(goodbye, Some(1000));
    server.stop().await;
}

#[tokio::test]
async fn a_ticket_that_comes_after_a_logout_opens_nothing() {
    let (server, front, client) = server().await;
    let held = Arc::new(Held::default());
    front.answer(Answer::Held(Arc::clone(&held)));

    let leaving = async {
        held.arrived.notified().await;
        client.logout().await.unwrap();
        held.release.notify_one();
    };
    let (answer, ()) = tokio::join!(opening(&client, false), leaving);

    assert!(matches!(answer, Err(ClientError::NoSession)), "{answer:?}");
    assert!(!front.has_socket());
    server.stop().await;
}

#[tokio::test]
async fn the_live_view_logs_no_ticket_no_token_and_nothing_the_bot_sees() {
    const SEEN: &[u8] = b"a chest at 1234 64 -5678";
    log_capture::install().unwrap();
    let (server, mut front, client) = server().await;
    let ViewOpening::Opened(mut view) = opening(&client, false).await.unwrap() else {
        panic!("refused");
    };
    let before = format!("{view:?}");
    let mut socket = connected(&mut view, &mut front).await;
    assert!(socket.message(SEEN).await);
    let seen = next(&mut view).await;
    let shown = format!("{view:?} {seen:?}");

    // The access token's end: a new ticket at once.
    let closing = socket.close(LiveViewClose::Unauthenticated);
    let ((), down) = tokio::join!(closing, next(&mut view));
    let mut socket = connected(&mut view, &mut front).await;
    // And a message that's none.
    assert!(socket.frame(SEEN.to_vec()).await);
    let broken = next(&mut view).await;
    server.stop().await;

    let base = client.server().as_str();
    assert_eq!(
        before,
        format!("LiveView {{ server: {base:?}, state: \"connecting\" }}")
    );
    assert_eq!(
        shown,
        format!(
            "LiveView {{ server: {base:?}, state: \"live\" }} \
             Ok(Message(ViewMessage {{ bytes: {} }}))",
            SEEN.len()
        )
    );
    assert_eq!(
        down,
        Ok(ViewUpdate::Reconnecting {
            retry_in: Duration::ZERO
        })
    );
    assert_eq!(broken, Err(ViewEnd::Failed));
    let secrets = front.secrets();
    assert_eq!(
        secrets
            .iter()
            .filter(|secret| secret.starts_with("afk_vt_"))
            .count(),
        2
    );
    assert!(secrets.iter().any(|secret| secret.starts_with("afk_at_")));
    for secret in &secrets {
        let (_, unprefixed) = secret.split_at(7);
        assert!(unprefixed.len() >= 32);
        log_capture::check_absent(secret).unwrap();
        log_capture::check_absent(unprefixed).unwrap();
    }
    for prefix in ["afk_vt_", "afk_at_"] {
        log_capture::check_absent(prefix).unwrap();
    }
    // tungstenite logs every frame at `trace`, the broken one that holds the
    // text as it is included, so every binary's filter caps it at `info`
    // (ADR-0020, S56), and the app has no log at all.
    for text in ["a chest at", "1234 64"] {
        log_capture::check_absent_except(text, "tungstenite::protocol").unwrap();
    }
    // The capture saw the view's own lines and the HTTP client's.
    for (target, line) in [
        ("fleet_client::view::socket", "a live view is over"),
        ("reqwest::connect", ""),
    ] {
        assert!(log_capture::count(target, line) > 0, "{target}: {line}");
    }
}

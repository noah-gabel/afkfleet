//! A bot's live view through the bridge (Plan.md P18.9; ADR-0081): the
//! `live_view` command's acts over real connections, and what ends a view.
//! [`ViewFront`] answers for the server, which has no route for it yet, so
//! who may watch and when the server ends a view are its own tests' to show.
//! The time a view lives without anybody asking is in `src/view/tests.rs`,
//! on paused time.

use core::time::Duration;
use std::sync::Arc;

use afkfleet_desktop::view::LiveViewAnswer;
use fleet_api_types::app::{
    CommandErrorCode, LiveDisconnect, LiveUpdateMessage, LiveViewAct, LiveViewEnd, LiveViewNews,
    LiveViewNumber, LiveViewOpening, LogoutResponse, ServerProfileRequest, ServerProfileResponse,
};
use fleet_api_types::live_view::{
    LIVE_VIEW_INFLATED_MAX_BYTES, LiveViewAskKind, LiveViewClose, LiveViewLacks, LiveViewRefusal,
    LiveViewStatus,
};
use fleet_api_types::{BotId, ErrorCode, Open};
use rstest::rstest;
use tauri::ipc::{Channel, InvokeResponseBody, IpcResponse as _};
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

use crate::support::{Bridge, OWNER, Server, WAIT, assert_no_token, is_api};
use crate::view_front::{Answer, Held, ViewFront, ViewSocket};

/// Less than a request may take, and plenty for what waits for none.
const SOON: Duration = Duration::from_secs(4);
const BOT: &str = "01900000-0000-7000-8000-000000000001";

/// The server's front as a profile.
fn profile(front: &ViewFront) -> ServerProfileRequest {
    ServerProfileRequest {
        url: front.url.as_str().to_owned(),
        ca_pem: None,
    }
}

/// A server with its front, and a bridge logged in through that.
async fn start() -> (Server, ViewFront, Arc<Bridge>) {
    let server = Server::start().await;
    let front = ViewFront::start(&server.url).await;
    let bridge = Bridge::new();
    bridge
        .state
        .set_server_profile(profile(&front))
        .await
        .unwrap();
    server.first_login(&bridge, OWNER).await;
    (server, front, Arc::new(bridge))
}

/// What `act` answers, within [`WAIT`].
async fn act(bridge: &Bridge, act: LiveViewAct) -> LiveViewAnswer {
    timeout(WAIT, bridge.state.live_view(act))
        .await
        .expect("an answer in time")
        .unwrap()
}

fn opening(take_over: bool) -> LiveViewAct {
    LiveViewAct::Open(LiveViewOpening {
        bot_id: BOT.parse::<BotId>().unwrap(),
        take_over,
    })
}

/// The next news of `view`, never `quiet`.
async fn news(bridge: &Bridge, view: u32) -> LiveViewNews {
    loop {
        match act(bridge, LiveViewAct::Next(LiveViewNumber { view })).await {
            LiveViewAnswer::News(LiveViewNews::Quiet) => {}
            LiveViewAnswer::News(news) => return news,
            LiveViewAnswer::Message(message) => panic!("a message: {message:?}"),
        }
    }
}

/// An open view whose first status the page has, and the server's end of its
/// socket.
async fn open(bridge: &Bridge, front: &mut ViewFront) -> (u32, ViewSocket) {
    let LiveViewAnswer::News(LiveViewNews::Opened { view }) = act(bridge, opening(false)).await
    else {
        panic!("it didn't open");
    };
    let mut socket = timeout(WAIT, front.socket()).await.unwrap();
    socket.status(true).await;
    assert_eq!(
        news(bridge, view).await,
        LiveViewNews::Status {
            status: LiveViewStatus {
                no_picture: true,
                lacks: LiveViewLacks::Nothing.into(),
            }
        }
    );
    (view, socket)
}

/// The code the client said goodbye with, once its socket is gone.
async fn gone(socket: ViewSocket) -> Option<u16> {
    timeout(WAIT, socket.gone())
        .await
        .expect("the socket was left behind")
}

const fn ended(why: LiveViewEnd) -> LiveViewNews {
    LiveViewNews::Ended { why }
}

#[tokio::test]
async fn a_view_opens_shows_a_picture_asks_for_another_and_closes() {
    let (server, mut front, bridge) = start().await;
    let (view, mut socket) = open(&bridge, &mut front).await;

    assert!(socket.message(b"a picture").await);
    let message = act(&bridge, LiveViewAct::Next(LiveViewNumber { view })).await;
    let shown = format!("{message:?}");
    let body = message.body().unwrap();
    let asked = act(&bridge, LiveViewAct::Picture(LiveViewNumber { view })).await;
    let ask = timeout(WAIT, socket.ask()).await.unwrap();
    let closed = act(&bridge, LiveViewAct::Close(LiveViewNumber { view })).await;
    let goodbye = gone(socket).await;
    let again = act(&bridge, LiveViewAct::Close(LiveViewNumber { view })).await;

    assert!(
        matches!(&body, InvokeResponseBody::Raw(bytes) if bytes == b"a picture"),
        "the page gets its bytes, and not as JSON"
    );
    assert_eq!(shown, "Message(ViewMessage { bytes: 9 })");
    assert_eq!(asked, LiveViewAnswer::News(LiveViewNews::Done));
    assert_eq!(ask.map(|ask| ask.ask), Some(LiveViewAskKind::Picture));
    assert_eq!(closed, LiveViewAnswer::News(LiveViewNews::Done));
    assert_eq!(goodbye, Some(1000));
    assert_eq!(again, LiveViewAnswer::News(LiveViewNews::Done));
    assert_eq!(news(&bridge, view).await, ended(LiveViewEnd::Closed));
    server.stop().await;
}

/// The ticket and the access token of a whole life of a view, a way back
/// included, are in none of its answers.
#[tokio::test]
async fn no_answer_holds_a_ticket_or_a_token() {
    let (server, mut front, bridge) = start().await;
    let mut told = Vec::new();
    let LiveViewAnswer::News(opened @ LiveViewNews::Opened { view }) =
        act(&bridge, opening(false)).await
    else {
        panic!("it didn't open");
    };
    told.push(opened);
    for close in [LiveViewClose::Unauthenticated, LiveViewClose::TakenOver] {
        let mut socket = timeout(WAIT, front.socket()).await.unwrap();
        socket.status(true).await;
        told.push(news(&bridge, view).await);
        let ((), end) = tokio::join!(
            async { timeout(WAIT, socket.close(close)).await.unwrap() },
            news(&bridge, view)
        );
        told.push(end);
    }

    let secrets = front.secrets();
    assert_eq!(told.len(), 5, "{told:?}");
    assert!(
        secrets.iter().any(|secret| secret.starts_with("afk_vt_"))
            && secrets.iter().any(|secret| secret.starts_with("afk_at_"))
    );
    for news in &told {
        let json = serde_json::to_string(news).unwrap();
        assert!(!json.contains("afk_"));
        for secret in &secrets {
            assert!(!json.contains(secret.as_str()));
        }
    }
    server.stop().await;
}

#[tokio::test]
async fn a_view_thats_refused_says_why_and_opens_when_it_takes_over() {
    let (server, mut front, bridge) = start().await;
    front.answer(Answer::Refused(LiveViewRefusal::Elsewhere));

    let refused = act(&bridge, opening(false)).await;
    let opened = act(&bridge, opening(true)).await;
    let socket = timeout(WAIT, front.socket()).await.unwrap();

    assert_eq!(
        refused,
        LiveViewAnswer::News(LiveViewNews::Refused {
            why: LiveViewRefusal::Elsewhere.into()
        })
    );
    assert!(
        matches!(opened, LiveViewAnswer::News(LiveViewNews::Opened { .. })),
        "{opened:?}"
    );
    assert_eq!(
        front
            .asked()
            .into_iter()
            .map(|asked| (asked.bot, asked.take_over))
            .collect::<Vec<_>>(),
        [(BOT.to_owned(), false), (BOT.to_owned(), true)]
    );
    drop(socket);
    server.stop().await;
}

#[tokio::test]
async fn an_opening_that_fails_is_its_error_and_the_other_acts_never_fail() {
    let bridge = Bridge::new();
    let no_server = bridge.state.live_view(opening(false)).await.unwrap_err();
    let next = act(&bridge, LiveViewAct::Next(LiveViewNumber { view: 1 })).await;
    let picture = act(&bridge, LiveViewAct::Picture(LiveViewNumber { view: 1 })).await;

    let (server, front, bridge) = start().await;
    front.answer(Answer::Error(403, ErrorCode::Forbidden));
    let forbidden = bridge.state.live_view(opening(false)).await.unwrap_err();
    bridge.state.logout().await;
    let signed_out = bridge.state.live_view(opening(false)).await.unwrap_err();

    assert_eq!(no_server.code, CommandErrorCode::NoServer);
    assert_eq!(next, LiveViewAnswer::News(ended(LiveViewEnd::Closed)));
    assert_eq!(picture, LiveViewAnswer::News(LiveViewNews::Done));
    assert!(
        is_api(&forbidden, 403, ErrorCode::Forbidden),
        "{forbidden:?}"
    );
    assert_no_token(&forbidden);
    assert_eq!(signed_out.code, CommandErrorCode::NoSession);
    assert!(!front.has_socket());
    server.stop().await;
}

#[tokio::test]
async fn a_second_view_ends_the_first_before_it_asks_for_a_ticket() {
    let (server, mut front, bridge) = start().await;
    let (first, old) = open(&bridge, &mut front).await;
    // The second one's ticket is held, so what's gone by then went first.
    let held = Arc::new(Held::default());
    front.answer(Answer::Held(Arc::clone(&held)));

    let second = async {
        let LiveViewAnswer::News(LiveViewNews::Opened { view }) =
            act(&bridge, opening(false)).await
        else {
            panic!("it didn't open");
        };
        view
    };
    let watching = async {
        timeout(WAIT, held.arrived.notified()).await.unwrap();
        let goodbye = gone(old).await;
        held.release.notify_one();
        goodbye
    };
    let (second, goodbye) = tokio::join!(second, watching);
    let new = timeout(WAIT, front.socket()).await.unwrap();

    assert_eq!(goodbye, Some(1000));
    assert_ne!(first, second);
    assert_eq!(news(&bridge, first).await, ended(LiveViewEnd::Closed));
    // An act of the old one's leaves the new one alone.
    act(&bridge, LiveViewAct::Close(LiveViewNumber { view: first })).await;
    let quiet = timeout(
        Duration::from_millis(200),
        bridge
            .state
            .live_view(LiveViewAct::Next(LiveViewNumber { view: second })),
    )
    .await;
    assert!(quiet.is_err(), "{quiet:?}");
    drop(new);
    server.stop().await;
}

#[tokio::test]
async fn a_sign_out_ends_the_view_and_drops_what_waits() {
    let (server, mut front, bridge) = start().await;
    let (view, mut socket) = open(&bridge, &mut front).await;
    assert!(socket.message(b"a picture").await);

    let logout = bridge.state.logout().await;

    assert_eq!(news(&bridge, view).await, ended(LiveViewEnd::SignedOut));
    // Without a word on its goodbye: a socket that closes with the picture
    // still unread is cut off by Windows, which may take that along.
    gone(socket).await;
    assert_eq!(logout, LogoutResponse::Ended);
    server.stop().await;
}

/// Another server, really switched to.
async fn switch(bridge: &Bridge, other: &Server) {
    let answer = bridge
        .state
        .set_server_profile(other.profile())
        .await
        .unwrap();
    assert!(
        matches!(answer, ServerProfileResponse::Switched { .. }),
        "{answer:?}"
    );
}

#[tokio::test]
async fn a_switch_ends_the_view_and_an_unchanged_profile_doesnt() {
    let (server, mut front, bridge) = start().await;
    let other = Server::start().await;
    let (view, mut socket) = open(&bridge, &mut front).await;

    let same = bridge
        .state
        .set_server_profile(profile(&front))
        .await
        .unwrap();
    assert!(socket.message(b"a picture").await);
    let message = act(&bridge, LiveViewAct::Next(LiveViewNumber { view })).await;
    switch(&bridge, &other).await;

    assert!(
        matches!(same, ServerProfileResponse::Unchanged { .. }),
        "{same:?}"
    );
    assert!(matches!(message, LiveViewAnswer::Message(_)), "{message:?}");
    assert_eq!(news(&bridge, view).await, ended(LiveViewEnd::SignedOut));
    assert_eq!(gone(socket).await, Some(1000));
    server.stop().await;
    other.stop().await;
}

/// What ends a session while a view's request is under way.
#[derive(Debug, Clone, Copy)]
enum Leaving {
    SignOut,
    SignOutAndIn,
    Switch,
}

/// Its ticket comes after that, and opens nothing.
#[rstest]
#[case::signed_out(Leaving::SignOut)]
#[case::signed_out_and_in_again(Leaving::SignOutAndIn)]
#[case::switched(Leaving::Switch)]
#[tokio::test]
async fn a_ticket_that_comes_after_the_sessions_end_opens_nothing(#[case] leaving: Leaving) {
    let server = Server::start().await;
    let front = ViewFront::start(&server.url).await;
    let other = Server::start().await;
    let bridge = Bridge::new();
    bridge
        .state
        .set_server_profile(profile(&front))
        .await
        .unwrap();
    let app = server.first_login(&bridge, OWNER).await;
    let bridge = Arc::new(bridge);
    let held = Arc::new(Held::default());
    front.answer(Answer::Held(Arc::clone(&held)));

    let mut opens = JoinSet::new();
    let opener = Arc::clone(&bridge);
    opens.spawn(async move { opener.state.live_view(opening(false)).await });
    timeout(WAIT, held.arrived.notified()).await.unwrap();
    // The request is still under way: none of these waits for it.
    timeout(WAIT, async {
        match leaving {
            Leaving::SignOut => {
                bridge.state.logout().await;
            }
            Leaving::SignOutAndIn => {
                bridge.state.logout().await;
                server.log_in(&bridge, OWNER, &app).await;
            }
            Leaving::Switch => switch(&bridge, &other).await,
        }
    })
    .await
    .unwrap();
    held.release.notify_one();
    let answer = timeout(WAIT, opens.join_next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    // Long enough for an upgrade on this PC, had there been one.
    sleep(Duration::from_millis(300)).await;

    assert_eq!(
        answer.unwrap(),
        LiveViewAnswer::News(ended(LiveViewEnd::SignedOut))
    );
    assert!(!front.has_socket());
    assert_eq!(front.asked().len(), 1);
    server.stop().await;
    other.stop().await;
}

/// A view that opens holds the connection its request goes over. Saving a
/// server takes it alone, and every command waits behind that: never for the
/// old server, which here doesn't answer at all.
#[rstest]
#[case::another_server(true)]
#[case::the_same_profile_again(false)]
#[tokio::test]
async fn a_saved_server_never_waits_for_a_views_answer(#[case] another: bool) {
    let (server, front, bridge) = start().await;
    let other = Server::start().await;
    let held = Arc::new(Held::default());
    front.answer(Answer::Held(Arc::clone(&held)));
    let mut opens = JoinSet::new();
    let opener = Arc::clone(&bridge);
    opens.spawn(async move { opener.state.live_view(opening(false)).await });
    timeout(WAIT, held.arrived.notified()).await.unwrap();

    let profile = if another {
        other.profile()
    } else {
        profile(&front)
    };
    let saved = timeout(SOON, bridge.state.set_server_profile(profile)).await;
    let current = timeout(SOON, bridge.state.server_profile()).await;

    assert!(matches!(saved, Ok(Ok(_))), "{saved:?}");
    assert!(current.is_ok());
    let opened = timeout(SOON, opens.join_next()).await.unwrap().unwrap();
    assert!(
        matches!(
            opened,
            Ok(Ok(LiveViewAnswer::News(LiveViewNews::Ended { .. })))
        ),
        "{opened:?}"
    );
    assert!(!front.has_socket());
    server.stop().await;
    other.stop().await;
}

/// The close codes that end a view, as the page gets them; what each means is
/// fleet-client's tests' to show in full.
#[rstest]
#[case::taken_over(LiveViewClose::TakenOver, ended(LiveViewEnd::TakenOver))]
#[case::not_allowed(LiveViewClose::NotAllowed, ended(LiveViewEnd::NotAllowed))]
#[case::too_slow(LiveViewClose::TooSlow, ended(LiveViewEnd::TooSlow))]
#[case::refused_frame(LiveViewClose::RefusedFrame, ended(LiveViewEnd::Failed))]
#[case::machine_full(
    LiveViewClose::MachineFull,
    LiveViewNews::Refused { why: Open::from(LiveViewRefusal::MachineFull) }
)]
#[tokio::test]
async fn the_servers_own_end_says_why_and_stays(
    #[case] close: LiveViewClose,
    #[case] why: LiveViewNews,
) {
    let (server, mut front, bridge) = start().await;
    let (view, socket) = open(&bridge, &mut front).await;

    let ((), told) = tokio::join!(
        async { timeout(WAIT, socket.close(close)).await.unwrap() },
        news(&bridge, view)
    );

    assert_eq!(told, why);
    assert_eq!(news(&bridge, view).await, why);
    assert_eq!(front.asked().len(), 1, "it doesn't come back by itself");
    server.stop().await;
}

/// The access token's end: back at once, with a ticket of its own.
#[tokio::test]
async fn a_view_comes_back_by_itself_and_says_so() {
    let (server, mut front, bridge) = start().await;
    let (view, socket) = open(&bridge, &mut front).await;

    let ((), down) = tokio::join!(
        async {
            timeout(WAIT, socket.close(LiveViewClose::Unauthenticated))
                .await
                .unwrap();
        },
        news(&bridge, view)
    );
    let mut socket = timeout(WAIT, front.socket()).await.unwrap();
    socket.status(false).await;
    let up = news(&bridge, view).await;

    assert_eq!(down, LiveViewNews::Reconnecting { retry_in_secs: 0 });
    assert!(matches!(up, LiveViewNews::Status { .. }), "{up:?}");
    assert_eq!(front.asked().len(), 2);
    server.stop().await;
}

/// The banner over a lost server is the live events' to raise: their watch
/// says it by itself, and the view says only how it stands.
#[tokio::test]
async fn a_lost_server_is_told_by_the_live_events_and_by_the_view_each_for_itself() {
    let (server, mut front, bridge) = start().await;
    let (told, mut updates) = mpsc::channel(64);
    let channel = Channel::new(move |body| {
        let InvokeResponseBody::Json(json) = body else {
            panic!("an update that isn't JSON");
        };
        let _ = told.try_send(serde_json::from_str::<LiveUpdateMessage>(&json).unwrap());
        Ok(())
    });
    let mut watches = JoinSet::new();
    let listener = Arc::clone(&bridge);
    watches.spawn(async move { listener.state.watch_events(channel).await });
    timeout(WAIT, updates.recv()).await.unwrap().unwrap();
    let (view, socket) = open(&bridge, &mut front).await;

    drop(socket);
    let view_alone = news(&bridge, view).await;
    let events_then = updates.try_recv();
    // The server is gone, with every connection it carried.
    drop(front);
    let lost = loop {
        let update = timeout(WAIT, updates.recv()).await.unwrap().unwrap();
        if let LiveUpdateMessage::Disconnected { disconnect, .. } = update {
            break disconnect;
        }
    };
    let down = news(&bridge, view).await;

    assert!(
        matches!(
            view_alone,
            LiveViewNews::Reconnecting {
                retry_in_secs: 1..=2
            }
        ),
        "{view_alone:?}"
    );
    assert!(events_then.is_err(), "the events' own socket still stood");
    assert_eq!(lost, LiveDisconnect::Lost);
    assert!(
        matches!(down, LiveViewNews::Reconnecting { .. }),
        "{down:?}"
    );
    watches.shutdown().await;
    server.stop().await;
}

/// A message that says less than it holds ends the view, and only that.
#[rstest]
#[case::past_the_longest(true)]
#[case::no_message(false)]
#[tokio::test]
async fn a_message_that_lies_ends_the_view_and_not_the_app(#[case] bomb: bool) {
    let (server, mut front, bridge) = start().await;
    let (view, mut socket) = open(&bridge, &mut front).await;

    if bomb {
        assert!(
            socket
                .message(&vec![0; LIVE_VIEW_INFLATED_MAX_BYTES + 1])
                .await
        );
    } else {
        assert!(socket.frame(b"no message".to_vec()).await);
    }
    let over = news(&bridge, view).await;
    let goodbye = gone(socket).await;
    let me = bridge.state.me().await;
    let (_, again) = open(&bridge, &mut front).await;

    assert_eq!(over, ended(LiveViewEnd::Failed));
    assert_eq!(goodbye, Some(1000));
    assert!(me.is_ok(), "{me:?}");
    drop(again);
    server.stop().await;
}

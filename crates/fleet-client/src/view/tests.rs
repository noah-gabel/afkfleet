//! A live view's socket over in-memory pipes, on paused time.

use core::future::Future;
use core::time::Duration;
use std::sync::Arc;

use fleet_api_types::live_view::{
    LIVE_VIEW_INFLATED_MAX_BYTES, LIVE_VIEW_MESSAGE_MAX_BYTES, LiveViewClose, LiveViewLacks,
    LiveViewRefusal, LiveViewStatus,
};
use fleet_api_types::{BotId, Open};
use rstest::rstest;
use serde_json::{Value, json};
use tokio::join;
use tokio::time::{Instant, sleep, timeout};
use tokio_tungstenite::tungstenite::Message;

use super::inflate::tests::{deflated, noise};
use super::socket::{ASK_EVERY, CATCH_UP, View};
use super::{ViewEnd, ViewUpdate};
use crate::error::{ClientError, Unexpected};
use crate::events::{CLOSE_TIMEOUT, READY_TIMEOUT, SILENCE_TIMEOUT};
use crate::session::Core;
use crate::store::{MemoryStore, SessionStore as _};
use crate::transport::scripted::{PipeServer, Scripted};
use crate::transport::{Incoming, TransportError};
use crate::url::ServerUrl;

const BOT: &str = "01900000-0000-7000-8000-000000000001";
const VIEW: &str = "POST /api/v1/bots/01900000-0000-7000-8000-000000000001/view";
const STATUS: &str = r#"{"no_picture":true,"lacks":"nothing"}"#;

type TestCore = Core<MemoryStore, Scripted>;
type TestView = View<MemoryStore, Scripted>;

/// How long a test may take, in paused time.
const TEST_BOUND: Duration = Duration::from_secs(600);

/// `test`, failing once [`TEST_BOUND`] has passed.
async fn bounded(test: impl Future<Output = ()>) {
    timeout(TEST_BOUND, test)
        .await
        .expect("the test didn't end within its bound");
}

fn bot() -> BotId {
    BOT.parse().unwrap()
}

fn answer(status: u16, body: &Value) -> Incoming {
    Incoming {
        status,
        retry_after: None,
        body: serde_json::to_vec(body).unwrap(),
    }
}

fn ticket(n: u32) -> Incoming {
    answer(
        200,
        &json!({ "ticket": format!("afk_vt_ticket{n}"), "expires_in": 30 }),
    )
}

fn refusal(status: u16, code: &str, retry_after: Option<u64>) -> Incoming {
    Incoming {
        retry_after: retry_after.map(Duration::from_secs),
        ..answer(
            status,
            &json!({ "error": { "code": code, "message": "Refused.", "request_id": "r-1" } }),
        )
    }
}

/// A session holding the access token `afk_at_1`.
async fn core() -> Arc<TestCore> {
    let store = MemoryStore::new();
    store
        .save(&secrecy::SecretString::from("afk_rt_1"))
        .await
        .unwrap();
    let core = Arc::new(Core::new(
        ServerUrl::parse("https://example.com").unwrap(),
        Scripted::default(),
        store,
        Duration::from_secs(5),
    ));
    core.hold_access("afk_at_1");
    core
}

/// The next ticket is ticket `n`, and the next upgrade switches.
fn connects(core: &TestCore, n: u32) -> PipeServer {
    core.transport().on(VIEW, Ok(ticket(n)));
    core.transport().switch()
}

async fn opened(core: &Arc<TestCore>, take_over: bool) -> TestView {
    match View::open(Arc::clone(core), bot(), take_over).await {
        Ok(Ok(view)) => view,
        Ok(Err(why)) => panic!("refused: {why:?}"),
        Err(error) => panic!("{error}"),
    }
}

fn status() -> LiveViewStatus {
    LiveViewStatus {
        no_picture: true,
        lacks: LiveViewLacks::Nothing.into(),
    }
}

/// A view that has told its first status, and its server.
async fn live_view(core: &Arc<TestCore>) -> (TestView, PipeServer) {
    let mut server = connects(core, 1);
    let mut view = opened(core, false).await;
    let ((), first) = join!(server.send_text(STATUS), view.recv());
    assert_eq!(first, Ok(ViewUpdate::Status(status())));
    (view, server)
}

fn bytes(update: Result<ViewUpdate, ViewEnd>) -> Vec<u8> {
    match update {
        Ok(ViewUpdate::Message(message)) => message.into_bytes(),
        other => panic!("no message: {other:?}"),
    }
}

fn retry_in(update: Result<ViewUpdate, ViewEnd>) -> Duration {
    match update {
        Ok(ViewUpdate::Reconnecting { retry_in }) => retry_in,
        other => panic!("no reconnect: {other:?}"),
    }
}

/// The tickets asked for, as their requests' bodies.
fn asked(core: &TestCore) -> Vec<Option<Value>> {
    core.transport()
        .seen()
        .into_iter()
        .filter(|seen| seen.route == VIEW)
        .map(|seen| seen.body)
        .collect()
}

fn is_close(message: Option<&Message>, code: u16) -> bool {
    matches!(message, Some(Message::Close(Some(frame))) if u16::from(frame.code) == code)
}

#[rstest]
#[case::first(false)]
#[case::taking_over(true)]
#[tokio::test(start_paused = true)]
async fn the_first_connect_spends_the_ticket_the_opening_got(#[case] take_over: bool) {
    bounded(async {
        let core = core().await;
        let mut server = connects(&core, 1);

        let mut view = opened(&core, take_over).await;
        let before = core.transport().upgrades();
        let ((), first) = join!(server.send_text(STATUS), view.recv());

        assert_eq!(before, [], "nothing connects before the first recv");
        assert_eq!(first, Ok(ViewUpdate::Status(status())));
        assert_eq!(asked(&core), [Some(json!({ "take_over": take_over }))]);
        let upgrades = core.transport().upgrades();
        assert_eq!(upgrades.len(), 1);
        assert_eq!(upgrades[0].path, format!("/api/v1/bots/{BOT}/view"));
        assert_eq!(upgrades[0].bearer, "afk_at_1");
        assert_eq!(upgrades[0].ticket.as_deref(), Some("afk_vt_ticket1"));
    })
    .await;
}

#[rstest]
#[case::known(json!({ "refused": "elsewhere" }), LiveViewRefusal::Elsewhere.into())]
#[case::a_newer_servers(json!({ "refused": "asleep" }), Open::recorded("asleep"))]
#[tokio::test(start_paused = true)]
async fn a_refusal_says_why_and_opens_nothing(
    #[case] body: Value,
    #[case] why: Open<LiveViewRefusal>,
) {
    let core = core().await;
    core.transport().on(VIEW, Ok(answer(200, &body)));

    let opening = View::open(Arc::clone(&core), bot(), false).await;

    assert!(matches!(opening, Ok(Err(told)) if told == why));
    assert_eq!(core.transport().upgrades(), []);
}

#[rstest]
#[case::neither(json!({}))]
#[case::both(json!({ "ticket": "afk_vt_ticket1", "expires_in": 30, "refused": "elsewhere" }))]
#[tokio::test(start_paused = true)]
async fn an_answer_that_is_neither_a_ticket_nor_a_refusal_is_no_answer(#[case] body: Value) {
    let core = core().await;
    core.transport().on(VIEW, Ok(answer(200, &body)));

    let opening = View::open(Arc::clone(&core), bot(), false).await;

    assert!(matches!(
        opening,
        Err(ClientError::UnexpectedResponse {
            status: 200,
            reason: Unexpected::Body
        })
    ));
}

#[tokio::test(start_paused = true)]
async fn an_openings_refused_request_is_its_error() {
    let core = core().await;
    core.transport()
        .on(VIEW, Ok(refusal(403, "forbidden", None)));

    let opening = View::open(Arc::clone(&core), bot(), false).await;

    assert!(matches!(opening, Err(ClientError::Api(failure)) if failure.status == 403));
}

/// The server never answers: the session's end doesn't wait for it.
#[tokio::test(start_paused = true)]
async fn the_sessions_end_ends_an_opening_at_once() {
    bounded(async {
        let core = core().await;
        let gate = core.transport().held(VIEW, ticket(1));
        let ending = async {
            gate.arrived.notified().await;
            core.discard().await.unwrap();
            Instant::now()
        };

        let (opening, ended) = join!(
            timeout(
                Duration::from_secs(5),
                View::open(Arc::clone(&core), bot(), false)
            ),
            ending
        );

        assert!(matches!(opening, Ok(Err(ClientError::NoSession))));
        assert_eq!(ended.elapsed(), Duration::ZERO);
    })
    .await;
}

/// The session ends while the request is under way, and its ticket comes
/// after that: also when the same person has logged in again meanwhile.
#[rstest]
#[case::signed_out(false)]
#[case::signed_in_again(true)]
#[tokio::test(start_paused = true)]
async fn a_ticket_that_comes_after_the_sessions_end_opens_nothing(#[case] again: bool) {
    bounded(async {
        let core = core().await;
        let gate = core.transport().held(VIEW, ticket(1));
        let _server = core.transport().switch();

        let ending = async {
            gate.arrived.notified().await;
            core.discard().await.unwrap();
            if again {
                core.hold_access("afk_at_2");
            }
            gate.release.notify_one();
        };
        let (opening, ()) = join!(View::open(Arc::clone(&core), bot(), false), ending);

        assert!(matches!(opening, Err(ClientError::NoSession)));
        assert_eq!(core.transport().upgrades(), []);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn messages_come_inflated_and_in_order_between_the_states() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;
        let messages = [noise(300), Vec::new(), b"AfkBot1".to_vec()];

        let sending = async {
            server.send_binary(&deflated(&messages[0])).await;
            server.send_binary(&deflated(&messages[1])).await;
            server
                .send_text(r#"{"no_picture":false,"lacks":"unreadable"}"#)
                .await;
            server.send_binary(&deflated(&messages[2])).await;
        };
        let receiving = async {
            (
                bytes(view.recv().await),
                bytes(view.recv().await),
                view.recv().await,
                bytes(view.recv().await),
            )
        };
        let ((), (first, second, third, fourth)) = join!(sending, receiving);

        assert_eq!([first, second, fourth], messages);
        assert_eq!(
            third,
            Ok(ViewUpdate::Status(LiveViewStatus {
                no_picture: false,
                lacks: LiveViewLacks::Unreadable.into(),
            }))
        );
    })
    .await;
}

/// A zlib stream of exactly `total` bytes that inflates to at most the
/// longest message: stored blocks (RFC 1951, 3.2.4), most of them empty.
fn frame_of(total: usize) -> (Vec<u8>, Vec<u8>) {
    // The header's 2 bytes, the checksum's 4, and 5 before each block.
    let blocks = total - 6;
    let length = (0..5)
        .map(|less| LIVE_VIEW_INFLATED_MAX_BYTES - less)
        .find(|length| (blocks - length).is_multiple_of(5))
        .unwrap();
    let message = noise(length);
    let mut frame = vec![0x78, 0x01];
    let parts: Vec<&[u8]> = message.chunks(65_535).collect();
    for _ in 0..(blocks - length) / 5 - parts.len() - 1 {
        frame.extend_from_slice(&[0, 0, 0, 0xFF, 0xFF]);
    }
    for part in parts {
        let length = u16::try_from(part.len()).unwrap();
        frame.push(0);
        frame.extend_from_slice(&length.to_le_bytes());
        frame.extend_from_slice(&(!length).to_le_bytes());
        frame.extend_from_slice(part);
    }
    frame.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]);
    let (mut a, mut b) = (1_u32, 0_u32);
    for byte in &message {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    frame.extend_from_slice(&((b << 16) | a).to_be_bytes());
    assert_eq!(frame.len(), total);
    (frame, message)
}

#[tokio::test(start_paused = true)]
async fn the_largest_frame_is_read_and_a_byte_more_ends_the_view() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;
        let (largest, message) = frame_of(LIVE_VIEW_MESSAGE_MAX_BYTES);

        let ((), read) = join!(server.send_binary(&largest), view.recv());
        // Of the frame past it only the head is sent: its length is enough.
        let length = u64::try_from(LIVE_VIEW_MESSAGE_MAX_BYTES).unwrap() + 1;
        let mut head = vec![0x82, 127];
        head.extend_from_slice(&length.to_be_bytes());
        let past = async {
            server.raw(&head).await;
            server.next().await
        };
        let (close, over) = join!(past, view.recv());

        assert!(bytes(read) == message);
        assert_eq!(over, Err(ViewEnd::Failed));
        assert!(is_close(close.as_ref(), 1000), "{close:?}");
        assert_eq!(asked(&core).len(), 1, "it doesn't come back");
    })
    .await;
}

#[rstest]
#[case::past_the_longest(deflated(&vec![0; LIVE_VIEW_INFLATED_MAX_BYTES + 1]))]
#[case::no_zlib(b"AfkBot1".to_vec())]
#[case::nothing(Vec::new())]
#[tokio::test(start_paused = true)]
async fn a_message_that_is_none_ends_the_view(#[case] message: Vec<u8>) {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;

        let sending = async {
            server.send_binary(&message).await;
            server.next().await
        };
        let (close, over) = join!(sending, view.recv());

        assert_eq!(over, Err(ViewEnd::Failed));
        assert_eq!(view.recv().await, Err(ViewEnd::Failed), "it stays over");
        assert!(is_close(close.as_ref(), 1000), "{close:?}");
        assert_eq!(asked(&core).len(), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_text_this_version_cant_read_is_passed_over() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;

        let sending = async {
            server.send_text(r#"{"weather":"rain"}"#).await;
            server.send_text("no json").await;
            server.send_binary(&deflated(b"AfkBot1")).await;
        };
        let ((), next) = join!(sending, view.recv());

        assert_eq!(bytes(next), b"AfkBot1");
    })
    .await;
}

/// The codes that come back: each with a new ticket, which never takes over,
/// though the opening did.
#[rstest]
#[case::shutting_down(Some(LiveViewClose::ShuttingDown.code()), 1, 2)]
#[case::busy(Some(LiveViewClose::Busy.code()), 1, 2)]
#[case::idle(Some(LiveViewClose::Idle.code()), 1, 2)]
#[case::the_tokens_end(Some(LiveViewClose::Unauthenticated.code()), 0, 0)]
#[case::no_code(None, 1, 2)]
#[tokio::test(start_paused = true)]
async fn a_close_that_isnt_final_comes_back_with_a_new_ticket(
    #[case] code: Option<u16>,
    #[case] at_least: u64,
    #[case] at_most: u64,
) {
    bounded(async {
        let core = core().await;
        let mut server = connects(&core, 1);
        let mut view = opened(&core, true).await;
        let ((), first) = join!(server.send_text(STATUS), view.recv());
        let closing = async {
            server.close(code).await;
            drop(server);
        };
        let ((), down) = join!(closing, view.recv());
        let (wait, since) = (retry_in(down), Instant::now());
        let mut server = connects(&core, 2);

        let ((), again) = join!(server.send_text(STATUS), view.recv());

        assert_eq!(first, Ok(ViewUpdate::Status(status())));
        assert!(
            (Duration::from_secs(at_least)..=Duration::from_secs(at_most)).contains(&wait),
            "{wait:?}"
        );
        assert_eq!(again, Ok(ViewUpdate::Status(status())));
        let second = &core.transport().upgrades()[1];
        assert_eq!(second.ticket.as_deref(), Some("afk_vt_ticket2"));
        assert_eq!(second.at - since, wait);
        assert_eq!(
            asked(&core),
            [
                Some(json!({ "take_over": true })),
                Some(json!({ "take_over": false }))
            ]
        );
    })
    .await;
}

#[rstest]
#[case::refused_frame(LiveViewClose::RefusedFrame.code(), ViewEnd::Failed)]
#[case::too_slow(LiveViewClose::TooSlow.code(), ViewEnd::TooSlow)]
#[case::taken_over(LiveViewClose::TakenOver.code(), ViewEnd::TakenOver)]
#[case::not_allowed(LiveViewClose::NotAllowed.code(), ViewEnd::NotAllowed)]
#[case::machine_full(
    LiveViewClose::MachineFull.code(),
    ViewEnd::Refused(LiveViewRefusal::MachineFull.into())
)]
#[case::agent_too_old(
    LiveViewClose::AgentTooOld.code(),
    ViewEnd::Refused(LiveViewRefusal::AgentTooOld.into())
)]
#[case::a_newer_servers(4007, ViewEnd::Failed)]
#[tokio::test(start_paused = true)]
async fn a_final_close_ends_the_view_for_good(#[case] code: u16, #[case] end: ViewEnd) {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;

        let closing = async {
            server.close(Some(code)).await;
            server.next().await
        };
        let (reply, over) = join!(closing, view.recv());

        assert!(is_close(reply.as_ref(), code), "{reply:?}");
        assert_eq!(over, Err(end.clone()));
        sleep(Duration::from_secs(120)).await;
        assert_eq!(view.recv().await, Err(end.clone()));
        assert_eq!(view.close().await, end, "a close after it changes nothing");
        assert_eq!(asked(&core).len(), 1, "no other ticket was asked for");
        assert_eq!(core.transport().upgrades().len(), 1);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_connection_that_breaks_comes_back() {
    bounded(async {
        let core = core().await;
        let (mut view, server) = live_view(&core).await;
        drop(server);

        let down = view.recv().await;
        let mut server = connects(&core, 2);
        let message = deflated(b"AfkBot1");
        let sending = server.send_binary(&message);
        let ((), again) = join!(sending, view.recv());

        assert!(retry_in(down) >= Duration::from_secs(1));
        assert_eq!(bytes(again), b"AfkBot1");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_live_socket_without_a_frame_for_30_s_is_taken_for_gone() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;
        let since = Instant::now();

        let waiting = async {
            sleep(Duration::from_secs(29)).await;
            server.ping().await;
            (server.next().await, server.next().await)
        };
        let ((pong, close), down) = join!(waiting, view.recv());

        assert!(matches!(pong, Some(Message::Pong(_))), "{pong:?}");
        assert!(is_close(close.as_ref(), 1000), "{close:?}");
        assert!(retry_in(down) >= Duration::from_secs(1));
        assert_eq!(
            since.elapsed(),
            Duration::from_secs(29) + SILENCE_TIMEOUT,
            "a ping is a sign of life"
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_socket_that_never_says_how_the_view_stands_comes_back() {
    bounded(async {
        let core = core().await;
        let mut server = connects(&core, 1);
        let mut view = opened(&core, false).await;
        let since = Instant::now();

        // A ping is no first frame.
        let waiting = async {
            sleep(Duration::from_secs(19)).await;
            server.ping().await;
            (server.next().await, server.next().await)
        };
        let ((_pong, close), down) = join!(waiting, view.recv());

        assert!(is_close(close.as_ref(), 1000), "{close:?}");
        assert!(retry_in(down) >= Duration::from_secs(1));
        assert_eq!(since.elapsed(), READY_TIMEOUT);
    })
    .await;
}

/// A consumer that had no room for a long while finds what came meanwhile,
/// not a silence of its own making.
#[tokio::test(start_paused = true)]
async fn a_pause_of_the_consumers_is_no_silence() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;

        let message = deflated(b"AfkBot1");
        let sending = server.send_binary(&message);
        let receiving = async {
            sleep(SILENCE_TIMEOUT * 2).await;
            view.recv().await
        };
        let ((), next) = join!(sending, receiving);

        assert_eq!(bytes(next), b"AfkBot1");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_server_thats_gone_after_a_pause_is_found_out_soon() {
    bounded(async {
        let core = core().await;
        let (mut view, _server) = live_view(&core).await;
        sleep(SILENCE_TIMEOUT * 2).await;
        let since = Instant::now();

        let down = view.recv().await;

        assert!(retry_in(down) >= Duration::from_secs(1));
        assert_eq!(since.elapsed(), CATCH_UP);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn nothing_is_read_while_the_consumer_doesnt_ask() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;

        let held = timeout(
            Duration::from_secs(5),
            server.send_binary(&deflated(&noise(300))),
        )
        .await;

        assert!(held.is_err(), "the pipe was full, and nobody read it");
        assert_eq!(view.state(), "live");
        drop(server);
        assert!(
            view.recv().await.is_ok(),
            "the break is found at the next recv"
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_recv_dropped_in_the_middle_of_a_frame_loses_none_of_it() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;
        let message = noise(300);
        let sent = deflated(&message);

        let halves = async {
            // An unmasked binary frame with a 16-bit length.
            let mut frame = vec![0x82, 126];
            frame.extend_from_slice(&u16::try_from(sent.len()).unwrap().to_be_bytes());
            frame.extend_from_slice(&sent);
            let (first, rest) = frame.split_at(100);
            server.raw(first).await;
            sleep(Duration::from_secs(2)).await;
            server.raw(rest).await;
        };
        let receiving = async {
            let dropped = timeout(Duration::from_secs(1), view.recv()).await;
            (dropped, view.recv().await)
        };
        let ((), (dropped, next)) = join!(halves, receiving);

        assert!(dropped.is_err());
        assert_eq!(bytes(next), message);
    })
    .await;
}

/// What follows a ticket that isn't had at a reconnect.
#[rstest]
#[case::gone(Ok(refusal(404, "not_found", None)), Some(ViewEnd::NotAllowed))]
#[case::forbidden(Ok(refusal(403, "forbidden", None)), Some(ViewEnd::NotAllowed))]
#[case::opened_elsewhere(
    Ok(answer(200, &json!({ "refused": "elsewhere" }))),
    Some(ViewEnd::Refused(LiveViewRefusal::Elsewhere.into()))
)]
#[case::a_certificate(Err(TransportError::Certificate("refused".into())), Some(ViewEnd::Failed))]
#[case::an_update_that_wants_more(
    Ok(refusal(422, "validation_failed", None)),
    Some(ViewEnd::Failed)
)]
#[case::an_app_too_old(Ok(refusal(426, "forbidden", None)), Some(ViewEnd::Failed))]
#[case::a_redirect(Ok(answer(307, &json!({}))), Some(ViewEnd::Failed))]
#[case::an_answer_that_is_none(Ok(answer(200, &json!({}))), Some(ViewEnd::Failed))]
#[case::not_signed_in(Ok(refusal(401, "unauthenticated", None)), None)]
#[case::too_many(Ok(refusal(429, "rate_limited", Some(7))), None)]
#[case::a_broken_server(Ok(refusal(500, "internal", None)), None)]
#[case::unreachable(Err(TransportError::Unreachable(None)), None)]
#[tokio::test(start_paused = true)]
async fn a_reconnects_ticket_that_isnt_had_ends_the_view_or_waits(
    #[case] reply: Result<Incoming, TransportError>,
    #[case] end: Option<ViewEnd>,
) {
    bounded(async {
        let core = core().await;
        let waits = matches!(&reply, Ok(answer) if answer.retry_after.is_some());
        let (mut view, server) = live_view(&core).await;
        drop(server);
        let _ = retry_in(view.recv().await);
        core.transport().on(VIEW, reply);

        let next = view.recv().await;

        match end {
            Some(end) => assert_eq!(next, Err(end)),
            None if waits => assert!(retry_in(next) >= Duration::from_secs(7)),
            None => assert!(retry_in(next) >= Duration::from_secs(1)),
        }
        assert_eq!(core.transport().upgrades().len(), 1);
    })
    .await;
}

/// The uniform answer to a ticket that was too late.
#[tokio::test(start_paused = true)]
async fn an_upgrade_that_is_refused_asks_for_a_new_ticket() {
    bounded(async {
        let core = core().await;
        core.transport().on(VIEW, Ok(ticket(1)));
        core.transport()
            .refuse_upgrade(refusal(404, "not_found", None));
        let mut view = opened(&core, false).await;

        let down = view.recv().await;
        let mut server = connects(&core, 2);
        let ((), again) = join!(server.send_text(STATUS), view.recv());

        assert!(retry_in(down) >= Duration::from_secs(1));
        assert_eq!(again, Ok(ViewUpdate::Status(status())));
        assert_eq!(
            core.transport().upgrades()[1].ticket.as_deref(),
            Some("afk_vt_ticket2")
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_refused_certificate_at_the_upgrade_ends_the_view() {
    bounded(async {
        let core = core().await;
        core.transport().on(VIEW, Ok(ticket(1)));
        core.transport()
            .fail_upgrade(TransportError::Certificate("refused".into()));
        let mut view = opened(&core, false).await;

        assert_eq!(view.recv().await, Err(ViewEnd::Failed));
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_sessions_end_closes_a_live_socket() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;

        let ending = async {
            sleep(Duration::from_secs(1)).await;
            core.discard().await.unwrap();
            (server.next().await, server.next().await)
        };
        let ((close, gone), over) = join!(ending, async {
            let over = view.recv().await;
            drop(view);
            over
        });

        assert!(is_close(close.as_ref(), 1000), "{close:?}");
        assert_eq!(gone, None);
        assert_eq!(over, Err(ViewEnd::NoSession));
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn the_sessions_end_ends_a_waiting_view_at_once() {
    bounded(async {
        let core = core().await;
        let (mut view, server) = live_view(&core).await;
        drop(server);
        let _ = retry_in(view.recv().await);
        let since = Instant::now();

        let ending = async {
            sleep(Duration::from_millis(200)).await;
            core.discard().await.unwrap();
        };
        let ((), over) = join!(ending, view.recv());

        assert_eq!(over, Err(ViewEnd::NoSession));
        assert_eq!(since.elapsed(), Duration::from_millis(200));
        assert_eq!(asked(&core).len(), 1);
    })
    .await;
}

/// A reconnect's ticket that arrives after the session's end.
#[tokio::test(start_paused = true)]
async fn the_sessions_end_ends_a_view_that_connects() {
    bounded(async {
        let core = core().await;
        let (mut view, server) = live_view(&core).await;
        drop(server);
        let _ = retry_in(view.recv().await);
        let gate = core.transport().held(VIEW, ticket(2));

        let ending = async {
            gate.arrived.notified().await;
            core.discard().await.unwrap();
            gate.release.notify_one();
        };
        let ((), over) = join!(ending, view.recv());

        assert_eq!(over, Err(ViewEnd::NoSession));
        assert_eq!(core.transport().upgrades().len(), 1, "it opens nothing");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_consumer_that_doesnt_read_still_learns_of_the_sessions_end() {
    bounded(async {
        let core = core().await;
        let (mut view, _server) = live_view(&core).await;
        let too_early = timeout(Duration::from_secs(1), view.session_ended()).await;

        core.discard().await.unwrap();
        view.session_ended().await;
        // And again: it stays ended.
        view.session_ended().await;

        assert!(too_early.is_err());
        assert_eq!(view.recv().await, Err(ViewEnd::NoSession));
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn closing_says_goodbye_to_the_server() {
    bounded(async {
        let core = core().await;
        let (view, mut server) = live_view(&core).await;

        let (end, close) = join!(view.close(), server.next());

        assert_eq!(end, ViewEnd::Closed);
        assert!(is_close(close.as_ref(), 1000), "{close:?}");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn closing_waits_a_second_at_most_for_a_server_that_doesnt_read() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;
        // Its pong fills the pipe.
        let ((), none) = join!(
            server.ping(),
            timeout(Duration::from_millis(1), view.recv())
        );
        let since = Instant::now();

        let end = view.close().await;

        assert!(none.is_err());
        assert_eq!(end, ViewEnd::Closed);
        assert_eq!(since.elapsed(), CLOSE_TIMEOUT);
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn closing_a_view_that_waits_or_hasnt_connected_takes_no_time() {
    bounded(async {
        let core = core().await;
        let (mut waiting, server) = live_view(&core).await;
        drop(server);
        let _ = retry_in(waiting.recv().await);
        core.transport().on(VIEW, Ok(ticket(2)));
        let unspent = opened(&core, false).await;
        let since = Instant::now();

        assert_eq!(waiting.close().await, ViewEnd::Closed);
        assert_eq!(unspent.close().await, ViewEnd::Closed);

        assert_eq!(since.elapsed(), Duration::ZERO);
        assert_eq!(core.transport().upgrades().len(), 1);
    })
    .await;
}

/// The end decided while the server's own close still drains.
#[tokio::test(start_paused = true)]
async fn closing_ends_a_view_that_was_about_to_come_back() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;
        let closing = async {
            server.ping().await;
            server.close(Some(1001)).await;
        };
        let ((), dropped) = join!(closing, timeout(CLOSE_TIMEOUT / 2, view.recv()));
        let state = view.state();

        let end = view.close().await;

        assert!(dropped.is_err(), "the drain was still waiting");
        assert_eq!(state, "closing");
        assert_eq!(end, ViewEnd::Closed);
    })
    .await;
}

const PICTURE: &str = r#"{"ask":"picture"}"#;

fn is_ask(message: Option<&Message>) -> bool {
    matches!(message, Some(Message::Text(text)) if text.as_str() == PICTURE)
}

#[tokio::test(start_paused = true)]
async fn an_ask_for_a_picture_goes_out_at_once_and_the_next_when_the_server_listens() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;
        let since = Instant::now();

        // Two asks at once are one.
        view.ask_for_picture();
        view.ask_for_picture();
        let first = tokio::select! {
            update = view.recv() => panic!("{update:?}"),
            first = server.next() => first,
        };
        let at_first = since.elapsed();
        view.ask_for_picture();
        let second = tokio::select! {
            update = view.recv() => panic!("{update:?}"),
            second = server.next() => second,
        };
        let at_second = since.elapsed();
        let third = tokio::select! {
            update = view.recv() => panic!("{update:?}"),
            third = timeout(SILENCE_TIMEOUT / 2, server.next()) => third,
        };

        assert!(is_ask(first.as_ref()), "{first:?}");
        assert_eq!(at_first, Duration::ZERO);
        assert!(is_ask(second.as_ref()), "{second:?}");
        assert_eq!(at_second, ASK_EVERY);
        assert!(third.is_err(), "nobody asked again: {third:?}");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn an_ask_the_server_doesnt_read_holds_no_message_up() {
    bounded(async {
        let core = core().await;
        let (mut view, mut server) = live_view(&core).await;
        let messages = [noise(300), noise(200)];

        view.ask_for_picture();
        let sending = async {
            server.send_binary(&deflated(&messages[0])).await;
            server.send_binary(&deflated(&messages[1])).await;
        };
        let receiving = async { (bytes(view.recv().await), bytes(view.recv().await)) };
        let ((), (first, second)) = join!(sending, receiving);
        let ask = tokio::select! {
            update = view.recv() => panic!("{update:?}"),
            ask = server.next() => ask,
        };

        assert_eq!([first, second], messages);
        assert!(is_ask(ask.as_ref()), "{ask:?}");
    })
    .await;
}

/// A picture begins anew with every connect.
#[tokio::test(start_paused = true)]
async fn an_ask_without_an_open_socket_is_dropped() {
    bounded(async {
        let core = core().await;
        let (mut view, server) = live_view(&core).await;
        drop(server);
        let _ = retry_in(view.recv().await);
        view.ask_for_picture();
        let mut server = connects(&core, 2);
        let ((), again) = join!(server.send_text(STATUS), view.recv());

        let heard = tokio::select! {
            update = view.recv() => panic!("{update:?}"),
            heard = timeout(Duration::from_secs(20), server.next()) => heard,
        };

        assert_eq!(again, Ok(ViewUpdate::Status(status())));
        assert!(heard.is_err(), "{heard:?}");
    })
    .await;
}

#[test]
fn a_messages_debug_says_how_long_it_is_and_nothing_else() {
    let update = ViewUpdate::Message(super::ViewMessage(b"AfkBot1".to_vec()));

    assert_eq!(format!("{update:?}"), "Message(ViewMessage { bytes: 7 })");
}

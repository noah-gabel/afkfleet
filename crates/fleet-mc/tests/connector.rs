//! Tests for `AzaleaConnector` and `McSession` without a Minecraft server:
//! connect failures, the connect timeout, teardown and the host limit
//! (Plan.md P3.4; ADR-0008 §5 and §10, ADR-0011).
//!
//! They talk to `127.0.0.1` only. Like the host-pool tests, they wait for real
//! OS threads, so they run in real time: every wait has an upper bound that
//! only runs out when a test fails, and none of them sleeps. The slow suite
//! covers sessions against a real server (P3.7).
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use core::future::Future;
use core::num::NonZeroUsize;
use core::time::Duration;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::sync::mpsc as std_mpsc;
use std::time::Instant;

use fleet_core::disconnect::{ConnectFailure, DisconnectReason};
use fleet_core::hud::Sidebar;
use fleet_core::id::BotId;
use fleet_core::live::{LiveFacts, LiveParts};
use fleet_core::mc::{
    BedrockLogin, ConnectError, ConnectParams, DeviceId, LoginKey, MinecraftConnector,
    SessionCredentials, SessionError, SessionEvent, SessionEvents, SessionHandle,
};
use fleet_core::mode::GameAction;
use fleet_core::net::{PrivateTargets, TargetPolicy};
use fleet_mc::{AzaleaConnector, McConfig, McEvents, McSession, ShutdownOutcome};
use rstest::rstest;

const BOT: &str = "018bcfe5-6800-7bab-abab-abababababab";

/// The upper bound for waits that only run out when a test fails.
const WITHIN: Duration = Duration::from_secs(30);
/// A connect timeout that a test expects to run out.
const SHORT_CONNECT: Duration = Duration::from_secs(1);
/// A connect timeout that must not run out. Refusing a connection to a closed
/// loopback port takes about 2 s on Windows.
const LONG_CONNECT: Duration = Duration::from_secs(15);

fn bot() -> BotId {
    BOT.parse().unwrap()
}

/// A connector that dials loopback: these tests' servers are local, and
/// the target check has tests of its own below.
fn connector() -> AzaleaConnector {
    AzaleaConnector::new(&McConfig::default()).with_targets(TargetPolicy::Unchecked)
}

fn params(port: u16, connect_timeout: Duration) -> ConnectParams {
    ConnectParams {
        bot_id: bot(),
        server: format!("127.0.0.1:{port}").parse().unwrap(),
        credentials: SessionCredentials::Offline {
            username: "AfkBot1".parse().unwrap(),
        }
        .into(),
        connect_timeout,
    }
}

/// A server that completes the TCP handshake (the OS does that) but never
/// accepts the connection, so the login never gets an answer.
fn silent_server() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

/// A loopback port nobody listens on.
fn closed_port() -> u16 {
    let (listener, port) = silent_server();
    drop(listener);
    port
}

/// Awaits `future`, failing the test if it takes longer than [`WITHIN`].
async fn within<F: Future>(future: F) -> F::Output {
    tokio::time::timeout(WITHIN, future)
        .await
        .expect("the session didn't get there within the test's bound")
}

/// Waits, without sleeping, until `done` holds.
async fn until(mut done: impl FnMut() -> bool) {
    within(async {
        while !done() {
            tokio::task::yield_now().await;
        }
    })
    .await;
}

async fn connect(connector: &AzaleaConnector, params: ConnectParams) -> (McSession, McEvents) {
    within(connector.connect(params)).await.unwrap()
}

// --- Connect failures ---

/// A Bedrock login never passes for a Java one: no thread starts for it, and
/// its server hears nothing (ADR-0082).
#[tokio::test]
async fn a_bedrock_login_starts_no_session_and_dials_nothing() {
    let connector = connector();
    let (server, port) = silent_server();
    server.set_nonblocking(true).unwrap();
    let login = BedrockLogin {
        token: "not-a-real.multiplayer.token".parse().unwrap(),
        key: LoginKey::try_from([0x5A; LoginKey::LEN].as_slice()).unwrap(),
        device_id: DeviceId::try_from(*bot().as_uuid()).unwrap(),
        gamertag: Some("AfkBot1".parse().unwrap()),
        expires_at: chrono::DateTime::from_timestamp(1_900_000_000, 0).unwrap(),
    };
    let params = ConnectParams {
        credentials: login.into(),
        ..params(port, LONG_CONNECT)
    };

    let refused = within(connector.connect(params)).await;

    assert_eq!(refused.unwrap_err(), ConnectError::NoTranslator);
    assert_eq!(connector.pool().live_threads(), 0);
    assert_eq!(
        server.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[tokio::test]
async fn a_server_that_never_answers_fails_at_the_connect_timeout() {
    let connector = connector();
    let (_listener, port) = silent_server();
    let started = Instant::now();
    let (session, mut events) = connect(&connector, params(port, SHORT_CONNECT)).await;

    let before = session.perform(GameAction::Jump).await;
    let event = within(events.next()).await;

    assert_eq!(before, Err(SessionError::NotInWorld));
    assert_eq!(
        event,
        Some(SessionEvent::ConnectionFailed(ConnectFailure::TimedOut))
    );
    assert!(started.elapsed() >= SHORT_CONNECT);
    assert_eq!(within(events.next()).await, None);
    assert_eq!(
        session.perform(GameAction::Jump).await,
        Err(SessionError::Closed)
    );
    within(session.disconnect()).await;
}

/// A bot that hasn't joined isn't in a world: nothing of it is known, and
/// that's an answer (ADR-0063).
#[tokio::test]
async fn a_bot_that_hasnt_joined_has_no_live_facts_and_that_is_an_answer() {
    let connector = connector();
    let (_listener, port) = silent_server();
    let (session, mut events) = connect(&connector, params(port, SHORT_CONNECT)).await;

    let before = session.facts(LiveParts::ALL).await;
    while within(events.next()).await.is_some() {}
    let after = session.facts(LiveParts::ALL).await;

    assert_eq!(before, Ok(LiveFacts::new()));
    assert_eq!(after, Err(SessionError::Closed));
    within(session.disconnect()).await;
}

/// Nor does it know of a sidebar (Plan.md P18.11).
#[tokio::test]
async fn a_bot_that_hasnt_joined_knows_no_sidebar_and_that_is_an_answer() {
    let connector = connector();
    let (_listener, port) = silent_server();
    let (session, mut events) = connect(&connector, params(port, SHORT_CONNECT)).await;

    let before = session.sidebar().await;
    while within(events.next()).await.is_some() {}
    let after = session.sidebar().await;

    assert_eq!(before, Ok(Sidebar::not_known()));
    assert_eq!(after, Err(SessionError::Closed));
    within(session.disconnect()).await;
}

#[tokio::test]
async fn a_closed_port_fails_with_refused() {
    let connector = connector();
    let (session, mut events) = connect(&connector, params(closed_port(), LONG_CONNECT)).await;

    let event = within(events.next()).await;

    assert_eq!(
        event,
        Some(SessionEvent::ConnectionFailed(ConnectFailure::Refused))
    );
    within(session.disconnect()).await;
}

// --- The target check (ADR-0019, S46, S69) ---

/// `127.0.0.1/32` listed, public addresses dialled, as a managed agent's
/// default `public_targets` has it.
fn loopback_listed() -> TargetPolicy {
    TargetPolicy::Checked {
        private: PrivateTargets::try_new(vec!["127.0.0.1/32".parse().unwrap()]).unwrap(),
        public: true,
    }
}

#[tokio::test]
async fn the_default_connector_never_dials_an_unlisted_loopback_server() {
    let connector = AzaleaConnector::new(&McConfig::default());
    let (listener, port) = silent_server();
    listener.set_nonblocking(true).unwrap();
    let (session, mut events) = connect(&connector, params(port, LONG_CONNECT)).await;

    let event = within(events.next()).await;
    let worlds = connector.live_worlds();
    let dialled = listener.accept().map(drop).map_err(|error| error.kind());

    assert_eq!(
        event,
        Some(SessionEvent::ConnectionFailed(ConnectFailure::Blocked))
    );
    assert_eq!(worlds, 0, "no World was started");
    assert_eq!(
        dialled,
        Err(std::io::ErrorKind::WouldBlock),
        "never dialled"
    );
    assert_eq!(within(events.next()).await, None);
    within(session.disconnect()).await;
}

#[tokio::test]
async fn a_listed_loopback_server_is_dialled() {
    let connector = AzaleaConnector::new(&McConfig::default()).with_targets(loopback_listed());
    let (session, mut events) = connect(&connector, params(closed_port(), LONG_CONNECT)).await;

    let event = within(events.next()).await;

    assert_eq!(
        event,
        Some(SessionEvent::ConnectionFailed(ConnectFailure::Refused))
    );
    within(session.disconnect()).await;
}

#[tokio::test]
async fn a_mapped_loopback_literal_is_judged_as_loopback() {
    let connector = AzaleaConnector::new(&McConfig::default());
    let mut mapped = params(closed_port(), LONG_CONNECT);
    mapped.server = format!("[::ffff:127.0.0.1]:{}", closed_port())
        .parse()
        .unwrap();
    let (session, mut events) = connect(&connector, mapped).await;

    let event = within(events.next()).await;

    assert_eq!(
        event,
        Some(SessionEvent::ConnectionFailed(ConnectFailure::Blocked))
    );
    within(session.disconnect()).await;
}

// --- Kicks (ADR-0062) ---

/// A server that reads what the bot sends first, its handshake and its
/// hello, answers with the login's kick with `reason`, a text as JSON, and
/// closes the connection as a server does.
fn kicking_server(reason: &'static str) -> (std::thread::JoinHandle<()>, u16) {
    let (listener, port) = silent_server();
    let server = std::thread::spawn(move || {
        let (mut bot, _) = listener.accept().unwrap();
        bot.set_read_timeout(Some(WITHIN)).unwrap();
        for _ in ["handshake", "hello"] {
            let mut length = [0];
            bot.read_exact(&mut length).unwrap();
            assert!(length[0] < 0x80, "one byte holds the length");
            bot.read_exact(&mut vec![0; usize::from(length[0])])
                .unwrap();
        }
        let text = u8::try_from(reason.len()).unwrap();
        assert!(text < 0x7e, "one byte holds each length");
        bot.write_all(&[&[text + 2, 0, text], reason.as_bytes()].concat())
            .unwrap();
        bot.shutdown(std::net::Shutdown::Write).unwrap();
        // Until the bot closes too: a socket closed on unread bytes can
        // take back what it sent.
        let _ = std::io::copy(&mut bot, &mut std::io::sink());
    });
    (server, port)
}

/// The whole way, with a session as the actor gets it: a kick azalea can
/// read ends it with its text, one it can't read as a kick without one, and
/// never as a closed connection.
#[rstest]
#[case::read(r#"{"text":"x"}"#, DisconnectReason::kicked(None, "x"))]
#[case::not_read(r#"{"sprite":"block/stone"}"#, DisconnectReason::KickUnread)]
#[tokio::test]
async fn a_kick_at_the_login_ends_the_session_as_a_kick(
    #[case] reason: &'static str,
    #[case] expected: DisconnectReason,
) {
    let connector = connector();
    let (server, port) = kicking_server(reason);
    let (session, mut events) = connect(&connector, params(port, LONG_CONNECT)).await;

    let event = within(events.next()).await;

    assert_eq!(event, Some(SessionEvent::Disconnected(expected)));
    within(session.disconnect()).await;
    server.join().unwrap();
}

// --- Teardown ---

#[tokio::test]
async fn disconnect_is_idempotent_and_frees_the_thread_and_the_world() {
    let connector = connector();
    let (_listener, port) = silent_server();
    let (session, mut events) = connect(&connector, params(port, LONG_CONNECT)).await;
    until(|| connector.live_worlds() == 1).await;
    let clone = session.clone();

    within(async { tokio::join!(session.disconnect(), clone.disconnect()) }).await;
    within(session.disconnect()).await;

    assert_eq!(connector.pool().live_threads(), 0);
    assert_eq!(connector.live_worlds(), 0);
    assert_eq!(connector.pool().abandoned_threads(), 0);
    // A torn-down session ends its events without a crash.
    assert_eq!(within(events.next()).await, None);
    assert_eq!(
        session.perform(GameAction::Jump).await,
        Err(SessionError::Closed)
    );
}

#[tokio::test]
async fn disconnect_after_the_session_ended_on_its_own_is_harmless() {
    let connector = connector();
    let (_listener, port) = silent_server();
    let (session, mut events) = connect(&connector, params(port, SHORT_CONNECT)).await;
    within(events.next()).await;

    within(session.disconnect()).await;

    assert_eq!(connector.pool().live_threads(), 0);
    assert_eq!(connector.live_worlds(), 0);
}

#[tokio::test]
async fn dropping_every_handle_ends_the_session_and_frees_its_thread() {
    let connector = connector();
    let (_listener, port) = silent_server();
    let (session, mut events) = connect(&connector, params(port, LONG_CONNECT)).await;
    until(|| connector.live_worlds() == 1).await;
    let clone = session.clone();

    drop(session);
    drop(clone);

    assert_eq!(
        within(events.next()).await,
        Some(SessionEvent::Disconnected(DisconnectReason::SessionCrashed))
    );
    assert_eq!(within(events.next()).await, None);
    until(|| connector.pool().live_threads() == 0).await;
    until(|| connector.live_worlds() == 0).await;
    assert_eq!(connector.pool().abandoned_threads(), 0);
}

#[tokio::test]
async fn liveness_starts_when_the_session_does() {
    let connector = connector();
    let (_listener, port) = silent_server();
    let before = Instant::now();

    let (session, _events) = connect(&connector, params(port, LONG_CONNECT)).await;
    let liveness = session.liveness();

    assert!(liveness.last_tick >= before);
    assert!(liveness.last_packet >= before);
    within(session.disconnect()).await;
}

/// A session that waits for its login ticks on, in no world yet: it isn't one
/// that hung.
#[tokio::test]
async fn a_session_ticks_while_it_connects() {
    let connector = connector();
    let (_listener, port) = silent_server();

    let (session, _events) = connect(&connector, params(port, LONG_CONNECT)).await;
    let first = session.liveness();
    until(|| session.liveness().last_tick > first.last_tick).await;

    assert_eq!(session.liveness().last_in_world, first.last_in_world);
    within(session.disconnect()).await;
}

// --- The host limit ---

#[tokio::test]
async fn connect_returns_host_unavailable_once_the_abandoned_limit_is_reached() {
    let connector = AzaleaConnector::new(&McConfig {
        max_abandoned_threads: NonZeroUsize::MIN,
        thread_shutdown_timeout: Duration::from_millis(100),
        ..McConfig::default()
    });
    // Hang one host thread and abandon it.
    let host = connector.pool().spawn(bot()).unwrap();
    let (release_tx, release_rx) = std_mpsc::sync_channel::<()>(1);
    let (started_tx, started_rx) = tokio::sync::oneshot::channel();
    let job = host.run(move || async move {
        started_tx.send(()).unwrap();
        let _ = release_rx.recv();
    });
    within(started_rx).await.unwrap();
    drop(job);
    assert_eq!(within(host.shutdown()).await, ShutdownOutcome::Abandoned);

    let refused = within(connector.connect(params(closed_port(), LONG_CONNECT))).await;

    assert_eq!(refused.unwrap_err(), ConnectError::HostUnavailable);
    release_tx.send(()).unwrap();
}

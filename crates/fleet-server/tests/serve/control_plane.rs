//! The control plane in `serve` (Plan.md P10.3, P10.4; ADR-0019, S12, S13,
//! S22): the gRPC port beside the API while `[grpc]` is configured, an
//! agent enrolled over it with a token the database holds, both stopping at
//! one signal; an enrolled agent's stream, which that signal ends without
//! holding up the drain;
//! the start's lines with the port on and off; an expired server
//! certificate logged without stopping the start; the binary refusing a
//! PKI it can't read; and a chat line's wait under serve's own request
//! timeout.

use core::time::Duration;
use std::net::IpAddr;
use std::path::Path;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Method, Request};
use chrono::{DateTime, TimeDelta, Utc};
use fleet_core::account::AccountStatus;
use fleet_core::audit::{AuditAction, AuditOutcome};
use fleet_core::auth::SessionPolicy;
use fleet_core::authz::Role;
use fleet_core::bot::{BotSnapshot, BotState, DesiredRunState, Hangs, Restarts, UnreadKicks};
use fleet_core::chat::{IncomingChat, PlayerChatKind};
use fleet_core::id::{AccountId, AgentId, BotId, UserId};
use fleet_core::mode::ModePreset;
use fleet_core::system::Clock as _;
use fleet_core::value::{McUsername, ServerAddress, Username};
use fleet_proto::PROTOCOL_VERSION;
use fleet_proto::control::{BotEvent, BotEventKind, ServerMessage};
use fleet_proto::generated as wire;
use fleet_proto::generated::EnrollRequest;
use fleet_proto::generated::agent_control_client::AgentControlClient;
use fleet_proto::generated::agent_enrollment_client::AgentEnrollmentClient;
use fleet_server::app::auth::TokenService;
use fleet_server::app::enrollment::EnrollmentTokenService;
use fleet_server::cli::agent as cli_agent;
use fleet_server::cli::healthcheck;
use fleet_server::cli::serve::{self, ControlPlane, Exit, GrpcPort, ServerPorts, ShutdownTimeouts};
use fleet_server::config::{GrpcConfig, PkiPaths, ServerConfig};
use fleet_server::grpc::control::{CERTIFICATE_REFUSED, CERTIFICATE_REQUIRED, SHUTTING_DOWN};
use fleet_server::grpc::listener as grpc_listener;
use fleet_server::grpc::reconciler::ReconcileTimings;
use fleet_server::infra::crypto::passwords::Argon2Passwords;
use fleet_server::infra::crypto::tokens::Sha256Tokens;
use fleet_server::infra::crypto::vault::{DerivedKey, XChaChaVault};
use fleet_server::infra::msauth::{BedrockClient, BedrockKeySource, ReqwestBedrockAuth};
use fleet_server::infra::pki::{CertificateAuthority, Ed25519Key, LoadedPki, ServerNames};
use fleet_server::infra::sqlite::{self, DatabaseOptions};
use fleet_server::infra::system::{MonotonicClock, OsRandom, SystemClock, TokioPace};
use fleet_server::metrics::Metrics;
use fleet_server::ports::accounts::{AccountCredential, McAccount};
use fleet_server::ports::audit::NewAuditEntry;
use fleet_server::ports::bots::NewBot;
use fleet_server::ports::chat::ChatEntry;
use fleet_server::ports::msauth::{
    DeviceCode, DeviceFlow, Failure, McToken, MicrosoftAuthProvider, MicrosoftTokens,
    MinecraftSession, MsAccessToken, PollOutcome, RefreshError, RefreshToken, SessionError,
};
use fleet_server::ports::page::{Page, PageLimit};
use fleet_server::ports::store::Store as _;
use fleet_server::ports::users::{NewUser, PasswordHash};
use fleet_server::ports::vault::{Vault as _, VaultPurpose};
use fleet_startup::signals::Signal;
use fleet_testkit::system::SeededRandom;
use rcgen::{CertificateParams, KeyPair, PKCS_ED25519};
use rustls::pki_types::PrivatePkcs8KeyDer;
use secrecy::ExposeSecret as _;
use tokio::net::TcpListener;
use tokio_stream::wrappers::ReceiverStream;
use tonic::Code;
use tonic::transport::{Certificate, ClientTlsConfig, Endpoint, Identity};
use tower::ServiceExt as _;
use zeroize::Zeroizing;

use crate::support::{
    ChannelSignals, capture, closed_port, config_body, config_body_without_database, finish,
    json_lines, lines_with, listener, path_arg, server_config, test_dir, toml_path, vault_keys,
    write_config,
};

/// What a start logs without `[grpc]`.
const OFF: &str =
    "the control plane is off: [grpc] isn't configured, so no agent can enroll or connect";
/// What a start logs with an expired server certificate.
const EXPIRED: &str = "the server certificate has expired: no agent can connect until `afkfleet-server pki server-cert` replaces it";
/// What a start logs within 30 days of the server certificate's end.
const EXPIRING: &str = "the server certificate expires soon: no agent can connect after that; renew it with `afkfleet-server pki server-cert` and restart the server";

/// The longest a test waits for anything.
const PATIENCE: Duration = Duration::from_secs(30);

/// [`online_bot`]'s profile name.
const ONLINE_NAME: &str = "AfkOnline1";
/// [`online_bot`]'s profile UUID.
const ONLINE_UUID: &str = "4566e69f-c907-48ee-8d71-d7ba5aa00d20";

/// A PKI whose certificates start at `at`: the CA, and the server's
/// certificate for localhost and 127.0.0.1.
fn pki(at: DateTime<Utc>) -> LoadedPki {
    let random = SeededRandom::new(41);
    let (ca, ca_cert) = CertificateAuthority::create(&random, at).unwrap();
    let key = Ed25519Key::generate(&random).unwrap();
    let names =
        ServerNames::try_new(&["localhost".to_owned()], &[IpAddr::from([127, 0, 0, 1])]).unwrap();
    let server = ca.issue_server(&key, &names, &random, at).unwrap();
    LoadedPki {
        ca,
        ca_cert_pem: ca_cert.pem.into_bytes(),
        server_cert_pem: server.pem.into_bytes(),
        server_key_pem: Zeroizing::new(key.to_pem().as_bytes().to_vec()),
        server_not_after: server.validity.not_after,
    }
}

/// `config` with `[grpc]` on `bind`; its file paths are never read here,
/// since `run` gets the PKI itself.
fn with_grpc(mut config: ServerConfig, dir: &Path, bind: std::net::SocketAddr) -> ServerConfig {
    config.grpc = Some(GrpcConfig {
        bind,
        pki: PkiPaths {
            ca_cert_file: dir.join("ca.crt"),
            ca_key_file: dir.join("ca.key"),
            server_cert_file: dir.join("server.crt"),
            server_key_file: dir.join("server.key"),
        },
        agent_cert_lifetime: TimeDelta::days(30),
        heartbeats: fleet_server::config::Heartbeats::default(),
    });
    config
}

fn agent_key() -> KeyPair {
    let der = fleet_core::pki::ed25519_pkcs8(&[9; 32]);
    KeyPair::from_pkcs8_der_and_sign_algo(
        &PrivatePkcs8KeyDer::from(der.expose_secret().as_slice()),
        &PKCS_ED25519,
    )
    .unwrap()
}

fn csr() -> Vec<u8> {
    CertificateParams::default()
        .serialize_request(&agent_key())
        .unwrap()
        .der()
        .to_vec()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_enrolls_over_the_grpc_port_beside_the_api_and_both_stop_at_one_signal() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_enroll");
    let (http, http_address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let config = with_grpc(server_config(&dir, http_address, false), &dir, grpc_address);
    let pki = pki(SystemClock.now());
    let ca_pem = String::from_utf8(pki.ca_cert_pem.clone()).unwrap();
    let fingerprint = pki.ca.fingerprint();
    let (sender, signals) = ChannelSignals::new();
    let keys = vault_keys(&config);
    let server = tokio::spawn({
        let config = config.clone();
        let plane = ControlPlane {
            listener: grpc,
            pki,
        };
        async move { serve::run(&config, http, Some(plane), None, signals, keys).await }
    });
    let ready = healthcheck::get(http_address, "/health/ready", PATIENCE)
        .await
        .unwrap();
    assert_eq!(ready.status, 200);
    let database = sqlite::open_migrated(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let random = Arc::new(OsRandom);
    let token = EnrollmentTokenService::new(
        Arc::new(SystemClock),
        random.clone(),
        Arc::new(database.clone()),
        Arc::new(Sha256Tokens::new(random)),
        fingerprint,
    )
    .create()
    .await
    .unwrap()
    .bundle
    .token()
    .expose_secret()
    .to_owned();
    let channel = Endpoint::from_shared(format!("https://127.0.0.1:{}", grpc_address.port()))
        .unwrap()
        .tls_config(
            ClientTlsConfig::new()
                .ca_certificate(Certificate::from_pem(&ca_pem))
                .domain_name("localhost"),
        )
        .unwrap()
        .connect_timeout(PATIENCE)
        .timeout(PATIENCE)
        .connect()
        .await
        .unwrap();
    let mut client = AgentEnrollmentClient::new(channel);

    let enrolled = client
        .enroll(EnrollRequest {
            token: token.clone(),
            name: "agent-1".to_owned(),
            csr_der: csr(),
        })
        .await
        .unwrap()
        .into_inner();
    let again = client
        .enroll(EnrollRequest {
            token,
            name: "agent-2".to_owned(),
            csr_der: csr(),
        })
        .await
        .unwrap_err();
    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .expect("the server should stop within its deadline")
        .unwrap();

    let enrolled = fleet_proto::enrollment::EnrollResponse::try_from(enrolled).unwrap();
    let certs = database.agents().certs(enrolled.agent_id).await.unwrap();
    assert_eq!(certs.len(), 1);
    assert_eq!(certs[0].not_after, enrolled.not_after);
    let lifetime = enrolled.not_after - SystemClock.now();
    assert!(
        lifetime > TimeDelta::days(29) && lifetime <= TimeDelta::days(30),
        "[grpc] agent_cert_lifetime_days: {lifetime}"
    );
    assert_eq!(again.code(), Code::Unauthenticated, "{again:?}");
    assert_eq!(exit, Exit::Stopped);
    assert!(
        TcpListener::bind(grpc_address).await.is_ok(),
        "the port closed"
    );
    database.close().await;
}

/// Enrolls agent-1 with `token` over the port at `grpc`, whose CA is
/// `ca_pem`, then connects it: what it sends, and what it reads after
/// `Welcome` and the welcome's one full reconcile, which gives it no bots.
/// Nothing more is due on the stream after that, so whatever comes next is
/// the test's.
async fn welcomed_agent(
    grpc: std::net::SocketAddr,
    ca_pem: &str,
    token: String,
) -> (
    tokio::sync::mpsc::Sender<wire::AgentMessage>,
    tonic::Streaming<wire::ServerMessage>,
) {
    let endpoint = Endpoint::from_shared(format!("https://127.0.0.1:{}", grpc.port()))
        .unwrap()
        .connect_timeout(PATIENCE);
    let tls = ClientTlsConfig::new()
        .ca_certificate(Certificate::from_pem(ca_pem))
        .domain_name("localhost");
    let channel = endpoint.clone().tls_config(tls.clone()).unwrap();
    let enrolled = AgentEnrollmentClient::new(channel.connect().await.unwrap())
        .enroll(EnrollRequest {
            token,
            name: "agent-1".to_owned(),
            csr_der: csr(),
        })
        .await
        .unwrap()
        .into_inner();
    let identity = Identity::from_pem(&enrolled.certificate_pem, agent_key().serialize_pem());
    let channel = endpoint.tls_config(tls.identity(identity)).unwrap();
    let mut control = AgentControlClient::new(channel.connect().await.unwrap());
    let (agent, outbox) = tokio::sync::mpsc::channel(4);
    let mut answers = control
        .connect(ReceiverStream::new(outbox))
        .await
        .unwrap()
        .into_inner();
    let hello = wire::Hello {
        name: "agent-1".to_owned(),
        agent_version: "0.1.0".to_owned(),
        protocol_version: PROTOCOL_VERSION,
        capacity: 10,
        running: Vec::new(),
        script_api: 1,
        facts: 0,
        translator: false,
        views: 0,
        views_at_once: 0,
    };
    agent
        .send(wire::AgentMessage {
            msg: Some(wire::agent_message::Msg::Hello(hello)),
        })
        .await
        .unwrap();
    let welcome = tokio::time::timeout(PATIENCE, answers.message())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(matches!(
        ServerMessage::try_from(welcome),
        Ok(ServerMessage::Welcome(_))
    ));
    // Every welcome gets one full reconcile, an empty one too (ADR-0019,
    // S42); read it, or it races what the test sends next.
    let reconcile = tokio::time::timeout(PATIENCE, answers.message())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let reconcile = ServerMessage::try_from(reconcile);
    assert!(
        matches!(&reconcile, Ok(ServerMessage::Reconcile(bots)) if bots.is_empty()),
        "{reconcile:?}"
    );
    (agent, answers)
}

#[tokio::test]
async fn an_enrolled_agent_connects_and_one_signal_ends_its_stream_and_the_server() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_connect");
    let (http, http_address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let config = with_grpc(server_config(&dir, http_address, false), &dir, grpc_address);
    let pki = pki(SystemClock.now());
    let ca_pem = String::from_utf8(pki.ca_cert_pem.clone()).unwrap();
    let fingerprint = pki.ca.fingerprint();
    // One thread: the server's lines reach this test's log.
    let (logs, _guard) = capture();
    let (sender, signals) = ChannelSignals::new();
    let keys = vault_keys(&config);
    let server = tokio::spawn({
        let config = config.clone();
        let plane = ControlPlane {
            listener: grpc,
            pki,
        };
        async move { serve::run(&config, http, Some(plane), None, signals, keys).await }
    });
    let ready = healthcheck::get(http_address, "/health/ready", PATIENCE)
        .await
        .unwrap();
    assert_eq!(ready.status, 200);
    let database = sqlite::open_migrated(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let random = Arc::new(OsRandom);
    let token = EnrollmentTokenService::new(
        Arc::new(SystemClock),
        random.clone(),
        Arc::new(database.clone()),
        Arc::new(Sha256Tokens::new(random)),
        fingerprint,
    )
    .create()
    .await
    .unwrap()
    .bundle
    .token()
    .expose_secret()
    .to_owned();
    let (_agent, mut answers) = welcomed_agent(grpc_address, &ca_pem, token).await;

    sender.send(Signal::Terminate).await.unwrap();
    let ended = tokio::time::timeout(PATIENCE, answers.message())
        .await
        .unwrap()
        .unwrap_err();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .expect("the server should stop within its deadline")
        .unwrap();

    assert_eq!(ended.code(), Code::Unavailable, "{ended:?}");
    assert_eq!(ended.message(), SHUTTING_DOWN);
    assert_eq!(exit, Exit::Stopped, "{}", logs.text());
    assert_eq!(
        logs.lines_with(
            "connections were still open at the drain limit; the server stops waiting for them"
        )
        .unwrap()
        .len(),
        0,
        "{}",
        logs.text()
    );
    let ends = logs.lines_with("an agent's stream ended").unwrap();
    assert_eq!(ends.len(), 1, "{}", logs.text());
    assert_eq!(ends[0]["reason"], "server_shutdown");
    database.close().await;
}

/// Microsoft as far as the next test needs it: a refresh that never
/// answers, and says when it was asked.
#[derive(Debug, Default)]
struct HangingRefresh(tokio::sync::Notify);

#[async_trait::async_trait]
impl MicrosoftAuthProvider for HangingRefresh {
    async fn start_device_flow(&self) -> Result<DeviceFlow, Failure> {
        Err(Failure::Unreachable)
    }

    async fn poll(&self, _code: &DeviceCode) -> Result<PollOutcome, Failure> {
        Err(Failure::Unreachable)
    }

    async fn refresh(&self, _token: &RefreshToken) -> Result<MicrosoftTokens, RefreshError> {
        self.0.notify_one();
        core::future::pending().await
    }

    async fn minecraft_session(
        &self,
        _access: &MsAccessToken,
    ) -> Result<MinecraftSession, SessionError> {
        Err(SessionError::Failed(Failure::Unreachable))
    }
}

/// serve builds the session-token service with a child of its shutdown
/// token and stops it within the deadline (P10.6; ADR-0019, S64): a refresh
/// still in flight at the signal gets the drain's time, is then left with
/// one `warn`, and the database still closes in time.
#[tokio::test]
async fn a_refresh_in_flight_at_the_signal_is_left_at_the_drain_and_the_server_stops_in_time() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_refresh");
    let (http, http_address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let config = with_grpc(server_config(&dir, http_address, false), &dir, grpc_address);
    let pki = pki(SystemClock.now());
    let ca_pem = String::from_utf8(pki.ca_cert_pem.clone()).unwrap();
    let fingerprint = pki.ca.fingerprint();
    // One thread: the server's lines reach this test's log.
    let (logs, _guard) = capture();
    let database = sqlite::open(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let microsoft = Arc::new(HangingRefresh::default());
    let (app, port) = app_and_port(&config, &database, pki, grpc, microsoft.clone()).await;
    let bot = online_bot(&config, &database).await;
    let (sender, signals) = ChannelSignals::new();
    let timeouts = ShutdownTimeouts {
        drain: Duration::from_secs(1),
        close: Duration::from_secs(5),
    };
    let server = tokio::spawn({
        let database = database.clone();
        async move { serve::serve(http, Some(port), None, app, &database, signals, timeouts).await }
    });
    let token = host_token(&database, fingerprint).await;
    let (agent, mut answers) = connected_agent(grpc_address, &ca_pem, token).await;
    let reconcile = ServerMessage::try_from(
        tokio::time::timeout(PATIENCE, answers.message())
            .await
            .unwrap()
            .unwrap()
            .unwrap(),
    );
    assert!(
        matches!(&reconcile, Ok(ServerMessage::Reconcile(bots)) if bots.len() == 1),
        "{reconcile:?}"
    );
    agent.send(session_request(bot)).await.unwrap();
    tokio::time::timeout(PATIENCE, microsoft.0.notified())
        .await
        .expect("the grant's refresh should reach Microsoft");

    let started = tokio::time::Instant::now();
    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .expect("the server should stop within its deadline")
        .unwrap();

    assert_eq!(exit, Exit::Stopped, "{}", logs.text());
    assert!(
        started.elapsed() < timeouts.deadline(),
        "{:?}",
        started.elapsed()
    );
    let left = logs.lines_with(serve::SESSION_TOKENS_LEFT).unwrap();
    assert_eq!(left.len(), 1, "{}", logs.text());
    assert_eq!(left[0]["level"], "WARN");
    assert_eq!(left[0]["flights"], 1);
    assert!(
        logs.lines_with("the database didn't close by the shutdown deadline")
            .unwrap()
            .is_empty(),
        "{}",
        logs.text()
    );
    assert!(!dir.join("afkfleet.db-wal").exists(), "closed cleanly");
}

/// serve's wiring of the control plane's counters (P12.4; ADR-0022, S12):
/// a session request for a bot the stream doesn't hold is denied by the
/// registry `app_with` built, and the denial reads in the app's own `GET
/// /metrics`, whose router serve serves on `[metrics] bind`.
#[tokio::test]
async fn a_denied_session_request_counts_in_the_apps_own_metrics() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_metrics");
    let (http, http_address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let config = with_grpc(server_config(&dir, http_address, false), &dir, grpc_address);
    let pki = pki(SystemClock.now());
    let ca_pem = String::from_utf8(pki.ca_cert_pem.clone()).unwrap();
    let fingerprint = pki.ca.fingerprint();
    let database = sqlite::open(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let microsoft = Arc::new(HangingRefresh::default());
    let (app, port) = app_and_port(&config, &database, pki, grpc, microsoft).await;
    let metrics = app.metrics.clone();
    let (sender, signals) = ChannelSignals::new();
    let server = tokio::spawn({
        let database = database.clone();
        let timeouts = ShutdownTimeouts::of(&config.http);
        async move { serve::serve(http, Some(port), None, app, &database, signals, timeouts).await }
    });
    let token = host_token(&database, fingerprint).await;
    let (agent, mut answers) = connected_agent(grpc_address, &ca_pem, token).await;

    let stranger = BotId::new_v7(SystemClock.now(), [9; 10]).unwrap();
    agent.send(session_request(stranger)).await.unwrap();
    let denied = tokio::time::timeout(PATIENCE, async {
        loop {
            let message = answers.message().await.unwrap().unwrap();
            if let Ok(ServerMessage::SessionDenied(denied)) = ServerMessage::try_from(message) {
                return denied;
            }
        }
    })
    .await
    .expect("the denial should come");
    let render = scrape(&metrics).await;

    assert!(denied.retryable);
    assert!(
        render.contains("afkfleet_session_denials_total{reason=\"not_assigned\"} 1"),
        "{render}"
    );
    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit, Exit::Stopped);
}

/// serve's wiring of the connect refusals' counter (P12.4; ADR-0022, S12;
/// PR #96's review): a call without a client certificate, which the control
/// service's gate refuses, and one with a certificate `agent disable`
/// revoked, which the connection service refuses, each count once in the
/// app's own `GET /metrics`. Without `metrics` in `ControlPorts`, or
/// without `.with_metrics` on `AgentConnectionService`, in `cli/serve.rs`,
/// one of them stays at 0.
#[tokio::test]
async fn refused_connects_count_through_serves_wiring() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_refusals");
    let (http, http_address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let config = with_grpc(server_config(&dir, http_address, false), &dir, grpc_address);
    let pki = pki(SystemClock.now());
    let ca_pem = String::from_utf8(pki.ca_cert_pem.clone()).unwrap();
    let fingerprint = pki.ca.fingerprint();
    let database = sqlite::open(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let microsoft = Arc::new(HangingRefresh::default());
    let (app, port) = app_and_port(&config, &database, pki, grpc, microsoft).await;
    let metrics = app.metrics.clone();
    let (sender, signals) = ChannelSignals::new();
    let server = tokio::spawn({
        let database = database.clone();
        let timeouts = ShutdownTimeouts::of(&config.http);
        async move { serve::serve(http, Some(port), None, app, &database, signals, timeouts).await }
    });
    let token = host_token(&database, fingerprint).await;
    let (endpoint, identity) = enrolled(grpc_address, &ca_pem, token).await;
    disable_every_agent(&config).await;

    let anonymous =
        refused_connect(endpoint.clone().tls_config(anonymous_tls(&ca_pem)).unwrap()).await;
    let revoked = refused_connect(endpoint.tls_config(identity).unwrap()).await;
    let render = scrape(&metrics).await;

    assert_eq!(anonymous.message(), CERTIFICATE_REQUIRED, "{anonymous:?}");
    assert_eq!(revoked.message(), CERTIFICATE_REFUSED, "{revoked:?}");
    for reason in ["no_certificate", "revoked"] {
        let series = format!("afkfleet_agent_connects_refused_total{{reason=\"{reason}\"}} 1");
        assert!(render.contains(&series), "{series} in {render}");
    }
    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit, Exit::Stopped);
}

/// Microsoft answering at once: a refresh hands out new tokens and the
/// session is [`online_bot`]'s profile, both valid for an hour.
#[derive(Debug)]
struct AnsweringMicrosoft;

#[async_trait::async_trait]
impl MicrosoftAuthProvider for AnsweringMicrosoft {
    async fn start_device_flow(&self) -> Result<DeviceFlow, Failure> {
        Err(Failure::Unreachable)
    }

    async fn poll(&self, _code: &DeviceCode) -> Result<PollOutcome, Failure> {
        Err(Failure::Unreachable)
    }

    async fn refresh(&self, _token: &RefreshToken) -> Result<MicrosoftTokens, RefreshError> {
        Ok(MicrosoftTokens {
            access: MsAccessToken::try_from(secret("access-of-the-test")).unwrap(),
            access_expires_at: SystemClock.now() + TimeDelta::hours(1),
            refresh: RefreshToken::try_from(secret("refresh-of-the-test")).unwrap(),
        })
    }

    async fn minecraft_session(
        &self,
        _access: &MsAccessToken,
    ) -> Result<MinecraftSession, SessionError> {
        Ok(MinecraftSession {
            token: McToken::try_from(secret("session-of-the-test")).unwrap(),
            expires_at: SystemClock.now() + TimeDelta::hours(1),
            uuid: ONLINE_UUID.parse().unwrap(),
            name: ONLINE_NAME.parse().unwrap(),
        })
    }
}

/// `text` as a secret.
fn secret(text: &str) -> secrecy::SecretString {
    secrecy::SecretString::from(text.to_owned())
}

/// serve's wiring of the grants' counter (P12.4; ADR-0022, S12; PR #96's
/// review): an online bot's session request, granted through the
/// session-token service with Microsoft answering, counts once as
/// `kind="online", fresh="false"` in the app's own metrics. Without
/// `.with_metrics` on `SessionGrantService` in `cli/serve.rs` it stays at 0.
#[tokio::test]
async fn a_granted_session_counts_through_serves_wiring() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_grant_metrics");
    let (http, http_address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let config = with_grpc(server_config(&dir, http_address, false), &dir, grpc_address);
    let pki = pki(SystemClock.now());
    let ca_pem = String::from_utf8(pki.ca_cert_pem.clone()).unwrap();
    let fingerprint = pki.ca.fingerprint();
    let database = sqlite::open(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let (app, port) =
        app_and_port(&config, &database, pki, grpc, Arc::new(AnsweringMicrosoft)).await;
    let metrics = app.metrics.clone();
    let bot = online_bot(&config, &database).await;
    let (sender, signals) = ChannelSignals::new();
    let server = tokio::spawn({
        let database = database.clone();
        let timeouts = ShutdownTimeouts::of(&config.http);
        async move { serve::serve(http, Some(port), None, app, &database, signals, timeouts).await }
    });
    let token = host_token(&database, fingerprint).await;
    let (agent, mut answers) = connected_agent(grpc_address, &ca_pem, token).await;
    let reconcile = ServerMessage::try_from(
        tokio::time::timeout(PATIENCE, answers.message())
            .await
            .unwrap()
            .unwrap()
            .unwrap(),
    );
    assert!(
        matches!(&reconcile, Ok(ServerMessage::Reconcile(bots)) if bots.len() == 1),
        "the bot should be assigned first: {reconcile:?}"
    );

    agent.send(session_request(bot)).await.unwrap();
    let answer = tokio::time::timeout(PATIENCE, async {
        loop {
            let message = answers.message().await.unwrap().unwrap();
            match ServerMessage::try_from(message) {
                Ok(ServerMessage::SessionGrant(_)) => return "granted",
                Ok(ServerMessage::SessionDenied(_)) => return "denied",
                _ => {}
            }
        }
    })
    .await
    .expect("the answer should come");
    let render = scrape(&metrics).await;

    assert_eq!(answer, "granted");
    assert!(
        render.contains("afkfleet_session_grants_total{kind=\"online\",fresh=\"false\"} 1"),
        "{render}"
    );
    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit, Exit::Stopped);
}

/// serve's ingest over a real port and database (P10.8; ADR-0019, S70): a
/// chat message the server admitted before the signal is in the database
/// once serve has returned, whether a tick or the final flush wrote it.
#[tokio::test]
async fn chat_admitted_before_the_signal_is_stored_before_the_database_closes() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_chat");
    let (http, http_address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let config = with_grpc(server_config(&dir, http_address, false), &dir, grpc_address);
    let pki = pki(SystemClock.now());
    let ca_pem = String::from_utf8(pki.ca_cert_pem.clone()).unwrap();
    let fingerprint = pki.ca.fingerprint();
    let (logs, _guard) = capture();
    let database = sqlite::open(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let microsoft = Arc::new(HangingRefresh::default());
    let (app, port) = app_and_port(&config, &database, pki, grpc, microsoft).await;
    let metrics = app.metrics.clone();
    let bot = online_bot(&config, &database).await;
    let http_config = config.http.clone();
    let (sender, signals) = ChannelSignals::new();
    let server = tokio::spawn({
        let database = database.clone();
        async move {
            serve::serve(
                http,
                Some(port),
                None,
                app,
                &database,
                signals,
                ShutdownTimeouts::of(&http_config),
            )
            .await
        }
    });
    let token = host_token(&database, fingerprint).await;
    let (agent, mut answers) = connected_agent(grpc_address, &ca_pem, token).await;
    let reconcile = ServerMessage::try_from(
        tokio::time::timeout(PATIENCE, answers.message())
            .await
            .unwrap()
            .unwrap()
            .unwrap(),
    );
    assert!(
        matches!(&reconcile, Ok(ServerMessage::Reconcile(bots)) if bots.len() == 1),
        "{reconcile:?}"
    );
    let chat = IncomingChat::player(PlayerChatKind::Whisper, "Steve", None, "hello");
    agent
        .send(
            wire::AgentMessage::try_from(fleet_proto::control::AgentMessage::Event(BotEvent {
                bot_id: bot,
                at: SystemClock.now(),
                kind: BotEventKind::ChatReceived(chat.clone()),
            }))
            .unwrap(),
        )
        .await
        .unwrap();
    // A session request for a bot it doesn't hold: its denial means the
    // chat before it was admitted.
    let unheld = BotId::new_v7(SystemClock.now(), [9; 10]).unwrap();
    agent.send(session_request(unheld)).await.unwrap();
    let denied = ServerMessage::try_from(
        tokio::time::timeout(PATIENCE, answers.message())
            .await
            .unwrap()
            .unwrap()
            .unwrap(),
    );
    assert!(
        matches!(denied, Ok(ServerMessage::SessionDenied(_))),
        "{denied:?}"
    );

    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .expect("the server should stop within its deadline")
        .unwrap();
    let stored = stored_chat(&config, bot).await;

    assert_eq!(exit, Exit::Stopped, "{}", logs.text());
    assert_eq!(stored, [ChatEntry::Received(chat)]);
    // serve's wiring of the ingest's counts (P12.4; PR #96's review): the
    // stored row counts in the app's own metrics, which outlive the stop.
    let render = scrape(&metrics).await;
    assert!(
        render.contains("afkfleet_ingest_rows_total{outcome=\"stored\"} 1"),
        "{render}"
    );
}

/// serve wires the chat wait from `[http] request_timeout_secs` (ADR-0020,
/// PR #60's review): under a 3 s request timeout, a line its agent never
/// answers is pending after the 1 s that leaves, well before the answer's
/// 6 s, which would run into the timeout's 408.
#[tokio::test]
async fn a_chat_lines_wait_follows_the_configured_request_timeout() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_chat_wait");
    let (http, http_address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let mut config = with_grpc(server_config(&dir, http_address, false), &dir, grpc_address);
    config.http.request_timeout = Duration::from_secs(3);
    let pki = pki(SystemClock.now());
    let ca_pem = String::from_utf8(pki.ca_cert_pem.clone()).unwrap();
    let fingerprint = pki.ca.fingerprint();
    let database = sqlite::open(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let microsoft = Arc::new(HangingRefresh::default());
    let (app, port) = app_and_port(&config, &database, pki, grpc, microsoft).await;
    let router = app
        .router
        .clone()
        .layer(MockConnectInfo(std::net::SocketAddr::from((
            [192, 0, 2, 10],
            4711,
        ))));
    let bot = online_bot(&config, &database).await;
    let access = owners_session(&database).await;
    let http_config = config.http.clone();
    let (sender, signals) = ChannelSignals::new();
    let server = tokio::spawn({
        let database = database.clone();
        async move {
            serve::serve(
                http,
                Some(port),
                None,
                app,
                &database,
                signals,
                ShutdownTimeouts::of(&http_config),
            )
            .await
        }
    });
    let token = host_token(&database, fingerprint).await;
    let (agent, mut answers) = connected_agent(grpc_address, &ca_pem, token).await;
    let reconcile = received(&mut answers).await;
    assert!(
        matches!(&reconcile, Ok(ServerMessage::Reconcile(bots)) if bots.len() == 1),
        "{reconcile:?}"
    );
    agent
        .send(
            wire::AgentMessage::try_from(fleet_proto::control::AgentMessage::Status(BotSnapshot {
                bot_id: bot,
                state: BotState::Online {
                    since: SystemClock.now(),
                    attempt: core::num::NonZeroU32::MIN,
                    unread_kicks: UnreadKicks::NONE,
                    restarts: Restarts::NONE,
                    hangs: Hangs::NONE,
                },
                since: SystemClock.now(),
                last_disconnect: None,
            }))
            .unwrap(),
        )
        .await
        .unwrap();
    // A session request for a bot it doesn't hold: its denial means the
    // report before it was taken.
    let unheld = BotId::new_v7(SystemClock.now(), [9; 10]).unwrap();
    agent.send(session_request(unheld)).await.unwrap();
    let denied = received(&mut answers).await;
    assert!(
        matches!(denied, Ok(ServerMessage::SessionDenied(_))),
        "{denied:?}"
    );
    let request = chat_request(bot, &access);
    let begun = tokio::time::Instant::now();

    let response = router.oneshot(request).await.unwrap();
    let elapsed = begun.elapsed();
    let status = response.status();
    let body: serde_json::Value =
        serde_json::from_slice(&to_bytes(response.into_body(), usize::MAX).await.unwrap())
            .unwrap_or_default();
    let line = received(&mut answers).await;
    sender.send(Signal::Terminate).await.unwrap();
    let exit = tokio::time::timeout(PATIENCE, server)
        .await
        .expect("the server should stop within its deadline")
        .unwrap();

    assert_eq!(status.as_u16(), 202, "{body}");
    assert_eq!(body["outcome"], "pending");
    // After the 1 s budget (the timeout less the margin), before the 408.
    assert!(
        (Duration::from_secs(1)..Duration::from_secs(3)).contains(&elapsed),
        "{elapsed:?}"
    );
    assert!(
        matches!(&line, Ok(ServerMessage::SendChat(sent)) if sent.message.as_str() == "hello"),
        "{line:?}"
    );
    assert_eq!(exit, Exit::Stopped);
}

/// `hello` to `bot`'s chat, as the holder of `access`.
fn chat_request(bot: BotId, access: &secrecy::SecretString) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1/bots/{bot}/chat"))
        .header(
            "authorization",
            format!("Bearer {}", access.expose_secret()),
        )
        .header("content-type", "application/json")
        .body(Body::from(r#"{"message":"hello"}"#))
        .unwrap()
}

/// The next message the server sent the agent, read back.
async fn received(
    answers: &mut tonic::Streaming<wire::ServerMessage>,
) -> Result<ServerMessage, fleet_proto::ConvertError> {
    ServerMessage::try_from(
        tokio::time::timeout(PATIENCE, answers.message())
            .await
            .unwrap()
            .unwrap()
            .unwrap(),
    )
}

/// A live session of [`online_bot`]'s owner, `user1`: its access token.
async fn owners_session(database: &sqlite::Database) -> secrecy::SecretString {
    let owner = database
        .users()
        .find_by_username(&Username::try_from("user1").unwrap())
        .await
        .unwrap()
        .unwrap();
    let random = Arc::new(OsRandom);
    let prepared = TokenService::new(
        Arc::new(SystemClock),
        random.clone(),
        Arc::new(database.clone()),
        Arc::new(Sha256Tokens::new(random)),
        SessionPolicy::default(),
    )
    .prepare(owner.id)
    .unwrap();
    let mut tx = database.write().await.unwrap();
    tx.sessions().insert(&prepared.new_session).await.unwrap();
    tx.commit(NewAuditEntry::new(
        SystemClock.now(),
        AuditAction::try_from("test.serve_setup").unwrap(),
        AuditOutcome::Success,
    ))
    .await
    .unwrap();
    prepared.tokens.access_token
}

/// serve's app over `config` and `database`, with `microsoft` for its
/// Microsoft and `pki`'s CA, and its gRPC port on `grpc`, as `run` builds
/// them.
async fn app_and_port(
    config: &ServerConfig,
    database: &sqlite::Database,
    pki: LoadedPki,
    grpc: TcpListener,
    microsoft: Arc<dyn MicrosoftAuthProvider>,
) -> (serve::App, GrpcPort) {
    let tls = grpc_listener::tls(&pki);
    let keys = vault_keys(config);
    let lockout_key = keys.derive_key(DerivedKey::LoginAttempts).unwrap();
    let passwords = Argon2Passwords::new(config.auth.argon2, Arc::new(OsRandom))
        .await
        .unwrap();
    let ports = ServerPorts {
        clock: Arc::new(SystemClock),
        limiter_clock: Arc::new(MonotonicClock::start()),
        random: Arc::new(OsRandom),
        microsoft,
        // Never called: these tests link no Bedrock account.
        bedrock: Arc::new(
            ReqwestBedrockAuth::new(BedrockClient::Android, Arc::new(SystemClock)).unwrap(),
        ),
        bedrock_keys: Arc::new(BedrockKeySource::new(Arc::new(OsRandom))),
        pace: Arc::new(TokioPace),
        reconcile: ReconcileTimings::default(),
        metrics: Metrics::prometheus(),
    };
    let mut app = serve::app_with(
        config,
        database,
        keys,
        lockout_key,
        Arc::new(passwords),
        ports,
        Some(pki.ca),
    );
    let routes = app.grpc.take().unwrap();
    let port = GrpcPort {
        listener: grpc,
        router: grpc_listener::router(
            tls,
            routes.enrollment,
            routes.control,
            fleet_server::config::Heartbeats::default(),
        )
        .unwrap(),
        sessions: routes.sessions,
        sweep: routes.sweep,
        reconciler: routes.reconciler,
        session_tokens: routes.session_tokens,
        ingest: routes.ingest,
    };
    (app, port)
}

/// An enrollment token the server's host created in `database`, for the CA
/// of `fingerprint`.
async fn host_token(
    database: &sqlite::Database,
    fingerprint: fleet_core::pki::CertFingerprint,
) -> String {
    let random = Arc::new(OsRandom);
    EnrollmentTokenService::new(
        Arc::new(SystemClock),
        random.clone(),
        Arc::new(database.clone()),
        Arc::new(Sha256Tokens::new(random)),
        fingerprint,
    )
    .create()
    .await
    .unwrap()
    .bundle
    .token()
    .expose_secret()
    .to_owned()
}

/// The agent's first session request, for `bot`.
fn session_request(bot: BotId) -> wire::AgentMessage {
    wire::AgentMessage::try_from(fleet_proto::control::AgentMessage::SessionRequest(
        fleet_proto::control::SessionRequest {
            id: fleet_proto::control::SessionRequestId::new(core::num::NonZeroU64::MIN),
            bot_id: bot,
            fresh: false,
        },
    ))
    .unwrap()
}

/// A user, their active Microsoft account with a sealed refresh token, and
/// its bot, set to run on `play.example.com`, in `database`.
async fn online_bot(config: &ServerConfig, database: &sqlite::Database) -> BotId {
    let now = SystemClock.now();
    let user = UserId::new_v7(now, [1; 10]).unwrap();
    let account = AccountId::new_v7(now, [1; 10]).unwrap();
    let bot = BotId::new_v7(now, [1; 10]).unwrap();
    let envelope = XChaChaVault::new(vault_keys(config), Arc::new(OsRandom))
        .seal(
            VaultPurpose::MsRefreshToken,
            account.into(),
            b"refresh-token-of-the-serve-test",
        )
        .unwrap();
    let mut tx = database.write().await.unwrap();
    tx.users()
        .insert(&NewUser {
            id: user,
            username: Username::try_from("user1").unwrap(),
            password_hash: PasswordHash::new(secrecy::SecretString::from(
                "$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$aGFzaGhhc2g",
            ))
            .unwrap(),
            role: Role::Owner,
            created_at: now,
        })
        .await
        .unwrap();
    tx.accounts()
        .insert(&McAccount {
            id: account,
            owner: user,
            name: ONLINE_NAME.parse::<McUsername>().unwrap().into(),
            created_at: now,
            credential: AccountCredential::Microsoft {
                uuid: ONLINE_UUID.parse().unwrap(),
                refresh_envelope: envelope,
                status: AccountStatus::Active,
            },
        })
        .await
        .unwrap();
    tx.bots()
        .insert(&NewBot {
            id: bot,
            account,
            mode: ModePreset::Afk.id(),
        })
        .await
        .unwrap();
    assert!(
        tx.bots()
            .set_server(bot, &ServerAddress::try_from("play.example.com").unwrap())
            .await
            .unwrap()
    );
    assert!(
        tx.bots()
            .set_desired(bot, DesiredRunState::Running)
            .await
            .unwrap()
    );
    tx.commit(NewAuditEntry::new(
        now,
        AuditAction::try_from("test.serve_setup").unwrap(),
        AuditOutcome::Success,
    ))
    .await
    .unwrap();
    bot
}

/// Enrolls agent-1 with `token` over the port at `grpc`, whose CA is
/// `ca_pem`: the port's endpoint, and TLS with the agent's new identity.
async fn enrolled(
    grpc: std::net::SocketAddr,
    ca_pem: &str,
    token: String,
) -> (Endpoint, ClientTlsConfig) {
    let endpoint = Endpoint::from_shared(format!("https://127.0.0.1:{}", grpc.port()))
        .unwrap()
        .connect_timeout(PATIENCE);
    let tls = anonymous_tls(ca_pem);
    let channel = endpoint.clone().tls_config(tls.clone()).unwrap();
    let enrolled = AgentEnrollmentClient::new(channel.connect().await.unwrap())
        .enroll(EnrollRequest {
            token,
            name: "agent-1".to_owned(),
            csr_der: csr(),
        })
        .await
        .unwrap()
        .into_inner();
    let identity = Identity::from_pem(&enrolled.certificate_pem, agent_key().serialize_pem());
    (endpoint, tls.identity(identity))
}

/// TLS that trusts `ca_pem` for `localhost`, with no client certificate.
fn anonymous_tls(ca_pem: &str) -> ClientTlsConfig {
    ClientTlsConfig::new()
        .ca_certificate(Certificate::from_pem(ca_pem))
        .domain_name("localhost")
}

/// Enrolls agent-1 with `token` and connects it, as [`welcomed_agent`]
/// does, but stops after `Welcome`: its full reconcile is the test's.
async fn connected_agent(
    grpc: std::net::SocketAddr,
    ca_pem: &str,
    token: String,
) -> (
    tokio::sync::mpsc::Sender<wire::AgentMessage>,
    tonic::Streaming<wire::ServerMessage>,
) {
    let (endpoint, tls) = enrolled(grpc, ca_pem, token).await;
    let channel = endpoint.tls_config(tls).unwrap();
    let mut control = AgentControlClient::new(channel.connect().await.unwrap());
    let (agent, outbox) = tokio::sync::mpsc::channel(4);
    let mut answers = control
        .connect(ReceiverStream::new(outbox))
        .await
        .unwrap()
        .into_inner();
    let hello = wire::Hello {
        name: "agent-1".to_owned(),
        agent_version: "0.1.0".to_owned(),
        protocol_version: PROTOCOL_VERSION,
        capacity: 10,
        running: Vec::new(),
        script_api: 1,
        facts: 0,
        translator: false,
        views: 0,
        views_at_once: 0,
    };
    agent
        .send(wire::AgentMessage {
            msg: Some(wire::agent_message::Msg::Hello(hello)),
        })
        .await
        .unwrap();
    let welcome = tokio::time::timeout(PATIENCE, answers.message())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(matches!(
        ServerMessage::try_from(welcome),
        Ok(ServerMessage::Welcome(_))
    ));
    (agent, answers)
}

/// The refusal a `Connect` over `channel` gets before its stream opens.
async fn refused_connect(channel: Endpoint) -> tonic::Status {
    let mut control = AgentControlClient::new(channel.connect().await.unwrap());
    let (_agent, outbox) = tokio::sync::mpsc::channel::<wire::AgentMessage>(1);
    tokio::time::timeout(PATIENCE, control.connect(ReceiverStream::new(outbox)))
        .await
        .expect("the refusal should come")
        .expect_err("the call should be refused")
}

/// Disables every agent in `config`'s database as `afkfleet-server agent
/// disable --id …` does beside the running server: through the agents'
/// service, which revokes every certificate.
async fn disable_every_agent(config: &ServerConfig) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let listed = cli_agent::list(config, Arc::new(SystemClock), &mut out, &mut err).await;
    assert_eq!(
        listed,
        cli_agent::Exit::Done,
        "{}",
        String::from_utf8_lossy(&err)
    );
    let ids = String::from_utf8(out)
        .unwrap()
        .lines()
        .skip(1)
        .map(|row| row.split('\t').next().unwrap().parse::<AgentId>().unwrap())
        .collect::<Vec<_>>();
    assert_ne!(ids.len(), 0, "an agent should be enrolled");
    for id in ids {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let disabled =
            cli_agent::disable(config, Arc::new(SystemClock), id, &mut out, &mut err).await;
        assert_eq!(
            disabled,
            cli_agent::Exit::Done,
            "{}",
            String::from_utf8_lossy(&err)
        );
    }
}

/// `bot`'s stored chat, newest first, read from `config`'s database opened
/// again after the server closed it.
async fn stored_chat(config: &ServerConfig, bot: BotId) -> Vec<ChatEntry> {
    let reopened = sqlite::open(&config.database, DatabaseOptions::default())
        .await
        .unwrap();
    let stored = reopened
        .chat()
        .page(
            bot,
            Page {
                before: None,
                limit: PageLimit::new(10).unwrap(),
            },
        )
        .await
        .unwrap();
    reopened.close().await;
    stored.into_iter().map(|line| line.record.entry).collect()
}

/// The metrics port's `router` scraped once: its `GET /metrics` body.
async fn scrape(router: &axum::Router) -> String {
    let scraped = router
        .clone()
        .layer(MockConnectInfo(std::net::SocketAddr::from((
            [127, 0, 0, 1],
            9,
        ))))
        .oneshot(
            Request::builder()
                .uri("/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = to_bytes(scraped.into_body(), usize::MAX).await.unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}

/// Starts `config`'s server with `plane`, stops it at once, and returns its
/// log.
async fn start_and_stop(
    config: &ServerConfig,
    plane: Option<ControlPlane>,
) -> fleet_testkit::log_buffer::LogBuffer {
    let (listener, _) = listener().await;
    let (logs, _guard) = capture();
    let (sender, signals) = ChannelSignals::new();
    sender.send(Signal::Terminate).await.unwrap();

    let exit = tokio::time::timeout(
        PATIENCE,
        serve::run(config, listener, plane, None, signals, vault_keys(config)),
    )
    .await
    .unwrap();

    assert_eq!(exit, Exit::Stopped, "{}", logs.text());
    logs
}

#[tokio::test]
async fn a_start_without_grpc_says_the_control_plane_is_off() {
    let dir = test_dir("control_plane_off");
    let (_, address) = listener().await;

    let logs = start_and_stop(&server_config(&dir, address, false), None).await;

    let off = logs.lines_with(OFF).unwrap();
    assert_eq!(off.len(), 1, "{}", logs.text());
    assert_eq!(off[0]["level"], "INFO");
    assert_eq!(
        logs.lines_with("the control plane is listening")
            .unwrap()
            .len(),
        0
    );
}

#[tokio::test]
async fn a_start_with_grpc_says_where_the_control_plane_listens() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_on");
    let (_, address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let config = with_grpc(server_config(&dir, address, false), &dir, grpc_address);
    let plane = ControlPlane {
        listener: grpc,
        pki: pki(SystemClock.now()),
    };

    let logs = start_and_stop(&config, Some(plane)).await;

    let on = logs.lines_with("the control plane is listening").unwrap();
    assert_eq!(on.len(), 1, "{}", logs.text());
    assert_eq!(on[0]["address"], grpc_address.to_string());
    assert_eq!(logs.lines_with(OFF).unwrap().len(), 0);
    assert_eq!(logs.lines_with(EXPIRED).unwrap().len(), 0);
    assert_eq!(logs.lines_with(EXPIRING).unwrap().len(), 0);
}

#[tokio::test]
async fn an_expired_server_certificate_is_an_error_and_the_server_still_starts() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_expired");
    let (_, address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let config = with_grpc(server_config(&dir, address, false), &dir, grpc_address);
    let pki = pki(SystemClock.now() - TimeDelta::days(400));
    let not_after = pki.server_not_after;
    let plane = ControlPlane {
        listener: grpc,
        pki,
    };

    let logs = start_and_stop(&config, Some(plane)).await;

    let expired = logs.lines_with(EXPIRED).unwrap();
    assert_eq!(expired.len(), 1, "{}", logs.text());
    assert_eq!(expired[0]["level"], "ERROR");
    assert_eq!(
        expired[0]["not_after"],
        not_after.to_string(),
        "{}",
        logs.text()
    );
    assert_eq!(logs.lines_with("the server is listening").unwrap().len(), 1);
}

#[tokio::test]
async fn a_server_certificate_in_its_last_thirty_days_is_a_warning_at_the_start() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = test_dir("control_plane_expiring");
    let (_, address) = listener().await;
    let grpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let grpc_address = grpc.local_addr().unwrap();
    let config = with_grpc(server_config(&dir, address, false), &dir, grpc_address);
    // Issued 340 days ago for a year: 25 days are left.
    let pki = pki(SystemClock.now() - TimeDelta::days(340));
    let not_after = pki.server_not_after;
    let plane = ControlPlane {
        listener: grpc,
        pki,
    };

    let logs = start_and_stop(&config, Some(plane)).await;

    let soon = logs.lines_with(EXPIRING).unwrap();
    assert_eq!(soon.len(), 1, "{}", logs.text());
    assert_eq!(soon[0]["level"], "WARN");
    assert_eq!(soon[0]["not_after"], not_after.to_string());
    assert_eq!(soon[0]["days_left"], 24, "{}", logs.text());
    assert_eq!(logs.lines_with(EXPIRED).unwrap().len(), 0);
    assert_eq!(logs.lines_with("the server is listening").unwrap().len(), 1);
}

/// The PKI is read before anything else starts, like the vault's keys: a
/// missing file stops `serve` with exit 1 and an error naming the file and
/// `pki init` (ADR-0019, S12).
#[test]
fn serve_with_a_missing_pki_logs_the_file_and_exits_1() {
    let dir = test_dir("serve_missing_pki");
    let pki = dir.join("pki");
    let config = write_config(
        &dir,
        &format!(
            "{}[grpc]\nca_cert_file = {}\nca_key_file = {}\nserver_cert_file = {}\nserver_key_file = {}\n",
            config_body_without_database(&dir, closed_port()),
            toml_path(&pki.join("ca.crt")),
            toml_path(&pki.join("ca.key")),
            toml_path(&pki.join("server.crt")),
            toml_path(&pki.join("server.key")),
        ),
    );

    let finished = finish(&["serve", "--config", path_arg(&config)]);

    assert_eq!(finished.status.code(), Some(1), "{}", finished.stdout);
    let lines = json_lines(&finished.stdout);
    let failed = lines_with(&lines, "the server can't start");
    assert_eq!(failed.len(), 1, "{}", finished.stdout);
    let error = failed[0]["error"].as_str().unwrap();
    assert!(
        error.starts_with(
            "the control plane's PKI can't be used: a file of the PKI can't be used; \
             `afkfleet-server pki init` creates the PKI: the secret file "
        ),
        "{error}"
    );
    assert!(error.contains("ca.crt"), "{error}");
    assert_eq!(error.matches("the secret file").count(), 1, "{error}");
    assert!(!dir.join("afkfleet.db").exists(), "nothing was opened");
}

/// The host's way to a token (U3): the real binary prints the bundle alone
/// on stdout, the expiry and the CA's fingerprint on stderr, and its help
/// lists the exit codes.
#[test]
fn the_binary_prints_a_bundle_that_pins_the_ca() {
    let dir = test_dir("agent_create_enrollment_token");
    let pki = dir.join("pki");
    std::fs::create_dir(&pki).unwrap();
    let config = write_config(
        &dir,
        &format!(
            "{}[grpc]\nca_cert_file = {}\nca_key_file = {}\nserver_cert_file = {}\nserver_key_file = {}\n",
            config_body(&dir, closed_port()),
            toml_path(&pki.join("ca.crt")),
            toml_path(&pki.join("ca.key")),
            toml_path(&pki.join("server.crt")),
            toml_path(&pki.join("server.key")),
        ),
    );
    let init = finish(&[
        "pki",
        "init",
        "--config",
        path_arg(&config),
        "--dns",
        "localhost",
    ]);
    assert_eq!(init.status.code(), Some(0), "{}", init.stderr);
    let migrated = finish(&["migrate", "--config", path_arg(&config)]);
    assert_eq!(migrated.status.code(), Some(0), "{}", migrated.stdout);
    let fingerprint = fleet_server::infra::pki::ca_fingerprint(&pki.join("ca.crt")).unwrap();

    let created = finish(&[
        "agent",
        "create-enrollment-token",
        "--config",
        path_arg(&config),
    ]);
    let help = finish(&["agent", "create-enrollment-token", "--help"]);

    assert_eq!(created.status.code(), Some(0), "{}", created.stderr);
    let lines: Vec<&str> = created.stdout.lines().collect();
    assert_eq!(lines.len(), 1, "{}", created.stdout);
    let bundle = fleet_core::enrollment::EnrollmentBundle::try_from(lines[0]).unwrap();
    assert_eq!(bundle.ca_fingerprint(), fingerprint);
    assert!(
        created
            .stderr
            .contains(&format!("CA fingerprint (SHA-256): {fingerprint}\n")),
        "{}",
        created.stderr
    );
    assert_eq!(help.status.code(), Some(0));
    assert!(
        help.stdout
            .contains(fleet_server::cli::agent::CREATE_ENROLLMENT_TOKEN_EXIT_CODES),
        "{}",
        help.stdout
    );
}

#[test]
fn the_binary_lists_agents_on_stdout_and_logs_on_stderr() {
    let dir = test_dir("agent_list");
    let config = write_config(&dir, &config_body(&dir, closed_port()));
    let migrated = finish(&["migrate", "--config", path_arg(&config)]);
    assert_eq!(migrated.status.code(), Some(0), "{}", migrated.stdout);

    let listed = finish(&["agent", "list", "--config", path_arg(&config)]);
    let unknown = finish(&[
        "agent",
        "disable",
        "--config",
        path_arg(&config),
        "--id",
        "019bcfe5-6800-7101-8101-010101010101",
    ]);

    assert_eq!(listed.status.code(), Some(0), "{}", listed.stderr);
    assert_eq!(
        listed.stdout,
        format!("{}\n", fleet_server::cli::agent::LIST_HEADER)
    );
    assert_eq!(unknown.status.code(), Some(1), "{}", unknown.stderr);
    assert_eq!(unknown.stdout, "");
    assert!(
        unknown
            .stderr
            .contains("afkfleet-server: no agent has the ID 019bcfe5-6800-7101-8101-010101010101"),
        "{}",
        unknown.stderr
    );
}

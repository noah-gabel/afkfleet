//! The health endpoints through the server's router (Plan.md P6.7,
//! ADR-0015): `GET /health/live` and `GET /health/ready` answer 200 with an
//! empty body, a failed readiness check answers like any store failure, and
//! no response reveals anything about the server.
//!
//! Each test gets a fresh database from `#[sqlx::test]` and opens it with
//! `Database::connect`, the production settings. Time isn't paused: sqlx's
//! worker threads would make paused timeouts fire early (CLAUDE.md).
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use core::time::Duration;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::Method;
use chrono::DateTime;
use fleet_core::auth::SessionPolicy;
use fleet_core::id::RequestId;
use fleet_server::app::auth::TokenService;
use fleet_server::app::challenges::Challenges;
use fleet_server::app::health::HealthService;
use fleet_server::app::login::LoginService;
use fleet_server::app::mfa::{MfaPorts, MfaService};
use fleet_server::config::{HttpConfig, LogConfig, LogFormat, RateLimitConfig};
use fleet_server::http::middleware::RequestIds;
use fleet_server::http::openapi::ApiDocs;
use fleet_server::http::rate_limit::{RateLimits, TrustedProxies};
use fleet_server::http::router::{AppState, Services, router};
use fleet_server::infra::crypto::attempt_keys::HmacAttemptKeys;
use fleet_server::infra::crypto::passwords::Argon2Passwords;
use fleet_server::infra::crypto::recovery_codes::Sha256RecoveryCodes;
use fleet_server::infra::crypto::tokens::Sha256Tokens;
use fleet_server::infra::crypto::totp::TotpRs;
use fleet_server::infra::crypto::vault::{VaultKeys, XChaChaVault};
use fleet_server::infra::qr::SvgQr;
use fleet_server::infra::sqlite::{Database, DatabaseOptions, READ_CONNECTIONS};
use fleet_startup::telemetry::{NoRules, layer_with};
use fleet_testkit::log_buffer::LogBuffer;
use fleet_testkit::system::{ManualClock, SeededRandom};
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tower::ServiceExt as _;
use tracing_subscriber::layer::SubscriberExt as _;

/// The acquire timeout of the test that waits for it (ADR-0015: it also
/// bounds opening the database, so it leaves room for a slow CI runner).
const SHORT_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(1);

/// The headers a test looks at, and a snapshot holds.
const SEEN_HEADERS: [&str; 10] = [
    "cache-control",
    "content-length",
    "content-security-policy",
    "content-type",
    "referrer-policy",
    "retry-after",
    "x-content-type-options",
    "x-frame-options",
    "x-request-id",
    "allow",
];

/// The session tokens over `db`, at §7.2's lifetimes. No test here
/// authenticates, but the state carries them.
fn tokens(db: &Database) -> TokenService {
    let random = SeededRandom::new(13);
    TokenService::new(
        Arc::new(ManualClock::new(
            DateTime::from_timestamp_millis(1_700_000_000_000).unwrap(),
        )),
        Arc::new(random.clone()),
        Arc::new(db.clone()),
        Arc::new(Sha256Tokens::new(Arc::new(random))),
        SessionPolicy::default(),
    )
}

/// The 2FA service over `db`, its vault on an in-memory key. No test here
/// enrolls, but the state carries it.
fn mfa(db: &Database) -> MfaService {
    let clock = Arc::new(ManualClock::new(
        chrono::DateTime::from_timestamp_millis(1_700_000_000_000).unwrap(),
    ));
    let random = SeededRandom::new(17);
    let keys = VaultKeys::from_keys(
        std::collections::BTreeMap::from([(1, secrecy::SecretBox::new(Box::new([0x42; 32])))]),
        1,
    )
    .unwrap();
    MfaService::new(
        clock.clone(),
        Arc::new(random.clone()),
        Arc::new(db.clone()),
        Arc::new(XChaChaVault::new(keys, Arc::new(random.clone()))),
        MfaPorts {
            totp: Arc::new(TotpRs::new()),
            recovery: Arc::new(Sha256RecoveryCodes::new()),
            qr: Arc::new(SvgQr::new()),
        },
        Challenges::new(clock, Arc::new(Sha256Tokens::new(Arc::new(random)))),
    )
}

/// The login over `db`, with `tokens` and `mfa`. No test here logs in, but
/// the state carries it.
async fn login(db: &Database, tokens: &TokenService, mfa: &MfaService) -> LoginService {
    let clock = Arc::new(ManualClock::new(
        chrono::DateTime::from_timestamp_millis(1_700_000_000_000).unwrap(),
    ));
    let passwords = Argon2Passwords::new(
        fleet_server::config::Argon2Params::default(),
        Arc::new(SeededRandom::new(19)),
    )
    .await
    .unwrap();
    let lockout = fleet_server::app::lockout::LockoutService::new(
        clock.clone(),
        Arc::new(db.clone()),
        Arc::new(HmacAttemptKeys::new(secrecy::SecretBox::new(Box::new(
            [7; 32],
        )))),
        fleet_core::auth::LockoutPolicy::default(),
    );
    LoginService::new(
        clock,
        Arc::new(SeededRandom::new(23)),
        Arc::new(db.clone()),
        Arc::new(passwords),
        lockout,
        tokens.clone(),
        mfa.clone(),
    )
}

/// The users' and invites' services over `db`. No test here uses them, but
/// the state carries them.
async fn accounts(
    db: &Database,
) -> (
    fleet_server::app::users::UserService,
    fleet_server::app::invites::InviteService,
) {
    let clock = Arc::new(ManualClock::new(
        chrono::DateTime::from_timestamp_millis(1_700_000_000_000).unwrap(),
    ));
    let random = Arc::new(SeededRandom::new(23));
    let passwords = Argon2Passwords::new(
        fleet_server::config::Argon2Params::default(),
        random.clone(),
    )
    .await
    .unwrap();
    let users = fleet_server::app::users::UserService::new(
        clock.clone(),
        random.clone(),
        Arc::new(db.clone()),
        Arc::new(passwords),
    );
    let invites = fleet_server::app::invites::InviteService::new(
        clock,
        random.clone(),
        Arc::new(db.clone()),
        Arc::new(fleet_server::infra::crypto::tokens::Sha256Tokens::new(
            random,
        )),
        fleet_core::auth::InviteTtl::default(),
    );
    (users, invites)
}

/// The server's router over `db`.
async fn app(db: &Database) -> Router {
    let ids = RequestIds::new(
        Arc::new(ManualClock::new(
            DateTime::from_timestamp_millis(1_700_000_000_000).unwrap(),
        )),
        Arc::new(SeededRandom::new(11)),
    );
    let http = HttpConfig {
        bind: HttpConfig::DEFAULT_BIND,
        request_timeout: Duration::from_secs(15),
        max_body_bytes: 65_536,
        trusted_proxies: TrustedProxies::default(),
    };
    let limits = RateLimits::new(
        &RateLimitConfig::default(),
        Arc::new(ManualClock::new(
            DateTime::from_timestamp_millis(1_700_000_000_000).unwrap(),
        )),
    );
    let tokens = tokens(db);
    let mfa = mfa(db);
    let login = login(db, &tokens, &mfa).await;
    let (users, invites) = accounts(db).await;
    let state = AppState::new(Services {
        health: HealthService::new(Arc::new(db.clone())),
        tokens,
        limits,
        mfa,
        login,
        users,
        invites,
        link_flows: idle_link_flows(db),
        accounts: idle_accounts(db),
        grants: idle_grants(db),
        agents: idle_agents(db),
        bots: idle_bots(db),
        modes: idle_modes(db),
        server_settings: idle_server_settings(db),
        events: idle_events(db),
        audit: fleet_server::app::audit::AuditService::new(
            std::sync::Arc::new(fleet_testkit::system::ManualClock::new(
                chrono::DateTime::UNIX_EPOCH,
            )),
            std::sync::Arc::new(db.clone()),
        ),
    });
    router(state, &http, ids, ApiDocs::Hidden)
        .layer(MockConnectInfo(SocketAddr::from(([192, 0, 2, 10], 4711))))
}

async fn open(options: SqliteConnectOptions, database: DatabaseOptions) -> Database {
    Database::connect(options, database).await.unwrap()
}

/// What a client sees of a response.
#[derive(Debug, Serialize)]
struct Seen {
    /// The status code.
    status: u16,
    /// The headers in `SEEN_HEADERS` that the response has.
    headers: BTreeMap<String, String>,
    /// The body, parsed as JSON (`null` when it's empty).
    body: Value,
    /// The body as text.
    #[serde(skip)]
    text: String,
}

/// Sends `method path` and reads the response, with the server's log layer
/// at `info` writing into a buffer. The tests run on tokio's current-thread
/// runtime, so the router runs on the thread that holds the subscriber.
async fn send(app: &Router, method: Method, path: &str) -> (Seen, LogBuffer) {
    let buffer = LogBuffer::default();
    let config = LogConfig {
        format: LogFormat::Json,
        filter: "info".parse().unwrap(),
    };
    let subscriber =
        tracing_subscriber::registry().with(layer_with(&config, &NoRules, false, buffer.clone()));
    let _guard = tracing::subscriber::set_default(subscriber);
    let request = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status().as_u16();
    let headers: BTreeMap<String, String> = SEEN_HEADERS
        .into_iter()
        .filter_map(|name| {
            let value = response.headers().get(name)?;
            Some((name.to_owned(), value.to_str().unwrap().to_owned()))
        })
        .collect();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    let body = if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap()
    };
    let seen = Seen {
        status,
        headers,
        body,
        text,
    };
    (seen, buffer)
}

/// `seen` with its request ID, checked first, replaced by a placeholder for a
/// snapshot: the ID comes from `SeededRandom`, whose bytes are never
/// hard-coded.
fn redacted(mut seen: Seen) -> Seen {
    let id = seen.headers["x-request-id"].clone();
    id.parse::<RequestId>().unwrap();
    seen.headers
        .insert("x-request-id".to_owned(), "[request_id]".to_owned());
    if !seen.body.is_null() {
        assert_eq!(seen.body["error"]["request_id"], id);
        seen.body["error"]["request_id"] = json!("[request_id]");
    }
    seen
}

/// GET `path` answers 200 with an empty body, no content type and no line
/// at `info`; snapshot `name`.
async fn assert_answers_200_with_an_empty_body(
    options: SqliteConnectOptions,
    path: &str,
    name: &str,
) {
    let db = open(options, DatabaseOptions::default()).await;

    let (seen, logs) = send(&app(&db).await, Method::GET, path).await;

    assert_eq!(seen.status, 200);
    assert_eq!(seen.text, "");
    assert_eq!(seen.headers.get("content-type"), None);
    assert_eq!(logs.text(), "", "a health check logs at debug only");
    insta::with_settings!({ sort_maps => true }, {
        insta::assert_json_snapshot!(format!("health_{name}"), redacted(seen));
    });
    db.close().await;
}

/// HEAD `path` answers 200 without a body.
async fn assert_answers_head_without_a_body(options: SqliteConnectOptions, path: &str) {
    let db = open(options, DatabaseOptions::default()).await;

    let (seen, _logs) = send(&app(&db).await, Method::HEAD, path).await;

    assert_eq!(seen.status, 200);
    assert_eq!(seen.text, "");
    db.close().await;
}

/// POST `path` answers 405 with `Allow: GET,HEAD`.
async fn assert_takes_only_get_and_head(options: SqliteConnectOptions, path: &str) {
    let db = open(options, DatabaseOptions::default()).await;

    let (seen, _logs) = send(&app(&db).await, Method::POST, path).await;

    assert_eq!(seen.status, 405);
    assert_eq!(seen.body["error"]["code"], "method_not_allowed");
    assert_eq!(seen.headers["allow"], "GET,HEAD");
    db.close().await;
}

#[sqlx::test(migrations = false)]
async fn liveness_answers_200_with_an_empty_body(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    assert_answers_200_with_an_empty_body(options, "/health/live", "live").await;
}

#[sqlx::test(migrations = false)]
async fn readiness_answers_200_with_an_empty_body_while_the_database_answers(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    assert_answers_200_with_an_empty_body(options, "/health/ready", "ready").await;
}

#[sqlx::test(migrations = false)]
async fn liveness_answers_head_without_a_body(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    assert_answers_head_without_a_body(options, "/health/live").await;
}

#[sqlx::test(migrations = false)]
async fn readiness_answers_head_without_a_body(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    assert_answers_head_without_a_body(options, "/health/ready").await;
}

#[sqlx::test(migrations = false)]
async fn liveness_takes_only_get_and_head(_pool: SqlitePoolOptions, options: SqliteConnectOptions) {
    assert_takes_only_get_and_head(options, "/health/live").await;
}

#[sqlx::test(migrations = false)]
async fn readiness_takes_only_get_and_head(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    assert_takes_only_get_and_head(options, "/health/ready").await;
}

#[sqlx::test(migrations = false)]
async fn liveness_answers_even_when_the_database_is_closed(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let db = open(options, DatabaseOptions::default()).await;
    db.close().await;

    let (seen, _logs) = send(&app(&db).await, Method::GET, "/health/live").await;

    assert_eq!(seen.status, 200);
}

#[sqlx::test(migrations = false)]
async fn readiness_is_busy_while_no_read_connection_is_free(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let db = open(
        options,
        DatabaseOptions::default().with_acquire_timeout(SHORT_ACQUIRE_TIMEOUT),
    )
    .await;
    let mut held = Vec::new();
    for _ in 0..READ_CONNECTIONS {
        held.push(db.read_pool().acquire().await.unwrap());
    }

    let (seen, logs) = send(&app(&db).await, Method::GET, "/health/ready").await;

    assert_eq!(seen.status, 503);
    assert_eq!(seen.body["error"]["code"], "busy");
    assert_eq!(seen.headers["retry-after"], "1");
    let lines = logs.json_lines().unwrap();
    let warnings: Vec<&Value> = lines
        .iter()
        .filter(|line| line["level"] == "WARN")
        .collect();
    assert_eq!(warnings.len(), 1, "{}", logs.text());
    assert_eq!(warnings[0]["request_id"], seen.headers["x-request-id"]);
    insta::with_settings!({ sort_maps => true }, {
        insta::assert_json_snapshot!("health_ready_busy", redacted(seen));
    });
    drop(held);
    db.close().await;
}

#[sqlx::test(migrations = false)]
async fn readiness_fails_with_the_internal_error_when_the_database_fails(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let db = open(options, DatabaseOptions::default()).await;
    db.close().await;

    let (seen, logs) = send(&app(&db).await, Method::GET, "/health/ready").await;

    assert_eq!(seen.status, 500);
    assert_eq!(seen.body["error"]["code"], "internal");
    for detail in ["database", "pool", "closed", "sqlx"] {
        assert!(!seen.text.contains(detail), "{detail} in {}", seen.text);
    }
    let lines = logs.json_lines().unwrap();
    let errors: Vec<&Value> = lines
        .iter()
        .filter(|line| line["level"] == "ERROR")
        .collect();
    assert_eq!(errors.len(), 1, "{}", logs.text());
    assert_eq!(errors[0]["request_id"], seen.headers["x-request-id"]);
    assert!(
        errors[0]["error"]
            .as_str()
            .is_some_and(|chain| chain.starts_with("the database failed: ")),
        "{}",
        logs.text()
    );
    insta::with_settings!({ sort_maps => true }, {
        insta::assert_json_snapshot!("health_ready_internal", redacted(seen));
    });
}

/// The link flows, which these tests never start (P9.4): a service over
/// `db` with Microsoft's real client, never called.
fn idle_link_flows(
    db: &fleet_server::infra::sqlite::Database,
) -> fleet_server::app::link_flows::LinkFlowService {
    use fleet_server::app::link_flows::{LinkFlowPorts, LinkFlowService, LinkFlowSettings};
    let clock: Arc<dyn fleet_core::system::Clock> =
        Arc::new(fleet_testkit::system::ManualClock::new(
            chrono::DateTime::from_timestamp_millis(1_800_000_000_000).unwrap(),
        ));
    let random: Arc<dyn fleet_core::system::SecureRandom> =
        Arc::new(fleet_testkit::system::SeededRandom::new(3));
    let keys = fleet_server::infra::crypto::vault::VaultKeys::from_keys(
        std::collections::BTreeMap::from([(1, secrecy::SecretBox::new(Box::new([1_u8; 32])))]),
        1,
    )
    .unwrap();
    LinkFlowService::new(
        LinkFlowPorts {
            live_hints: std::sync::Arc::new(fleet_server::ports::live_hints::NoLiveHints),
            bedrock: None,
            microsoft: Arc::new(
                fleet_server::infra::msauth::ReqwestMicrosoftAuth::new(Arc::clone(&clock)).unwrap(),
            ),
            vault: Arc::new(fleet_server::infra::crypto::vault::XChaChaVault::new(
                keys,
                Arc::clone(&random),
            )),
            store: Arc::new(db.clone()),
            pace: Arc::new(fleet_server::infra::system::TokioPace),
            clock,
            random,
        },
        LinkFlowSettings {
            total: core::num::NonZeroU32::MIN,
            per_user_per_day: core::num::NonZeroU32::MIN,
            max_per_member: core::num::NonZeroU32::MIN,
        },
    )
}

/// The grants, which these tests never write.
fn idle_grants(
    db: &fleet_server::infra::sqlite::Database,
) -> fleet_server::app::grants::GrantService {
    fleet_server::app::grants::GrantService::new(
        Arc::new(fleet_testkit::system::ManualClock::new(
            chrono::DateTime::from_timestamp_millis(1_800_000_000_000).unwrap(),
        )),
        Arc::new(db.clone()),
    )
}

/// The account service, which these tests never call (P9.7).
fn idle_accounts(
    db: &fleet_server::infra::sqlite::Database,
) -> fleet_server::app::accounts::AccountService {
    fleet_server::app::accounts::AccountService::new(
        Arc::new(fleet_testkit::system::ManualClock::new(
            chrono::DateTime::from_timestamp_millis(1_800_000_000_000).unwrap(),
        )),
        Arc::new(fleet_testkit::system::SeededRandom::new(4)),
        Arc::new(db.clone()),
        fleet_server::app::accounts::AccountSettings {
            allow_offline: false,
            max_per_member: core::num::NonZeroU32::MIN,
        },
    )
}

/// The agents' service, which these tests never call (P10.10).
fn idle_agents(
    db: &fleet_server::infra::sqlite::Database,
) -> fleet_server::app::agents::AgentService {
    let clock = Arc::new(fleet_testkit::system::ManualClock::new(
        chrono::DateTime::from_timestamp_millis(1_800_000_000_000).unwrap(),
    ));
    fleet_server::app::agents::AgentService::new(
        clock.clone(),
        Arc::new(db.clone()),
        Arc::new(fleet_server::grpc::registry::AgentRegistry::new(clock)),
    )
}

/// The bots' service, which these tests never call (P11.2).
fn idle_bots(db: &fleet_server::infra::sqlite::Database) -> fleet_server::app::bots::BotService {
    let clock = Arc::new(fleet_testkit::system::ManualClock::new(
        chrono::DateTime::from_timestamp_millis(1_800_000_000_000).unwrap(),
    ));
    fleet_server::app::bots::BotService::new(
        clock.clone(),
        Arc::new(fleet_testkit::system::SeededRandom::new(1)),
        Arc::new(db.clone()),
        Arc::new(fleet_server::grpc::registry::AgentRegistry::new(clock)),
        fleet_server::app::events::EventBus::new(),
        fleet_core::placement::PlacePolicy::default(),
    )
}

/// The servers' settings' service, which these tests never write through
/// (P11.9).
fn idle_server_settings(
    db: &fleet_server::infra::sqlite::Database,
) -> fleet_server::app::server_settings::ServerSettingsService {
    fleet_server::app::server_settings::ServerSettingsService::new(
        Arc::new(fleet_testkit::system::ManualClock::new(
            chrono::DateTime::from_timestamp_millis(1_800_000_000_000).unwrap(),
        )),
        Arc::new(fleet_testkit::system::SeededRandom::new(1)),
        Arc::new(db.clone()),
    )
}

/// The modes' service, which these tests never write through (P11.4).
fn idle_modes(db: &fleet_server::infra::sqlite::Database) -> fleet_server::app::modes::ModeService {
    fleet_server::app::modes::ModeService::new(
        Arc::new(fleet_testkit::system::ManualClock::new(
            chrono::DateTime::from_timestamp_millis(1_800_000_000_000).unwrap(),
        )),
        Arc::new(fleet_testkit::system::SeededRandom::new(1)),
        Arc::new(db.clone()),
    )
}

/// The live events with no ticket held and no socket open (P11.5).
fn idle_events(db: &fleet_server::infra::sqlite::Database) -> fleet_server::http::ws::LiveEvents {
    let clock = Arc::new(fleet_testkit::system::ManualClock::new(
        chrono::DateTime::<chrono::Utc>::UNIX_EPOCH,
    ));
    let tokens = fleet_server::infra::crypto::tokens::Sha256Tokens::new(Arc::new(
        fleet_testkit::system::SeededRandom::new(77),
    ));
    let tokens = Arc::new(tokens);
    let registry = Arc::new(fleet_server::grpc::registry::AgentRegistry::new(
        clock.clone(),
    ));
    let bus = fleet_server::app::events::EventBus::new();
    fleet_server::http::ws::LiveEvents::new(
        fleet_server::app::event_tickets::EventTickets::new(clock.clone(), tokens.clone()),
        bus.clone(),
        fleet_server::http::ws::LiveSockets::new(tokio_util::sync::CancellationToken::new()),
        fleet_server::app::events::LiveRights::new(Arc::new(db.clone())),
        fleet_server::app::live_facts::LiveFactsService::new(clock.clone(), registry.clone()),
        fleet_server::app::live_view::LiveViewService::new(
            clock,
            tokens,
            registry,
            bus,
            fleet_server::config::LiveViewConfig::default(),
        ),
    )
}

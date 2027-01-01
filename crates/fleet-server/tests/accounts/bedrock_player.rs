//! What the maintainer's yes to the stored fingerprint of a Bedrock account's
//! player asks for (ADR-0072, L4), through serve's own app and with a sign-in
//! whose player is known here:
//!
//! - it's stored encrypted in the account's sealed record, and nowhere else;
//! - no answer, no live event and no log line has it;
//! - it's deleted with the account.
//!
//! The ID it's made from never gets past the sign-in's adapter: the port has
//! no place for it, and the adapter's own tests look for it in its logs and
//! errors. Every path of a link and of a login is searched for both in
//! [`link_flows`](super::link_flows)' and
//! [`session_tokens`](super::session_tokens)' tests.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::http::Method;
use fleet_core::authz::Role;
use fleet_core::id::{AccountId, LinkFlowId};
use fleet_core::placement::BedrockServers;
use fleet_server::app::link_flows::LinkFlowStatus;
use fleet_server::config::{AccountsConfig, BedrockConfig, RateLimitConfig, ServerConfig};
use fleet_server::http::rate_limit::RateLimits;
use fleet_server::http::router::api_routes;
use fleet_server::http::routes::Routes;
use fleet_server::infra::crypto::bedrock_record::VaultBedrockRecords;
use fleet_server::infra::crypto::vault::{VaultKeys, XChaChaVault};
use fleet_server::infra::pki::CertificateAuthority;
use fleet_server::ports::accounts::AccountCredential;
use fleet_server::ports::bedrock_auth::BedrockSession;
use fleet_server::ports::bedrock_record::BedrockRecords as _;
use fleet_server::ports::msauth::PollOutcome;
use fleet_testkit::log_capture;
use fleet_testkit::system::{ManualClock, SeededRandom};
use futures_util::StreamExt as _;
use secrecy::{ExposeSecret as _, SecretBox};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::AbortHandle;
use tokio::time::timeout;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::http::HeaderValue;

use crate::support::bedrock::{Token, bedrock_session, player, player_written};
use crate::support::http::{HttpSetup, Person, Seen, config, control_plane};
use crate::support::link::USER_CODE;
use crate::support::msauth::{Script, device_flow, tokens};
use crate::support::service::{DAY, T0, at, bounded, xuid};

const GAMERTAG: &str = "Afk Bot#1234";

/// The reason of an account without a player it may play as.
const REFUSED: &str = "no_bedrock_player";

/// How long an event may take.
const PATIENCE: Duration = Duration::from_secs(10);

/// A host that allows Bedrock accounts, its control plane on.
async fn host(options: SqliteConnectOptions) -> HttpSetup {
    let (ca, _) = CertificateAuthority::create(&SeededRandom::new(31), at(T0)).unwrap();
    let config = ServerConfig {
        bedrock: BedrockConfig {
            enabled: true,
            servers: BedrockServers::try_new(&["play.example.com"]).unwrap(),
        },
        ..config(
            &RateLimitConfig::default(),
            AccountsConfig::default(),
            Some(control_plane()),
        )
    };
    HttpSetup::on(options, config, Some(ca)).await
}

/// Scripts a session for `player(n)`, and the sign-in before it.
fn script_sign_in(setup: &HttpSetup, n: u8) {
    setup
        .bedrock
        .script_poll(Script::Answer(Ok(PollOutcome::Authorized(tokens(
            &format!("access-{n}"),
            &format!("refresh-{n}"),
            at(T0 + 3_600_000),
        )))));
    script_session(setup, n);
    setup.bedrock.script_start(Script::Answer(Ok(device_flow(
        "device-code",
        USER_CODE,
        at(T0 + 900_000),
    ))));
    setup.bedrock.script_token(Script::Answer(Ok(Token::of(
        xuid(1),
        GAMERTAG,
        at(T0 + DAY),
    ))));
}

fn script_session(setup: &HttpSetup, n: u8) {
    setup
        .bedrock
        .script_session(Script::Answer(Ok(BedrockSession {
            player: Some(player(n)),
            ..bedrock_session("session", at(T0 + DAY))
        })));
}

/// The account that the flow `started` linked, and its flow.
async fn linked(setup: &HttpSetup, started: &Seen) -> (AccountId, LinkFlowId) {
    assert_eq!(started.status, 201, "{}", started.text);
    let flow: LinkFlowId = started.body["flow_id"].as_str().unwrap().parse().unwrap();
    let account = bounded(async {
        loop {
            match setup.link_flows.status(flow).map(|view| view.status) {
                Some(LinkFlowStatus::Linked { account, .. }) => return account,
                Some(LinkFlowStatus::Waiting { .. } | LinkFlowStatus::Finishing) => {}
                ended => panic!("it didn't link: {ended:?}"),
            }
            tokio::task::yield_now().await;
        }
    })
    .await;
    (account, flow)
}

/// The Owner's Bedrock account whose player is `player(1)`.
async fn link(setup: &HttpSetup, owner: &Person) -> AccountId {
    script_sign_in(setup, 1);
    let started = setup.start_bedrock_link(owner).await;
    linked(setup, &started).await.0
}

/// A live events socket, and the frames it was sent.
struct Listener {
    socket: WebSocketStream<TcpStream>,
    frames: Vec<String>,
    server: AbortHandle,
}

impl Listener {
    /// Opens `by`'s socket, with the app served for it.
    async fn open(setup: &HttpSetup, by: &Person) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = setup.router.clone();
        let server = tokio::spawn(async move {
            axum::serve(listener, app.into_make_service())
                .await
                .unwrap();
        })
        .abort_handle();
        let ticket = setup.api(Method::POST, "/events/ticket", by, None).await;
        let ticket = ticket.body["ticket"].as_str().unwrap();
        let mut request = format!("ws://{address}/api/v1/events?ticket={ticket}")
            .into_client_request()
            .unwrap();
        request.headers_mut().insert(
            "authorization",
            HeaderValue::from_str(&format!("Bearer {}", by.access.expose_secret())).unwrap(),
        );
        let stream = TcpStream::connect(address).await.unwrap();
        let (socket, _) = timeout(PATIENCE, tokio_tungstenite::client_async(request, stream))
            .await
            .expect("the handshake in time")
            .unwrap();
        let mut listener = Self {
            socket,
            frames: Vec::new(),
            server,
        };
        listener.until("ready").await;
        listener
    }

    /// Reads frames until one says `text`.
    async fn until(&mut self, text: &str) {
        let reading = async {
            loop {
                match self.socket.next().await {
                    Some(Ok(Message::Text(frame))) => {
                        self.frames.push(frame.to_string());
                        if frame.contains(text) {
                            return;
                        }
                    }
                    Some(Ok(Message::Ping(_))) => {}
                    other => panic!("not an event: {other:?}"),
                }
            }
        };
        timeout(PATIENCE, reading)
            .await
            .unwrap_or_else(|_| panic!("no event says {text}"));
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// Every route that reads, asked by the Owner, about the `account`, its `bot`
/// and the `flow` that linked it.
async fn read_everything(setup: &HttpSetup, owner: &Person, about: [&str; 3]) -> Vec<Seen> {
    let [account, bot, flow] = about;
    let clock = Arc::new(ManualClock::new(at(T0)));
    let limits = RateLimits::new(&RateLimitConfig::default(), clock);
    let routes = api_routes(Routes::new(&limits));
    let mut answers = Vec::new();
    for entry in routes.entries() {
        if entry.method != Method::GET {
            continue;
        }
        let Some(path) = entry.path.strip_prefix("/api/v1") else {
            continue;
        };
        let id = match path.split('/').nth(1) {
            Some("bots") => bot,
            Some("users") => &owner.id.to_string(),
            _ => account,
        };
        let path = path.replace("{id}", id).replace("{flow_id}", flow);
        // A session of its own and a fresh allowance for each.
        setup.clock.advance(Duration::from_mins(1));
        let asking = setup.session_of(owner.id, Role::Owner).await;
        answers.push(setup.api(Method::GET, &path, &asking, None).await);
    }
    answers
}

/// An account is linked, linked again with another player, and then refused
/// at a login, because `PlayFab` has a third one for it. What the server says
/// of it all, to the Owner, who may see everything, and to its log, has none
/// of the three.
#[sqlx::test(migrations = false)]
async fn no_answer_no_live_event_and_no_log_has_an_accounts_player(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    log_capture::install().unwrap();
    let setup = host(options).await;
    let owner = setup.person(1, Role::Owner).await;
    let mut events = Listener::open(&setup, &owner).await;

    let account = link(&setup, &owner).await;
    let about = format!("/accounts/{account}");
    let bots = setup.api(Method::GET, "/bots", &owner, None).await;
    let bot = bots.body["items"][0]["id"].as_str().unwrap().to_owned();
    events.until(&bot).await;
    script_sign_in(&setup, 2);
    let relink = format!("{about}/relink");
    let again = setup.api(Method::POST, &relink, &owner, None).await;
    let (_, flow) = linked(&setup, &again).await;
    setup.bedrock.script_refresh(Script::Answer(Ok(tokens(
        "access-3",
        "refresh-3",
        at(T0 + DAY),
    ))));
    script_session(&setup, 3);
    let plane = setup.app.as_ref().unwrap().grpc.as_ref().unwrap();
    let refused = bounded(plane.session_tokens.bedrock_login(account, false))
        .await
        .unwrap_err();
    events.until(REFUSED).await;
    let ids = [account.to_string(), bot, flow.to_string()];
    let mut answers = read_everything(&setup, &owner, ids.each_ref().map(String::as_str)).await;
    let asking = setup.session_of(owner.id, Role::Owner).await;
    let deleted = setup.api(Method::DELETE, &about, &asking, None).await;

    // The account's page, its bot's, the two lists and the audit log.
    let about_it = |answer: &&Seen| answer.text.contains(REFUSED);
    assert_eq!(answers.iter().filter(about_it).count(), 5);
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    answers.extend([bots, again, deleted]);
    let mut said: Vec<String> = answers.into_iter().map(|answer| answer.text).collect();
    said.extend(events.frames.iter().cloned());
    said.push(format!("{refused} {refused:?}"));
    for part in [1, 2, 3].into_iter().flat_map(player_written) {
        for text in &said {
            assert!(!text.contains(&part), "{part} in {text}");
        }
        log_capture::check_absent(&part).unwrap();
    }
}

/// Whether `bytes` are in `file`, its `-wal` or its `-shm`.
fn holds(file: &Path, bytes: &[u8]) -> bool {
    let mut read = 0;
    let mut found = false;
    for suffix in ["", "-wal", "-shm"] {
        let mut path = file.to_owned().into_os_string();
        path.push(suffix);
        let Ok(stored) = std::fs::read(&path) else {
            continue;
        };
        read += 1;
        found |= stored.windows(bytes.len()).any(|window| window == bytes);
    }
    assert!(read > 0, "no file of the database to read");
    found
}

/// The files hold the sealed record and no part of the player beside it. Once
/// the account is deleted and the database closed, no part of the record is
/// left in them either.
#[sqlx::test(migrations = false)]
async fn the_player_is_stored_sealed_alone_and_deleted_with_the_account(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let file = options.get_filename().to_owned();
    let setup = host(options).await;
    let owner = setup.person(1, Role::Owner).await;
    let account = link(&setup, &owner).await;
    let stored = setup.stored(account).await.unwrap().credential;
    let AccountCredential::Bedrock {
        sign_in_envelope: record,
        ..
    } = stored
    else {
        panic!("not a Bedrock account: {stored:?}");
    };
    let in_plain = || {
        let mut parts = vec![player(1).as_bytes()[..6].to_vec()];
        parts.extend(player_written(1).map(String::into_bytes));
        parts.retain(|part| holds(&file, part));
        parts
    };
    let keys = [(1, SecretBox::new(Box::new([0x21; 32])))].into();
    let vault = XChaChaVault::new(
        VaultKeys::from_keys(keys, 1).unwrap(),
        Arc::new(SeededRandom::new(5)),
    );
    let sign_in = VaultBedrockRecords::new(Arc::new(vault))
        .open(account, &record)
        .unwrap();
    let before = (holds(&file, &record), in_plain());

    let deleted = setup
        .api(
            Method::DELETE,
            &format!("/accounts/{account}"),
            &owner,
            None,
        )
        .await;
    setup.db.close().await;

    assert_eq!(sign_in.player, player(1));
    assert_eq!(before, (true, vec![]));
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    for part in record.as_chunks::<16>().0 {
        assert!(!holds(&file, part), "a part of the record is left");
    }
    assert_eq!(in_plain(), Vec::<Vec<u8>>::new());
}

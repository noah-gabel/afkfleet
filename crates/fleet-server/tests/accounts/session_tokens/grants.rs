//! The session grants over the real session-token service and the Microsoft
//! fakes (P10.6; ADR-0019, S59, S60, U14; Phase 9 group E's note): a bot held
//! by a live stream of the registry, its answers read off that stream's
//! queue as its agent would read them.

use core::num::NonZeroU64;
use core::time::Duration;
use std::sync::Arc;

use fleet_core::account::AccountStatus;
use fleet_core::authz::Role;
use fleet_core::bot::DesiredRunState;
use fleet_core::id::{AccountId, AgentId, BotId, RequestId};
use fleet_core::mc::{BedrockLogin, GrantedSession, SessionCredentials};
use fleet_core::mode::ModePreset;
use fleet_core::pki::CertFingerprint;
use fleet_core::placement::{BedrockServers, PlacePolicy, Runs};
use fleet_core::value::{AgentCapacity, AgentName, ServerAddress};
use fleet_proto::control::ServerMessage;
use fleet_proto::generated as wire;
use fleet_server::app::agents::SessionGrantService;
use fleet_server::grpc::registry::{Activation, AgentRegistry, Halt, Hold, HoldEntry, Lease};
use fleet_server::metrics::Metrics;
use fleet_server::ports::agent_connections::Admitted;
use fleet_server::ports::agents::{NewAgent, NewAgentCert};
use fleet_server::ports::bedrock_auth::BedrockSessionError;
use fleet_server::ports::bots::NewBot;
use fleet_server::ports::msauth::Endpoint;
use fleet_server::ports::session_grants::{GrantRequest, GrantStream, SessionGrants as _};
use fleet_server::ports::store::Store as _;
use fleet_testkit::log_capture;
use secrecy::ExposeSecret as _;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tokio::sync::{mpsc, oneshot};

use crate::support::bedrock::{Token, bedrock_session, no_session};
use crate::support::msauth::{Call, Script, gated};
use crate::support::service::{
    DAY, PROFILE, Setup, T0, at, bounded, json_logs, mc_session, ms_tokens, setup_entry, xuid,
};

/// The bot, its agent's live stream, and the grants that answer on it.
struct Rig {
    grants: SessionGrantService,
    stream: GrantStream,
    queued: mpsc::Receiver<wire::ServerMessage>,
    metrics: Metrics,
    /// Keeps the stream's slot.
    _lease: Lease,
    _ended: oneshot::Receiver<fleet_server::ports::agent_connections::StreamEnd>,
}

impl Rig {
    /// The next answer the stream's agent reads.
    async fn answer(&mut self) -> ServerMessage {
        let message = bounded(self.queued.recv()).await.unwrap();
        ServerMessage::try_from(message).unwrap()
    }

    async fn grant(&self, number: u64, fresh: bool) {
        let request = GrantRequest {
            number: NonZeroU64::new(number).unwrap(),
            bot: bot(),
            fresh,
        };
        self.grants.grant(self.stream, request).await;
    }
}

fn bot() -> BotId {
    BotId::new_v7(at(T0), [8; 10]).unwrap()
}

/// The rig's agent.
fn agent() -> AgentId {
    AgentId::new_v7(at(T0), [7; 10]).unwrap()
}

/// The certificate the rig's agent connects with.
const FINGERPRINT: [u8; 32] = [7; 32];

/// When the rig's agent's certificate expires.
fn not_after() -> chrono::DateTime<chrono::Utc> {
    at(T0 + 60 * DAY)
}

/// The rig's rows: an enrolled agent, and `account`'s bot, set to run and
/// assigned to it.
async fn rows(setup: &Setup, account: AccountId) {
    let now = at(T0);
    let agent = agent();
    let fingerprint = CertFingerprint::from_digest(FINGERPRINT);
    let not_after = not_after();
    let mut tx = setup.db.write().await.unwrap();
    tx.agents()
        .insert(&NewAgent {
            id: agent,
            name: AgentName::try_from("agent-1").unwrap(),
            created_at: now,
        })
        .await
        .unwrap();
    tx.agents()
        .insert_cert(&NewAgentCert {
            fingerprint,
            agent,
            not_after,
            created_at: now,
        })
        .await
        .unwrap();
    tx.bots()
        .insert(&NewBot {
            id: bot(),
            account,
            mode: ModePreset::Afk.id(),
        })
        .await
        .unwrap();
    let server = ServerAddress::try_from("play.example.com").unwrap();
    assert!(tx.bots().set_server(bot(), &server).await.unwrap());
    assert!(
        tx.bots()
            .set_desired(bot(), DesiredRunState::Running)
            .await
            .unwrap()
    );
    assert!(tx.bots().assign(bot(), agent).await.unwrap());
    tx.commit(setup_entry()).await.unwrap();
}

/// `account`'s bot, set to run and assigned to an enrolled agent whose live
/// stream holds it.
async fn rig(setup: &Setup, account: AccountId) -> Rig {
    let allowed = BedrockServers::try_new(&["play.example.com"]).unwrap();
    rig_with(setup, account, true, Some(allowed)).await
}

/// [`rig`] of an agent that said whether it has a `translator`, on a host
/// that lets a Bedrock bot of an Admin play on the servers of `bedrock`.
async fn rig_with(
    setup: &Setup,
    account: AccountId,
    translator: bool,
    bedrock: Option<BedrockServers>,
) -> Rig {
    rows(setup, account).await;
    let now = at(T0);
    let agent = agent();
    let fingerprint = CertFingerprint::from_digest(FINGERPRINT);
    let not_after = not_after();
    let registry = AgentRegistry::new(setup.clock.clone());
    let metrics = Metrics::prometheus();
    let lease = registry
        .claim(&Admitted {
            request: RequestId::new_v7(now, [7; 10]).unwrap(),
            agent,
            name: AgentName::try_from("agent-1").unwrap(),
            fingerprint,
            not_after,
            peer: None,
        })
        .unwrap();
    let (queue, mut queued) = mpsc::channel(16);
    let ended = registry
        .activate(
            &lease,
            Activation {
                queue,
                halt: Halt::default(),
                connected_at: now,
                capacity: AgentCapacity::try_from(10_u32).unwrap(),
                runs: Runs {
                    script_api: 1,
                    translator,
                },
                facts: 0,
                views: fleet_proto::control::ViewSupport::NONE,
                taken: fleet_server::grpc::registry::TakenBytes::default(),
                running: Vec::new(),
                welcome: wire::ServerMessage::default(),
            },
        )
        .unwrap();
    registry
        .settle(
            agent,
            lease.generation(),
            vec![(
                bot(),
                HoldEntry {
                    hold: Hold::Assigned,
                    since: now,
                    sent: None,
                    stopping: None,
                },
            )],
            ServerMessage::Reconcile(Vec::new()),
        )
        .unwrap();
    // The welcome and the full reconcile.
    queued.try_recv().unwrap();
    queued.try_recv().unwrap();
    Rig {
        grants: SessionGrantService::new(
            setup.clock.clone(),
            setup.store.clone(),
            Arc::new(registry),
            Arc::new(setup.service.clone()),
            PlacePolicy {
                allow_offline: false,
                bedrock,
            },
        )
        .with_metrics(metrics.recording().clone()),
        metrics,
        stream: GrantStream {
            agent,
            generation: lease.generation(),
            fingerprint,
            request: RequestId::new_v7(now, [9; 10]).unwrap(),
        },
        queued,
        _lease: lease,
        _ended: ended,
    }
}

fn token(answer: &ServerMessage) -> String {
    match answer {
        ServerMessage::SessionGrant(grant) => match &grant.credentials {
            GrantedSession::Java(SessionCredentials::Online { access_token, .. }) => {
                access_token.expose_secret().to_owned()
            }
            other => panic!("an online session: {other:?}"),
        },
        other => panic!("a grant: {other:?}"),
    }
}

/// Phase 9 group E's note, end to end: an account linked again while a
/// grant's refresh runs answers `ChangedMeanwhile`, a retryable denial, and
/// the agent's next request gets a session minted from the new link's
/// token.
#[sqlx::test(migrations = false)]
async fn a_link_again_during_a_grants_refresh_is_a_retryable_denial_and_the_retry_uses_the_new_token(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let account = setup
        .link(1, "AfkOnline1", PROFILE, AccountStatus::Active, "refresh-0")
        .await;
    let mut rig = rig(&setup, account).await;
    let (script, mut gate) = gated();
    setup.fake.script_refresh(script);

    bounded(async {
        tokio::join!(rig.grant(1, false), async {
            gate.entered().await;
            setup.relink(account, "relinked").await;
            gate.release(Ok(ms_tokens("access-1", "refresh-1")));
        })
    })
    .await;
    let first = rig.answer().await;
    // Past any backoff the failed refresh started.
    setup.clock.advance(Duration::from_mins(10));
    setup
        .fake
        .script_refresh(Script::Answer(Ok(ms_tokens("access-2", "refresh-2"))));
    setup.fake.script_session(Script::Answer(Ok(mc_session(
        "token-from-the-new-link",
        PROFILE,
        "AfkOnline1",
    ))));
    bounded(rig.grant(2, false)).await;
    let second = rig.answer().await;

    assert!(
        matches!(&first, ServerMessage::SessionDenied(denied) if denied.retryable && denied.id.get().get() == 1),
        "{first:?}"
    );
    assert_eq!(token(&second), "token-from-the-new-link");
    assert_eq!(
        setup.fake.calls(),
        [
            Call::Refresh {
                refresh_token: "refresh-0".to_owned()
            },
            Call::Refresh {
                refresh_token: "relinked".to_owned()
            },
            Call::MinecraftSession {
                access_token: "access-2".to_owned()
            },
        ]
    );
}

/// ADR-0018's margin through a grant: a cached session goes out while more
/// than 10 minutes are left, and no sooner a new one is minted.
#[sqlx::test(migrations = false)]
async fn a_cached_session_goes_out_only_with_more_than_ten_minutes_left(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let account = setup
        .link(1, "AfkOnline1", PROFILE, AccountStatus::Active, "refresh-0")
        .await;
    let mut rig = rig(&setup, account).await;
    for (access, refresh, minted) in [
        ("access-1", "refresh-1", "token-1"),
        ("access-2", "refresh-2", "token-2"),
    ] {
        setup
            .fake
            .script_refresh(Script::Answer(Ok(ms_tokens(access, refresh))));
        setup.fake.script_session(Script::Answer(Ok(mc_session(
            minted,
            PROFILE,
            "AfkOnline1",
        ))));
    }

    bounded(rig.grant(1, false)).await;
    let first = rig.answer().await;
    setup.clock.set(at(T0 + DAY - 600_001));
    bounded(rig.grant(2, false)).await;
    let cached = rig.answer().await;
    setup.clock.set(at(T0 + DAY - 600_000));
    bounded(rig.grant(3, false)).await;
    let renewed = rig.answer().await;

    assert_eq!(token(&first), "token-1");
    assert_eq!(token(&cached), "token-1", "10 min and 1 ms left");
    assert_eq!(token(&renewed), "token-2", "10 min left: a new one");
    assert_eq!(setup.fake.calls().len(), 4, "two refreshes, two sessions");
}

#[sqlx::test(migrations = false)]
async fn a_fresh_request_gets_a_session_minted_after_it(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let account = setup
        .link(1, "AfkOnline1", PROFILE, AccountStatus::Active, "refresh-0")
        .await;
    let mut rig = rig(&setup, account).await;
    for (access, refresh, minted) in [
        ("access-1", "refresh-1", "token-1"),
        ("access-2", "refresh-2", "token-2"),
    ] {
        setup
            .fake
            .script_refresh(Script::Answer(Ok(ms_tokens(access, refresh))));
        setup.fake.script_session(Script::Answer(Ok(mc_session(
            minted,
            PROFILE,
            "AfkOnline1",
        ))));
    }

    bounded(rig.grant(1, false)).await;
    let first = rig.answer().await;
    bounded(rig.grant(2, true)).await;
    let fresh = rig.answer().await;

    assert_eq!(token(&first), "token-1");
    assert_eq!(
        token(&fresh),
        "token-2",
        "the rejected session isn't reused"
    );
}

/// A Bedrock bot's agent gets a login for its account, and a second one with
/// a key of its own. Java's sign-in is never asked for it (ADR-0067).
#[sqlx::test(migrations = false)]
async fn a_bedrock_bot_is_granted_a_login_of_its_own_and_never_a_java_session(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let account = bedrock_account(&setup).await;
    let mut rig = rig(&setup, account).await;
    script_bedrock(&setup, 2);
    let (logs, guard) = json_logs();

    bounded(rig.grant(1, false)).await;
    let first = bedrock_login(rig.answer().await);
    bounded(rig.grant(2, false)).await;
    let second = bedrock_login(rig.answer().await);

    drop(guard);
    let (device, _) = setup.stored_sign_in(account).await;
    for login in [&first, &second] {
        assert_eq!(login.device_id, device.id);
        assert_eq!(login.gamertag.as_ref().unwrap().as_str(), GAMERTAG);
        assert_eq!(login.expires_at, at(T0 + DAY));
    }
    assert_ne!(
        first.key.secret().expose_secret(),
        second.key.secret().expose_secret()
    );
    assert_eq!(setup.fake.calls(), [], "Java's sign-in was asked for");
    let grants = logs.lines_with("a session was granted").unwrap();
    let kinds: Vec<_> = grants.iter().map(|line| &line["kind"]).collect();
    assert_eq!(kinds, ["bedrock", "bedrock"], "{}", logs.text());
    let rendered = rig.metrics.render().text();
    assert!(
        rendered.contains("afkfleet_session_grants_total{kind=\"bedrock\",fresh=\"false\"} 2"),
        "{rendered}"
    );
}

/// An agent without a translator can't play as a Bedrock account, so it gets
/// no login, and none is made for it. The reconciler takes the bot from it.
#[sqlx::test(migrations = false)]
async fn an_agent_without_a_translator_gets_no_login_and_nobody_is_asked(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let account = bedrock_account(&setup).await;
    let allowed = BedrockServers::try_new(&["play.example.com"]).unwrap();
    let rig = rig_with(&setup, account, false, Some(allowed)).await;

    assert_denied_unasked(&setup, rig, "no_translator").await;
}

/// What the host's files and the owner's role allow is asked before anybody
/// at Microsoft is (ADR-0074).
#[sqlx::test(migrations = false)]
async fn a_bedrock_bot_the_host_doesnt_allow_never_reaches_the_sign_in(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let account = bedrock_account(&setup).await;

    let off = rig_with(&setup, account, true, None).await;
    assert_denied_unasked(&setup, off, "bedrock_not_allowed").await;
}

#[sqlx::test(migrations = false)]
async fn a_bedrock_bot_on_a_server_that_isnt_listed_never_reaches_the_sign_in(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let account = bedrock_account(&setup).await;
    let another = BedrockServers::try_new(&["mc.example.com"]).unwrap();

    let rig = rig_with(&setup, account, true, Some(another)).await;
    assert_denied_unasked(&setup, rig, "server_not_listed").await;
}

#[sqlx::test(migrations = false)]
async fn a_members_bedrock_bot_never_reaches_the_sign_in(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let account = bedrock_account(&setup).await;
    setup.set_owner_role(Role::Member).await;

    let rig = rig(&setup, account).await;
    assert_denied_unasked(&setup, rig, "owner_not_admin").await;
}

/// An account that Minecraft refuses for good is denied for good, so the
/// agent doesn't ask again, and the denial's line holds nothing of it.
#[sqlx::test(migrations = false)]
async fn a_banned_bedrock_accounts_bot_is_denied_for_good(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    log_capture::install().unwrap();
    let setup = Setup::new(options).await;
    let account = bedrock_account(&setup).await;
    let mut rig = rig(&setup, account).await;
    setup.bedrock.script_refresh(Script::Answer(Ok(ms_tokens(
        "bedrock-access-1",
        "bedrock-refresh-1",
    ))));
    setup.bedrock.script_session(Script::Answer(Err(no_session(
        Endpoint::PlayFabLogin,
        BedrockSessionError::Banned,
    ))));

    bounded(rig.grant(1, false)).await;
    let answer = rig.answer().await;

    assert!(
        matches!(&answer, ServerMessage::SessionDenied(denied) if !denied.retryable),
        "{answer:?}"
    );
    assert_eq!(
        log_capture::count(
            "fleet_server::app::agents::session_grants",
            "a session request was denied"
        ),
        1
    );
    for secret in ["bedrock-", GAMERTAG, &xuid(1).to_string()] {
        log_capture::check_absent(secret).unwrap();
    }
}

/// The gamertag of [`bedrock_account`].
const GAMERTAG: &str = "Afk Bot#1234";

/// An Admin's active Bedrock account.
async fn bedrock_account(setup: &Setup) -> AccountId {
    setup.set_owner_role(Role::Admin).await;
    setup.link_bedrock(1, GAMERTAG, AccountStatus::Active).await
}

/// Scripts a refresh, a session and `tokens` multiplayer tokens that end a
/// day after T0.
fn script_bedrock(setup: &Setup, tokens: usize) {
    let bedrock = &setup.bedrock;
    bedrock.script_refresh(Script::Answer(Ok(ms_tokens(
        "bedrock-access-1",
        "bedrock-refresh-1",
    ))));
    bedrock.script_session(Script::Answer(Ok(bedrock_session(
        "bedrock-session-1",
        at(T0 + DAY),
    ))));
    for _ in 0..tokens {
        let token = Token::of(xuid(1), GAMERTAG, at(T0 + DAY));
        bedrock.script_token(Script::Answer(Ok(token)));
    }
}

/// The Bedrock login in `answer`.
fn bedrock_login(answer: ServerMessage) -> BedrockLogin {
    match answer {
        ServerMessage::SessionGrant(grant) => match grant.credentials {
            GrantedSession::Bedrock(login) => login,
            other @ GrantedSession::Java(_) => panic!("a Bedrock login: {other:?}"),
        },
        other => panic!("a grant: {other:?}"),
    }
}

/// `rig`'s request is denied for `reason`, one that may pass, and nobody at
/// Microsoft was asked, for either edition.
async fn assert_denied_unasked(setup: &Setup, mut rig: Rig, reason: &str) {
    let (logs, _guard) = json_logs();

    bounded(rig.grant(1, false)).await;
    let answer = rig.answer().await;

    assert!(
        matches!(&answer, ServerMessage::SessionDenied(denied) if denied.retryable && denied.id.get().get() == 1),
        "{answer:?}"
    );
    let denials = logs.lines_with("a session request was denied").unwrap();
    let reasons: Vec<_> = denials.iter().map(|line| &line["reason"]).collect();
    assert_eq!(reasons, [reason], "{}", logs.text());
    let counted = format!("afkfleet_session_denials_total{{reason=\"{reason}\"}} 1");
    let rendered = rig.metrics.render().text();
    assert!(rendered.contains(&counted), "{rendered}");
    assert_eq!(setup.bedrock.calls(), [], "Bedrock's sign-in was asked for");
    assert_eq!(setup.fake.calls(), [], "Java's sign-in was asked for");
}

/// U14: the session-token service's flight reads the owner again once it
/// holds the account's lock, so an owner disabled while a grant waits comes
/// back as its `OwnerDisabled`, which a grant answers retryable, as it does
/// one it finds itself; the bot then comes back without a Reset.
#[sqlx::test(migrations = false)]
async fn an_owner_disabled_while_a_grant_waits_is_a_retryable_denial(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let account = setup
        .link(1, "AfkOnline1", PROFILE, AccountStatus::Active, "refresh-0")
        .await;
    let mut rig = rig(&setup, account).await;
    // The request's own read passes; its flight's waits.
    let mut gate = setup.store.gate_account_read_after(1);

    bounded(async {
        tokio::join!(rig.grant(1, false), async {
            gate.entered().await;
            setup.set_disabled(setup.owner, true).await;
            gate.release();
        })
    })
    .await;
    let answer = rig.answer().await;

    assert!(
        matches!(&answer, ServerMessage::SessionDenied(denied) if denied.retryable),
        "{answer:?}"
    );
    assert_eq!(setup.fake.calls(), [], "Microsoft was never asked");
}

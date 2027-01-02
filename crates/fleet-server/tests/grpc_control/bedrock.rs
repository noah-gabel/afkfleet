//! A Bedrock bot over the real port (P18.56; ADR-0071, ADR-0074): it goes
//! only to an agent whose hello says it has a translator, says why it waits
//! while there's none, and costs an agent of the last release neither its
//! stream nor its Java bots.
//!
//! The rule has two fences, the placement and the registry. The tests below
//! see them together, from where an agent stands; each has tests of its own
//! (fleet-core's `placement`, the registry's).

use core::num::{NonZeroU32, NonZeroU64};
use core::time::Duration;

use chrono::DateTime;
use fleet_core::audit::AuditAction;
use fleet_core::authz::Role;
use fleet_core::bot::{
    BotAccount, BotSnapshot, BotState, DesiredRunState, Hangs, Restarts, ShownState, UnplacedWhy,
    UnreadKicks,
};
use fleet_core::id::BotId;
use fleet_core::mc::GrantedSession;
use fleet_core::placement::{BedrockServers, PlacePolicy};
use fleet_core::value::{AgentCapacity, AgentName, AgentVersion};
use fleet_proto::PROTOCOL_VERSION;
use fleet_proto::control::{
    AgentMessage, Assignment, Hello, ServerMessage, SessionGrant, ViewSupport,
};
use fleet_proto::generated as wire;
use fleet_server::app::users::UserChange;
use fleet_server::grpc::reconciler::ReconcileTimings;
use fleet_server::ports::live_agents::LiveAgents as _;
use fleet_server::ports::session_grants::{GrantRequest, SessionGrants as _};
use secrecy::ExposeSecret as _;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use wire::bot_account::Account;
use wire::server_message::Msg;

use super::support::{
    AGENT_VERSION, Agent, BOUND, CAPACITY, Call, Port, Settings, barrier, bedrock_login, removed,
    session_request, snapshot, start, text,
};

fn ids(assignments: &[Assignment]) -> Vec<BotId> {
    assignments
        .iter()
        .map(|assignment| assignment.spec.id)
        .collect()
}

fn online(bot: BotId) -> BotSnapshot {
    let state = BotState::Online {
        since: DateTime::from_timestamp_millis(1_790_000_000_000).unwrap(),
        attempt: NonZeroU32::MIN,
        unread_kicks: UnreadKicks::NONE,
        restarts: Restarts::NONE,
        hangs: Hangs::NONE,
    };
    snapshot(bot, state)
}

/// Opens `agent`'s stream with a hello that says it has a translator and
/// lists `running`, and reads `Welcome`.
async fn welcomed_translating(port: &Port, agent: &Agent, running: Vec<BotSnapshot>) -> Call {
    let mut call = port.open(agent).await.unwrap();
    let hello = AgentMessage::Hello(Hello {
        name: AgentName::try_from(agent.name.as_str()).unwrap(),
        agent_version: AgentVersion::try_from(AGENT_VERSION).unwrap(),
        protocol_version: PROTOCOL_VERSION,
        capacity: AgentCapacity::try_from(CAPACITY).unwrap(),
        running,
        script_api: 1,
        facts: 0,
        translator: true,
        views: ViewSupport::NONE,
    });
    call.send(wire::AgentMessage::try_from(hello).unwrap())
        .await;
    call.welcome().await;
    call
}

/// That `call`'s stream lives: it still answers.
async fn answers(call: &mut Call) {
    call.send(barrier()).await;
    let answer = call.next().await;
    assert!(
        matches!(answer, Ok(Some(ServerMessage::SessionDenied(_)))),
        "{answer:?}"
    );
}

/// Beside a translator a Bedrock bot is placed as any other, with its spec
/// saying which account it plays.
#[sqlx::test(migrations = false)]
async fn a_bedrock_bot_goes_to_an_agent_whose_hello_says_translator(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let port = start(options, Settings::reconciling()).await;
    let agent = port.enroll(1, "agent-1").await;
    let bedrock = port.bedrock_bot(1).await;
    let java = port.bot(2).await;

    let mut call = welcomed_translating(&port, &agent, Vec::new()).await;
    let given = call.reconciled().await;

    assert_eq!(ids(&given), [bedrock, java]);
    let account = port.bot_row(bedrock).await.unwrap().account;
    assert_eq!(given[0].spec.account, BotAccount::Bedrock(account));
    assert_eq!(port.bot_row(bedrock).await.unwrap().agent, Some(agent.id));
    port.stop().await;
}

/// An agent whose translator was taken away still runs both bots when it
/// comes back. It's told to run the Java one alone, so it stops the other
/// one, whose assignment is cleared once it's gone; its stream lives through
/// all of it.
#[sqlx::test(migrations = false)]
async fn an_agent_back_without_its_translator_loses_the_bedrock_bot_and_keeps_its_stream(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let port = start(options, Settings::reconciling()).await;
    let agent = port.enroll(1, "agent-1").await;
    let bedrock = port.bedrock_bot(1).await;
    let java = port.bot(2).await;
    let mut before = welcomed_translating(&port, &agent, Vec::new()).await;
    assert_eq!(ids(&before.reconciled().await), [bedrock, java]);
    before.close();
    port.disconnect(&agent).await;

    let running = vec![online(bedrock), online(java)];
    let mut call = port.welcomed_with(&agent, CAPACITY, running).await;
    let given = ids(&call.reconciled().await);
    call.send(removed(bedrock)).await;
    // The reconciler clears it on its own task.
    let cleared = port.entries_once(&AuditAction::BOT_DETACH, 1).await;
    port.changed();
    answers(&mut call).await;

    assert_eq!(given, [java]);
    assert_eq!(text(&cleared[0], "agent"), Some(agent.id.to_string()));
    assert_eq!(port.bot_row(bedrock).await.unwrap().agent, None);
    assert_eq!(port.bot_row(java).await.unwrap().agent, Some(agent.id));
    assert!(port.registry.held(agent.id, java).is_some());
    port.stop().await;
}

/// While no agent is live, that's what it waits for, as any bot does. Beside
/// one that has room and no translator, the translator is what's missing.
#[sqlx::test(migrations = false)]
async fn a_bedrock_bot_says_why_it_waits(_pool: SqlitePoolOptions, options: SqliteConnectOptions) {
    let port = start(options, Settings::reconciling()).await;
    let agent = port.enroll(1, "agent-1").await;
    let bedrock = port.bedrock_bot(1).await;
    let java = port.bot(2).await;
    let by = port.acting(1).await;
    let java_by = port.acting(2).await;
    let bots = port.bots();
    let why = async |by: &fleet_server::app::users::ActingUser, bot| match bots
        .view(&by.actor, bot)
        .await
        .unwrap()
        .unwrap()
        .shown
    {
        ShownState::Unplaced { why, .. } => Some(why),
        _ => None,
    };

    let without_an_agent = why(&by, bedrock).await;
    let (mut call, _) = port.welcomed(&agent).await;
    let given = ids(&call.reconciled().await);
    let without_a_translator = why(&by, bedrock).await;
    let java_waits = why(&java_by, java).await;

    assert_eq!(without_an_agent, Some(UnplacedWhy::AwaitingAgent));
    assert_eq!(given, [java]);
    assert_eq!(without_a_translator, Some(UnplacedWhy::AwaitingTranslator));
    assert_eq!(java_waits, None, "it's placed");
    port.stop().await;
}

/// The agent that holds it gets a Bedrock login for it over its stream, whole,
/// and Java's sessions are never asked for one.
#[sqlx::test(migrations = false)]
async fn a_bedrock_bots_request_is_answered_with_a_bedrock_login(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let port = start(options, Settings::reconciling()).await;
    let agent = port.enroll(1, "agent-1").await;
    let bedrock = port.bedrock_bot(1).await;
    let mut call = welcomed_translating(&port, &agent, Vec::new()).await;
    assert_eq!(ids(&call.reconciled().await), [bedrock]);

    call.send(session_request(1, bedrock, true)).await;
    let answer = call.next().await;

    let Ok(Some(ServerMessage::SessionGrant(SessionGrant {
        bot_id,
        credentials: GrantedSession::Bedrock(login),
        ..
    }))) = answer
    else {
        panic!("a Bedrock login: {answer:?}");
    };
    let expected = bedrock_login();
    assert_eq!(bot_id, bedrock);
    assert_eq!(
        login.token.secret().expose_secret(),
        expected.token.secret().expose_secret()
    );
    assert_eq!(
        login.key.secret().expose_secret(),
        expected.key.secret().expose_secret()
    );
    assert_eq!(
        (login.device_id, login.gamertag, login.expires_at),
        (expected.device_id, expected.gamertag, expected.expires_at)
    );
    let account = port.bot_row(bedrock).await.unwrap().account;
    assert_eq!(port.minecraft.bedrock_calls(), [(account, true)]);
    assert_eq!(port.minecraft.calls(), []);
    port.stop().await;
}

/// What the host's files and the owner's role say is asked again at every
/// login (ADR-0074): an agent that still holds the bot gets none, for a
/// reason that may pass.
#[sqlx::test(migrations = false)]
async fn a_bedrock_bot_the_host_no_longer_allows_gets_no_login(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let settings = Settings {
        sweep: Duration::from_hours(1),
        ..Settings::reconciling()
    };
    let port = start(options, settings).await;
    let agent = port.enroll(1, "agent-1").await;
    let bedrock = port.bedrock_bot(1).await;
    let mut call = welcomed_translating(&port, &agent, Vec::new()).await;
    assert_eq!(ids(&call.reconciled().await), [bedrock]);
    let stream = port.grant_stream(&agent, bedrock);
    let listing = |server: &str| PlacePolicy {
        bedrock: Some(BedrockServers::try_new(&[server]).unwrap()),
        ..PlacePolicy::default()
    };
    let request = GrantRequest {
        number: NonZeroU64::MIN,
        bot: bedrock,
        fresh: false,
    };

    for (policy, role, why) in [
        (PlacePolicy::default(), Role::Admin, "bedrock_not_allowed"),
        (listing("mc.example.com"), Role::Admin, "server_not_listed"),
        (listing("play.example.com"), Role::Member, "owner_not_admin"),
    ] {
        port.set_role(1, role).await;
        port.grants_of(policy).grant(stream, request).await;
        let answer = call.next().await;

        assert!(
            matches!(&answer, Ok(Some(ServerMessage::SessionDenied(denied))) if denied.retryable),
            "{why}: {answer:?}"
        );
        let counted = format!("afkfleet_session_denials_total{{reason=\"{why}\"}}");
        assert_eq!(port.metric(&counted).as_deref(), Some("1"), "{why}");
    }
    port.stop().await;
}

/// The maintainer's rule that Bedrock is the Admins' and the Owner's alone
/// holds for an account from before a demotion: its bot stops with the
/// demotion, not at the reconciler's next look, and runs again once its owner
/// is an Admin again. Their Java bot runs on.
#[sqlx::test(migrations = false)]
async fn a_demoted_admins_bedrock_bot_stops_at_once(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let mut settings = Settings::reconciling();
    settings.reconcile = Some(ReconcileTimings {
        interval: Duration::from_hours(1),
        ..ReconcileTimings::default()
    });
    let port = start(options, settings).await;
    let agent = port.enroll(1, "agent-1").await;
    let bedrock = port.bedrock_bot(1).await;
    let java = port.bot(2).await;
    let mut call = welcomed_translating(&port, &agent, Vec::new()).await;
    assert_eq!(ids(&call.reconciled().await), [bedrock, java]);
    let admin = port.acting(1).await.actor.id;
    port.set_role(2, Role::Owner).await;
    let owner = port.acting(2).await;
    let users = port.users().await;

    users
        .set(&owner, admin, UserChange::Role(Role::Member))
        .await
        .unwrap();
    let demoted = call.next().await;
    users
        .set(&owner, admin, UserChange::Role(Role::Admin))
        .await
        .unwrap();
    let promoted = call.next().await;

    for (told, desired) in [
        (demoted, DesiredRunState::Stopped),
        (promoted, DesiredRunState::Running),
    ] {
        assert!(
            matches!(&told, Ok(Some(ServerMessage::Update(spec))) if spec.id == bedrock && spec.desired == desired),
            "{desired:?}: {told:?}"
        );
    }
    port.stop().await;
}

// --- An agent of the last release --------------------------------------------------

/// The bot of `spec`, as an agent of the last release reads it: it knows two
/// kinds of account, and in a third one's place it finds none, which is no
/// spec to it. fleet-proto's `an_older_agent_finds_no_account_in_a_bedrock_bot`
/// holds that against the messages' older forms.
fn read_before(spec: Option<wire::BotSpec>) -> Result<BotId, &'static str> {
    let spec = spec.ok_or("no spec")?;
    match spec.account.and_then(|account| account.account) {
        Some(Account::OfflineUsername(_) | Account::OnlineAccountId(_)) => {
            Ok(BotId::try_from(uuid::Uuid::from_slice(&spec.id).unwrap()).unwrap())
        }
        Some(Account::BedrockAccountId(_)) | None => Err("a bot without an account"),
    }
}

/// An agent of the last release on its open stream. It runs what it's given,
/// and ends its stream at a message it can't read, as every release does.
struct LastRelease {
    call: Call,
    runs: Vec<BotId>,
}

impl LastRelease {
    /// Reads the next message and does what it says.
    ///
    /// # Errors
    /// What it couldn't read; its stream has ended then, both ways.
    async fn read(&mut self) -> Result<Msg, &'static str> {
        let message = tokio::time::timeout(BOUND, self.call.answers.message())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let msg = message.msg.unwrap();
        let read = match &msg {
            Msg::Reconcile(all) => all
                .bots
                .iter()
                .map(|assigned| read_before(assigned.spec.clone()))
                .collect::<Result<_, _>>()
                .map(|bots| self.runs = bots),
            Msg::Assign(assigned) => {
                read_before(assigned.spec.clone()).map(|bot| self.runs.push(bot))
            }
            Msg::Update(update) => read_before(update.spec.clone()).map(drop),
            _ => Ok(()),
        };
        if let Err(unread) = read {
            self.call.close();
            return Err(unread);
        }
        Ok(msg)
    }
}

/// The case a server update brings: the server knows Bedrock, the agent is
/// still the last release's. One Bedrock bot waits, and one is even stored
/// as this agent's, as after an agent that went back a release. The agent
/// gets its Java bots, the one from its reconcile and the one started later,
/// and never a word it can't read, however often the server looks.
#[sqlx::test(migrations = false)]
async fn the_last_releases_agent_keeps_its_stream_and_its_java_bots_beside_a_bedrock_bot(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let port = start(options, Settings::reconciling()).await;
    let agent = port.enroll(1, "agent-1").await;
    let waiting = port.bedrock_bot(1).await;
    let stored = port.bedrock_bot(2).await;
    port.assign(stored, &agent).await;
    let java = port.bot(3).await;
    let mut old = LastRelease {
        call: port.welcomed(&agent).await.0,
        runs: Vec::new(),
    };

    let reconciled = old.read().await;
    let first = old.runs.clone();
    let later = port.bot(4).await;
    port.changed();
    let assigned = old.read().await;
    old.call.send(barrier()).await;
    let answered = old.read().await;

    assert!(
        matches!(reconciled, Ok(Msg::Reconcile(_))),
        "{reconciled:?}"
    );
    assert_eq!(first, [java]);
    assert!(matches!(assigned, Ok(Msg::Assign(_))), "{assigned:?}");
    assert_eq!(old.runs, [java, later]);
    assert!(
        matches!(answered, Ok(Msg::SessionDenied(_))),
        "{answered:?}"
    );
    for (bot, expected) in [
        (waiting, None),
        (stored, None),
        (java, Some(agent.id)),
        (later, Some(agent.id)),
    ] {
        assert_eq!(port.bot_row(bot).await.unwrap().agent, expected, "{bot}");
    }
    assert!(port.registry.held(agent.id, java).is_some());
    port.stop().await;
}

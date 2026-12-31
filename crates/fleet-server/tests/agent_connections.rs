//! Tests for the agents' connections (Plan.md P10.4; ADR-0019, S24, S29,
//! S30): which presented certificate admits its agent, which refusals are
//! audited and how many, what an accepted hello records, and what a
//! stream's end records, the bots' last states included (P10.5, S40).
//!
//! Each test gets a fresh database from `#[sqlx::test]` and opens it with
//! `Database::connect`. Time isn't paused: sqlx's worker threads would make
//! paused timeouts fire early (CLAUDE.md). The service's clock is a
//! `ManualClock`.
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use core::time::Duration;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, TimeDelta, Utc};
use fleet_core::audit::{AuditAction, AuditOutcome, AuditTarget, RecordedTarget, RecordedValue};
use fleet_core::authz::Role;
use fleet_core::bot::{BotSnapshot, BotState, LastReport, LastState, PauseReason};
use fleet_core::disconnect::ConflictKind;
use fleet_core::id::{AccountId, AgentId, BotId, RequestId, UserId};
use fleet_core::mode::ModePreset;
use fleet_core::pki::CertFingerprint;
use fleet_core::value::{AgentCapacity, AgentName, AgentVersion, McUsername, Username};
use fleet_server::app::agents::{AgentConnectionService, AgentService, Disabler};
use fleet_server::grpc::registry::AgentRegistry;
use fleet_server::infra::pki::{CertificateAuthority, Ed25519Key, X509AgentNames, fingerprint};
use fleet_server::infra::sqlite::{Database, DatabaseOptions};
use fleet_server::metrics::Metrics;
use fleet_server::ports::accounts::{AccountCredential, McAccount};
use fleet_server::ports::agent_connections::{
    AdmitError, Admitted, AgentConnections as _, Conflict, Ended, LiveCertificate, Presented,
    StreamEnd,
};
use fleet_server::ports::agents::{NewAgent, NewAgentCert};
use fleet_server::ports::audit::{AuditLimit, AuditPage, AuditRecord, NewAuditEntry};
use fleet_server::ports::bots::NewBot;
use fleet_server::ports::live_agents::PermissionEnd;
use fleet_server::ports::live_hints::{LiveHints, ModeEvent};
use fleet_server::ports::store::Store as _;
use fleet_server::ports::users::{NewUser, PasswordHash};
use fleet_testkit::system::{ManualClock, SeededRandom};
use secrecy::SecretString;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

const T0: &str = "2027-01-15T08:00:00Z";
const AGENT_IP: [u8; 4] = [192, 0, 2, 20];
/// The setup's own audit entries, which the checks leave out.
const SETUP: &str = "test.connections_setup";
/// A valid Argon2id PHC string (not a real hash).
const PHC: &str = "$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$aGFzaGhhc2g";

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn peer() -> IpAddr {
    IpAddr::from(AGENT_IP)
}

struct Setup {
    db: Database,
    clock: ManualClock,
    connections: AgentConnectionService,
    metrics: Metrics,
    heard: Arc<Heard>,
    ca: CertificateAuthority,
    random: SeededRandom,
}

/// The bots a service told the live events sockets about, each with the
/// database's commit count at the call: a hint sent before its commit shows
/// as one count short (ADR-0020, S42).
#[derive(Debug)]
struct Heard {
    commits: tokio::sync::watch::Receiver<u64>,
    calls: Mutex<Vec<(u64, Vec<BotId>)>>,
}

impl Heard {
    fn new(db: &Database) -> Self {
        Self {
            commits: db.commits(),
            calls: Mutex::new(Vec::new()),
        }
    }

    /// The hints since the last call.
    fn take(&self) -> Vec<(u64, Vec<BotId>)> {
        core::mem::take(&mut *self.calls.lock().unwrap())
    }

    /// What one hint of `bots` after the last commit leaves.
    fn once(&self, bots: &[BotId]) -> Vec<(u64, Vec<BotId>)> {
        vec![(*self.commits.borrow(), bots.to_vec())]
    }
}

impl LiveHints for Heard {
    fn bots(&self, bots: &[BotId]) {
        if !bots.is_empty() {
            let count = *self.commits.borrow();
            self.calls.lock().unwrap().push((count, bots.to_vec()));
        }
    }

    fn mode(&self, event: ModeEvent) {
        panic!("an agents' service told a mode: {event:?}");
    }

    fn role_changed(&self, user: UserId) {
        panic!("an agents' service told a role change: {user}");
    }
}

/// An enrolled agent and the certificate it connects with.
struct Enrolled {
    id: AgentId,
    name: AgentName,
    der: Vec<u8>,
    fingerprint: CertFingerprint,
    not_after: DateTime<Utc>,
}

async fn setup_with(options: SqliteConnectOptions, db_options: DatabaseOptions) -> Setup {
    let db = Database::connect(options, db_options).await.unwrap();
    let clock = ManualClock::new(at(T0));
    let random = SeededRandom::new(21);
    let (ca, _) = CertificateAuthority::create(&random, at(T0)).unwrap();
    let heard = Arc::new(Heard::new(&db));
    let metrics = Metrics::prometheus();
    let connections = AgentConnectionService::new(
        Arc::new(clock.clone()),
        Arc::new(db.clone()),
        Arc::new(X509AgentNames),
    )
    .with_live_hints(Arc::clone(&heard) as Arc<dyn LiveHints>)
    .with_metrics(metrics.recording().clone());
    Setup {
        db,
        clock,
        connections,
        metrics,
        heard,
        ca,
        random,
    }
}

async fn setup(options: SqliteConnectOptions) -> Setup {
    setup_with(options, DatabaseOptions::default()).await
}

fn setup_entry() -> NewAuditEntry {
    NewAuditEntry::new(
        at(T0),
        AuditAction::try_from(SETUP).unwrap(),
        AuditOutcome::Success,
    )
}

impl Setup {
    /// Enrolls agent `n` named `name`: its row and a 60-day certificate
    /// whose SAN names `named`, stored under the agent's row.
    async fn enroll_named(&self, n: u8, name: &str, named: AgentId) -> Enrolled {
        let id = AgentId::new_v7(at(T0), [n; 10]).unwrap();
        let key = Ed25519Key::generate(&self.random).unwrap();
        let issued = self
            .ca
            .issue_agent(&key, named, TimeDelta::days(60), &self.random, at(T0))
            .unwrap();
        let mut tx = self.db.write().await.unwrap();
        tx.agents()
            .insert(&NewAgent {
                id,
                name: AgentName::try_from(name).unwrap(),
                created_at: at(T0),
            })
            .await
            .unwrap();
        tx.agents()
            .insert_cert(&NewAgentCert {
                fingerprint: issued.fingerprint,
                agent: id,
                not_after: issued.validity.not_after,
                created_at: at(T0),
            })
            .await
            .unwrap();
        tx.commit(setup_entry()).await.unwrap();
        Enrolled {
            id,
            name: AgentName::try_from(name).unwrap(),
            der: issued.der.to_vec(),
            fingerprint: issued.fingerprint,
            not_after: issued.validity.not_after,
        }
    }

    /// Enrolls agent `n` named `name`, its certificate naming it.
    async fn enroll(&self, n: u8, name: &str) -> Enrolled {
        let id = AgentId::new_v7(at(T0), [n; 10]).unwrap();
        self.enroll_named(n, name, id).await
    }

    /// Runs `sql` with `id` through the write pool.
    async fn revoke(&self, agent: AgentId) {
        let id = agent.as_uuid().hyphenated().to_string();
        sqlx::query!(
            "UPDATE agent_certs SET revoked_at = '2027-01-15T08:00:00.000Z' WHERE agent_id = ?",
            id
        )
        .execute(self.db.write_pool())
        .await
        .unwrap();
    }

    async fn disable(&self, agent: AgentId) {
        let id = agent.as_uuid().hyphenated().to_string();
        sqlx::query!("UPDATE agents SET enabled = 0 WHERE id = ?", id)
            .execute(self.db.write_pool())
            .await
            .unwrap();
    }

    /// Disables `agent` as the host does: through the agents' service, which
    /// revokes every certificate too, with a registry of its own that holds
    /// no stream.
    async fn host_disable(&self, agent: AgentId) {
        let clock = Arc::new(self.clock.clone());
        AgentService::new(
            clock.clone(),
            Arc::new(self.db.clone()),
            Arc::new(AgentRegistry::new(clock)),
        )
        .disable(Disabler::Host, agent)
        .await
        .unwrap();
    }

    /// Adds user `n`, their offline account `AfkBot<n>` and its bot,
    /// assigned to `agent` when given.
    async fn bot(&self, n: u8, agent: Option<AgentId>) -> BotId {
        let owner = UserId::new_v7(at(T0), [n; 10]).unwrap();
        let account = AccountId::new_v7(at(T0), [n; 10]).unwrap();
        let bot = BotId::new_v7(at(T0), [n; 10]).unwrap();
        let mut tx = self.db.write().await.unwrap();
        tx.users()
            .insert(&NewUser {
                id: owner,
                username: Username::try_from(format!("user{n}").as_str()).unwrap(),
                password_hash: PasswordHash::new(SecretString::from(PHC)).unwrap(),
                role: Role::Member,
                created_at: at(T0),
            })
            .await
            .unwrap();
        tx.accounts()
            .insert(&McAccount {
                id: account,
                owner,
                name: format!("AfkBot{n}").parse::<McUsername>().unwrap().into(),
                created_at: at(T0),
                credential: AccountCredential::Offline,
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
        if let Some(agent) = agent {
            assert!(tx.bots().assign(bot, agent).await.unwrap());
        }
        tx.commit(setup_entry()).await.unwrap();
        bot
    }

    /// `bot`'s stored last state.
    async fn last(&self, bot: BotId) -> Option<LastReport> {
        self.db.bots().find(bot).await.unwrap().unwrap().last
    }

    async fn admit(&self, enrolled: &Enrolled) -> Result<Admitted, AdmitError> {
        self.connections
            .admit(Presented {
                request: RequestId::new_v7(at(T0), [1; 10]).unwrap(),
                fingerprint: enrolled.fingerprint,
                certificate: enrolled.der.clone(),
                peer: Some(peer()),
            })
            .await
    }

    /// The entries of `action`.
    async fn entries_of(&self, action: &AuditAction) -> Vec<AuditRecord> {
        self.entries()
            .await
            .into_iter()
            .filter(|record| &record.action == action)
            .collect()
    }

    async fn entries(&self) -> Vec<AuditRecord> {
        self.db
            .audit()
            .list(AuditPage {
                before: None,
                limit: AuditLimit::new(100).unwrap(),
            })
            .await
            .unwrap()
            .into_iter()
            .filter(|record| record.action.as_str() != SETUP)
            .collect()
    }
}

fn text(record: &AuditRecord, key: &str) -> Option<String> {
    record
        .metadata
        .entries()
        .iter()
        .find(|(found, _)| found == key)
        .map(|(_, value)| match value {
            RecordedValue::Text(text) => text.clone(),
            RecordedValue::Int(n) => n.to_string(),
            other => format!("{other:?}"),
        })
}

/// The one entry of `entries`, which must be `action` with `outcome` on
/// `agent`, from the agent's address and with no actor.
fn the_entry(
    entries: &[AuditRecord],
    action: &AuditAction,
    outcome: AuditOutcome,
    agent: AgentId,
) -> AuditRecord {
    assert_eq!(entries.len(), 1, "{entries:?}");
    let entry = entries[0].clone();
    assert_eq!(&entry.action, action);
    assert_eq!(entry.outcome, outcome);
    assert_eq!(
        entry.target,
        Some(RecordedTarget::Known(AuditTarget::Agent(agent)))
    );
    assert_eq!(entry.actor, None);
    assert_eq!(entry.ip, Some(peer()));
    entry
}

/// A report of `bot` paused by a human's login.
fn paused(bot: BotId) -> BotSnapshot {
    BotSnapshot {
        bot_id: bot,
        state: BotState::Paused {
            reason: PauseReason::Conflict {
                kind: ConflictKind::DuplicateLogin,
            },
        },
        since: at(T0),
        last_disconnect: None,
    }
}

/// The stored form of [`paused`], received at `received`.
fn paused_at(received: DateTime<Utc>) -> LastReport {
    LastReport {
        state: LastState::Paused(PauseReason::Conflict {
            kind: ConflictKind::DuplicateLogin,
        }),
        at: received,
    }
}

fn refused<T: core::fmt::Debug>(result: &Result<T, AdmitError>) {
    assert!(matches!(result, Err(AdmitError::Refused)), "{result:?}");
}

// --- Admission ---------------------------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn an_enrolled_agents_certificate_admits_it_with_its_name_and_expiry(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;

    let admitted = setup.admit(&agent).await.unwrap();

    assert_eq!(admitted.agent, agent.id);
    assert_eq!(admitted.name, agent.name);
    assert_eq!(admitted.fingerprint, agent.fingerprint);
    assert_eq!(admitted.not_after, agent.not_after);
    assert_eq!(admitted.peer, Some(peer()));
    assert_eq!(
        setup.entries().await,
        Vec::new(),
        "admitting writes nothing"
    );
}

#[sqlx::test(migrations = false)]
async fn a_certificate_no_agent_holds_is_refused_unrecorded(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let key = Ed25519Key::generate(&setup.random).unwrap();
    let stranger = AgentId::new_v7(at(T0), [9; 10]).unwrap();
    let issued = setup
        .ca
        .issue_agent(&key, stranger, TimeDelta::days(60), &setup.random, at(T0))
        .unwrap();

    let result = setup
        .admit(&Enrolled {
            id: stranger,
            name: AgentName::try_from("stranger").unwrap(),
            der: issued.der.to_vec(),
            fingerprint: fingerprint(&issued.der),
            not_after: issued.validity.not_after,
        })
        .await;

    refused(&result);
    assert_eq!(setup.entries().await, Vec::new());
}

#[sqlx::test(migrations = false)]
async fn a_revoked_certificate_is_refused_and_recorded_with_its_reason_agent_and_address(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    setup.revoke(agent.id).await;

    let result = setup.admit(&agent).await;

    refused(&result);
    let entry = the_entry(
        &setup.entries().await,
        &AuditAction::AGENT_CONNECT,
        AuditOutcome::Failure,
        agent.id,
    );
    assert_eq!(text(&entry, "reason").as_deref(), Some("revoked"));
    assert_eq!(
        text(&entry, "fingerprint"),
        Some(agent.fingerprint.to_string())
    );
}

#[sqlx::test(migrations = false)]
async fn a_certificate_expired_by_the_servers_clock_is_refused_and_recorded(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    setup.clock.set(agent.not_after);

    let result = setup.admit(&agent).await;

    refused(&result);
    let entry = the_entry(
        &setup.entries().await,
        &AuditAction::AGENT_CONNECT,
        AuditOutcome::Failure,
        agent.id,
    );
    assert_eq!(text(&entry, "reason").as_deref(), Some("expired"));
}

#[sqlx::test(migrations = false)]
async fn a_disabled_agents_unrevoked_certificate_is_refused_as_disabled(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    setup.disable(agent.id).await;

    let result = setup.admit(&agent).await;

    refused(&result);
    let entry = the_entry(
        &setup.entries().await,
        &AuditAction::AGENT_CONNECT,
        AuditOutcome::Failure,
        agent.id,
    );
    assert_eq!(text(&entry, "reason").as_deref(), Some("disabled"));
}

#[sqlx::test(migrations = false)]
async fn a_revoked_certificate_of_a_disabled_agent_is_recorded_as_revoked(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    setup.disable(agent.id).await;
    setup.revoke(agent.id).await;

    refused(&setup.admit(&agent).await);

    let entries = setup.entries().await;
    assert_eq!(text(&entries[0], "reason").as_deref(), Some("revoked"));
}

#[sqlx::test(migrations = false)]
async fn a_certificate_whose_san_names_another_agent_is_refused_as_a_san_mismatch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let other = AgentId::new_v7(at(T0), [2; 10]).unwrap();
    let agent = setup.enroll_named(1, "agent-1", other).await;

    let result = setup.admit(&agent).await;

    refused(&result);
    let entry = the_entry(
        &setup.entries().await,
        &AuditAction::AGENT_CONNECT,
        AuditOutcome::Failure,
        agent.id,
    );
    assert_eq!(text(&entry, "reason").as_deref(), Some("san_mismatch"));
}

#[sqlx::test(migrations = false)]
async fn an_agents_refusals_are_recorded_ten_times_a_day_and_then_only_logged(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    setup.revoke(agent.id).await;

    for _ in 0..11 {
        refused(&setup.admit(&agent).await);
        setup.clock.advance(Duration::from_secs(60));
    }
    let within = setup.entries().await.len();
    setup.clock.set(at(T0) + TimeDelta::hours(24));
    refused(&setup.admit(&agent).await);

    assert_eq!(within, 10);
    assert_eq!(
        setup.entries().await.len(),
        11,
        "the first one is a day old"
    );
}

/// P12.4: every refusal counts in the metrics by its reason, also past the
/// audit log's daily cap, which is what the counter is for (S30); a
/// certificate the CA signed that no agent holds counts as unknown.
#[sqlx::test(migrations = false)]
async fn every_refusal_counts_in_the_metrics_past_the_audit_cap_too(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let revoked = setup.enroll(1, "agent-1").await;
    setup.revoke(revoked.id).await;
    let key = Ed25519Key::generate(&setup.random).unwrap();
    let stranger = AgentId::new_v7(at(T0), [9; 10]).unwrap();
    let issued = setup
        .ca
        .issue_agent(&key, stranger, TimeDelta::days(60), &setup.random, at(T0))
        .unwrap();

    for _ in 0..12 {
        refused(&setup.admit(&revoked).await);
    }
    refused(
        &setup
            .admit(&Enrolled {
                id: stranger,
                name: AgentName::try_from("stranger").unwrap(),
                der: issued.der.to_vec(),
                fingerprint: fingerprint(&issued.der),
                not_after: issued.validity.not_after,
            })
            .await,
    );

    assert_eq!(setup.entries().await.len(), 10, "the cap records ten");
    let render = setup.metrics.render().text();
    let value = |reason: &str| {
        let series = format!("afkfleet_agent_connects_refused_total{{reason=\"{reason}\"}} ");
        render
            .lines()
            .find_map(|line| line.strip_prefix(series.as_str()))
            .map(str::to_owned)
    };
    assert_eq!(value("revoked").as_deref(), Some("12"), "{render}");
    assert_eq!(
        value("unknown_certificate").as_deref(),
        Some("1"),
        "{render}"
    );
    assert_eq!(value("disabled").as_deref(), Some("0"), "{render}");
}

#[sqlx::test(migrations = false)]
async fn two_refusals_racing_for_the_last_place_record_one(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    setup.revoke(agent.id).await;
    for _ in 0..9 {
        refused(&setup.admit(&agent).await);
    }

    let (first, second) = tokio::join!(setup.admit(&agent), setup.admit(&agent));

    refused(&first);
    refused(&second);
    assert_eq!(setup.entries().await.len(), 10);
}

// --- The hello ---------------------------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn an_accepted_hello_commits_agent_connect_with_the_certificate_the_version_and_the_capacity(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let admitted = setup.admit(&agent).await.unwrap();
    setup.clock.advance(Duration::from_secs(2));

    setup
        .connections
        .hello(
            &admitted,
            AgentCapacity::try_from(50_u32).unwrap(),
            &AgentVersion::try_from("0.1.0").unwrap(),
            &[],
        )
        .await
        .unwrap();

    let entry = the_entry(
        &setup.entries().await,
        &AuditAction::AGENT_CONNECT,
        AuditOutcome::Success,
        agent.id,
    );
    assert_eq!(
        text(&entry, "fingerprint"),
        Some(agent.fingerprint.to_string())
    );
    assert_eq!(text(&entry, "version").as_deref(), Some("0.1.0"));
    assert_eq!(text(&entry, "capacity").as_deref(), Some("50"));
    let row = setup.db.agents().find(agent.id).await.unwrap().unwrap();
    assert_eq!(row.capacity, Some(AgentCapacity::try_from(50_u32).unwrap()));
    assert_eq!(row.version, Some(AgentVersion::try_from("0.1.0").unwrap()));
    assert_eq!(row.last_seen_at, Some(at(T0) + TimeDelta::seconds(2)));
}

#[sqlx::test(migrations = false)]
async fn a_hellos_reports_are_stored_for_the_bots_assigned_to_its_agent_only(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let other = setup.enroll(2, "agent-2").await;
    let own = setup.bot(1, Some(agent.id)).await;
    let elsewhere = setup.bot(2, Some(other.id)).await;
    let unassigned = setup.bot(3, None).await;
    let admitted = setup.admit(&agent).await.unwrap();
    setup.clock.advance(Duration::from_secs(2));

    setup
        .connections
        .hello(
            &admitted,
            AgentCapacity::try_from(50_u32).unwrap(),
            &AgentVersion::try_from("0.1.0").unwrap(),
            &[paused(own), paused(elsewhere), paused(unassigned)],
        )
        .await
        .unwrap();

    assert_eq!(
        setup.last(own).await,
        Some(paused_at(at(T0) + TimeDelta::seconds(2)))
    );
    assert_eq!(setup.last(elsewhere).await, None);
    assert_eq!(setup.last(unassigned).await, None);
    the_entry(
        &setup.entries_of(&AuditAction::AGENT_CONNECT).await,
        &AuditAction::AGENT_CONNECT,
        AuditOutcome::Success,
        agent.id,
    );
}

#[sqlx::test(migrations = false)]
async fn a_hello_tells_the_sockets_its_agents_bots_after_its_commit_and_a_refused_one_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let other = setup.enroll(2, "agent-2").await;
    let mut own = vec![
        setup.bot(1, Some(agent.id)).await,
        setup.bot(2, Some(agent.id)).await,
    ];
    own.sort();
    setup.bot(3, Some(other.id)).await;
    let admitted = setup.admit(&agent).await.unwrap();
    let version = AgentVersion::try_from("0.1.0").unwrap();
    let hello = || {
        setup.connections.hello(
            &admitted,
            AgentCapacity::try_from(50_u32).unwrap(),
            &version,
            &[],
        )
    };

    hello().await.unwrap();
    let after_the_hello = (setup.heard.take(), setup.heard.once(&own));
    setup.revoke(agent.id).await;
    let refused_hello = hello().await;

    assert_eq!(after_the_hello.0, after_the_hello.1);
    refused(&refused_hello);
    assert_eq!(setup.heard.take(), [], "a refused hello's entry");
}

#[sqlx::test(migrations = false)]
async fn a_hellos_bots_it_wasnt_given_are_fenced_in_its_transaction(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let other = setup.enroll(2, "agent-2").await;
    let elsewhere = setup.bot(1, Some(other.id)).await;
    let unassigned = setup.bot(2, None).await;
    let unknown = BotId::new_v7(at(T0), [9; 10]).unwrap();
    let admitted = setup.admit(&agent).await.unwrap();

    setup
        .connections
        .hello(
            &admitted,
            AgentCapacity::try_from(50_u32).unwrap(),
            &AgentVersion::try_from("0.1.0").unwrap(),
            &[paused(elsewhere), paused(unassigned), paused(unknown)],
        )
        .await
        .unwrap();

    let mut fenced: Vec<_> = setup
        .db
        .bots()
        .fleet()
        .await
        .unwrap()
        .releases
        .iter()
        .map(|record| (record.bot, record.agent))
        .collect();
    fenced.sort();
    let mut expected = vec![(elsewhere, agent.id), (unassigned, agent.id)];
    expected.sort();
    assert_eq!(fenced, expected, "an unknown bot names no account to fence");
    let strays = setup.entries_of(&AuditAction::BOT_STRAY).await;
    assert_eq!(strays.len(), 2, "{strays:?}");
    let of = |bot: BotId| {
        strays
            .iter()
            .find(|entry| entry.target == Some(RecordedTarget::Known(AuditTarget::Bot(bot))))
            .unwrap()
    };
    for bot in [elsewhere, unassigned] {
        assert_eq!(of(bot).outcome, AuditOutcome::Failure);
        assert_eq!(of(bot).actor, None);
        assert_eq!(text(of(bot), "agent"), Some(agent.id.to_string()));
    }
    assert_eq!(
        text(of(elsewhere), "assigned_to"),
        Some(other.id.to_string())
    );
    assert_eq!(text(of(unassigned), "assigned_to"), None);
}

#[sqlx::test(migrations = false)]
async fn a_refused_hello_stores_no_report(_pool: SqlitePoolOptions, options: SqliteConnectOptions) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let own = setup.bot(1, Some(agent.id)).await;
    let unassigned = setup.bot(2, None).await;
    let admitted = setup.admit(&agent).await.unwrap();
    setup.revoke(agent.id).await;

    let result = setup
        .connections
        .hello(
            &admitted,
            AgentCapacity::try_from(50_u32).unwrap(),
            &AgentVersion::try_from("0.1.0").unwrap(),
            &[paused(own), paused(unassigned)],
        )
        .await;

    refused(&result);
    assert_eq!(setup.last(own).await, None);
    assert_eq!(setup.db.bots().fleet().await.unwrap().releases, []);
}

#[sqlx::test(migrations = false)]
async fn a_hello_after_the_certificate_was_revoked_is_refused_and_recorded(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let admitted = setup.admit(&agent).await.unwrap();
    setup.revoke(agent.id).await;

    let result = setup
        .connections
        .hello(
            &admitted,
            AgentCapacity::try_from(50_u32).unwrap(),
            &AgentVersion::try_from("0.1.0").unwrap(),
            &[],
        )
        .await;

    refused(&result);
    let entry = the_entry(
        &setup.entries().await,
        &AuditAction::AGENT_CONNECT,
        AuditOutcome::Failure,
        agent.id,
    );
    assert_eq!(text(&entry, "reason").as_deref(), Some("revoked"));
    let row = setup.db.agents().find(agent.id).await.unwrap().unwrap();
    assert_eq!(row.capacity, None, "nothing recorded");
}

#[sqlx::test(migrations = false)]
async fn a_hello_after_the_agent_was_disabled_is_refused(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let admitted = setup.admit(&agent).await.unwrap();
    setup.disable(agent.id).await;

    let result = setup
        .connections
        .hello(
            &admitted,
            AgentCapacity::try_from(50_u32).unwrap(),
            &AgentVersion::try_from("0.1.0").unwrap(),
            &[],
        )
        .await;

    refused(&result);
    let entries = setup.entries().await;
    assert_eq!(text(&entries[0], "reason").as_deref(), Some("disabled"));
}

#[sqlx::test(migrations = false)]
async fn a_hello_while_the_writer_is_held_is_busy_and_records_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with(
        options,
        DatabaseOptions::default().with_acquire_timeout(Duration::from_millis(300)),
    )
    .await;
    let agent = setup.enroll(1, "agent-1").await;
    let admitted = setup.admit(&agent).await.unwrap();
    let held = setup.db.write().await.unwrap();

    let result = setup
        .connections
        .hello(
            &admitted,
            AgentCapacity::try_from(50_u32).unwrap(),
            &AgentVersion::try_from("0.1.0").unwrap(),
            &[],
        )
        .await;
    drop(held);

    assert!(matches!(result, Err(AdmitError::Busy)), "{result:?}");
    assert_eq!(setup.entries().await, Vec::new());
}

#[sqlx::test(migrations = false)]
async fn a_hello_naming_another_agent_is_recorded_as_a_name_mismatch(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let admitted = setup.admit(&agent).await.unwrap();

    setup.connections.name_refused(&admitted).await;

    let entry = the_entry(
        &setup.entries().await,
        &AuditAction::AGENT_CONNECT,
        AuditOutcome::Failure,
        agent.id,
    );
    assert_eq!(text(&entry, "reason").as_deref(), Some("name_mismatch"));
}

// --- The end ------------------------------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn the_end_of_a_stream_records_its_reason_and_when_it_was_last_seen(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let admitted = setup.admit(&agent).await.unwrap();
    let connected_at = at(T0) + TimeDelta::seconds(1);
    let last_seen = at(T0) + TimeDelta::minutes(5);

    setup
        .connections
        .ended(
            &admitted,
            Ended {
                reason: StreamEnd::HeartbeatTimeout,
                connected_at,
                last_seen,
                held: Vec::new(),
            },
        )
        .await;

    let entry = the_entry(
        &setup.entries().await,
        &AuditAction::AGENT_DISCONNECT,
        AuditOutcome::Success,
        agent.id,
    );
    assert_eq!(text(&entry, "reason").as_deref(), Some("heartbeat_timeout"));
    assert_eq!(
        text(&entry, "connected_at").as_deref(),
        Some("2027-01-15T08:00:01.000Z")
    );
    let row = setup.db.agents().find(agent.id).await.unwrap().unwrap();
    assert_eq!(row.last_seen_at, Some(last_seen));
}

#[sqlx::test(migrations = false)]
async fn the_end_of_a_stream_stores_its_held_bots_reports_where_its_agent_still_runs_them(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let other = setup.enroll(2, "agent-2").await;
    let own = setup.bot(1, Some(agent.id)).await;
    let moved = setup.bot(2, Some(other.id)).await;
    let admitted = setup.admit(&agent).await.unwrap();
    let received = at(T0) + TimeDelta::minutes(4);

    setup
        .connections
        .ended(
            &admitted,
            Ended {
                reason: StreamEnd::HeartbeatTimeout,
                connected_at: at(T0),
                last_seen: at(T0) + TimeDelta::minutes(5),
                held: vec![(own, paused_at(received)), (moved, paused_at(received))],
            },
        )
        .await;

    assert_eq!(setup.last(own).await, Some(paused_at(received)));
    assert_eq!(setup.last(moved).await, None, "another agent's bot");
    the_entry(
        &setup.entries().await,
        &AuditAction::AGENT_DISCONNECT,
        AuditOutcome::Success,
        agent.id,
    );
}

#[sqlx::test(migrations = false)]
async fn the_end_of_a_stream_tells_the_sockets_its_agents_bots_after_its_commit(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let idle = setup.enroll(2, "agent-2").await;
    let own = setup.bot(1, Some(agent.id)).await;
    let setup = &setup;
    let ended = move |admitted: Admitted| async move {
        setup
            .connections
            .ended(
                &admitted,
                Ended {
                    reason: StreamEnd::Closed,
                    connected_at: at(T0),
                    last_seen: at(T0) + TimeDelta::minutes(1),
                    held: Vec::new(),
                },
            )
            .await;
    };

    ended(setup.admit(&agent).await.unwrap()).await;
    let after_its_end = (setup.heard.take(), setup.heard.once(&[own]));
    ended(setup.admit(&idle).await.unwrap()).await;

    assert_eq!(after_its_end.0, after_its_end.1);
    assert_eq!(setup.heard.take(), [], "an agent without bots");
}

#[test]
fn every_end_has_its_stable_name() {
    let names = [
        StreamEnd::Closed,
        StreamEnd::HeartbeatTimeout,
        StreamEnd::StreamError,
        StreamEnd::ProtocolError,
        StreamEnd::TooSlow,
        StreamEnd::Disabled,
        StreamEnd::CertificateRevoked,
        StreamEnd::CertificateExpired,
        StreamEnd::ServerShutdown,
    ]
    .map(|end| end.to_string());

    assert_eq!(
        names,
        [
            "closed",
            "heartbeat_timeout",
            "stream_error",
            "protocol_error",
            "too_slow",
            "disabled",
            "certificate_revoked",
            "certificate_expired",
            "server_shutdown",
        ]
    );
}

// --- Conflicts and the sweep (P10.5) ------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn a_conflict_is_recorded_with_both_ends_of_it(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    let admitted = setup.admit(&agent).await.unwrap();
    let refused = IpAddr::from([192, 0, 2, 30]);
    let other = CertFingerprint::from_digest([9; 32]);

    setup
        .connections
        .conflict(
            &admitted,
            Conflict {
                fingerprint: other,
                peer: Some(refused),
                refused_at: at(T0) + TimeDelta::seconds(2),
                connected_at: at(T0),
            },
        )
        .await;

    let entries = setup.entries().await;
    assert_eq!(entries.len(), 1, "{entries:?}");
    let entry = &entries[0];
    assert_eq!(entry.action, AuditAction::SECURITY_AGENT_IDENTITY_CONFLICT);
    assert_eq!(entry.outcome, AuditOutcome::Failure);
    assert_eq!(
        entry.target,
        Some(RecordedTarget::Known(AuditTarget::Agent(agent.id)))
    );
    assert_eq!(entry.actor, None);
    assert_eq!(entry.ip, Some(refused));
    assert_eq!(text(entry, "fingerprint"), Some(other.to_string()));
    assert_eq!(text(entry, "live_ip"), Some(peer().to_string()));
    assert_eq!(
        text(entry, "connected_at").as_deref(),
        Some("2027-01-15T08:00:00.000Z")
    );
    assert_eq!(
        text(entry, "refused_at").as_deref(),
        Some("2027-01-15T08:00:02.000Z")
    );
}

#[sqlx::test(migrations = false)]
async fn the_sweep_names_each_stream_whose_permission_ended_with_why(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let fine = setup.enroll(1, "agent-1").await;
    let revoked = setup.enroll(2, "agent-2").await;
    let disabled = setup.enroll(3, "agent-3").await;
    let expired = setup.enroll(4, "agent-4").await;
    setup.revoke(revoked.id).await;
    setup.host_disable(disabled.id).await;
    let unknown = LiveCertificate {
        agent: AgentId::new_v7(at(T0), [5; 10]).unwrap(),
        fingerprint: CertFingerprint::from_digest([5; 32]),
    };
    let live = |agent: &Enrolled| LiveCertificate {
        agent: agent.id,
        fingerprint: agent.fingerprint,
    };
    let streams = [live(&fine), live(&revoked), live(&disabled), unknown];

    let mut ended = setup.connections.sweep(&streams).await.unwrap();
    setup.clock.set(expired.not_after);
    // Revoked and expired by now, the disabled agent's end is still its
    // disable.
    let mut at_expiry = setup
        .connections
        .sweep(&[live(&expired), live(&disabled)])
        .await
        .unwrap();
    at_expiry.sort_by_key(|(agent, _)| *agent);

    ended.sort_by_key(|(agent, _)| *agent);
    let mut expected = vec![
        (revoked.id, PermissionEnd::CertificateRevoked),
        (disabled.id, PermissionEnd::Disabled),
        // A row that's gone admits nobody.
        (unknown.agent, PermissionEnd::CertificateRevoked),
    ];
    expected.sort_by_key(|(agent, _)| *agent);
    assert_eq!(ended, expected);
    let mut expected_at_expiry = vec![
        (expired.id, PermissionEnd::CertificateExpired),
        (disabled.id, PermissionEnd::Disabled),
    ];
    expected_at_expiry.sort_by_key(|(agent, _)| *agent);
    assert_eq!(at_expiry, expected_at_expiry);
}

#[sqlx::test(migrations = false)]
async fn a_sweep_that_cant_read_is_an_error(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let agent = setup.enroll(1, "agent-1").await;
    setup.db.close().await;

    let result = setup
        .connections
        .sweep(&[LiveCertificate {
            agent: agent.id,
            fingerprint: agent.fingerprint,
        }])
        .await;

    assert!(
        matches!(result, Err(AdmitError::Internal(_) | AdmitError::Busy)),
        "{result:?}"
    );
}

#[sqlx::test(migrations = false)]
async fn a_stream_whose_rows_cant_be_read_is_skipped_and_the_sweep_goes_on(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let broken = setup.enroll(1, "agent-1").await;
    let revoked = setup.enroll(2, "agent-2").await;
    setup.revoke(broken.id).await;
    setup.revoke(revoked.id).await;
    // A name that doesn't read back as an agent's: the row is corrupt.
    let id = broken.id.as_uuid().hyphenated().to_string();
    sqlx::query!("UPDATE agents SET name = '.hidden' WHERE id = ?", id)
        .execute(setup.db.write_pool())
        .await
        .unwrap();
    let live = |agent: &Enrolled| LiveCertificate {
        agent: agent.id,
        fingerprint: agent.fingerprint,
    };

    let ended = setup
        .connections
        .sweep(&[live(&broken), live(&revoked)])
        .await
        .unwrap();

    assert_eq!(ended, vec![(revoked.id, PermissionEnd::CertificateRevoked)]);
}

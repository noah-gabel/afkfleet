//! `GET /audit` (Plan.md P11.9, Appendix B; ADR-0020, S47, S48, R64–R66):
//! every entry, newest first, for Admins and the Owner, each as the log
//! stores it; everyone else refused; the query's rules; the limit; and a
//! read that writes nothing and tells the sockets nothing.

use core::num::NonZeroU32;

use chrono::TimeDelta;
use fleet_core::audit::{AuditAction, AuditMetadata, AuditOutcome, AuditTarget};
use fleet_core::authz::Role;
use fleet_core::id::{AgentId, BotId, EnrollmentTokenId, InviteId, SessionId};
use fleet_server::config::{Rate, RateLimitConfig};
use fleet_server::ports::audit::NewAuditEntry;
use fleet_server::ports::store::Store as _;
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::support::{Options, Person, Setup, T0, at, redacted, setup, setup_with};

const AUDIT: &str = "/api/v1/audit";

impl Setup {
    /// Records `entry` as it stands.
    async fn record(&self, entry: NewAuditEntry) -> i64 {
        let tx = self.db.write().await.unwrap();
        tx.commit(entry).await.unwrap().get()
    }

    /// The log's IDs, newest first, as the store lists them.
    async fn audit_ids(&self) -> Vec<i64> {
        self.audit()
            .await
            .iter()
            .map(|entry| entry.id.get())
            .collect()
    }
}

/// The IDs a page answered, in its order.
fn ids(page: &Value) -> Vec<i64> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_i64().unwrap())
        .collect()
}

#[sqlx::test(migrations = false)]
async fn admins_and_the_owner_page_through_every_entry_newest_first(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    let owner = setup.person(3, "owner", Role::Owner).await;
    let all = setup.audit_ids().await;
    let newest = all[..2].to_vec();

    let first = setup
        .get(&format!("{AUDIT}?limit=2"), Some(&admin.token))
        .await;
    let rest = setup
        .get(
            &format!("{AUDIT}?before={}&limit=100", newest[1]),
            Some(&owner.token),
        )
        .await;

    assert_eq!(first.status, 200, "{}", first.text);
    assert_eq!(ids(&first.body), newest);
    assert_eq!(first.body["next"], json!(newest[1]));
    assert_eq!(rest.status, 200, "{}", rest.text);
    assert_eq!(ids(&rest.body), all[2..]);
    assert!(rest.body.get("next").is_none(), "{}", rest.text);
}

/// A page that ends exactly at the oldest entry names no next page: the
/// one more read finds nothing older (R64).
#[sqlx::test(migrations = false)]
async fn a_full_last_page_names_no_next_page(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    let all = setup.audit_ids().await;

    let whole = setup
        .get(&format!("{AUDIT}?limit={}", all.len()), Some(&admin.token))
        .await;

    assert_eq!(whole.status, 200, "{}", whole.text);
    assert_eq!(ids(&whole.body), all);
    assert!(whole.body.get("next").is_none(), "{}", whole.text);
}

#[sqlx::test(migrations = false)]
async fn a_member_may_not_read_the_audit_log(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let member = setup.person(4, "member", Role::Member).await;

    let seen = setup.get(AUDIT, Some(&member.token)).await;

    assert_eq!(seen.status, 403, "{}", seen.text);
    assert_eq!(seen.code(), "forbidden");
}

#[sqlx::test(migrations = false)]
async fn without_credentials_the_audit_log_is_401(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;

    let seen = setup.get(AUDIT, None).await;

    assert_eq!(seen.status, 401, "{}", seen.text);
}

#[sqlx::test(migrations = false)]
async fn a_query_that_doesnt_parse_is_400_and_a_limit_or_cursor_out_of_range_422(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;

    let mut seen = Vec::new();
    for query in [
        "before=nonsense",
        "action=auth.login",
        "limit=0",
        "limit=101",
        "before=0",
    ] {
        seen.push(
            setup
                .get(&format!("{AUDIT}?{query}"), Some(&admin.token))
                .await,
        );
    }

    let statuses: Vec<u16> = seen.iter().map(|seen| seen.status).collect();
    assert_eq!(statuses, [400, 400, 422, 422, 422]);
}

#[sqlx::test(migrations = false)]
async fn reading_the_audit_log_spends_the_users_limit(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup_with(
        options,
        Options {
            limits: RateLimitConfig {
                per_user: Rate::per_second(NonZeroU32::MIN, NonZeroU32::MIN),
                ..RateLimitConfig::default()
            },
            ..Options::default()
        },
    )
    .await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    assert_eq!(setup.get(AUDIT, Some(&admin.token)).await.status, 200);

    let seen = setup.get(AUDIT, Some(&admin.token)).await;

    assert_eq!(seen.status, 429, "{}", seen.text);
}

/// Four entries, as the newest page shows them to an Admin: an Admin
/// disabling a Member, with its IP, target and details; a bot's new server;
/// an agent's refused connect with its IP and reason; and the retention's
/// summary, the server's own, with no actor, IP or target.
#[sqlx::test(migrations = false)]
async fn each_entry_shows_what_the_log_stores_and_the_servers_own_has_no_actor_ip_or_target(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    let member = setup.person(3, "member", Role::Member).await;
    let bot = BotId::new_v7(at(T0), [5; 10]).unwrap();
    let agent = AgentId::new_v7(at(T0), [6; 10]).unwrap();
    setup
        .record(
            NewAuditEntry::new(
                at(T0 + 500),
                AuditAction::USER_SET_DISABLED,
                AuditOutcome::Success,
            )
            .actor(admin.id)
            .ip("192.0.2.10".parse().unwrap())
            .target(AuditTarget::User(member.id))
            .metadata(
                AuditMetadata::new()
                    .flag("disabled", true)
                    .unwrap()
                    .int("sessions_revoked", 2)
                    .unwrap(),
            ),
        )
        .await;
    setup
        .record(
            NewAuditEntry::new(
                at(T0 + 1000),
                AuditAction::BOT_SET_SERVER,
                AuditOutcome::Success,
            )
            .actor(admin.id)
            .ip("192.0.2.10".parse().unwrap())
            .target(AuditTarget::Bot(bot))
            .metadata(
                AuditMetadata::new()
                    .text("server_host", "play.example.com")
                    .unwrap()
                    .int("server_port", 25565)
                    .unwrap(),
            ),
        )
        .await;
    setup
        .record(
            NewAuditEntry::new(
                at(T0 + 2000),
                AuditAction::AGENT_CONNECT,
                AuditOutcome::Failure,
            )
            .ip("2001:db8::7".parse().unwrap())
            .target(AuditTarget::Agent(agent))
            .metadata(AuditMetadata::new().text("reason", "expired").unwrap()),
        )
        .await;
    setup
        .record(
            NewAuditEntry::new(
                at(T0 + 3000),
                AuditAction::RETENTION_PURGE,
                AuditOutcome::Success,
            )
            .metadata(
                AuditMetadata::new()
                    .time("since", at(T0) - TimeDelta::hours(1))
                    .unwrap()
                    .int("chat_by_age", 1200)
                    .unwrap(),
            ),
        )
        .await;

    let seen = setup
        .get(&format!("{AUDIT}?limit=4"), Some(&admin.token))
        .await;

    assert_eq!(seen.status, 200, "{}", seen.text);
    let purge = &seen.body["items"][0];
    assert!(
        purge.get("actor").is_none() && purge.get("ip").is_none() && purge.get("target").is_none(),
        "{purge}"
    );
    let mut page = redacted(
        &seen.body,
        &[
            (admin.id.to_string(), "admin"),
            (member.id.to_string(), "member"),
            (bot.to_string(), "bot-5"),
            (agent.to_string(), "agent-6"),
        ],
    );
    // The IDs are the log's rows: in order, but not pinned.
    for item in page["items"].as_array_mut().unwrap() {
        item["id"] = json!("[row]");
    }
    page["next"] = json!("[row]");
    insta::with_settings!({ sort_maps => true }, {
        insta::assert_json_snapshot!("audit_page", page);
    });
}

/// Entries naming an invite, an enrollment token and a session that no
/// longer exist (deleted, or never there): each lists as it is.
#[sqlx::test(migrations = false)]
async fn an_entry_naming_a_deleted_invite_token_or_session_still_lists(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let owner = setup.person(3, "owner", Role::Owner).await;
    let invite = InviteId::new_v7(at(T0), [7; 10]).unwrap();
    let token = EnrollmentTokenId::new_v7(at(T0), [8; 10]).unwrap();
    let session = SessionId::new_v7(at(T0), [9; 10]).unwrap();
    for (action, target) in [
        (AuditAction::INVITE_REVOKE, AuditTarget::Invite(invite)),
        (
            AuditAction::ENROLLMENT_TOKEN_CREATE,
            AuditTarget::EnrollmentToken(token),
        ),
        (AuditAction::SESSION_REVOKE, AuditTarget::Session(session)),
    ] {
        setup
            .record(
                NewAuditEntry::new(at(T0), action, AuditOutcome::Success)
                    .actor(owner.id)
                    .target(target),
            )
            .await;
    }

    let seen = setup
        .get(&format!("{AUDIT}?limit=3"), Some(&owner.token))
        .await;

    assert_eq!(seen.status, 200, "{}", seen.text);
    let targets: Vec<&Value> = seen.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| &item["target"])
        .collect();
    assert_eq!(
        targets,
        [
            &json!({ "kind": "session", "id": session.to_string() }),
            &json!({ "kind": "enrollment_token", "id": token.to_string() }),
            &json!({ "kind": "invite", "id": invite.to_string() }),
        ]
    );
}

/// A row only a newer server would write: an action, a target kind and
/// metadata values this version doesn't know. The page still answers, the
/// names as their text and each value as text.
#[sqlx::test(migrations = false)]
async fn names_and_values_only_a_newer_server_records_list_as_text(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    sqlx::query!(
        r#"INSERT INTO audit_log (at, action, target_type, target_id, outcome, metadata_json)
           VALUES ('2027-01-15T08:00:05.000Z', 'agent.teleport', 'planet',
                   '018bcfe5-6800-7cdc-8dcd-cdcdcdcd0009', 'success',
                   '{"depth": 1.5, "far": 9007199254740993, "nested": {"a": 1}}')"#
    )
    .execute(setup.db.write_pool())
    .await
    .unwrap();

    let seen = setup
        .get(&format!("{AUDIT}?limit=1"), Some(&admin.token))
        .await;

    assert_eq!(seen.status, 200, "{}", seen.text);
    let entry = &seen.body["items"][0];
    assert_eq!(entry["action"], json!("agent.teleport"));
    assert_eq!(entry["target"]["kind"], json!("planet"));
    assert_eq!(
        entry["metadata"],
        json!([
            { "key": "depth", "text": "1.5" },
            { "key": "far", "text": "9007199254740993" },
            { "key": "nested", "text": "{\"a\":1}" },
        ])
    );
}

/// The second-newest entry no longer reads back (its time changed outside
/// the server): every page around it answers 200, its ID is in its page's
/// `unreadable`, the pages chain to the oldest entry, and no body holds the
/// stored value (ADR-0020, S52).
#[sqlx::test(migrations = false)]
async fn an_entry_that_doesnt_read_back_lists_by_its_id_and_the_pages_go_on_past_it(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    const BROKEN_AT: &str = "2027-13-45T08:00:00.000Z";
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    let all = setup.audit_ids().await;
    let broken = all[1];
    sqlx::query!(
        "UPDATE audit_log SET at = ? WHERE id = ?",
        BROKEN_AT,
        broken
    )
    .execute(setup.db.write_pool())
    .await
    .unwrap();

    let mut listed = Vec::new();
    let mut unreadable = Vec::new();
    let mut next = None::<i64>;
    for _ in 0..all.len() {
        let query = next.map_or(String::new(), |before| format!("&before={before}"));
        let seen = setup
            .get(&format!("{AUDIT}?limit=2{query}"), Some(&admin.token))
            .await;
        assert_eq!(seen.status, 200, "{}", seen.text);
        assert!(!seen.text.contains("2027-13-45"), "{}", seen.text);
        let skipped: Vec<i64> = seen.body["unreadable"]
            .as_array()
            .unwrap()
            .iter()
            .map(|id| id.as_i64().unwrap())
            .collect();
        listed.extend(ids(&seen.body));
        listed.extend(&skipped);
        unreadable.extend(skipped);
        next = seen.body.get("next").map(|next| next.as_i64().unwrap());
        if next.is_none() {
            break;
        }
    }

    listed.sort_unstable_by(|a, b| b.cmp(a));
    assert_eq!(listed, all, "every entry, each once");
    assert_eq!(unreadable, [broken]);
    assert_eq!(next, None, "the last page was reached");
}

/// Reading the log twice, the second within the session's touch minute:
/// the second commits nothing and puts nothing on the bus (ADR-0020, F's
/// note from D2).
#[sqlx::test(migrations = false)]
async fn reading_the_audit_log_writes_nothing_and_tells_the_sockets_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let admin: Person = setup.person(2, "admin", Role::Admin).await;
    assert_eq!(setup.get(AUDIT, Some(&admin.token)).await.status, 200);
    let mut bus = setup.events.subscribe();
    let commits = *setup.db.commits().borrow();

    let seen = setup.get(AUDIT, Some(&admin.token)).await;

    assert_eq!(seen.status, 200, "{}", seen.text);
    assert_eq!(*setup.db.commits().borrow(), commits);
    assert!(bus.try_recv().is_err());
}

// The filter by target (ADR-0020, U78, S89).

impl Setup {
    /// An entry about `target`, recorded `millis` after `T0`.
    async fn about(&self, target: AuditTarget, millis: i64) -> i64 {
        self.record(
            NewAuditEntry::new(
                at(T0 + millis),
                AuditAction::BOT_START,
                AuditOutcome::Success,
            )
            .target(target),
        )
        .await
    }
}

/// Bot `n` as a target.
fn bot(n: u8) -> AuditTarget {
    AuditTarget::Bot(BotId::new_v7(at(T0), [n; 10]).unwrap())
}

/// The query that narrows the log to `target`.
fn only(target: AuditTarget) -> String {
    format!("target_kind={}&target_id={}", target.kind(), target.id())
}

#[sqlx::test(migrations = false)]
async fn a_filter_lists_only_that_targets_entries_and_chains_its_pages(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    let oldest = setup.about(bot(5), 100).await;
    setup.about(bot(6), 200).await;
    let middle = setup.about(bot(5), 300).await;
    setup.about(bot(6), 400).await;
    let newest = setup.about(bot(5), 500).await;
    let query = only(bot(5));

    let first = setup
        .get(&format!("{AUDIT}?{query}&limit=2"), Some(&admin.token))
        .await;
    assert_eq!(first.status, 200, "{}", first.text);
    let before = first.body["next"].as_i64().unwrap();
    let second = setup
        .get(
            &format!("{AUDIT}?{query}&limit=2&before={before}"),
            Some(&admin.token),
        )
        .await;

    assert_eq!(ids(&first.body), [newest, middle]);
    assert_eq!(before, middle);
    assert_eq!(second.status, 200, "{}", second.text);
    assert_eq!(ids(&second.body), [oldest]);
    assert_eq!(second.body.get("next"), None);
}

#[sqlx::test(migrations = false)]
async fn a_full_last_filtered_page_names_no_next_though_other_targets_are_older(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    setup.about(bot(6), 100).await;
    let only_one = setup.about(bot(5), 200).await;

    let seen = setup
        .get(
            &format!("{AUDIT}?{}&limit=1", only(bot(5))),
            Some(&admin.token),
        )
        .await;

    assert_eq!(seen.status, 200, "{}", seen.text);
    assert_eq!(ids(&seen.body), [only_one]);
    assert_eq!(seen.body.get("next"), None, "{}", seen.text);
}

#[sqlx::test(migrations = false)]
async fn an_unreadable_entry_under_the_target_lists_by_id_and_another_targets_never_appears(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    const BROKEN_AT: &str = "2027-13-45T08:00:00.000Z";
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    let oldest = setup.about(bot(5), 100).await;
    let broken = setup.about(bot(5), 200).await;
    let other_broken = setup.about(bot(6), 300).await;
    let newest = setup.about(bot(5), 400).await;
    for id in [broken, other_broken] {
        sqlx::query!("UPDATE audit_log SET at = ? WHERE id = ?", BROKEN_AT, id)
            .execute(setup.db.write_pool())
            .await
            .unwrap();
    }

    let seen = setup
        .get(
            &format!("{AUDIT}?{}&limit=3", only(bot(5))),
            Some(&admin.token),
        )
        .await;

    assert_eq!(seen.status, 200, "{}", seen.text);
    assert_eq!(ids(&seen.body), [newest, oldest]);
    assert_eq!(seen.body["unreadable"], json!([broken]));
    assert_eq!(seen.body.get("next"), None, "{}", seen.text);
}

/// The filter reads the target's columns as stored: a row whose target was
/// changed leaves the filtered view, and the full log still shows it (S89).
#[sqlx::test(migrations = false)]
async fn a_row_whose_target_was_changed_leaves_the_filter_and_stays_in_the_full_log(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    let changed = setup.about(bot(5), 100).await;
    let other = bot(6).id().to_string();
    sqlx::query!(
        "UPDATE audit_log SET target_id = ? WHERE id = ?",
        other,
        changed
    )
    .execute(setup.db.write_pool())
    .await
    .unwrap();

    let filtered = setup
        .get(&format!("{AUDIT}?{}", only(bot(5))), Some(&admin.token))
        .await;
    let full = setup.get(AUDIT, Some(&admin.token)).await;

    assert_eq!(filtered.status, 200, "{}", filtered.text);
    assert_eq!(ids(&filtered.body), Vec::<i64>::new());
    assert!(ids(&full.body).contains(&changed));
}

#[sqlx::test(migrations = false)]
async fn a_kind_this_version_doesnt_know_filters_by_its_text(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    const PLANET: &str = "018bcfe5-6800-7cdc-8dcd-cdcdcdcd0009";
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    sqlx::query!(
        "INSERT INTO audit_log (at, action, target_type, target_id, outcome)
         VALUES ('2027-01-15T08:00:05.000Z', 'agent.teleport', 'planet', ?, 'success')",
        PLANET
    )
    .execute(setup.db.write_pool())
    .await
    .unwrap();

    let seen = setup
        .get(
            &format!("{AUDIT}?target_kind=planet&target_id={PLANET}"),
            Some(&admin.token),
        )
        .await;

    assert_eq!(seen.status, 200, "{}", seen.text);
    assert_eq!(seen.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(seen.body["items"][0]["target"]["kind"], json!("planet"));
}

#[sqlx::test(migrations = false)]
async fn a_target_query_half_given_or_malformed_is_422(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    const ID: &str = "018bcfe5-6800-7cdc-8dcd-cdcdcdcd0009";
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;
    let upper = ID.to_uppercase();
    let simple = ID.replace('-', "");

    let mut seen = Vec::new();
    for query in [
        "target_kind=bot".to_owned(),
        format!("target_id={ID}"),
        format!("target_kind=&target_id={ID}"),
        format!("target_kind=Not-A-Kind&target_id={ID}"),
        format!("target_kind={}&target_id={ID}", "k".repeat(65)),
        "target_kind=bot&target_id=".to_owned(),
        "target_kind=bot&target_id=nonsense".to_owned(),
        format!("target_kind=bot&target_id={upper}"),
        format!("target_kind=bot&target_id={simple}"),
    ] {
        seen.push(
            setup
                .get(&format!("{AUDIT}?{query}"), Some(&admin.token))
                .await,
        );
    }
    let twice = setup
        .get(
            &format!("{AUDIT}?target_kind=bot&target_kind=bot&target_id={ID}"),
            Some(&admin.token),
        )
        .await;

    for one in &seen {
        assert_eq!(one.status, 422, "{}", one.text);
    }
    assert_eq!(twice.status, 400, "{}", twice.text);
}

#[sqlx::test(migrations = false)]
async fn an_unknown_target_is_an_empty_200(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let admin = setup.person(2, "admin", Role::Admin).await;

    let seen = setup
        .get(&format!("{AUDIT}?{}", only(bot(9))), Some(&admin.token))
        .await;

    assert_eq!(seen.status, 200, "{}", seen.text);
    assert_eq!(
        seen.body,
        json!({ "items": [], "unreadable": [] }),
        "{}",
        seen.text
    );
}

#[sqlx::test(migrations = false)]
async fn a_member_may_not_filter_the_audit_log_and_without_credentials_it_is_401(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = setup(options).await;
    let member = setup.person(2, "member", Role::Member).await;
    let path = format!("{AUDIT}?{}", only(bot(5)));

    let refused = setup.get(&path, Some(&member.token)).await;
    let nobody = setup.get(&path, None).await;

    assert_eq!(refused.status, 403, "{}", refused.text);
    assert_eq!(nobody.status, 401, "{}", nobody.text);
}

/// `text` with every run of whitespace as one space, as SQL reads it.
fn normalised(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 0007's index would read and sort all of a target's rows for each page.
/// `query!` takes only a literal, so the port and this test can't share the
/// text, and an `EXPLAIN` of the port's text at run time would need raw SQL. So
/// the test reads the port's source and requires the clause that picks the
/// plan to be the one it EXPLAINs (ADR-0020, R183).
#[sqlx::test(migrations = false)]
async fn a_targets_page_walks_its_index_without_sorting(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    const CLAUSE: &str = "FROM audit_log WHERE target_type = ? AND target_id = ? AND id < ? \
                          ORDER BY id DESC LIMIT ?";
    let setup = setup(options).await;
    let port = normalised(include_str!("../../src/infra/sqlite/audit.rs"));
    let (_, from_the_port) = port.split_once("fn list_for_target").unwrap();
    let (the_ports_query, _) = from_the_port.split_once(".fetch_all").unwrap();
    assert!(
        the_ports_query.contains(&format!("metadata_json {CLAUSE}")),
        "{the_ports_query}"
    );
    assert!(
        normalised(include_str!("audit.rs")).contains(&format!("metadata_json {CLAUSE}")),
        "this test EXPLAINs another clause than the port's"
    );

    let plan = sqlx::query!(
        "EXPLAIN QUERY PLAN
         SELECT id, at, actor_user_id, actor_ip, action, target_type, target_id, outcome,
                metadata_json
         FROM audit_log WHERE target_type = ? AND target_id = ? AND id < ?
         ORDER BY id DESC LIMIT ?",
        "bot",
        "id",
        1_i64,
        1_i64
    )
    .fetch_all(setup.db.write_pool())
    .await
    .unwrap();

    let details: Vec<String> = plan.into_iter().filter_map(|row| row.detail).collect();
    assert_eq!(details.len(), 1, "{details:?}");
    assert!(details[0].contains("audit_log_target_id"), "{details:?}");
    assert!(!details[0].contains("TEMP B-TREE"), "{details:?}");
}

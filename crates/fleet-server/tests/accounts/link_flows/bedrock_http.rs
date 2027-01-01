//! The route that links a Bedrock account (P18.56; ADR-0074), through
//! serve's own app: who it's there for, and that nobody else learns of it.
//! What the flow behind it does is [`bedrock`](super::bedrock)'s, and what
//! every start answers the Java route's tests'.
//!
//! The sign-in, its keys and the record's seal are wired in every server, so
//! what these tests call off is off through the configuration alone.

use core::num::NonZeroU32;
use core::time::Duration;
use std::sync::Arc;

use axum::http::Method;
use fleet_core::account::AccountStatus;
use fleet_core::audit::AuditAction;
use fleet_core::authz::Role;
use fleet_core::id::LinkFlowId;
use fleet_core::placement::BedrockServers;
use fleet_server::app::link_flows::LinkFlowStatus;
use fleet_server::config::{
    AccountsConfig, BedrockConfig, LinkFlowLimits, Rate, RateLimitConfig, ServerConfig,
};
use fleet_server::http::rate_limit::RateLimits;
use fleet_server::http::router::api_routes;
use fleet_server::http::routes::Routes;
use fleet_server::ports::msauth::Failure;
use fleet_testkit::system::ManualClock;
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tempfile::TempDir;

use super::approval;
use crate::support::bedrock::{Token, bedrock_session};
use crate::support::http::{HttpSetup, Person, Seen, config};
use crate::support::link::USER_CODE;
use crate::support::msauth::{Script, device_flow, gated};
use crate::support::service::{DAY, T0, at, bounded, xuid};

const LINK: &str = "/accounts/link/bedrock";

/// `[bedrock]` with one server on its list, on or off.
fn bedrock(enabled: bool) -> BedrockConfig {
    BedrockConfig {
        enabled,
        servers: BedrockServers::try_new(&["play.example.com"]).unwrap(),
    }
}

/// A host that allows Bedrock accounts, with these limits.
async fn limited(options: SqliteConnectOptions, limits: &RateLimitConfig) -> HttpSetup {
    let config = ServerConfig {
        bedrock: bedrock(true),
        ..config(limits, AccountsConfig::default(), None)
    };
    HttpSetup::on(options, config, None).await
}

/// An empty database `name` in `dir`.
fn database(dir: &TempDir, name: &str) -> SqliteConnectOptions {
    let file = dir.path().join(format!("{name}.db"));
    std::fs::File::create_new(&file).unwrap();
    SqliteConnectOptions::new().filename(&file)
}

/// Scripts the next Bedrock start; its code expires 15 minutes after T0.
fn script_start(setup: &HttpSetup, code: &str) {
    setup.bedrock.script_start(Script::Answer(Ok(device_flow(
        code,
        USER_CODE,
        at(T0 + 900_000),
    ))));
}

/// The flow a start answered.
fn flow_of(seen: &Seen) -> LinkFlowId {
    assert_eq!(seen.status, 201, "{}", seen.text);
    seen.body["flow_id"].as_str().unwrap().parse().unwrap()
}

/// The flow `id`'s status once it ended; fails the test after 10 seconds.
async fn ended(setup: &HttpSetup, id: LinkFlowId) -> LinkFlowStatus {
    bounded(async {
        loop {
            match setup.link_flows.status(id).map(|view| view.status) {
                Some(LinkFlowStatus::Waiting { .. } | LinkFlowStatus::Finishing) | None => {}
                Some(status) => return status,
            }
            tokio::task::yield_now().await;
        }
    })
    .await
}

/// Without `[bedrock] enabled` nobody finds the route, the Owner as little
/// as a Member, whatever else the section says: the answer is the one a path
/// that isn't there gets. Nothing is asked, drawn or recorded.
#[tokio::test]
async fn while_bedrock_is_off_the_route_isnt_there_for_anybody() {
    let dir = TempDir::new().unwrap();

    for (name, off) in [
        ("default", BedrockConfig::default()),
        ("off", bedrock(false)),
    ] {
        let setup = HttpSetup::with_bedrock(database(&dir, name), off).await;
        for (n, role) in [(1, Role::Member), (2, Role::Admin), (3, Role::Owner)] {
            let by = setup.person(n, role).await;

            let seen = setup.start_bedrock_link(&by).await;
            let nowhere = setup.api(Method::POST, "/nowhere", &by, None).await;
            let me = setup.api(Method::GET, "/me", &by, None).await;

            assert_eq!(seen.status, 404, "{role:?}: {}", seen.text);
            assert_eq!(
                seen.body_without_request_id(),
                nowhere.body_without_request_id(),
                "{role:?}"
            );
            assert_eq!(seen.retry_after, None, "{role:?}");
            assert_eq!(me.status, 200, "{role:?}: {}", me.text);
            assert!(!me.text.contains("bedrock"), "{role:?}: {}", me.text);
        }
        assert_eq!(setup.bedrock.calls(), []);
        assert_eq!(setup.keys.devices(), []);
        let starts = setup.entries(&AuditAction::ACCOUNT_START_LINK).await;
        assert_eq!(starts.len(), 0);
    }
}

/// An Admin and the Owner link one, from the code to the account's page.
#[sqlx::test(migrations = false)]
async fn an_admin_and_the_owner_link_one_where_the_host_allows_it(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::with_bedrock(options, bedrock(true)).await;

    for (n, role, status) in [(1, Role::Admin, "pending"), (2, Role::Owner, "active")] {
        let by = setup.person(n, role).await;
        let other = setup.person(n + 4, Role::Admin).await;
        let mut wait = setup.pace.hold_next();
        setup.bedrock.script_poll(Script::Answer(Ok(approval(n))));
        setup
            .bedrock
            .script_session(Script::Answer(Ok(bedrock_session("session", at(T0 + DAY)))));
        setup.bedrock.script_token(Script::Answer(Ok(Token::of(
            xuid(n),
            "Afk Bot#1234",
            at(T0 + DAY),
        ))));
        script_start(&setup, "device-code");

        let me = setup.api(Method::GET, "/me", &by, None).await;
        let started = setup.start_bedrock_link(&by).await;
        let flow = flow_of(&started);
        wait.entered().await;
        let waiting = setup.status(&by, &flow.to_string()).await;
        let anothers = setup.status(&other, &flow.to_string()).await;
        wait.release();
        ended(&setup, flow).await;
        let linked = setup.status(&by, &flow.to_string()).await;

        assert_eq!(me.body["may_link_bedrock"], true, "{role:?}");
        assert_eq!(started.body["user_code"], USER_CODE);
        assert_eq!(waiting.body["status"], "waiting", "{}", waiting.text);
        assert_eq!(anothers.status, 404, "{}", anothers.text);
        assert_eq!(linked.body["status"], "linked", "{}", linked.text);
        assert_eq!(linked.body["name"], "Afk Bot#1234");
        let id = linked.body["account_id"].as_str().unwrap();
        let account = setup
            .api(Method::GET, &format!("/accounts/{id}"), &by, None)
            .await;
        assert_eq!(account.body["edition"], "bedrock", "{}", account.text);
        assert_eq!(account.body["status"], status, "{}", account.text);
        for seen in [&started, &waiting, &linked, &account] {
            assert!(!seen.text.contains(&xuid(n).to_string()), "{}", seen.text);
        }
    }
}

// --- What a Member learns -----------------------------------------------------------

/// The caller's own things in a [`Member`]'s world.
const ACCOUNT: u8 = 10;
const JAVA: u8 = 11;

/// A host with one Member on it, who owns a Bedrock account from before their
/// demotion, its bot, and a Java account with one.
struct Member {
    setup: HttpSetup,
    me: Person,
    friend: Person,
    account: String,
    java: String,
    bot: String,
}

impl Member {
    async fn on(dir: &TempDir, enabled: bool) -> Self {
        let name = if enabled { "on" } else { "off" };
        let setup = HttpSetup::with_bedrock(database(dir, name), bedrock(enabled)).await;
        let me = setup.person(1, Role::Member).await;
        let friend = setup.person(2, Role::Member).await;
        let account = setup
            .add_bedrock_account(me.id, ACCOUNT, "Afk Bot#1234", AccountStatus::Active)
            .await;
        let java = setup
            .add_account(me.id, JAVA, Some(AccountStatus::Active))
            .await;
        let bot = setup.add_bot(account, ACCOUNT).await;
        setup.add_bot(java, JAVA).await;
        Self {
            setup,
            me,
            friend,
            account: account.to_string(),
            java: java.to_string(),
            bot: bot.to_string(),
        }
    }

    /// What `method` to `path` is answered, in a session of its own and with
    /// a fresh allowance, without the request's ID.
    async fn answer(&self, method: &Method, path: &str, body: Option<Value>) -> (u16, Value) {
        self.setup.clock.advance(Duration::from_mins(1));
        let me = self.setup.session_of(self.me.id, Role::Member).await;
        if path == "/accounts/link" {
            self.setup
                .fake
                .script_start(Script::Answer(Err(Failure::TimedOut)));
        }
        let seen = self
            .setup
            .api(method.clone(), path, &me, body.clone())
            .await;
        (seen.status, seen.body_without_request_id())
    }
}

/// The path `template` about the Member's own things.
fn path_of(member: &Member, template: &str) -> String {
    let id = if template.starts_with("/bots") {
        &member.bot
    } else {
        &member.account
    };
    template
        .replace("{id}", id)
        .replace("{user}", &member.friend.id.to_string())
        .replace("{flow_id}", &member.java)
}

/// Every route the server has, asked by a Member on a host that allows
/// Bedrock accounts and on one that doesn't, answers them word for word the
/// same: about the Bedrock account they still own, too.
#[tokio::test]
async fn no_route_tells_a_member_whether_the_host_allows_bedrock() {
    let dir = TempDir::new().unwrap();
    let on = Member::on(&dir, true).await;
    let off = Member::on(&dir, false).await;
    let clock = Arc::new(ManualClock::new(at(T0)));
    let limits = RateLimits::new(&RateLimitConfig::default(), clock);
    let routes = api_routes(Routes::new(&limits));
    let listed = json!({ "server_address": "play.example.com" });
    let share = json!({ "username": "user2", "level": "view" });
    let mut asked = vec![
        (Method::POST, LINK.to_owned(), None),
        (Method::GET, LINK.to_owned(), None),
        (Method::PATCH, "/bots/{id}".to_owned(), Some(listed)),
        (
            Method::POST,
            "/accounts/{id}/grants".to_owned(),
            Some(share),
        ),
    ];
    let mut entries: Vec<_> = routes
        .entries()
        .iter()
        .filter_map(|entry| {
            let path = entry.path.strip_prefix("/api/v1")?;
            Some((entry.method.clone(), path.to_owned(), None))
        })
        .collect();
    assert!(entries.len() > 50, "{}", entries.len());
    // What takes something away comes last.
    entries.sort_by_key(|(method, ..)| *method == Method::DELETE);
    asked.extend(entries);

    for (method, template, body) in asked {
        let path = path_of(&on, &template);
        let there = on.answer(&method, &path, body.clone()).await;
        let path = path_of(&off, &template);
        let here = off.answer(&method, &path, body).await;

        assert_eq!(there, here, "{method} {template}");
        assert_ne!(here.0, 500, "{method} {template}: {here:?}");
    }
    for member in [&on, &off] {
        assert_eq!(member.setup.bedrock.calls(), []);
    }
}

/// A Member's own answers, as they are on both hosts.
#[sqlx::test(migrations = false)]
async fn a_member_gets_404_for_a_link_and_403_for_linking_theirs_again(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::with_bedrock(options, bedrock(true)).await;
    let member = setup.person(1, Role::Member).await;
    let account = setup
        .add_bedrock_account(member.id, 3, "Afk Bot#1234", AccountStatus::ReauthRequired)
        .await;

    let link = setup.start_bedrock_link(&member).await;
    let nowhere = setup.api(Method::POST, "/nowhere", &member, None).await;
    let again = setup
        .api(
            Method::POST,
            &format!("/accounts/{account}/relink"),
            &member,
            None,
        )
        .await;
    let me = setup.api(Method::GET, "/me", &member, None).await;
    let nobody = setup
        .request(Method::POST, &format!("/api/v1{LINK}"), None, None)
        .await;

    assert_eq!(link.status, 404, "{}", link.text);
    assert_eq!(
        link.body_without_request_id(),
        nowhere.body_without_request_id()
    );
    assert_eq!(again.status, 403, "{}", again.text);
    assert!(!me.text.contains("bedrock"), "{}", me.text);
    assert_eq!(nobody.status, 401, "{}", nobody.text);
    assert_eq!(setup.bedrock.calls(), []);
}

// --- The limits ----------------------------------------------------------------------

/// The user's daily cap is one for both editions; a Member behind it still
/// gets the 404.
#[sqlx::test(migrations = false)]
async fn the_daily_cap_answers_429_whichever_edition_used_it_up(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let limits = RateLimitConfig {
        link_flows: LinkFlowLimits {
            total: NonZeroU32::new(5).unwrap(),
            per_user_per_day: NonZeroU32::MIN,
        },
        ..RateLimitConfig::default()
    };
    let setup = limited(options, &limits).await;
    let admin = setup.person(1, Role::Admin).await;
    let member = setup.person(2, Role::Member).await;
    for by in [&admin, &member] {
        let mut wait = setup.pace.hold_next();
        setup.fake.script_start(Script::Answer(Ok(device_flow(
            "device-code-java",
            USER_CODE,
            at(T0 + 900_000),
        ))));
        flow_of(&setup.start(by).await);
        wait.entered().await;
    }

    let capped = setup.start_bedrock_link(&admin).await;
    let a_members = setup.start_bedrock_link(&member).await;

    assert_eq!(capped.status, 429, "{}", capped.text);
    assert_eq!(capped.code(), "rate_limited");
    assert_eq!(capped.retry_after.as_deref(), Some("86400"));
    assert_eq!(a_members.status, 404, "{}", a_members.text);
    assert_eq!(a_members.retry_after, None);
}

#[sqlx::test(migrations = false)]
async fn a_finishing_flow_answers_429_and_the_users_request_limit_counts_too(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let limits = RateLimitConfig {
        per_user: Rate::per_second(NonZeroU32::MIN, NonZeroU32::MIN),
        ..RateLimitConfig::default()
    };
    let setup = limited(options, &limits).await;
    let admin = setup.person(1, Role::Admin).await;
    let (session, mut gate) = gated();
    setup.bedrock.script_poll(Script::Answer(Ok(approval(1))));
    setup.bedrock.script_session(session);
    script_start(&setup, "device-code-1");
    flow_of(&setup.start_bedrock_link(&admin).await);
    gate.entered().await;

    // The poll's 5 s gave the allowance of one request back.
    let finishing = setup.start_bedrock_link(&admin).await;
    let too_many = setup.start_bedrock_link(&admin).await;

    for refused in [&finishing, &too_many] {
        assert_eq!(refused.status, 429, "{}", refused.text);
        assert_eq!(refused.code(), "rate_limited");
    }
    assert_eq!(finishing.retry_after.as_deref(), Some("5"));
    assert_eq!(too_many.retry_after.as_deref(), Some("1"));
    drop(gate);
}

// --- Linking again -----------------------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn linking_again_asks_the_bedrock_sign_in_where_the_host_allows_it(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::with_bedrock(options, bedrock(true)).await;
    let admin = setup.person(1, Role::Admin).await;
    let owner = setup.person(2, Role::Owner).await;
    let account = setup
        .add_bedrock_account(admin.id, 3, "Afk Bot#1234", AccountStatus::ReauthRequired)
        .await;
    let relink = format!("/accounts/{account}/relink");
    let mut wait = setup.pace.hold_next();
    script_start(&setup, "device-code-1");

    let started = setup.api(Method::POST, &relink, &admin, None).await;
    wait.entered().await;
    let mut wait = setup.pace.hold_next();
    script_start(&setup, "device-code-2");
    let owners = setup.api(Method::POST, &relink, &owner, None).await;
    wait.entered().await;

    assert_eq!(started.status, 201, "{}", started.text);
    assert_eq!(started.body["user_code"], USER_CODE);
    assert_eq!(owners.status, 201, "{}", owners.text);
    assert_eq!(setup.fake.calls().len(), 0, "Java's sign-in isn't asked");
}

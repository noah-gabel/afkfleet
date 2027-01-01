//! What a host's `[bedrock]` and the maintainer's rules say of a Bedrock
//! account beside its link (P18.56; ADR-0067, ADR-0074), through serve's own
//! app: its bot joins only the servers the host's files list, and a Java
//! account knows nothing of any of it. Linking one is
//! [`link_flows`](super::link_flows)'; what starts and stops its bot is in
//! the control plane's tests.

use core::time::Duration;

use axum::http::Method;
use fleet_core::account::AccountStatus;
use fleet_core::audit::AuditAction;
use fleet_core::authz::Role;
use fleet_core::bot::DesiredRunState;
use fleet_core::id::BotId;
use fleet_core::placement::BedrockServers;
use fleet_server::config::BedrockConfig;
use fleet_server::ports::store::Store as _;
use serde_json::json;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use crate::support::http::{HttpSetup, Person, Seen};
use crate::support::service::setup_entry;

/// `[bedrock]` turned on for `servers`.
fn on(servers: &[&str]) -> BedrockConfig {
    BedrockConfig {
        enabled: true,
        servers: BedrockServers::try_new(servers).unwrap(),
    }
}

async fn set_server(setup: &HttpSetup, by: &Person, bot: BotId, address: &str) -> Seen {
    setup
        .api(
            Method::PATCH,
            &format!("/bots/{bot}"),
            by,
            Some(json!({ "server_address": address })),
        )
        .await
}

/// `by`'s Bedrock bot and their Java one.
async fn bots(setup: &HttpSetup, by: &Person) -> (BotId, BotId) {
    let bedrock = setup
        .add_bedrock_account(by.id, 10, "Afk Bot#1234", AccountStatus::Active)
        .await;
    let java = setup
        .add_account(by.id, 11, Some(AccountStatus::Active))
        .await;
    (
        setup.add_bot(bedrock, 10).await,
        setup.add_bot(java, 11).await,
    )
}

/// Puts `bot` on `address` and starts it directly, as from before.
async fn point_and_run(setup: &HttpSetup, bot: BotId, address: &str) {
    let mut tx = setup.db.write().await.unwrap();
    let address = address.parse().unwrap();
    assert!(tx.bots().set_server(bot, &address).await.unwrap());
    let running = DesiredRunState::Running;
    assert!(tx.bots().set_desired(bot, running).await.unwrap());
    tx.commit(setup_entry()).await.unwrap();
}

/// The same server however it's written, and another one however alike: a
/// port that isn't said is 19132, capitals don't count, and no name stands
/// for its address or for the names under it.
#[sqlx::test(migrations = false)]
async fn a_bedrock_bot_is_pointed_only_at_a_server_on_the_hosts_list(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::with_bedrock(
        options,
        on(&["play.example.com", "mc.example.com:19133", "192.0.2.10"]),
    )
    .await;
    let admin = setup.person(1, Role::Admin).await;
    let (bedrock, java) = bots(&setup, &admin).await;

    for address in [
        "play.example.com",
        "PLAY.Example.com:19132",
        "mc.example.com:19133",
        "192.0.2.10:19132",
    ] {
        let seen = set_server(&setup, &admin, bedrock, address).await;
        assert_eq!(seen.status, 200, "{address}: {}", seen.text);
    }
    let stored = setup.db.bots().find(bedrock).await.unwrap().unwrap().server;
    // A bot takes ten actions a minute.
    setup.clock.advance(Duration::from_mins(1));
    for address in [
        "play.example.com:25565",
        "mc.example.com",
        "sub.play.example.com",
        "example.com",
        "192.0.2.11",
    ] {
        let seen = set_server(&setup, &admin, bedrock, address).await;
        assert_eq!(seen.status, 422, "{address}: {}", seen.text);
        assert_eq!(seen.code(), "validation_failed");
        assert_eq!(
            seen.body["error"]["fields"],
            json!([{
                "path": "server_address",
                "message": "This host allows Bedrock bots only on the servers in its configuration."
            }])
        );
        let joined = set_server(&setup, &admin, java, address).await;
        assert_eq!(joined.status, 200, "{address}, Java: {}", joined.text);
    }

    assert_eq!(
        setup.db.bots().find(bedrock).await.unwrap().unwrap().server,
        stored,
        "a refused address changes nothing"
    );
    assert_eq!(
        setup.entries(&AuditAction::BOT_SET_SERVER).await.len(),
        4 + 5,
        "one for each that was set"
    );
}

/// A demoted Admin keeps their Bedrock account, and its bot rests. What they
/// read of it says nothing of the host's `[bedrock]`: no server is taken from
/// them, listed or not, and the bot waits for its owner's role, on and off.
#[sqlx::test(migrations = false)]
async fn a_demoted_admin_reads_the_same_whether_bedrock_is_on_or_off(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let listed = on(&["play.example.com"]);
    let setup = HttpSetup::with_bedrock(options.clone(), listed.clone()).await;
    let demoted = setup.person(1, Role::Member).await;
    let (bedrock, _) = bots(&setup, &demoted).await;
    point_and_run(&setup, bedrock, "play.example.com").await;
    let other = HttpSetup::with_bedrock(
        options,
        BedrockConfig {
            enabled: false,
            ..listed
        },
    )
    .await;

    let mut answers = Vec::new();
    for setup in [&setup, &other] {
        let set = set_server(setup, &demoted, bedrock, "play.example.com").await;
        let read = setup
            .api(Method::GET, &format!("/bots/{bedrock}"), &demoted, None)
            .await;
        answers.push([set, read].map(|seen| (seen.status, seen.body_without_request_id())));
    }

    let [(set, _), (read, bot)] = &answers[0];
    assert_eq!((*set, *read), (422, 200), "{bot}");
    assert!(bot.to_string().contains("owner_not_admin"), "{bot}");
    assert_eq!(answers[0], answers[1]);
}

/// With the switch off no server is allowed: not one that's listed, and not
/// the one the bot has from before.
#[sqlx::test(migrations = false)]
async fn a_bedrock_bot_is_pointed_nowhere_while_bedrock_is_off(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = HttpSetup::with_bedrock(
        options,
        BedrockConfig {
            enabled: false,
            ..on(&["play.example.com"])
        },
    )
    .await;
    let owner = setup.person(1, Role::Owner).await;
    let (bedrock, java) = bots(&setup, &owner).await;
    point_and_run(&setup, bedrock, "play.example.com").await;

    let same = set_server(&setup, &owner, bedrock, "play.example.com").await;
    let joined = set_server(&setup, &owner, java, "play.example.com").await;

    assert_eq!(same.status, 422, "{}", same.text);
    assert_eq!(joined.status, 200, "{}", joined.text);
}

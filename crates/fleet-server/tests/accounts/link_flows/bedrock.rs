//! A Bedrock account's link (P18.56; ADR-0067, ADR-0074): who may start one
//! and where, what its sign-in's every end becomes, and what is stored. The
//! code, the polls, the caps and the rest of the commit are the Java flow's,
//! and tested there; what's here is what differs.

use core::time::Duration;

use fleet_core::account::{AccountStatus, RefusalReason};
use fleet_core::audit::{AuditAction, AuditOutcome, AuditTarget, RecordedTarget, RecordedValue};
use fleet_core::authz::{AuthzError, Role};
use fleet_core::id::{AccountId, LinkFlowId};
use fleet_core::system::{Clock as _, RandomError};
use fleet_core::value::Gamertag;
use fleet_server::app::link_flows::{LinkFlowStatus, LinkStartError};
use fleet_server::app::users::ActingUser;
use fleet_server::ports::accounts::{AccountCredential, McAccount};
use fleet_server::ports::audit::AuditRecord;
use fleet_server::ports::bedrock_auth::{
    BedrockKeys as _, BedrockSession, BedrockSessionError, KeyError, MultiplayerError,
};
use fleet_server::ports::bedrock_record::BedrockRecords as _;
use fleet_server::ports::msauth::{Endpoint, Failure, PollOutcome, Rule, XboxRefusal};
use fleet_server::ports::store::Store as _;
use fleet_testkit::log_capture;
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::{approval, script_link};
use crate::support::bedrock::{
    BedrockCall, Device, Token, bedrock_session, no_session, player, player_written,
};
use crate::support::link::{IP, LinkSetup, USER_CODE, meta};
use crate::support::msauth::{Script, gated, refresh_token};
use crate::support::service::{DAY, T0, at, bounded, json_logs, levels, setup_entry, xuid};

const GAMERTAG: &str = "Afk Bot#1234";
const HOUR: i64 = 3_600_000;

const RETRY: &str = "a link flow couldn't sign the Bedrock account in; it tries again";
const FAILED: &str = "a link flow couldn't sign the Bedrock account in, and the flow ended";
const RENEWED: &str = "a link flow's Bedrock session isn't taken any more; it starts a new one";
const NEW_PLAYER: &str = "PlayFab made a link flow's account a new player, which it's asked never to; nothing was stored, and the flow ended";
const UNNAMED: &str = "a link flow's Bedrock account has no readable gamertag; nothing was stored, and the flow ended";

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// The Bedrock sign-in's approval with `access-<n>` and `refresh-<n>`.
fn approved(setup: &LinkSetup, n: u8) {
    setup.bedrock.script_poll(Script::Answer(Ok(approval(n))));
}

/// Scripts a session whose header carries `session-<n>`.
fn script_session(setup: &LinkSetup, n: u8) {
    let session = bedrock_session(&format!("session-{n}"), at(T0 + DAY));
    setup.bedrock.script_session(Script::Answer(Ok(session)));
}

/// The token of `xuid(n)`, named `gamertag`, that ends in four hours.
fn token(n: u8, gamertag: &str) -> Token {
    Token::of(xuid(n), gamertag, at(T0 + 4 * HOUR))
}

fn script_token(setup: &LinkSetup, token: Token) {
    setup.bedrock.script_token(Script::Answer(Ok(token)));
}

/// Scripts everything behind a start: the approval, a session and the token
/// of `xuid(n)`, named `gamertag`.
fn script_sign_in(setup: &LinkSetup, n: u8, gamertag: &str) {
    approved(setup, n);
    script_session(setup, n);
    script_token(setup, token(n, gamertag));
}

/// Links `xuid(n)` as `gamertag` for `by`: the account.
async fn linked(setup: &LinkSetup, by: &ActingUser, n: u8, gamertag: &str) -> AccountId {
    script_sign_in(setup, n, gamertag);
    let flow = setup.started_bedrock(by, &format!("device-code-{n}")).await;
    match setup.ended(flow).await {
        LinkFlowStatus::Linked { account, .. } => account,
        status => panic!("{status:?}"),
    }
}

/// The access tokens the sessions were asked for with, and from which
/// device.
fn sessions(setup: &LinkSetup) -> Vec<(String, Device)> {
    setup
        .bedrock
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            BedrockCall::Session {
                access_token,
                device,
            } => Some((access_token, device)),
            _ => None,
        })
        .collect()
}

/// The sessions' headers the multiplayer tokens were asked for with, and for
/// which key.
fn tokens_asked(setup: &LinkSetup) -> Vec<(String, Vec<u8>)> {
    setup
        .bedrock
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            BedrockCall::MultiplayerToken { header, key } => Some((header, key)),
            _ => None,
        })
        .collect()
}

fn text(value: &str) -> RecordedValue {
    RecordedValue::Text(value.to_owned())
}

/// The metadata's keys of `entry`, which read back sorted.
fn keys(entry: &AuditRecord) -> Vec<&str> {
    entry
        .metadata
        .entries()
        .iter()
        .map(|(key, _)| key.as_str())
        .collect()
}

// --- What a link stores ------------------------------------------------------

#[sqlx::test(migrations = false)]
async fn the_account_is_stored_with_its_xbox_id_and_its_sealed_device(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let cases = [
        (1, Role::Admin, AccountStatus::Pending, "Afk Bot#1234"),
        (2, Role::Owner, AccountStatus::Active, "AfkBot2"),
    ];

    for (n, role, status, gamertag) in cases {
        let by = setup.person(n, role).await;
        script_sign_in(&setup, n, gamertag);
        let flow = setup
            .started_bedrock(&by, &format!("device-code-{n}"))
            .await;

        let ended = setup.ended(flow).await;

        let LinkFlowStatus::Linked {
            account,
            status: told,
            name,
        } = ended
        else {
            panic!("{role:?}: {ended:?}");
        };
        let gamertag = Gamertag::try_from(gamertag).unwrap();
        assert_eq!((told, &name), (status, &gamertag.into()));
        let stored = setup.account(account).await;
        let AccountCredential::Bedrock {
            xuid: id,
            sign_in_envelope,
            ..
        } = &stored.credential
        else {
            panic!("{role:?}: a Bedrock account");
        };
        assert_eq!(*id, xuid(n));
        assert_eq!(stored.owner, by.actor.id);
        assert_eq!((&stored.name, stored.status()), (&name, status));
        assert_eq!(stored.created_at, setup.clock.now());
        // The device the session was asked for from is the one that's kept.
        let (access, device) = sessions(&setup).pop().unwrap();
        assert_eq!(access, format!("access-{n}"));
        assert_eq!(
            setup.stored_record(account).await,
            (device, format!("refresh-{n}"))
        );
        // Sealed for this account alone.
        let other = AccountId::new_v7(at(T0), [99; 10]).unwrap();
        assert!(setup.records.open(other, sign_in_envelope).is_err());
        let bot = setup.db.bots().of_account(account).await.unwrap().unwrap();
        assert_eq!(bot.server, None);
        assert_eq!(setup.heard.take(), setup.heard.once(&[bot.id]));
    }

    assert_eq!(setup.keys.devices().len(), 2, "one device for each account");
    assert_eq!(setup.fake.calls(), [], "Java's sign-in isn't asked");
}

/// The entries name the edition and the Xbox ID, in place of a Java
/// profile's UUID, and never the device. A Java account's say neither, as
/// before: an entry without an edition is about Java.
#[sqlx::test(migrations = false)]
async fn the_audit_entries_name_the_edition_and_the_xbox_id(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let admin = setup.person(1, Role::Admin).await;
    script_sign_in(&setup, 1, GAMERTAG);
    let flow = setup.started_bedrock(&admin, "device-code-1").await;
    let LinkFlowStatus::Linked { account, .. } = setup.ended(flow).await else {
        panic!("linked");
    };
    script_link(&setup, 2);
    let java = setup.started(&admin, "device-code-2").await;
    setup.ended(java).await;

    let starts = setup.entries(&AuditAction::ACCOUNT_START_LINK).await;
    let links = setup.entries(&AuditAction::ACCOUNT_LINK).await;

    assert_eq!(starts.len(), 2);
    assert_eq!(keys(&starts[0]), ["edition", "flow"]);
    assert_eq!(meta(&starts[0], "edition"), Some(&text("bedrock")));
    assert_eq!(keys(&starts[1]), ["flow"]);
    assert_eq!(links.len(), 2);
    let link = &links[0];
    assert_eq!(link.outcome, AuditOutcome::Success);
    assert_eq!((link.actor, link.ip), (Some(admin.actor.id), Some(IP)));
    assert_eq!(
        link.target,
        Some(RecordedTarget::Known(AuditTarget::Account(account)))
    );
    let bot = setup.db.bots().of_account(account).await.unwrap().unwrap();
    for (key, value) in [
        ("kind", "microsoft"),
        ("name", GAMERTAG),
        ("edition", "bedrock"),
        ("xuid", &xuid(1).to_string()),
        ("status", "pending"),
        ("flow", &flow.to_string()),
        ("bot", &bot.id.to_string()),
    ] {
        assert_eq!(meta(link, key), Some(&text(value)), "{key}");
    }
    assert_eq!(link.metadata.entries().len(), 7);
    assert_eq!(
        keys(&links[1]),
        ["bot", "flow", "kind", "name", "status", "uuid"]
    );
}

/// One Microsoft account plays both games, so it's linked twice: two
/// accounts with a bot each, and two in the quota's count.
#[sqlx::test(migrations = false)]
async fn one_microsoft_account_links_once_as_java_and_once_as_bedrock(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    script_link(&setup, 1);
    let flow = setup.started(&owner, "device-code-1").await;
    let LinkFlowStatus::Linked { account: java, .. } = setup.ended(flow).await else {
        panic!("linked");
    };
    let bedrock = linked(&setup, &owner, 1, GAMERTAG).await;

    let again = [
        {
            script_link(&setup, 1);
            let flow = setup.started(&owner, "device-code-3").await;
            setup.ended(flow).await
        },
        {
            script_sign_in(&setup, 1, GAMERTAG);
            let flow = setup.started_bedrock(&owner, "device-code-4").await;
            setup.ended(flow).await
        },
    ];

    assert_eq!(again, [LinkFlowStatus::Taken, LinkFlowStatus::Taken]);
    assert_ne!(java, bedrock);
    let bot = async |id| setup.db.bots().of_account(id).await.unwrap().unwrap().id;
    assert_ne!(bot(java).await, bot(bedrock).await);
    assert_eq!(setup.owned(owner.actor.id).await, 2);
    assert_eq!(setup.stored_token(java).await, "refresh-1");
}

/// Whoever linked it first is named to nobody, and its record stays.
#[sqlx::test(migrations = false)]
async fn an_xbox_account_that_is_linked_already_is_taken(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let first = setup.person(1, Role::Admin).await;
    let second = setup.person(2, Role::Admin).await;
    let account = linked(&setup, &first, 3, GAMERTAG).await;
    let before = setup.account(account).await;
    script_sign_in(&setup, 3, "Another Name");

    let flow = setup.started_bedrock(&second, "device-code-9").await;

    assert_eq!(setup.ended(flow).await, LinkFlowStatus::Taken);
    assert_eq!(setup.account(account).await, before);
    assert_eq!(setup.owned(second.actor.id).await, 0);
    let entries = setup.entries(&AuditAction::ACCOUNT_LINK).await;
    let refused = entries.last().unwrap();
    assert_eq!(refused.outcome, AuditOutcome::Failure);
    assert_eq!(meta(refused, "reason"), Some(&text("taken")));
    assert_eq!(meta(refused, "xuid"), Some(&text(&xuid(3).to_string())));
}

// --- Who may, and where --------------------------------------------------------

/// A Member and everybody on a host without Bedrock are refused before
/// anything else is looked at, so that no cap, no flow of theirs and no
/// shutdown answers in another way. Microsoft is never asked.
#[sqlx::test(migrations = false)]
async fn a_start_is_refused_first_of_all_for_a_member_and_while_bedrock_is_off(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let member = setup.person(1, Role::Member).await;
    let admin = setup.person(2, Role::Admin).await;
    let owner = setup.person(3, Role::Owner).await;
    let off = setup.without_bedrock();
    let refused = async |service: &fleet_server::app::link_flows::LinkFlowService,
                         by: &ActingUser| {
        bounded(service.start_bedrock(by)).await.unwrap_err()
    };

    let of_a_member = [
        refused(&setup.service, &member).await,
        refused(&off, &member).await,
    ];
    let while_off = [refused(&off, &admin).await, refused(&off, &owner).await];
    setup.service.shutdown().await;
    off.shutdown().await;
    let stopped_member = refused(&setup.service, &member).await;
    let stopped_off = refused(&off, &owner).await;
    let stopped = refused(&setup.service, &admin).await;

    for error in of_a_member.iter().chain([&stopped_member]) {
        assert!(
            matches!(error, LinkStartError::Denied(AuthzError::NotFound)),
            "{error:?}"
        );
    }
    for error in while_off.iter().chain([&stopped_off]) {
        assert!(matches!(error, LinkStartError::BedrockOff), "{error:?}");
    }
    assert!(matches!(stopped, LinkStartError::ShuttingDown));
    assert!(setup.service.links_bedrock() && !off.links_bedrock());
    assert_eq!(setup.bedrock.calls(), []);
    assert_eq!(
        setup.entries(&AuditAction::ACCOUNT_START_LINK).await.len(),
        0
    );
}

/// A start reads the role again inside its transaction.
#[sqlx::test(migrations = false)]
async fn a_demotion_while_microsoft_is_asked_refuses_the_start(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let admin = setup.person(1, Role::Admin).await;
    setup.script_bedrock_start("device-code-1");
    setup.set_role(&admin, Role::Member).await;

    let refused = setup.start_bedrock(&admin).await.unwrap_err();

    assert!(
        matches!(refused, LinkStartError::Denied(AuthzError::NotFound)),
        "{refused:?}"
    );
    assert_eq!(setup.service.flows().active(), 0);
}

/// One flow for each person and one daily count, whichever edition.
#[sqlx::test(migrations = false)]
async fn both_editions_share_the_users_one_flow_and_their_daily_count(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let admin = setup.person(1, Role::Admin).await;
    let first = super::held_start(&setup, &admin, "device-code-java").await;
    let mut wait = setup.pace.hold_next();
    let second = setup.started_bedrock(&admin, "device-code-bedrock").await;
    wait.entered().await;
    let mut wait = setup.pace.hold_next();
    let third = setup.started(&admin, "device-code-java-2").await;
    wait.entered().await;

    assert_eq!(setup.status(first), None);
    assert_eq!(setup.status(second), None);
    assert!(setup.status(third).is_some());
    for n in 4..=10 {
        setup.script_bedrock_start(&format!("device-code-{n}"));
        let mut wait = setup.pace.hold_next();
        setup.start_bedrock(&admin).await.unwrap();
        wait.entered().await;
    }
    for capped in [setup.start(&admin).await, setup.start_bedrock(&admin).await] {
        assert!(
            matches!(capped, Err(LinkStartError::DailyCap { .. })),
            "{capped:?}"
        );
    }
}

/// The role is asked for once more where the account is stored: a demotion
/// ends the user's sessions too, but the right is its own.
#[sqlx::test(migrations = false)]
async fn a_demotion_during_the_flow_stores_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let (logs, _guard) = json_logs();
    let admin = setup.person(1, Role::Admin).await;
    approved(&setup, 1);
    script_session(&setup, 1);
    let (token_call, mut gate) = gated();
    setup.bedrock.script_token(token_call);
    let flow = setup.started_bedrock(&admin, "device-code-1").await;
    gate.entered().await;
    setup.set_role(&admin, Role::Member).await;

    gate.release(Ok(token(1, GAMERTAG)));

    assert_eq!(setup.ended(flow).await, LinkFlowStatus::Failed);
    assert_eq!(setup.owned(admin.actor.id).await, 0);
    assert_eq!(setup.entries(&AuditAction::ACCOUNT_LINK).await.len(), 0);
    assert_eq!(
        levels(
            &logs,
            "a link flow's creator may not link a Bedrock account any more; nothing was stored"
        ),
        ["INFO"]
    );
}

// --- What the sign-in's ends become ------------------------------------------------

/// The ends that are about the account: each has its reason, nothing is
/// stored, and no token is asked for.
#[sqlx::test(migrations = false)]
async fn an_account_that_cant_play_is_refused_with_its_reason(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (logs, _guard) = json_logs();
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    let playfab = Endpoint::PlayFabLogin;
    let sisu = Endpoint::XboxSisu;
    let cases = [
        (playfab, BedrockSessionError::NoPlayer, "no_bedrock_player"),
        (playfab, BedrockSessionError::Deleted, "no_bedrock_player"),
        (playfab, BedrockSessionError::Banned, "bedrock_banned"),
        (sisu, XboxRefusal::Banned.into_error(), "xbox_banned"),
        (
            sisu,
            XboxRefusal::NoXboxProfile.into_error(),
            "xbox_no_xbox_profile",
        ),
        (
            sisu,
            XboxRefusal::CountryUnavailable.into_error(),
            "xbox_country_unavailable",
        ),
        (
            sisu,
            XboxRefusal::AdultVerification.into_error(),
            "xbox_adult_verification",
        ),
        (
            sisu,
            XboxRefusal::ChildAccount.into_error(),
            "xbox_child_account",
        ),
    ];

    for (endpoint, error, reason) in cases {
        approved(&setup, 1);
        let failure = no_session(endpoint, error);
        setup.bedrock.script_session(Script::Answer(Err(failure)));
        let flow = setup.started_bedrock(&owner, "device-code-1").await;

        let ended = setup.ended(flow).await;

        let LinkFlowStatus::Refused(why) = ended else {
            panic!("{reason}: {ended:?}");
        };
        assert_eq!(why.as_str(), reason);
    }
    assert_eq!(tokens_asked(&setup), []);
    assert_eq!(setup.owned(owner.actor.id).await, 0);
    assert_eq!(levels(&logs, FAILED), [""; 0]);
}

/// A service that's away for a moment doesn't throw the approval away. The
/// waits are one count over both steps, the session is kept while only the
/// token fails, and the account keeps the one device it began with.
#[sqlx::test(migrations = false)]
async fn a_passing_failure_is_retried_with_the_same_device_and_session(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (logs, _guard) = json_logs();
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    approved(&setup, 1);
    for failure in [Failure::Unreachable, Failure::TimedOut] {
        let failure = no_session(Endpoint::XboxDevice, BedrockSessionError::Failed(failure));
        setup.bedrock.script_session(Script::Answer(Err(failure)));
    }
    script_session(&setup, 1);
    for failure in [Failure::RateLimited, Failure::Unavailable { status: 503 }] {
        let failure = MultiplayerError::Failed(failure);
        setup.bedrock.script_token(Script::Answer(Err(failure)));
    }
    script_token(&setup, token(1, GAMERTAG));

    let flow = setup.started_bedrock(&owner, "device-code-1").await;

    let LinkFlowStatus::Linked { account, .. } = setup.ended(flow).await else {
        panic!("linked");
    };
    // The poll's interval, then the one backoff.
    assert_eq!(
        setup.pace.waits(),
        [secs(5), secs(5), secs(10), secs(20), secs(40)]
    );
    assert_eq!(levels(&logs, RETRY), ["WARN"; 4]);
    let asked = sessions(&setup);
    assert_eq!(asked.len(), 3);
    assert_eq!(setup.keys.devices().len(), 1);
    assert!(asked.iter().all(|(_, device)| *device == asked[0].1));
    assert_eq!(setup.stored_record(account).await.0, asked[0].1);
    let tokens = tokens_asked(&setup);
    assert!(
        tokens
            .iter()
            .all(|(header, _)| header == "MCToken session-1")
    );
    // A key of its own for every request.
    assert_eq!(tokens.len(), 3);
    assert!(tokens[0].1 != tokens[1].1 && tokens[1].1 != tokens[2].1 && tokens[0].1 != tokens[2].1);
}

#[sqlx::test(migrations = false)]
async fn the_retries_stop_5_minutes_after_the_approval(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (logs, _guard) = json_logs();
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    approved(&setup, 1);
    script_session(&setup, 1);
    for _ in 0..8 {
        let failure = MultiplayerError::Failed(Failure::TimedOut);
        setup.bedrock.script_token(Script::Answer(Err(failure)));
    }

    let flow = setup.started_bedrock(&owner, "device-code-1").await;

    assert_eq!(setup.ended(flow).await, LinkFlowStatus::Failed);
    assert_eq!(tokens_asked(&setup).len(), 8);
    assert_eq!(levels(&logs, FAILED), ["ERROR"]);
    assert_eq!(setup.owned(owner.actor.id).await, 0);
}

/// A session the service no longer takes says nothing of the account: it's
/// made anew once, from the same device.
#[sqlx::test(migrations = false)]
async fn a_session_that_isnt_taken_is_made_anew_once(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (logs, _guard) = json_logs();
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    let refuse = || {
        let refused = MultiplayerError::SessionRefused;
        setup.bedrock.script_token(Script::Answer(Err(refused)));
    };
    approved(&setup, 1);
    script_session(&setup, 1);
    refuse();
    script_session(&setup, 2);
    script_token(&setup, token(1, GAMERTAG));
    let flow = setup.started_bedrock(&owner, "device-code-1").await;
    let taken_then = setup.ended(flow).await;
    let headers: Vec<_> = tokens_asked(&setup)
        .into_iter()
        .map(|(header, _)| header)
        .collect();

    approved(&setup, 2);
    script_session(&setup, 3);
    refuse();
    script_session(&setup, 4);
    refuse();
    let flow = setup.started_bedrock(&owner, "device-code-2").await;
    let never_taken = setup.ended(flow).await;

    assert!(
        matches!(taken_then, LinkFlowStatus::Linked { .. }),
        "{taken_then:?}"
    );
    assert_eq!(headers, ["MCToken session-1", "MCToken session-2"]);
    assert_eq!(never_taken, LinkFlowStatus::Failed);
    assert_eq!(setup.keys.devices().len(), 2, "one for each flow");
    assert_eq!(levels(&logs, RENEWED), ["INFO"; 2]);
    assert_eq!(levels(&logs, FAILED), ["ERROR"]);
}

/// `PlayFab` is asked never to make a player. When its answer says that it
/// did, nothing is stored, whatever else the sign-in says: a session, a
/// failure that would pass, or a refusal.
#[sqlx::test(migrations = false)]
async fn a_player_made_just_then_fails_the_flow_whatever_else_is_said(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (logs, _guard) = json_logs();
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    let failed = |error| {
        let mut failure = no_session(Endpoint::BedrockSession, error);
        failure.new_player = Some(true);
        Err(failure)
    };
    let answers = [
        Ok(BedrockSession {
            new_player: Some(true),
            ..bedrock_session("session-1", at(T0 + DAY))
        }),
        failed(BedrockSessionError::Failed(Failure::TimedOut)),
        failed(BedrockSessionError::NoPlayer),
    ];
    let cases = answers.len();

    for answer in answers {
        approved(&setup, 1);
        setup.bedrock.script_session(Script::Answer(answer));
        let flow = setup.started_bedrock(&owner, "device-code-1").await;
        assert_eq!(setup.ended(flow).await, LinkFlowStatus::Failed);
    }

    assert_eq!(levels(&logs, NEW_PLAYER), vec!["ERROR"; cases]);
    assert_eq!(tokens_asked(&setup), []);
    assert_eq!(setup.owned(owner.actor.id).await, 0);
}

/// An answer that says nothing of a new player is taken: not every one does.
#[sqlx::test(migrations = false)]
async fn a_session_that_says_nothing_of_a_new_player_links(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    approved(&setup, 1);
    setup
        .bedrock
        .script_session(Script::Answer(Ok(BedrockSession {
            new_player: None,
            ..bedrock_session("session-1", at(T0 + DAY))
        })));
    script_token(&setup, token(1, GAMERTAG));

    let flow = setup.started_bedrock(&owner, "device-code-1").await;

    assert!(matches!(
        setup.ended(flow).await,
        LinkFlowStatus::Linked { .. }
    ));
}

/// An answer nobody knows ends the flow with one `error` line that names the
/// step, and never with "no player", which is the user's to mend.
#[sqlx::test(migrations = false)]
async fn a_failure_that_wont_pass_ends_the_flow_and_names_the_step(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    let unknown = Failure::Unexpected {
        endpoint: Endpoint::PlayFabLogin,
        rule: Rule::Status(418),
    };
    let of_a_session = |endpoint, error| (Some(no_session(endpoint, error)), None, endpoint.name());
    let of_a_token = |answer| (None, Some(answer), "multiplayer token");
    let cases = [
        of_a_session(
            Endpoint::PlayFabLogin,
            BedrockSessionError::Failed(unknown.clone()),
        ),
        of_a_session(
            Endpoint::XboxDevice,
            BedrockSessionError::Failed(Failure::Certificate),
        ),
        of_a_session(
            Endpoint::XboxSisu,
            BedrockSessionError::Key(KeyError::Refused),
        ),
        of_a_token(Err(MultiplayerError::Failed(Failure::Certificate))),
        of_a_token(Ok(token(1, GAMERTAG).for_another_key())),
        of_a_token(Ok(token(1, GAMERTAG).with("xid", Value::Null))),
        of_a_token(Ok(token(1, GAMERTAG).with("xid", json!("no number")))),
        of_a_token(Ok(Token::of(xuid(1), GAMERTAG, at(T0)))),
    ];

    for (n, (session, answer, step)) in cases.into_iter().enumerate() {
        let (logs, _guard) = json_logs();
        approved(&setup, 1);
        match session {
            Some(failure) => setup.bedrock.script_session(Script::Answer(Err(failure))),
            None => script_session(&setup, 1),
        }
        if let Some(answer) = answer {
            setup.bedrock.script_token(Script::Answer(answer));
        }
        // No more than ten a day for one person.
        let flow = setup.started_bedrock(&owner, "device-code-1").await;

        assert_eq!(setup.ended(flow).await, LinkFlowStatus::Failed, "{n}");
        let lines = logs.lines_with(FAILED).unwrap();
        let [line] = lines.as_slice() else {
            panic!("{n}: {lines:?}");
        };
        assert_eq!(line["level"], "ERROR", "{n}");
        assert_eq!(line["step"], step, "{n}");
        assert!(line["error"].is_string(), "{n}: {line}");
    }
    assert_eq!(setup.owned(owner.actor.id).await, 0);
}

/// A bot is known by its name, so an account whose name can't be read isn't
/// linked for now (the plan's question 8).
#[sqlx::test(migrations = false)]
async fn an_account_without_a_readable_gamertag_isnt_linked(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let (logs, _guard) = json_logs();
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    let odd = [json!(""), json!(7), Value::Null];
    let cases = odd.len();

    for name in odd {
        approved(&setup, 1);
        script_session(&setup, 1);
        script_token(&setup, token(1, GAMERTAG).with("xname", name));
        let flow = setup.started_bedrock(&owner, "device-code-1").await;
        assert_eq!(setup.ended(flow).await, LinkFlowStatus::Failed);
    }

    assert_eq!(levels(&logs, UNNAMED), vec!["ERROR"; cases]);
    assert_eq!(setup.owned(owner.actor.id).await, 0);
}

/// Without a key nothing is asked that needs one, and nothing is stored.
#[sqlx::test(migrations = false)]
async fn a_key_or_a_seal_that_fails_ends_the_flow(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;

    // The device's key.
    approved(&setup, 1);
    setup.keys.random.fail_next(RandomError::Os { code: 5 });
    let flow = setup.started_bedrock(&owner, "device-code-1").await;
    let without_a_device = setup.ended(flow).await;
    let sessions_then = sessions(&setup).len();

    // The login's.
    approved(&setup, 2);
    let (session, mut gate) = gated();
    setup.bedrock.script_session(session);
    let flow = setup.started_bedrock(&owner, "device-code-2").await;
    gate.entered().await;
    setup.keys.random.fail_next(RandomError::Os { code: 5 });
    gate.release(Ok(bedrock_session("session-2", at(T0 + DAY))));
    let without_a_pair = setup.ended(flow).await;
    let tokens_then = tokens_asked(&setup).len();

    // The seal.
    approved(&setup, 3);
    script_session(&setup, 3);
    let (token_call, mut gate) = gated();
    setup.bedrock.script_token(token_call);
    let flow = setup.started_bedrock(&owner, "device-code-3").await;
    gate.entered().await;
    setup.vault_random.fail_next(RandomError::Os { code: 5 });
    gate.release(Ok(token(3, GAMERTAG)));
    let without_a_seal = setup.ended(flow).await;

    for (name, status) in [
        ("device", without_a_device),
        ("pair", without_a_pair),
        ("seal", without_a_seal),
    ] {
        assert_eq!(status, LinkFlowStatus::Failed, "{name}");
    }
    assert_eq!((sessions_then, tokens_then), (0, 0));
    assert_eq!(setup.owned(owner.actor.id).await, 0);
}

#[sqlx::test(migrations = false)]
async fn a_shutdown_drops_a_session_and_a_token_in_flight(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let first = setup.person(1, Role::Admin).await;
    let second = setup.person(2, Role::Admin).await;
    let third = setup.person(3, Role::Admin).await;
    approved(&setup, 1);
    script_session(&setup, 1);
    let (token_call, mut at_the_token) = gated();
    setup.bedrock.script_token(token_call);
    let waits_for_a_token = setup.started_bedrock(&first, "device-code-1").await;
    at_the_token.entered().await;
    approved(&setup, 2);
    let (session, mut at_the_session) = gated();
    setup.bedrock.script_session(session);
    let waits_for_a_session = setup.started_bedrock(&second, "device-code-2").await;
    at_the_session.entered().await;
    approved(&setup, 3);
    let (session, mut gate) = gated();
    setup.bedrock.script_session(session);
    let waits_to_retry = setup.started_bedrock(&third, "device-code-3").await;
    gate.entered().await;
    let mut wait = setup.pace.hold_next();
    gate.release(Err(no_session(
        Endpoint::XboxDevice,
        BedrockSessionError::Failed(Failure::TimedOut),
    )));
    wait.entered().await;

    bounded(setup.service.shutdown()).await;

    for (flow, by) in [
        (waits_for_a_token, &first),
        (waits_for_a_session, &second),
        (waits_to_retry, &third),
    ] {
        assert_eq!(setup.status(flow), Some(LinkFlowStatus::Failed));
        assert_eq!(setup.owned(by.actor.id).await, 0);
    }
    assert_eq!(setup.service.flows().active(), 0);
}

// --- Linking it again ----------------------------------------------------------

/// Bedrock account `n` of `owner`, in `status`, with the device and the
/// refresh token `old`.
async fn add_bedrock(
    setup: &LinkSetup,
    owner: &ActingUser,
    n: u8,
    status: AccountStatus,
) -> AccountId {
    let id = AccountId::new_v7(at(T0), [n; 10]).unwrap();
    let device = setup.keys.device().unwrap();
    let account = McAccount {
        id,
        owner: owner.actor.id,
        name: Gamertag::try_from(GAMERTAG).unwrap().into(),
        created_at: at(T0),
        credential: AccountCredential::Bedrock {
            xuid: xuid(n),
            sign_in_envelope: setup
                .records
                .seal(id, &device, &player(1), &refresh_token("old"))
                .unwrap(),
            status,
        },
    };
    let mut tx = setup.db.write().await.unwrap();
    tx.accounts().insert(&account).await.unwrap();
    tx.commit(setup_entry()).await.unwrap();
    setup.add_bot(n).await;
    id
}

/// Starts linking `account` again for `by`, through the Bedrock sign-in.
async fn relinking(setup: &LinkSetup, by: &ActingUser, account: AccountId) -> LinkFlowId {
    setup.script_bedrock_start("device-code-1");
    bounded(setup.service.start_relink(by, account))
        .await
        .unwrap()
        .id
}

#[sqlx::test(migrations = false)]
async fn a_bedrock_account_is_linked_again_through_its_own_sign_in(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let admin = setup.person(1, Role::Admin).await;
    let refused = AccountStatus::Refused(RefusalReason::BedrockBanned);
    let account = add_bedrock(&setup, &admin, 3, refused).await;
    let (old, _) = setup.stored_record(account).await;
    script_sign_in(&setup, 3, "Renamed Bot");

    let flow = relinking(&setup, &admin, account).await;
    let ended = setup.ended(flow).await;

    let name = Gamertag::try_from("Renamed Bot").unwrap();
    assert_eq!(
        ended,
        LinkFlowStatus::Linked {
            account,
            status: AccountStatus::Active,
            name: name.clone().into(),
        }
    );
    let stored = setup.account(account).await;
    assert_eq!(
        (stored.status(), stored.name),
        (AccountStatus::Active, name.into())
    );
    let (device, refresh) = setup.stored_record(account).await;
    assert_eq!(refresh, "refresh-3");
    assert_ne!(device, old, "a new link has a new device");
    assert_eq!(setup.fake.calls(), [], "Java's sign-in isn't asked");
    let starts = setup.entries(&AuditAction::ACCOUNT_START_LINK).await;
    assert_eq!(keys(&starts[0]), ["account", "edition", "flow"]);
    let entries = setup.entries(&AuditAction::ACCOUNT_RELINK).await;
    let [entry] = entries.as_slice() else {
        panic!("{entries:?}");
    };
    assert_eq!(entry.outcome, AuditOutcome::Success);
    for (key, value) in [
        ("edition", "bedrock"),
        ("previous_status", "refused"),
        ("name", "Renamed Bot"),
        ("previous_name", GAMERTAG),
    ] {
        assert_eq!(meta(entry, key), Some(&text(value)), "{key}");
    }
}

/// Which player the account has at `PlayFab` is sealed with its sign-in: the
/// one of the session that linked it, and after a new link the one it has
/// then. Its owner decided that by linking it again.
#[sqlx::test(migrations = false)]
async fn a_link_seals_the_player_and_a_new_link_the_one_it_has_then(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    let session = |n| {
        Script::Answer(Ok(BedrockSession {
            player: Some(player(n)),
            ..bedrock_session(&format!("session-{n}"), at(T0 + DAY))
        }))
    };
    approved(&setup, 1);
    setup.bedrock.script_session(session(7));
    // The first session isn't taken any more, so a second one links it.
    setup
        .bedrock
        .script_token(Script::Answer(Err(MultiplayerError::SessionRefused)));
    setup.bedrock.script_session(session(3));
    script_token(&setup, token(1, GAMERTAG));
    let flow = setup.started_bedrock(&owner, "device-code-1").await;
    let LinkFlowStatus::Linked { account, .. } = setup.ended(flow).await else {
        panic!("it links");
    };
    let linked = setup.stored_player(account).await;
    approved(&setup, 1);
    setup.bedrock.script_session(session(4));
    script_token(&setup, token(1, GAMERTAG));

    let flow = relinking(&setup, &owner, account).await;
    let ended = setup.ended(flow).await;

    assert!(matches!(ended, LinkFlowStatus::Linked { .. }), "{ended:?}");
    assert_eq!(linked, player(3));
    assert_eq!(setup.stored_player(account).await, player(4));
}

#[sqlx::test(migrations = false)]
async fn another_xbox_account_changes_nothing_and_is_recorded(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let admin = setup.person(1, Role::Admin).await;
    let account = add_bedrock(&setup, &admin, 3, AccountStatus::ReauthRequired).await;
    let before = setup.account(account).await;
    script_sign_in(&setup, 4, GAMERTAG);

    let flow = relinking(&setup, &admin, account).await;

    assert_eq!(
        setup.ended(flow).await,
        LinkFlowStatus::Refused(RefusalReason::ProfileMismatch)
    );
    assert_eq!(setup.account(account).await, before);
    let entries = setup.entries(&AuditAction::ACCOUNT_RELINK).await;
    let [entry] = entries.as_slice() else {
        panic!("{entries:?}");
    };
    assert_eq!(entry.outcome, AuditOutcome::Failure);
    assert_eq!(keys(entry), ["edition", "flow", "reason"]);
}

/// What its owner reads of their Bedrock account after a demotion is the
/// same on every host: it's forbidden. For who may link one, a host without
/// Bedrock answers that it can't be linked again, as for a pending one.
#[sqlx::test(migrations = false)]
async fn linking_it_again_needs_the_right_to_link_one_and_a_host_that_allows_it(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let off = setup.without_bedrock();
    let admin = setup.person(1, Role::Admin).await;
    let demoted = setup.person(2, Role::Member).await;
    let active = add_bedrock(&setup, &admin, 3, AccountStatus::Active).await;
    let pending = add_bedrock(&setup, &admin, 4, AccountStatus::Pending).await;
    let a_members = add_bedrock(&setup, &demoted, 5, AccountStatus::Active).await;

    let mut refused = Vec::new();
    for service in [&setup.service, &off] {
        refused.push(bounded(service.start_relink(&demoted, a_members)).await);
    }
    let while_off = bounded(off.start_relink(&admin, active)).await;
    let while_pending = bounded(setup.service.start_relink(&admin, pending)).await;

    for refused in refused {
        assert!(
            matches!(refused, Err(LinkStartError::Denied(AuthzError::Forbidden))),
            "{refused:?}"
        );
    }
    for refused in [while_off, while_pending] {
        assert!(
            matches!(refused, Err(LinkStartError::NotRelinkable)),
            "{refused:?}"
        );
    }
    assert_eq!(setup.bedrock.calls(), []);
}

#[sqlx::test(migrations = false)]
async fn a_demotion_while_linking_it_again_stores_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = LinkSetup::new(options).await;
    let admin = setup.person(1, Role::Admin).await;
    let account = add_bedrock(&setup, &admin, 3, AccountStatus::Active).await;
    let before = setup.account(account).await;
    approved(&setup, 3);
    script_session(&setup, 3);
    let (token_call, mut gate) = gated();
    setup.bedrock.script_token(token_call);
    let flow = relinking(&setup, &admin, account).await;
    gate.entered().await;
    setup.set_role(&admin, Role::Member).await;

    gate.release(Ok(token(3, GAMERTAG)));

    assert_eq!(setup.ended(flow).await, LinkFlowStatus::Failed);
    assert_eq!(setup.account(account).await, before);
}

// --- Nothing secret or personal in a log ------------------------------------------------

/// Security rule 4, on every path a Bedrock link takes: no code, no token,
/// no header, no gamertag, no Xbox ID, and nothing of the device or of the
/// account's player.
#[sqlx::test(migrations = false)]
async fn no_secret_name_or_device_reaches_any_log(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    log_capture::install().unwrap();
    let setup = LinkSetup::new(options).await;
    let owner = setup.person(1, Role::Owner).await;
    let name = "Hidden Name#1";
    // A retry at each step and a session that's renewed, then linked.
    setup
        .bedrock
        .script_poll(Script::Answer(Err(Failure::Unreachable)));
    setup
        .bedrock
        .script_poll(Script::Answer(Ok(PollOutcome::SlowDown)));
    approved(&setup, 1);
    setup.bedrock.script_session(Script::Answer(Err(no_session(
        Endpoint::XstsPlayFab,
        BedrockSessionError::Failed(Failure::TimedOut),
    ))));
    script_session(&setup, 1);
    for error in [
        MultiplayerError::Failed(Failure::TimedOut),
        MultiplayerError::SessionRefused,
    ] {
        setup.bedrock.script_token(Script::Answer(Err(error)));
    }
    script_session(&setup, 2);
    script_token(&setup, token(1, name));
    let flow = setup.started_bedrock(&owner, "device-code-1").await;
    let LinkFlowStatus::Linked { account, .. } = setup.ended(flow).await else {
        panic!("linked");
    };
    // Taken, refused, a token that doesn't fit, and another account.
    script_sign_in(&setup, 1, name);
    let flow = setup.started_bedrock(&owner, "device-code-2").await;
    assert_eq!(setup.ended(flow).await, LinkFlowStatus::Taken);
    approved(&setup, 2);
    setup.bedrock.script_session(Script::Answer(Err(no_session(
        Endpoint::XboxSisu,
        XboxRefusal::Banned.into_error(),
    ))));
    let flow = setup.started_bedrock(&owner, "device-code-3").await;
    setup.ended(flow).await;
    // A player that was made.
    approved(&setup, 3);
    setup
        .bedrock
        .script_session(Script::Answer(Ok(BedrockSession {
            new_player: Some(true),
            player: Some(player(2)),
            ..bedrock_session("session-3", at(T0 + DAY))
        })));
    let flow = setup.started_bedrock(&owner, "device-code-3").await;
    setup.ended(flow).await;
    for odd in [
        token(1, name).for_another_key(),
        token(1, name).with("xname", json!(7)),
    ] {
        approved(&setup, 3);
        script_session(&setup, 3);
        script_token(&setup, odd);
        let flow = setup.started_bedrock(&owner, "device-code-4").await;
        assert_eq!(setup.ended(flow).await, LinkFlowStatus::Failed);
    }
    script_sign_in(&setup, 2, name);
    let flow = relinking(&setup, &owner, account).await;
    setup.ended(flow).await;
    let shown = format!("{:?}", setup.service);

    assert!(log_capture::count("fleet_server::app::link_flows::bedrock", "flow_id") >= 5);
    let mut secrets = vec![
        USER_CODE.to_owned(),
        "device-code-".to_owned(),
        "access-".to_owned(),
        "refresh-".to_owned(),
        "MCToken".to_owned(),
        // With its number: a migration's comment says "session-token".
        "session-1".to_owned(),
        "session-2".to_owned(),
        "session-3".to_owned(),
        name.to_owned(),
        xuid(1).to_string(),
        xuid(2).to_string(),
    ];
    for device in setup.keys.devices() {
        let id = device.id.get();
        secrets.push(id.to_string());
        secrets.push(id.simple().to_string());
        secrets.push(format!("{:?}", device.key));
    }
    secrets.extend([player_written(1), player_written(2)].concat());
    for secret in secrets {
        log_capture::check_absent(&secret).unwrap_or_else(|leak| panic!("{secret}: {leak:?}"));
        assert!(!shown.contains(&secret));
    }
}

/// An Xbox refusal as the sign-in's error.
trait IntoError {
    fn into_error(self) -> BedrockSessionError;
}

impl IntoError for XboxRefusal {
    fn into_error(self) -> BedrockSessionError {
        BedrockSessionError::Xbox(self)
    }
}

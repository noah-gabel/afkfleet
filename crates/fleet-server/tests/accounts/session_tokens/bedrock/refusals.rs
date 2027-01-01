//! What an account gets no login for: a status, an owner or an edition that
//! has none, a refusal that stops it with a reason its owner sees, and a
//! token that is another account's.

use fleet_core::account::{AccountStatus, RefusalReason};
use fleet_core::audit::{AuditAction, AuditOutcome};
use fleet_core::mc::BedrockLogin;
use fleet_server::app::session_tokens::SessionTokenError;
use fleet_server::ports::bedrock_auth::{
    BedrockSession, BedrockSessionError, BedrockSessionFailure, MultiplayerError,
};
use fleet_server::ports::msauth::{Endpoint, Failure, RefreshError, XboxRefusal};
use fleet_server::ports::store::StoreError;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::{GAMERTAG, asked, ends, link, login, script_refresh, script_session, script_token};
use crate::support::bedrock::{Token, bedrock_session, no_session, player};
use crate::support::msauth::{Script, gated};
use crate::support::service::{
    DAY, Setup, T0, assert_targets, at, bounded, json_logs, levels, metadata, profile, text, xuid,
};

const REAUTH: &str = "Microsoft refused an account's refresh token; it must be linked again";
const REFUSED: &str = "Minecraft refused an account; it must be linked again";
const MISMATCH: &str =
    "an account's refresh token leads to another Minecraft profile; the account was refused";
const NEW_PLAYER: &str = "PlayFab made a new player for an account, although it was asked for none; the account was refused";

const OTHER_PLAYER: &str =
    "PlayFab has another player for an account than when it was linked; the account was refused";
/// What a refusal that couldn't be stored logs.
const KEPT: &str = "an account's refusal couldn't be stored; nobody is asked for the account again before a later request stores it";

/// Asserts that `answer` is a write the database had no time for.
fn assert_busy(answer: &Result<BedrockLogin, SessionTokenError>) {
    assert!(
        matches!(answer, Err(SessionTokenError::Store(StoreError::Busy))),
        "{answer:?}"
    );
}

/// Asserts that `answer` refuses the account for its `status`.
fn assert_not_active(answer: &Result<BedrockLogin, SessionTokenError>, status: AccountStatus) {
    assert!(
        matches!(answer, Err(SessionTokenError::NotActive { status: now }) if *now == status),
        "expected {status:?}: {answer:?}"
    );
}

#[sqlx::test(migrations = false)]
async fn an_account_that_cant_be_used_gets_no_login_and_nobody_is_asked(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let statuses = [
        AccountStatus::Pending,
        AccountStatus::ReauthRequired,
        AccountStatus::Refused(RefusalReason::BedrockBanned),
    ];
    for (n, status) in (1_u8..).zip(statuses) {
        let id = setup.link_bedrock(n, GAMERTAG, status).await;
        assert_not_active(&login(&setup, id).await, status);
    }
    let java = setup
        .link(4, "AfkBot4", &profile(4), AccountStatus::Active, "r-4")
        .await;
    let offline = setup.link_offline(5, "Offline5").await;

    let java = login(&setup, java).await;
    let offline = login(&setup, offline).await;
    let missing = login(&setup, Setup::account_id(9)).await;

    assert!(matches!(java, Err(SessionTokenError::Java)), "{java:?}");
    assert!(
        matches!(offline, Err(SessionTokenError::Offline)),
        "{offline:?}"
    );
    assert!(
        matches!(missing, Err(SessionTokenError::NotFound)),
        "{missing:?}"
    );
    assert_eq!(asked(&setup), Vec::<String>::new());
    assert_eq!(setup.fake.calls(), []);
    assert_eq!(setup.server_entries().await, 0);
}

/// A kept session is of no use to an account that stopped being usable, and
/// it's forgotten there: whoever makes the account usable again may have
/// meant to end it.
#[sqlx::test(migrations = false)]
async fn a_kept_session_is_forgotten_once_the_account_or_its_owner_cant_be_used(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    for n in 1..=3 {
        script_session(&setup, n);
        script_token(&setup, 1);
    }
    login(&setup, id).await.unwrap();

    setup.set_status(id, AccountStatus::Pending).await;
    let pending = login(&setup, id).await;
    setup.set_status(id, AccountStatus::Active).await;
    login(&setup, id).await.unwrap();
    setup.set_disabled(setup.owner, true).await;
    let disabled = login(&setup, id).await;
    setup.set_disabled(setup.owner, false).await;
    login(&setup, id).await.unwrap();

    assert_not_active(&pending, AccountStatus::Pending);
    assert!(
        matches!(disabled, Err(SessionTokenError::OwnerDisabled)),
        "{disabled:?}"
    );
    assert_eq!(
        asked(&setup),
        [
            "refresh-0",
            "access-1",
            "session-1",
            "refresh-1",
            "access-2",
            "session-2",
            "refresh-2",
            "access-3",
            "session-3"
        ]
    );
}

/// What the account's owner has to settle stops it, with a reason they see,
/// and the next request asks nobody.
#[sqlx::test(migrations = false)]
async fn a_refusal_of_the_account_stops_it_with_its_reason(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let cases = [
        (
            Endpoint::PlayFabLogin,
            BedrockSessionError::NoPlayer,
            RefusalReason::NoBedrockPlayer,
        ),
        (
            Endpoint::PlayFabLogin,
            BedrockSessionError::Deleted,
            RefusalReason::NoBedrockPlayer,
        ),
        (
            Endpoint::PlayFabLogin,
            BedrockSessionError::Banned,
            RefusalReason::BedrockBanned,
        ),
        (
            Endpoint::XboxSisu,
            BedrockSessionError::Xbox(XboxRefusal::Banned),
            RefusalReason::XboxBanned,
        ),
        (
            Endpoint::XboxSisu,
            BedrockSessionError::Xbox(XboxRefusal::NoXboxProfile),
            RefusalReason::XboxNoXboxProfile,
        ),
        (
            Endpoint::XboxSisu,
            BedrockSessionError::Xbox(XboxRefusal::ChildAccount),
            RefusalReason::XboxChildAccount,
        ),
    ];
    let (logs, guard) = json_logs();

    for (n, (endpoint, error, reason)) in (1_u8..).zip(cases) {
        let id = link(&setup, n).await;
        script_refresh(&setup, 1);
        setup
            .bedrock
            .script_session(Script::Answer(Err(no_session(endpoint, error))));
        let before = asked(&setup).len();

        let answer = login(&setup, id).await;
        let again = bounded(setup.service.bedrock_login(id, true)).await;

        let refused = AccountStatus::Refused(reason);
        assert_not_active(&answer, refused);
        assert_not_active(&again, refused);
        assert_eq!(setup.status(id).await, refused);
        assert_eq!(asked(&setup)[before..], ["refresh-0", "access-1"]);
        assert_eq!(setup.stored_sign_in(id).await.1, "bedrock-refresh-1");
        let entries = setup.entries(&AuditAction::ACCOUNT_SET_STATUS).await;
        let entry = entries.last().unwrap();
        assert_targets(entry, id);
        assert_eq!(
            entry.metadata.entries(),
            metadata(&[
                ("previous_status", text("active")),
                ("reason", text(reason.as_str())),
                ("status", text("refused")),
            ])
        );
    }
    drop(guard);
    assert_eq!(levels(&logs, REFUSED), ["WARN"; 6], "{}", logs.text());
}

#[sqlx::test(migrations = false)]
async fn a_refused_refresh_token_asks_for_a_new_sign_in(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    setup
        .bedrock
        .script_refresh(Script::Answer(Err(RefreshError::InvalidGrant)));
    let (logs, guard) = json_logs();

    let answer = login(&setup, id).await;
    let again = login(&setup, id).await;

    drop(guard);
    assert_not_active(&answer, AccountStatus::ReauthRequired);
    assert_not_active(&again, AccountStatus::ReauthRequired);
    assert_eq!(setup.status(id).await, AccountStatus::ReauthRequired);
    assert_eq!(asked(&setup), ["refresh-0"]);
    assert_eq!(levels(&logs, REAUTH), ["WARN"], "{}", logs.text());
}

/// The fleet promises never to make an account a player (ADR-0072, L3). If
/// `PlayFab` does all the same, whether the way went on behind it or not,
/// nobody plays as it: the next request would find it and say nothing.
#[sqlx::test(migrations = false)]
async fn a_player_that_was_made_is_never_played_as_and_stops_the_account(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let made = [
        Ok(BedrockSession {
            new_player: Some(true),
            ..bedrock_session("bedrock-session-1", at(T0 + DAY))
        }),
        Err(BedrockSessionFailure {
            new_player: Some(true),
            ..no_session(
                Endpoint::BedrockSession,
                BedrockSessionError::Failed(Failure::TimedOut),
            )
        }),
    ];
    let (logs, guard) = json_logs();

    for (n, started) in (1_u8..).zip(made) {
        let id = link(&setup, n).await;
        script_refresh(&setup, 1);
        setup.bedrock.script_session(Script::Answer(started));
        let before = asked(&setup).len();

        let answer = login(&setup, id).await;
        let again = login(&setup, id).await;

        let refused = AccountStatus::Refused(RefusalReason::NoBedrockPlayer);
        assert_not_active(&answer, refused);
        assert_not_active(&again, refused);
        assert_eq!(setup.status(id).await, refused);
        assert_eq!(asked(&setup)[before..], ["refresh-0", "access-1"]);
    }
    drop(guard);
    assert_eq!(levels(&logs, NEW_PLAYER), ["ERROR"; 2], "{}", logs.text());
}

/// Whatever the row's sign-in leads to, a login leaves only for the account
/// it was asked for: with a new session, and with a kept one.
#[sqlx::test(migrations = false)]
async fn a_token_of_another_xbox_account_never_leaves_and_refuses_the_account(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let (logs, guard) = json_logs();

    for (n, kept) in [(1_u8, false), (2, true)] {
        let id = link(&setup, n).await;
        let bot = setup.add_bot(n).await;
        script_session(&setup, 1);
        if kept {
            script_token(&setup, n);
            login(&setup, id).await.unwrap();
        }
        setup
            .bedrock
            .script_token(Script::Answer(Ok(Token::of(xuid(9), GAMERTAG, ends()))));
        setup.heard.take();

        let answer = login(&setup, id).await;
        let again = login(&setup, id).await;

        let refused = AccountStatus::Refused(RefusalReason::ProfileMismatch);
        assert_not_active(&answer, refused);
        assert_not_active(&again, refused);
        assert_eq!(setup.status(id).await, refused);
        assert_eq!(setup.heard.take(), setup.heard.once(&[bot]));
        let entries = setup
            .entries(&AuditAction::SECURITY_ACCOUNT_PROFILE_MISMATCH)
            .await;
        assert_eq!(entries.len(), usize::from(n));
        let entry = entries.last().unwrap();
        assert_eq!(entry.outcome, AuditOutcome::Failure);
        assert_targets(entry, id);
        assert_eq!(
            entry.metadata.entries(),
            metadata(&[
                ("previous_status", text("active")),
                ("status", text("refused"))
            ])
        );
    }
    drop(guard);
    assert_eq!(levels(&logs, MISMATCH), ["ERROR"; 2], "{}", logs.text());
}

/// The account was linked again while its old sign-in led to another one:
/// the new sign-in isn't refused for it, and the login still doesn't leave.
#[sqlx::test(migrations = false)]
async fn a_token_of_another_account_from_before_a_new_link_changes_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_session(&setup, 1);
    let (script, mut gate) = gated();
    setup.bedrock.script_token(script);

    let (answer, ()) = bounded(async {
        tokio::join!(setup.service.bedrock_login(id, false), async {
            gate.entered().await;
            setup.relink_bedrock(id, "bedrock-relinked").await;
            gate.release(Ok::<_, MultiplayerError>(Token::of(
                xuid(9),
                GAMERTAG,
                ends(),
            )));
        })
    })
    .await;

    assert!(
        matches!(answer, Err(SessionTokenError::ChangedMeanwhile)),
        "{answer:?}"
    );
    assert_eq!(setup.status(id).await, AccountStatus::Active);
    assert_eq!(setup.stored_sign_in(id).await.1, "bedrock-relinked");
}

/// What was said of the account holds although the database had no time for
/// it: the next request stores it, and nobody is asked before. `PlayFab` says
/// of a banned player never to ask again, and a player that was made would be
/// found.
#[sqlx::test(migrations = false)]
async fn a_refusal_that_couldnt_be_stored_is_stored_before_anybody_is_asked_again(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let refusing = |endpoint, error| Err(no_session(endpoint, error));
    let cases = [
        (
            Ok(BedrockSession {
                new_player: Some(true),
                ..bedrock_session("bedrock-session-1", at(T0 + DAY))
            }),
            RefusalReason::NoBedrockPlayer,
        ),
        (
            refusing(Endpoint::PlayFabLogin, BedrockSessionError::Banned),
            RefusalReason::BedrockBanned,
        ),
        (
            refusing(Endpoint::PlayFabLogin, BedrockSessionError::Deleted),
            RefusalReason::NoBedrockPlayer,
        ),
        (
            refusing(Endpoint::PlayFabLogin, BedrockSessionError::NoPlayer),
            RefusalReason::NoBedrockPlayer,
        ),
        (
            refusing(
                Endpoint::XboxSisu,
                BedrockSessionError::Xbox(XboxRefusal::Banned),
            ),
            RefusalReason::XboxBanned,
        ),
    ];
    let (logs, guard) = json_logs();

    for (n, (started, reason)) in (1_u8..).zip(cases) {
        let id = link(&setup, n).await;
        script_refresh(&setup, 1);
        setup.bedrock.script_session(Script::Answer(started));
        let before = asked(&setup).len();
        // The new refresh token is stored, and the refusal isn't, twice.
        setup.store.fail_writes_after(1, 2);

        let first = login(&setup, id).await;
        let still_busy = bounded(setup.service.bedrock_login(id, true)).await;
        let status_meanwhile = setup.status(id).await;
        let stored = login(&setup, id).await;
        let after = login(&setup, id).await;

        assert_busy(&first);
        assert_busy(&still_busy);
        assert_eq!(status_meanwhile, AccountStatus::Active);
        let refused = AccountStatus::Refused(reason);
        assert_not_active(&stored, refused);
        assert_not_active(&after, refused);
        assert_eq!(setup.status(id).await, refused);
        assert_eq!(asked(&setup)[before..], ["refresh-0", "access-1"]);
        let entries = setup.entries(&AuditAction::ACCOUNT_SET_STATUS).await;
        assert_eq!(entries.len(), usize::from(n));
        assert_targets(entries.last().unwrap(), id);
    }
    drop(guard);
    assert_eq!(levels(&logs, KEPT), ["ERROR"; 10], "{}", logs.text());
}

/// The same for another account's token, from a new session and from a kept
/// one.
#[sqlx::test(migrations = false)]
async fn another_accounts_token_refuses_the_account_also_after_a_failed_write(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;

    for (n, kept) in [(1_u8, false), (2, true)] {
        let id = link(&setup, n).await;
        script_session(&setup, 1);
        if kept {
            script_token(&setup, n);
            login(&setup, id).await.unwrap();
        }
        setup
            .bedrock
            .script_token(Script::Answer(Ok(Token::of(xuid(9), GAMERTAG, ends()))));
        // With a new session, its refresh token is stored first.
        setup.store.fail_writes_after(u32::from(!kept), 1);

        let first = login(&setup, id).await;
        let before = asked(&setup).len();
        let stored = login(&setup, id).await;

        assert_busy(&first);
        let refused = AccountStatus::Refused(RefusalReason::ProfileMismatch);
        assert_not_active(&stored, refused);
        assert_eq!(setup.status(id).await, refused);
        assert_eq!(asked(&setup).len(), before, "somebody was asked");
        let entries = setup
            .entries(&AuditAction::SECURITY_ACCOUNT_PROFILE_MISMATCH)
            .await;
        assert_eq!(entries.len(), usize::from(n));
        assert_targets(entries.last().unwrap(), id);
    }
}

/// Only the database is asked for it, so no wait holds it up.
#[sqlx::test(migrations = false)]
async fn a_kept_refusal_is_stored_during_a_pause(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    let other = link(&setup, 2).await;
    script_refresh(&setup, 1);
    setup.bedrock.script_session(Script::Answer(Err(no_session(
        Endpoint::PlayFabLogin,
        BedrockSessionError::Banned,
    ))));
    setup.store.fail_writes_after(1, 1);
    assert_busy(&login(&setup, id).await);
    setup
        .bedrock
        .script_refresh(Script::Answer(Err(RefreshError::Failed(
            Failure::RateLimited,
        ))));
    login(&setup, other).await.unwrap_err();

    let answer = login(&setup, id).await;

    assert_not_active(
        &answer,
        AccountStatus::Refused(RefusalReason::BedrockBanned),
    );
}

/// It was said of the old sign-in, so whoever links the account again isn't
/// stopped by it.
#[sqlx::test(migrations = false)]
async fn a_kept_refusal_says_nothing_of_a_new_link(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_refresh(&setup, 1);
    setup.bedrock.script_session(Script::Answer(Err(no_session(
        Endpoint::PlayFabLogin,
        BedrockSessionError::NoPlayer,
    ))));
    setup.store.fail_writes_after(1, 1);
    assert_busy(&login(&setup, id).await);
    setup.relink_bedrock(id, "bedrock-relinked").await;
    script_session(&setup, 2);
    script_token(&setup, 1);

    let answer = login(&setup, id).await;

    assert!(answer.is_ok(), "{answer:?}");
    assert_eq!(setup.status(id).await, AccountStatus::Active);
    assert_eq!(asked(&setup)[2..], ["relinked", "access-2", "session-2"]);
}

/// What `PlayFab` said of the player it made can get lost: with a write the
/// database had no time for and a restart behind it, or with the answer
/// itself. The next login finds the player and is told of nothing new. But it
/// isn't the one the account was linked with, so nobody plays as it.
#[sqlx::test(migrations = false)]
async fn a_player_made_unnoticed_is_never_played_as(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let mut setup = Setup::new(options).await;
    let said = Ok(BedrockSession {
        new_player: Some(true),
        player: Some(player(9)),
        ..bedrock_session("bedrock-session-1", at(T0 + DAY))
    });
    let lost = Err(no_session(
        Endpoint::PlayFabLogin,
        BedrockSessionError::Failed(Failure::TimedOut),
    ));
    // The session that finds it, or one that fails behind `PlayFab`'s login.
    let found = Ok(BedrockSession {
        player: Some(player(9)),
        ..bedrock_session("bedrock-session-2", at(T0 + DAY))
    });
    let found_behind_a_fault = Err(BedrockSessionFailure {
        player: Some(player(9)),
        ..no_session(
            Endpoint::BedrockSession,
            BedrockSessionError::Failed(Failure::TimedOut),
        )
    });
    let (logs, guard) = json_logs();

    for (n, first, next) in [(1_u8, said, found), (2, lost, found_behind_a_fault)] {
        let id = link(&setup, n).await;
        script_refresh(&setup, 1);
        setup.bedrock.script_session(Script::Answer(first));
        setup.store.fail_writes_after(1, 1);
        login(&setup, id).await.unwrap_err();
        setup.store.fail_next_writes(0);
        let status_meanwhile = setup.status(id).await;
        setup.restart();
        script_refresh(&setup, 2);
        setup.bedrock.script_session(Script::Answer(next));
        let before = asked(&setup).len();

        let answer = login(&setup, id).await;
        let again = login(&setup, id).await;

        assert_eq!(status_meanwhile, AccountStatus::Active);
        let refused = AccountStatus::Refused(RefusalReason::NoBedrockPlayer);
        assert_not_active(&answer, refused);
        assert_not_active(&again, refused);
        assert_eq!(setup.status(id).await, refused);
        assert_eq!(asked(&setup)[before..], ["refresh-1", "access-2"]);
    }
    drop(guard);
    assert_eq!(levels(&logs, OTHER_PLAYER), ["ERROR"; 2], "{}", logs.text());
}

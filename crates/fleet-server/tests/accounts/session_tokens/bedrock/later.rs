//! What passes by itself: every fault that isn't the account's backs it off
//! and is asked again, a 429 pauses both editions, and a new refresh token
//! that couldn't be stored waits for the next request. And what doesn't: a
//! stored sign-in that can't be read.

use core::time::Duration;

use fleet_core::account::AccountStatus;
use fleet_core::audit::AuditAction;
use fleet_core::system::RandomError;
use fleet_server::app::session_tokens::SessionTokenError;
use fleet_server::ports::bedrock_auth::{
    BedrockSessionError, KeyError, LoginTokenError, MultiplayerError,
};
use fleet_server::ports::bedrock_record::RecordRule;
use fleet_server::ports::msauth::{Endpoint, Failure, RefreshError, Rule};
use fleet_server::ports::store::StoreError;
use fleet_server::ports::vault::{Vault as _, VaultError, VaultPurpose};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::{GAMERTAG, asked, ends, link, login, script_refresh, script_session, script_token};
use crate::support::bedrock::{Token, bedrock_session, no_session};
use crate::support::msauth::{Script, gated};
use crate::support::service::{
    PROFILE, Setup, T0, at, bounded, json_logs, levels, mc_session, ms_tokens, xuid,
};

const UNUSABLE: &str = "an account's stored refresh token can't be used";
const KEPT: &str = "an account's rotated refresh token couldn't be stored; it's kept until a later request stores it";

/// Where a login fails, and with what.
enum Fault {
    Refresh(Failure),
    Session(Endpoint, BedrockSessionError),
    /// No random bytes for the login's key pair.
    Pair,
    Multiplayer(MultiplayerError),
    /// A token that makes no login.
    Token(Token),
}

/// What the request after the backoff asks for: everything again, or only a
/// multiplayer token, with the session it has.
const ALL: [&str; 3] = ["refresh-1", "access-2", "session-2"];
const TOKEN_ALONE: [&str; 1] = ["session-1"];

/// (the fault, what the request after the backoff asks for)
fn faults(n: u8) -> Vec<(Fault, &'static [&'static str])> {
    let unexpected = |endpoint, rule| Failure::Unexpected { endpoint, rule };
    let token = || Token::of(xuid(n), GAMERTAG, ends());
    vec![
        // Nothing came back, so the old refresh token still stands.
        (
            Fault::Refresh(Failure::Unavailable { status: 503 }),
            &["refresh-0", "access-2", "session-2"],
        ),
        (
            Fault::Session(
                Endpoint::XboxDevice,
                BedrockSessionError::Failed(Failure::Unreachable),
            ),
            &ALL,
        ),
        (
            Fault::Session(
                Endpoint::PlayFabLogin,
                BedrockSessionError::Failed(unexpected(Endpoint::PlayFabLogin, Rule::Status(400))),
            ),
            &ALL,
        ),
        (
            Fault::Session(
                Endpoint::XboxDevice,
                BedrockSessionError::Key(KeyError::Refused),
            ),
            &ALL,
        ),
        (Fault::Pair, &TOKEN_ALONE),
        (
            Fault::Multiplayer(MultiplayerError::Failed(Failure::TimedOut)),
            &TOKEN_ALONE,
        ),
        // A session that isn't taken when it's new, or whose token makes no
        // login, is the one thing a later request can change.
        (Fault::Multiplayer(MultiplayerError::SessionRefused), &ALL),
        (Fault::Token(token().for_another_key()), &ALL),
        (
            Fault::Token(token().with("xid", serde_json::Value::Null)),
            &ALL,
        ),
    ]
}

/// Scripts a login that ends with `fault`.
fn script(setup: &Setup, fault: Fault) {
    match fault {
        Fault::Refresh(failure) => setup
            .bedrock
            .script_refresh(Script::Answer(Err(RefreshError::Failed(failure)))),
        Fault::Session(endpoint, error) => {
            script_refresh(setup, 1);
            setup
                .bedrock
                .script_session(Script::Answer(Err(no_session(endpoint, error))));
        }
        Fault::Pair => {
            script_session(setup, 1);
            setup.keys.random.fail_next(RandomError::Unavailable);
        }
        Fault::Multiplayer(error) => {
            script_session(setup, 1);
            setup.bedrock.script_token(Script::Answer(Err(error)));
        }
        Fault::Token(token) => {
            script_session(setup, 1);
            setup.bedrock.script_token(Script::Answer(Ok(token)));
        }
    }
}

#[sqlx::test(migrations = false)]
async fn a_fault_that_isnt_the_accounts_backs_it_off_and_is_asked_again(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;

    for n in 1..=9_u8 {
        let (fault, then) = faults(n).remove(usize::from(n) - 1);
        let id = link(&setup, n).await;
        script(&setup, fault);

        let failed = login(&setup, id).await.unwrap_err();
        let before = asked(&setup).len();
        setup.clock.advance(Duration::from_millis(4_999));
        let waiting = login(&setup, id).await;
        let meanwhile = asked(&setup).len();
        setup.clock.advance(Duration::from_millis(1));
        if then.len() > 1 {
            script_session(&setup, 2);
        }
        script_token(&setup, n);
        let next = login(&setup, id).await;

        assert!(failed.retryable(), "{n}: {failed:?}");
        let expected = match n {
            1 => matches!(
                failed,
                SessionTokenError::Microsoft(Failure::Unavailable { status: 503 })
            ),
            2..=4 => matches!(failed, SessionTokenError::BedrockSession(_)),
            5 => matches!(
                failed,
                SessionTokenError::LoginKey(KeyError::Random(RandomError::Unavailable))
            ),
            6 | 7 => matches!(failed, SessionTokenError::BedrockToken(_)),
            8 => matches!(
                failed,
                SessionTokenError::BedrockLogin(LoginTokenError::OtherKey)
            ),
            _ => matches!(
                failed,
                SessionTokenError::BedrockLogin(LoginTokenError::Missing("xid"))
            ),
        };
        assert!(expected, "{n}: {failed:?}");
        assert!(
            matches!(waiting, Err(SessionTokenError::BackingOff { .. })),
            "{n}: {waiting:?}"
        );
        assert_eq!(meanwhile, before, "{n}: asked while it backs off");
        assert!(next.is_ok(), "{n}: {next:?}");
        assert_eq!(asked(&setup)[before..], *then, "{n}");
        assert_eq!(setup.status(id).await, AccountStatus::Active);
    }
    assert_eq!(
        setup.entries(&AuditAction::ACCOUNT_SET_STATUS).await,
        [],
        "a fault that passes changed an account's status"
    );
}

/// Each step asks another service, and a limit at any of them is the
/// server's.
#[sqlx::test(migrations = false)]
async fn a_429_at_any_step_makes_another_account_wait(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let other = link(&setup, 9).await;
    for n in 1..=3 {
        let limited = link(&setup, n).await;
        match n {
            1 => setup
                .bedrock
                .script_refresh(Script::Answer(Err(RefreshError::Failed(
                    Failure::RateLimited,
                )))),
            2 => {
                script_refresh(&setup, n);
                setup.bedrock.script_session(Script::Answer(Err(no_session(
                    Endpoint::XboxSisu,
                    BedrockSessionError::Failed(Failure::RateLimited),
                ))));
            }
            _ => {
                script_session(&setup, n);
                setup
                    .bedrock
                    .script_token(Script::Answer(Err(MultiplayerError::Failed(
                        Failure::RateLimited,
                    ))));
            }
        }
        login(&setup, limited).await.unwrap_err();
        let before = asked(&setup).len();

        let waits = login(&setup, other).await;

        assert!(
            matches!(waits, Err(SessionTokenError::BackingOff { .. })),
            "step {n}: {waits:?}"
        );
        assert_eq!(asked(&setup).len(), before, "step {n}");
        // Longer than the longest pause.
        setup.clock.advance(Duration::from_hours(1));
    }
}

/// The services limit the server, not an account: whoever hears it first,
/// both editions wait. A login that works ends the pause's run.
#[sqlx::test(migrations = false)]
async fn a_429_pauses_the_accounts_of_both_editions(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let bedrock = link(&setup, 1).await;
    let other = link(&setup, 2).await;
    let java = setup
        .link(3, "AfkBot3", PROFILE, AccountStatus::Active, "refresh-0")
        .await;
    script_session(&setup, 1);
    setup
        .bedrock
        .script_token(Script::Answer(Err(MultiplayerError::Failed(
            Failure::RateLimited,
        ))));

    login(&setup, bedrock).await.unwrap_err();
    setup.clock.advance(Duration::from_millis(29_999));
    let java_waits = bounded(setup.service.session(java, false)).await;
    let other_waits = login(&setup, other).await;
    setup.clock.advance(Duration::from_millis(1));
    setup
        .fake
        .script_refresh(Script::Answer(Err(RefreshError::Failed(
            Failure::RateLimited,
        ))));
    bounded(setup.service.session(java, false))
        .await
        .unwrap_err();
    setup.clock.advance(Duration::from_millis(59_999));
    let bedrock_waits = login(&setup, bedrock).await;
    setup.clock.advance(Duration::from_millis(1));
    script_token(&setup, 1);
    let after = login(&setup, bedrock).await;
    // The run is over, so the next pause is 30 s again.
    setup
        .fake
        .script_refresh(Script::Answer(Err(RefreshError::Failed(
            Failure::RateLimited,
        ))));
    bounded(setup.service.session(java, false))
        .await
        .unwrap_err();
    setup.clock.advance(Duration::from_secs(30));
    script_token(&setup, 1);
    let after_30_s = login(&setup, bedrock).await;

    let waits = |answer: &Result<_, SessionTokenError>| {
        matches!(answer, Err(SessionTokenError::BackingOff { .. }))
    };
    assert!(
        matches!(java_waits, Err(SessionTokenError::BackingOff { .. })),
        "{java_waits:?}"
    );
    assert!(waits(&other_waits), "{other_waits:?}");
    assert!(waits(&bedrock_waits), "{bedrock_waits:?}");
    assert!(after.is_ok(), "{after:?}");
    assert!(after_30_s.is_ok(), "{after_30_s:?}");
}

/// The old token is worthless once Microsoft answered with a new one, so a
/// new one that couldn't be stored is kept, with the device it belongs to,
/// and stored before the next request does anything else.
#[sqlx::test(migrations = false)]
async fn a_new_token_that_couldnt_be_stored_is_kept_for_the_next_request(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    let (device, _) = setup.stored_sign_in(id).await;
    script_refresh(&setup, 1);
    setup.store.fail_next_writes(1);
    let (logs, guard) = json_logs();

    let failed = login(&setup, id).await;
    let stored = setup.stored_sign_in(id).await;
    script_session(&setup, 2);
    script_token(&setup, 1);
    let next = login(&setup, id).await;

    drop(guard);
    assert!(
        matches!(failed, Err(SessionTokenError::Store(StoreError::Busy))),
        "{failed:?}"
    );
    assert_eq!(stored, (device, "bedrock-refresh-0".to_owned()));
    assert!(next.is_ok(), "{next:?}");
    assert_eq!(
        asked(&setup),
        ["refresh-0", "refresh-1", "access-2", "session-2"]
    );
    assert_eq!(
        setup.stored_sign_in(id).await,
        (device, "bedrock-refresh-2".to_owned())
    );
    assert_eq!(levels(&logs, KEPT), ["ERROR"], "{}", logs.text());
}

/// A kept token is stored while the accounts wait too, since only the
/// database is asked for it. The wait holds behind it all the same.
#[sqlx::test(migrations = false)]
async fn a_kept_token_is_stored_during_a_pause_and_nobody_is_asked(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    let other = link(&setup, 2).await;
    script_refresh(&setup, 1);
    setup.store.fail_next_writes(1);
    login(&setup, id).await.unwrap_err();
    setup
        .bedrock
        .script_refresh(Script::Answer(Err(RefreshError::Failed(
            Failure::RateLimited,
        ))));
    login(&setup, other).await.unwrap_err();
    let before = asked(&setup).len();

    let answer = login(&setup, id).await;

    assert!(
        matches!(answer, Err(SessionTokenError::BackingOff { .. })),
        "{answer:?}"
    );
    assert_eq!(asked(&setup).len(), before);
    let (_, stored) = setup.stored_sign_in(id).await;
    assert_eq!(stored, "bedrock-refresh-1");
}

/// The refresh may have reached Microsoft, so what it brings is stored
/// whether its caller is still there or not.
#[sqlx::test(migrations = false)]
async fn a_caller_that_left_still_leaves_the_new_token_and_the_session(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_session(&setup, 1);
    let (script, mut gate) = gated();
    setup.bedrock.script_token(script);
    let mut left = Box::pin(setup.service.bedrock_login(id, false));

    bounded(async {
        tokio::select! {
            biased;
            answer = &mut left => panic!("answered before its token came: {answer:?}"),
            () = gate.entered() => {}
        }
    })
    .await;
    drop(left);
    gate.release(Ok(Token::of(xuid(1), GAMERTAG, ends())));
    script_token(&setup, 1);
    let next = login(&setup, id).await;

    assert!(next.is_ok(), "{next:?}");
    assert_eq!(
        asked(&setup),
        ["refresh-0", "access-1", "session-1", "session-1"]
    );
    assert_eq!(setup.stored_sign_in(id).await.1, "bedrock-refresh-1");
}

/// A sign-in that can't be read stays unreadable, so it isn't tried again,
/// and nobody is asked with a guess. Its account keeps its status: the fault
/// is the server's, a vault key that's gone for one.
#[sqlx::test(migrations = false)]
async fn a_stored_sign_in_that_cant_be_read_is_an_error_and_nobody_is_asked(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let sealed = |n: u8, plaintext: &[u8]| {
        setup
            .vault
            .seal(
                VaultPurpose::MsBedrockSignIn,
                Setup::account_id(n).into(),
                plaintext,
            )
            .unwrap()
    };
    let another_accounts = sealed(9, b"anything");
    let no_record = sealed(2, &[7; 60]);
    let (logs, guard) = json_logs();

    let mut answers = Vec::new();
    for (n, envelope) in [(1, another_accounts), (2, no_record)] {
        let id = setup
            .link_bedrock_with_envelope(n, GAMERTAG, AccountStatus::Active, envelope)
            .await;
        answers.push(login(&setup, id).await.unwrap_err());
        assert_eq!(setup.status(id).await, AccountStatus::Active);
    }

    drop(guard);
    assert!(
        matches!(
            answers.as_slice(),
            [
                SessionTokenError::Envelope(VaultError::Rejected { key_id: 1 }),
                SessionTokenError::StoredSignIn(RecordRule::Form),
            ]
        ),
        "{answers:?}"
    );
    assert!(answers.iter().all(|answer| !answer.retryable()));
    assert_eq!(asked(&setup), Vec::<String>::new());
    assert_eq!(setup.server_entries().await, 0);
    assert_eq!(levels(&logs, UNUSABLE), ["ERROR"; 2], "{}", logs.text());
}

/// A login always asks Minecraft's service, so a stopping server makes none,
/// kept session or not. What runs still ends, and its token is stored.
#[sqlx::test(migrations = false)]
async fn a_stopping_server_makes_no_login_and_stores_what_a_running_one_got(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    let (script, mut gate) = gated();
    setup.bedrock.script_refresh(script);
    setup
        .bedrock
        .script_session(Script::Answer(Ok(bedrock_session(
            "bedrock-session-1",
            ends(),
        ))));

    let running = bounded(async {
        tokio::join!(setup.service.bedrock_login(id, false), async {
            gate.entered().await;
            setup.stop.cancel();
            gate.release(Ok(ms_tokens("bedrock-access-1", "bedrock-refresh-1")));
        })
        .0
    })
    .await;
    bounded(setup.service.shutdown()).await;
    let with_a_kept_session = login(&setup, id).await;

    for answer in [running, with_a_kept_session] {
        assert!(
            matches!(answer, Err(SessionTokenError::ShuttingDown)),
            "{answer:?}"
        );
    }
    assert_eq!(asked(&setup), ["refresh-0", "access-1"]);
    assert_eq!(setup.stored_sign_in(id).await.1, "bedrock-refresh-1");
}

/// Each login asks Minecraft's service, which a kept session saves a Java
/// account. An agent that asks again and again would bring a 429 there, and
/// with it the pause of every account. So an account has ten logins, and one
/// more a minute: more than a bot needs that comes back after every kick.
#[sqlx::test(migrations = false)]
async fn an_account_has_ten_logins_at_once_and_then_one_a_minute(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    let other = link(&setup, 2).await;
    script_session(&setup, 1);
    for _ in 0..11 {
        script_token(&setup, 1);
    }

    for _ in 0..10 {
        login(&setup, id).await.unwrap();
    }
    let eleventh = login(&setup, id).await;
    setup.clock.advance(Duration::from_millis(59_999));
    let too_soon = login(&setup, id).await;
    setup.clock.advance(Duration::from_millis(1));
    let a_minute_later = login(&setup, id).await;
    script_session(&setup, 1);
    script_token(&setup, 2);
    let others = login(&setup, other).await;

    for refused in [eleventh, too_soon] {
        assert!(
            matches!(refused, Err(SessionTokenError::BackingOff { until }) if until == at(T0 + 60_000)),
            "{refused:?}"
        );
    }
    assert!(a_minute_later.is_ok(), "{a_minute_later:?}");
    assert!(others.is_ok(), "{others:?}");
}

/// A Java session and a Bedrock login are two things: an account's backoff
/// and its kept session hold for it alone.
#[sqlx::test(migrations = false)]
async fn a_bedrock_accounts_backoff_is_its_own(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let failing = link(&setup, 1).await;
    let other = link(&setup, 2).await;
    let java = setup
        .link(3, "AfkBot3", PROFILE, AccountStatus::Active, "refresh-0")
        .await;
    setup
        .bedrock
        .script_refresh(Script::Answer(Err(RefreshError::Failed(
            Failure::Unreachable,
        ))));
    login(&setup, failing).await.unwrap_err();
    script_session(&setup, 1);
    script_token(&setup, 2);
    setup
        .fake
        .script_refresh(Script::Answer(Ok(ms_tokens("access-1", "refresh-1"))));
    setup.fake.script_session(Script::Answer(Ok(mc_session(
        "minecraft-1",
        PROFILE,
        "AfkBot3",
    ))));

    let other = login(&setup, other).await;
    let java = bounded(setup.service.session(java, false)).await;
    let failing = login(&setup, failing).await;

    assert!(other.is_ok(), "{other:?}");
    assert!(java.is_ok(), "{java:?}");
    assert!(
        matches!(failing, Err(SessionTokenError::BackingOff { .. })),
        "{failing:?}"
    );
}

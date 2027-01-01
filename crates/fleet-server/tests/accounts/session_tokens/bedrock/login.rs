//! A login's way: the refresh, whose token is stored first, the session,
//! which is kept, and a token for a key pair of the login's own.

use core::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use fleet_core::audit::{AuditAction, RecordedValue};
use fleet_core::system::Clock as _;
use fleet_core::time::add;
use fleet_server::app::session_tokens::SessionTokenError;
use fleet_server::ports::bedrock_auth::MultiplayerError;
use fleet_server::ports::msauth::Failure;
use secrecy::ExposeSecret as _;
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::{
    GAMERTAG, asked, ends, keys_asked_with, link, login, script_refresh, script_session,
    script_token, token_of,
};
use crate::support::bedrock::{BedrockCall, Token, bedrock_session};
use crate::support::msauth::{Script, gated};
use crate::support::service::{
    DAY, Setup, T0, assert_targets, at, bounded, metadata, ms_tokens, poll_once, text, xuid,
};

const MINUTE: u64 = 60_000;
const HOUR: u64 = 60 * MINUTE;

/// The claim `name` in a token.
fn claim(token: &str, name: &str) -> Value {
    let claims = token.split('.').nth(1).unwrap();
    let claims: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims).unwrap()).unwrap();
    claims[name].clone()
}

#[sqlx::test(migrations = false)]
async fn a_login_takes_a_refresh_a_session_and_a_token_for_its_own_key(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    let (device, _) = setup.stored_sign_in(id).await;
    script_session(&setup, 1);
    script_token(&setup, 1);

    let login = login(&setup, id).await.unwrap();

    let keys = keys_asked_with(&setup);
    assert_eq!(
        setup.bedrock.calls(),
        [
            BedrockCall::Refresh {
                refresh_token: "bedrock-refresh-0".to_owned()
            },
            BedrockCall::Session {
                access_token: "bedrock-access-1".to_owned(),
                device,
            },
            BedrockCall::MultiplayerToken {
                header: "MCToken bedrock-session-1".to_owned(),
                key: keys[0].clone(),
            },
        ]
    );
    assert_eq!(
        claim(&token_of(&login), "cpk"),
        json!(STANDARD.encode(&keys[0]))
    );
    assert_eq!(login.device_id, device.id);
    assert_eq!(login.expires_at, ends());
    assert_eq!(login.gamertag.unwrap().as_str(), GAMERTAG);
    assert_eq!(setup.fake.calls(), [], "Java's sign-in was asked for");
}

/// Microsoft no longer takes the old token once it gave a new one, so the
/// new one is in the row before anything else can fail.
#[sqlx::test(migrations = false)]
async fn the_new_refresh_token_is_stored_first_beside_the_same_device(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    let (device, _) = setup.stored_sign_in(id).await;
    script_refresh(&setup, 1);
    let (script, mut gate) = gated();
    setup.bedrock.script_session(script);
    script_token(&setup, 1);

    let (answer, stored) = bounded(async {
        tokio::join!(setup.service.bedrock_login(id, false), async {
            gate.entered().await;
            let stored = setup.stored_sign_in(id).await;
            gate.release(Ok(bedrock_session("bedrock-session-1", at(T0 + DAY))));
            stored
        })
    })
    .await;

    assert!(answer.is_ok(), "{answer:?}");
    assert_eq!(stored, (device, "bedrock-refresh-1".to_owned()));
    assert_eq!(setup.stored_sign_in(id).await, stored);
    let entries = setup.entries(&AuditAction::ACCOUNT_REFRESH).await;
    assert_eq!(entries.len(), 1);
    assert_targets(&entries[0], id);
    assert_eq!(
        entries[0].metadata.entries(),
        metadata(&[("rotated", RecordedValue::Bool(true))])
    );
    assert_eq!(setup.keys.devices(), [], "an account keeps its device");
}

#[sqlx::test(migrations = false)]
async fn each_login_has_a_key_and_a_token_of_its_own_from_one_session(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    let (device, _) = setup.stored_sign_in(id).await;
    script_session(&setup, 1);
    script_token(&setup, 1);
    script_token(&setup, 1);

    let first = login(&setup, id).await.unwrap();
    let second = login(&setup, id).await.unwrap();

    assert_eq!(
        asked(&setup),
        ["refresh-0", "access-1", "session-1", "session-1"]
    );
    let keys = keys_asked_with(&setup);
    assert_ne!(keys[0], keys[1]);
    assert_ne!(token_of(&first), token_of(&second));
    assert_ne!(
        first.key.secret().expose_secret(),
        second.key.secret().expose_secret()
    );
    assert_eq!((first.device_id, second.device_id), (device.id, device.id));
}

/// A kept session is used until 10 minutes before its service ends it, and
/// for a day at most, whatever the service says. (A table in one test:
/// rstest's cases can't take `sqlx::test`'s database.)
#[sqlx::test(migrations = false)]
async fn a_kept_session_is_used_until_shortly_before_its_end_and_a_day_at_most(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let cases = [
        // (it ends after, the next login comes after, it's used)
        (4 * HOUR, 4 * HOUR - 10 * MINUTE - 1, true),
        (4 * HOUR, 4 * HOUR - 10 * MINUTE, false),
        (720 * HOUR, 24 * HOUR - 10 * MINUTE - 1, true),
        (720 * HOUR, 24 * HOUR - 10 * MINUTE, false),
    ];

    for (n, (ends_after, next_after, used)) in (1_u8..).zip(cases) {
        let id = link(&setup, n).await;
        script_refresh(&setup, 1);
        setup
            .bedrock
            .script_session(Script::Answer(Ok(bedrock_session(
                "bedrock-session-1",
                add(setup.clock.now(), Duration::from_millis(ends_after)),
            ))));
        script_token(&setup, n);
        login(&setup, id).await.unwrap();
        setup.clock.advance(Duration::from_millis(next_after));
        let before = asked(&setup).len();
        if !used {
            script_session(&setup, 2);
        }
        script_token(&setup, n);

        let next = login(&setup, id).await;

        assert!(next.is_ok(), "case {n}: {next:?}");
        let expected: &[&str] = if used {
            &["session-1"]
        } else {
            &["refresh-1", "access-2", "session-2"]
        };
        assert_eq!(asked(&setup)[before..], *expected, "case {n}");
    }
}

#[sqlx::test(migrations = false)]
async fn a_fresh_login_uses_no_session_from_before_it(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_session(&setup, 1);
    script_token(&setup, 1);
    login(&setup, id).await.unwrap();
    script_session(&setup, 2);
    script_token(&setup, 1);

    bounded(setup.service.bedrock_login(id, true))
        .await
        .unwrap();

    assert_eq!(
        asked(&setup)[3..],
        ["refresh-1", "access-2", "session-2"],
        "the session from before was used again"
    );
}

/// A fresh login whose last step fails has made a session that no server saw
/// a login of, so the next one, fresh as well, takes that step alone. Once a
/// login left, the session is used up for a fresh one.
#[sqlx::test(migrations = false)]
async fn a_session_no_login_left_from_serves_a_fresh_one_and_then_no_other(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_session(&setup, 1);
    script_token(&setup, 1);
    login(&setup, id).await.unwrap();
    script_session(&setup, 2);
    setup
        .bedrock
        .script_token(Script::Answer(Err(MultiplayerError::Failed(
            Failure::TimedOut,
        ))));

    let failed = bounded(setup.service.bedrock_login(id, true)).await;
    setup.clock.advance(Duration::from_secs(5));
    script_token(&setup, 1);
    let retry = bounded(setup.service.bedrock_login(id, true)).await;
    let asked_by_retry = asked(&setup)[6..].to_vec();
    script_session(&setup, 3);
    script_token(&setup, 1);
    let refused_again = bounded(setup.service.bedrock_login(id, true)).await;

    assert!(
        matches!(failed, Err(SessionTokenError::BedrockToken(_))),
        "{failed:?}"
    );
    assert!(retry.is_ok(), "{retry:?}");
    assert_eq!(asked_by_retry, ["session-2"]);
    assert!(refused_again.is_ok(), "{refused_again:?}");
    assert_eq!(
        asked(&setup)[7..],
        ["refresh-2", "access-3", "session-3"],
        "a session that a login left from was used again"
    );
}

/// A session that was being started when the fresh request came may be the
/// one the server just refused, so it doesn't count either.
#[sqlx::test(migrations = false)]
async fn a_fresh_login_uses_no_session_that_was_being_started_when_it_came(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_refresh(&setup, 1);
    let (script, mut gate) = gated();
    setup.bedrock.script_session(script);
    script_session(&setup, 2);
    script_token(&setup, 1);
    script_token(&setup, 1);

    let (first, fresh) = bounded(async {
        tokio::join!(setup.service.bedrock_login(id, false), async {
            gate.entered().await;
            let mut fresh = Box::pin(setup.service.bedrock_login(id, true));
            assert!(poll_once(&mut fresh).await.is_none());
            gate.release(Ok(bedrock_session("bedrock-session-1", at(T0 + DAY))));
            fresh.await
        })
    })
    .await;

    assert!(first.is_ok() && fresh.is_ok(), "{first:?} {fresh:?}");
    assert_eq!(
        asked(&setup)[2..],
        ["session-1", "refresh-1", "access-2", "session-2"]
    );
}

/// Who links an account again wants the new sign-in used, and a refusal of
/// the old one's session must not be held against it.
#[sqlx::test(migrations = false)]
async fn a_login_after_a_new_link_uses_the_new_sign_in(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_session(&setup, 1);
    script_token(&setup, 1);
    login(&setup, id).await.unwrap();
    setup.relink_bedrock(id, "bedrock-relinked").await;
    script_session(&setup, 2);
    script_token(&setup, 1);

    login(&setup, id).await.unwrap();

    assert_eq!(asked(&setup)[3..], ["relinked", "access-2", "session-2"]);
}

/// Two requests at once make two logins, and refresh the token once. The
/// second is a fresh one: the session it uses was started after it came.
#[sqlx::test(migrations = false)]
async fn a_login_that_waited_for_another_uses_the_session_it_started(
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
            at(T0 + DAY),
        ))));
    script_token(&setup, 1);
    script_token(&setup, 1);

    let (first, second) = bounded(async {
        tokio::join!(setup.service.bedrock_login(id, false), async {
            gate.entered().await;
            let mut second = Box::pin(setup.service.bedrock_login(id, true));
            assert!(poll_once(&mut second).await.is_none());
            gate.release(Ok(ms_tokens("bedrock-access-1", "bedrock-refresh-1")));
            second.await
        })
    })
    .await;

    assert_ne!(token_of(&first.unwrap()), token_of(&second.unwrap()));
    assert_eq!(
        asked(&setup),
        ["refresh-0", "access-1", "session-1", "session-1"]
    );
}

/// The service may end a session earlier than it said. That says nothing
/// about the account, so the same request goes on with a new one.
#[sqlx::test(migrations = false)]
async fn a_kept_session_that_is_no_longer_taken_is_replaced_at_once(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_session(&setup, 1);
    script_token(&setup, 1);
    login(&setup, id).await.unwrap();
    setup
        .bedrock
        .script_token(Script::Answer(Err(MultiplayerError::SessionRefused)));
    script_session(&setup, 2);
    script_token(&setup, 1);
    script_token(&setup, 1);

    let replaced = login(&setup, id).await;
    let next = login(&setup, id).await;

    assert!(replaced.is_ok(), "{replaced:?}");
    assert!(next.is_ok(), "{next:?}");
    assert_eq!(
        asked(&setup)[3..],
        [
            "session-1",
            "refresh-1",
            "access-2",
            "session-2",
            "session-2"
        ]
    );
}

#[sqlx::test(migrations = false)]
async fn a_new_gamertag_is_stored_and_one_nobody_can_read_changes_nothing(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    let bot = setup.add_bot(1).await;
    script_session(&setup, 1);
    setup.bedrock.script_token(Script::Answer(Ok(
        Token::of(xuid(1), GAMERTAG, ends()).with("xname", json!(""))
    )));
    setup
        .bedrock
        .script_token(Script::Answer(Ok(Token::of(xuid(1), "New Name", ends()))));

    let unread = login(&setup, id).await.unwrap();
    let kept = setup.account(id).await.name;
    let heard_nothing = setup.heard.take();
    let renamed = login(&setup, id).await.unwrap();

    assert_eq!(unread.gamertag, None);
    assert_eq!(kept.as_str(), GAMERTAG);
    assert_eq!(heard_nothing, []);
    assert_eq!(renamed.gamertag.unwrap().as_str(), "New Name");
    assert_eq!(setup.account(id).await.name.as_str(), "New Name");
    assert_eq!(setup.heard.take(), setup.heard.once(&[bot]));
    let entries = setup.entries(&AuditAction::ACCOUNT_RENAME).await;
    assert_eq!(entries.len(), 1);
    assert_targets(&entries[0], id);
    assert_eq!(
        entries[0].metadata.entries(),
        metadata(&[
            ("name", text("New Name")),
            ("previous_name", text(GAMERTAG))
        ])
    );
}

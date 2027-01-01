//! The whole time a login may take. Its caller waits [`WAIT_BOUND`]; the
//! sign-in's calls take 100 s at worst, and every write and read between
//! them may wait for the database. So the last step, a multiplayer token and
//! the write behind it, is only begun while there's time for it.
//!
//! The manual clock says how long each call took. Nothing here waits.

use core::time::Duration;

use fleet_core::id::AccountId;
use fleet_core::system::Clock as _;
use fleet_core::time::{add, sub};
use fleet_server::app::session_tokens::{LAST_STEP_BOUND, SessionTokenError, WAIT_BOUND};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::{GAMERTAG, asked, ends, link, login, script_session, script_token};
use crate::support::bedrock::{Token, bedrock_session};
use crate::support::msauth::gated;
use crate::support::service::{Setup, bounded, ms_tokens, poll_once, xuid};

/// The adapter's bounds: a refresh, and a session.
const REFRESH: Duration = Duration::from_secs(20);
const SESSION: Duration = Duration::from_secs(60);
/// How long after its request a login's last step may still begin.
const LAST_BEGIN: Duration = WAIT_BOUND.checked_sub(LAST_STEP_BOUND).unwrap();

/// A login for a new account whose refresh and session take `refresh` and
/// `session`.
async fn slow_login(
    setup: &Setup,
    refresh: Duration,
    session: Duration,
) -> Result<(), SessionTokenError> {
    let id = link(setup, 1).await;
    slow_sign_in(setup, id, false, refresh, session).await
}

/// A login of `id` whose refresh and session take `refresh` and `session`.
async fn slow_sign_in(
    setup: &Setup,
    id: AccountId,
    fresh: bool,
    refresh: Duration,
    session: Duration,
) -> Result<(), SessionTokenError> {
    let (refreshes, mut refreshing) = gated();
    setup.bedrock.script_refresh(refreshes);
    let (starts, mut starting) = gated();
    setup.bedrock.script_session(starts);
    bounded(async {
        tokio::join!(setup.service.bedrock_login(id, fresh), async {
            refreshing.entered().await;
            setup.clock.advance(refresh);
            refreshing.release(Ok(ms_tokens("bedrock-access-1", "bedrock-refresh-1")));
            starting.entered().await;
            setup.clock.advance(session);
            let ends = add(setup.clock.now(), Duration::from_hours(24));
            starting.release(Ok(bedrock_session("bedrock-session-1", ends)));
        })
        .0
    })
    .await
    .map(drop)
}

/// The slowest sign-in that Microsoft's side can make of it still ends in a
/// login, as long as the database doesn't make it wait as well.
#[sqlx::test(migrations = false)]
async fn a_login_is_made_while_there_is_time_for_its_last_step(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let left = LAST_BEGIN.checked_sub(REFRESH + SESSION).unwrap();
    script_token(&setup, 1);

    let made = slow_login(&setup, REFRESH, SESSION + left).await;

    assert!(made.is_ok(), "{made:?}");
    assert_eq!(asked(&setup), ["refresh-0", "access-1", "session-1"]);
}

/// A token nobody waits for any more would be thrown away. The session is
/// kept instead, and the request after it takes only the last step.
#[sqlx::test(migrations = false)]
async fn a_login_too_late_for_its_last_step_leaves_the_session_to_the_next_request(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let left = LAST_BEGIN.checked_sub(REFRESH + SESSION).unwrap();

    let late = slow_login(&setup, REFRESH, SESSION + left + Duration::from_millis(1)).await;
    let asked_late = asked(&setup);
    script_token(&setup, 1);
    let next = login(&setup, Setup::account_id(1)).await;

    let late = late.unwrap_err();
    assert!(matches!(late, SessionTokenError::TimedOut), "{late:?}");
    assert!(late.retryable());
    assert_eq!(asked_late, ["refresh-0", "access-1"]);
    assert!(next.is_ok(), "{next:?}");
    assert_eq!(asked(&setup)[2..], ["session-1"]);
}

/// The time counts from the request, also while it waits for another one's
/// flight.
#[sqlx::test(migrations = false)]
async fn the_wait_for_another_login_counts_too(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_session(&setup, 1);
    script_token(&setup, 1);
    login(&setup, id).await.unwrap();
    let (script, mut gate) = gated();
    setup.bedrock.script_token(script);

    let (first, second) = bounded(async {
        tokio::join!(setup.service.bedrock_login(id, false), async {
            gate.entered().await;
            let mut second = Box::pin(setup.service.bedrock_login(id, false));
            assert!(poll_once(&mut second).await.is_none());
            setup.clock.advance(LAST_BEGIN + Duration::from_millis(1));
            gate.release(Ok(Token::of(xuid(1), GAMERTAG, ends())));
            second.await
        })
    })
    .await;

    assert!(first.is_ok(), "{first:?}");
    assert!(
        matches!(second, Err(SessionTokenError::TimedOut)),
        "{second:?}"
    );
}

/// A fresh request may not use the session its refused login came from. One
/// that no login left from yet can't be that one, whoever started it. So while
/// Microsoft's side is slow, a bot that asks freshly again comes through as
/// well, instead of signing in from the start until it has no try left.
#[sqlx::test(migrations = false)]
async fn a_fresh_login_too_late_for_its_last_step_leaves_the_session_to_a_fresh_one(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_session(&setup, 9);
    script_token(&setup, 1);
    login(&setup, id).await.unwrap();
    let too_long = LAST_BEGIN.checked_sub(REFRESH).unwrap() + Duration::from_millis(1);

    let late = slow_sign_in(&setup, id, true, REFRESH, too_long).await;
    let before = asked(&setup).len();
    script_token(&setup, 1);
    let retry = bounded(setup.service.bedrock_login(id, true)).await;

    assert!(matches!(late, Err(SessionTokenError::TimedOut)), "{late:?}");
    assert!(retry.is_ok(), "{retry:?}");
    assert_eq!(asked(&setup)[before..], ["session-1"]);
}

/// A clock that's set back, by an operator or by a server whose own ran
/// ahead, makes no account wait longer than it would have: its ten logins
/// come back a minute each, and its session counts a day at most.
#[sqlx::test(migrations = false)]
async fn a_clock_that_is_set_back_locks_no_account_out_and_keeps_no_session_longer(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    let setup = Setup::new(options).await;
    let id = link(&setup, 1).await;
    script_session(&setup, 1);
    for _ in 0..11 {
        script_token(&setup, 1);
    }
    for _ in 0..10 {
        login(&setup, id).await.unwrap();
    }
    setup
        .clock
        .set(sub(setup.clock.now(), Duration::from_hours(6)));

    let none_left = login(&setup, id).await;
    let a_minute_on = add(setup.clock.now(), Duration::from_mins(1));
    setup.clock.advance(Duration::from_mins(1));
    let one_more = login(&setup, id).await;
    setup.clock.advance(Duration::from_hours(24));
    let before = asked(&setup).len();
    script_session(&setup, 2);
    script_token(&setup, 1);
    let a_day_later = login(&setup, id).await;

    assert!(
        matches!(none_left, Err(SessionTokenError::BackingOff { until }) if until == a_minute_on),
        "{none_left:?}"
    );
    assert!(one_more.is_ok(), "{one_more:?}");
    assert!(a_day_later.is_ok(), "{a_day_later:?}");
    assert_eq!(
        asked(&setup)[before..],
        ["refresh-1", "access-2", "session-2"]
    );
}

//! The Bedrock sign-in's fake keeps its contract (ADR-0072): scripts answered
//! in order per method, a panic naming the method on an unscripted call, a log
//! of every call with what it got, and a multiplayer token that fits the key
//! it was asked with, and only that one.
//!
//! How a [`Script`] hangs and waits at a gate is the Microsoft fake's to show
//! ([`msauth_fake`](crate::msauth_fake)): both answer through the same code.

use core::future::Future;
use core::time::Duration;

use chrono::{DateTime, Utc};
use fleet_core::system::RandomError;
use fleet_core::value::Xuid;
use fleet_server::ports::bedrock_auth::{
    BedrockAuthProvider as _, BedrockKeys as _, BedrockSessionError, KeyError, LoginTokenError,
    MadeLogin, MultiplayerError,
};
use fleet_server::ports::msauth::{Endpoint, Failure, PollOutcome, RefreshError};
use rstest::rstest;
use serde_json::{Value, json};

use crate::support::bedrock::{
    BedrockCall, CountedKeys, FakeBedrockAuth, Token, bedrock_session, no_session,
};
use crate::support::msauth::{
    Script, access_token, device_code, device_flow, refresh_token, tokens,
};
use crate::support::service::xuid;

fn at() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

/// The end of every token here: four hours on.
fn ends() -> DateTime<Utc> {
    at() + Duration::from_hours(4)
}

/// `call`'s answer; a call that hangs fails the test.
async fn answered<T>(call: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(60), call)
        .await
        .expect("the fake answered")
}

/// The login a connection makes of `token`, asked for with a pair of its own.
async fn login(token: Token) -> Result<MadeLogin, LoginTokenError> {
    let fake = FakeBedrockAuth::new();
    let keys = CountedKeys::new(1);
    fake.script_token(Script::Answer(Ok(token)));
    let pair = keys.login_pair().unwrap();
    let session = bedrock_session("session-1", ends());
    let signed = answered(fake.multiplayer_token(&session, &pair.public))
        .await
        .unwrap();
    signed.into_login(pair, keys.device().unwrap().id, at())
}

#[tokio::test(start_paused = true)]
async fn each_method_answers_its_scripts_in_order_and_logs_what_it_got() {
    let fake = FakeBedrockAuth::new();
    let keys = CountedKeys::new(1);
    let device = keys.device().unwrap();
    let pair = keys.login_pair().unwrap();
    fake.script_start(Script::Answer(Ok(device_flow("code-1", "ABCD1234", at()))));
    fake.script_start(Script::Answer(Err(Failure::RateLimited)));
    fake.script_poll(Script::Answer(Ok(PollOutcome::Pending)));
    fake.script_refresh(Script::Answer(Ok(tokens("access-2", "refresh-2", at()))));
    fake.script_refresh(Script::Answer(Err(RefreshError::InvalidGrant)));
    fake.script_session(Script::Answer(Err(no_session(
        Endpoint::PlayFabLogin,
        BedrockSessionError::NoPlayer,
    ))));
    fake.script_session(Script::Answer(Ok(bedrock_session("session-1", ends()))));
    fake.script_token(Script::Answer(Err(MultiplayerError::SessionRefused)));
    let access = access_token("access-1");
    let refresh = refresh_token("refresh-1");

    let flow = answered(fake.start_device_flow()).await.unwrap();
    let second_start = answered(fake.start_device_flow()).await.unwrap_err();
    let poll = answered(fake.poll(&device_code("code-1"))).await.unwrap();
    let refreshed = answered(fake.refresh(&refresh)).await.unwrap();
    let second_refresh = answered(fake.refresh(&refresh)).await.unwrap_err();
    let first_session = answered(fake.bedrock_session(&access, &device))
        .await
        .unwrap_err();
    let session = answered(fake.bedrock_session(&access, &device))
        .await
        .unwrap();
    let token = answered(fake.multiplayer_token(&session, &pair.public))
        .await
        .unwrap_err();

    assert_eq!(flow.code.expose_secret(), "code-1");
    assert_eq!(second_start, Failure::RateLimited);
    assert!(matches!(poll, PollOutcome::Pending), "{poll:?}");
    assert_eq!(refreshed.refresh.expose_secret(), "refresh-2");
    assert_eq!(second_refresh, RefreshError::InvalidGrant);
    assert_eq!(first_session.error, BedrockSessionError::NoPlayer);
    assert_eq!(session.expires_at, ends());
    assert_eq!(session.new_player, Some(false));
    assert_eq!(token, MultiplayerError::SessionRefused);
    let signed_in = BedrockCall::Session {
        access_token: "access-1".to_owned(),
        device: (&device).into(),
    };
    let refreshed = BedrockCall::Refresh {
        refresh_token: "refresh-1".to_owned(),
    };
    assert_eq!(
        fake.calls(),
        [
            BedrockCall::StartDeviceFlow,
            BedrockCall::StartDeviceFlow,
            BedrockCall::Poll {
                device_code: "code-1".to_owned()
            },
            refreshed.clone(),
            refreshed,
            signed_in.clone(),
            signed_in,
            BedrockCall::MultiplayerToken {
                header: "MCToken session-1".to_owned(),
                key: pair.public.as_der().to_vec(),
            },
        ]
    );
}

#[tokio::test(start_paused = true)]
#[should_panic(expected = "FakeBedrockAuth::multiplayer_token was called with nothing scripted")]
async fn an_unscripted_call_panics_naming_the_method() {
    let pair = CountedKeys::new(1).login_pair().unwrap();
    let session = bedrock_session("session-1", ends());

    let _ = answered(FakeBedrockAuth::new().multiplayer_token(&session, &pair.public)).await;
}

#[tokio::test(start_paused = true)]
async fn a_scripted_token_becomes_the_login_it_says() {
    let made = login(Token::of(xuid(7), "Afk Bot1", ends())).await.unwrap();

    assert_eq!(made.xuid, xuid(7));
    assert_eq!(made.login.gamertag.unwrap().as_str(), "Afk Bot1");
    assert_eq!(made.login.expires_at, ends());
}

#[rstest]
#[case::another_key(Token::of(xuid(7), "AfkBot1", ends()).for_another_key(), LoginTokenError::OtherKey)]
#[case::no_xbox_id(
    Token::of(xuid(7), "AfkBot1", ends()).with("xid", Value::Null),
    LoginTokenError::Missing("xid")
)]
#[case::an_odd_xbox_id(
    Token::of(xuid(7), "AfkBot1", ends()).with("xid", json!("AfkBot1")),
    LoginTokenError::Malformed("xid")
)]
#[case::ended(Token::of(xuid(7), "AfkBot1", at()), LoginTokenError::End)]
#[tokio::test(start_paused = true)]
async fn a_scripted_token_that_doesnt_fit_is_refused_as_a_real_one(
    #[case] token: Token,
    #[case] expected: LoginTokenError,
) {
    assert_eq!(login(token).await.err(), Some(expected));
}

#[tokio::test(start_paused = true)]
async fn a_token_without_a_name_still_makes_a_login() {
    let token = Token::of(xuid(7), "AfkBot1", ends()).with("xname", Value::Null);

    let made = login(token).await.unwrap();

    assert_eq!((made.xuid, made.login.gamertag), (xuid(7), None::<_>));
}

#[test]
fn the_keys_record_each_device_and_can_fail() {
    let keys = CountedKeys::new(1);

    let first = keys.device().unwrap();
    let second = keys.device().unwrap();
    keys.random.fail_next(RandomError::Os { code: 5 });
    let failed = keys.device().unwrap_err();

    assert_eq!(keys.devices(), [(&first).into(), (&second).into()]);
    assert_ne!(keys.devices()[0], keys.devices()[1]);
    assert!(matches!(failed, KeyError::Random(_)), "{failed:?}");
}

/// The invented Xbox IDs are ones.
#[test]
fn an_invented_xbox_id_reads_back() {
    assert_eq!(xuid(7).to_string().parse::<Xuid>().unwrap(), xuid(7));
}

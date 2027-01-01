//! Nothing secret of a Bedrock account, and nothing that says who it is,
//! reaches a log line on any path, an error or a `Debug`.

use fleet_core::account::AccountStatus;
use fleet_core::id::AccountId;
use fleet_server::ports::bedrock_auth::{
    BedrockSession, BedrockSessionError, BedrockSessionFailure, MultiplayerError,
};
use fleet_server::ports::msauth::{Endpoint, Failure, RefreshError};
use fleet_server::ports::vault::{Vault as _, VaultPurpose};
use fleet_testkit::log_capture;
use secrecy::ExposeSecret as _;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::{GAMERTAG, ends, link, login, script_refresh, script_session, script_token, token_of};
use crate::support::bedrock::{
    Token, bedrock_session, no_session, player, player_written, written,
};
use crate::support::msauth::Script;
use crate::support::service::{DAY, Setup, T0, at, xuid};

/// What the login of `id` that fails says of it.
async fn failed(setup: &Setup, id: AccountId) -> String {
    let error = login(setup, id).await.unwrap_err();
    format!("{error} {error:?}")
}

/// Each account takes one way a login can end, with every log line of every
/// level captured, and what each error says. The count of the service's own
/// lines proves that the capture works.
#[sqlx::test(migrations = false)]
async fn nothing_of_a_bedrock_account_reaches_a_log_on_any_path(
    _pool: SqlitePoolOptions,
    options: SqliteConnectOptions,
) {
    log_capture::install().unwrap();
    let setup = Setup::new(options).await;
    // Every account is linked with the first player; another one is found later.
    let mut secrets = [player_written(1), player_written(2)].concat();
    let mut errors = Vec::new();
    for n in (1..=9).chain([11]) {
        let id = link(&setup, n).await;
        secrets.extend(written(&setup.stored_sign_in(id).await.0.key));
        secrets.push(xuid(n).to_string());
    }
    let id = Setup::account_id;
    let bedrock = &setup.bedrock;

    // A login with a new name, and one with the kept session.
    script_session(&setup, 1);
    bedrock.script_token(Script::Answer(Ok(Token::of(xuid(1), "New Name", ends()))));
    script_token(&setup, 1);
    for _ in 0..2 {
        let made = login(&setup, id(1)).await.unwrap();
        secrets.push(token_of(&made));
        secrets.extend(written(made.key.secret().expose_secret()));
        assert!(!format!("{made:?} {made:#?}").contains(&token_of(&made)));
    }
    // A kept session that's over, then a new one that isn't taken either.
    bedrock.script_token(Script::Answer(Err(MultiplayerError::SessionRefused)));
    script_session(&setup, 2);
    bedrock.script_token(Script::Answer(Err(MultiplayerError::SessionRefused)));
    errors.push(failed(&setup, id(1)).await);
    // Another account's token.
    script_session(&setup, 3);
    bedrock.script_token(Script::Answer(Ok(Token::of(xuid(99), GAMERTAG, ends()))));
    errors.push(failed(&setup, id(2)).await);
    secrets.push(xuid(99).to_string());
    // A refused refresh token, a banned player, and one that was made.
    bedrock.script_refresh(Script::Answer(Err(RefreshError::InvalidGrant)));
    errors.push(failed(&setup, id(3)).await);
    script_refresh(&setup, 4);
    bedrock.script_session(Script::Answer(Err(no_session(
        Endpoint::PlayFabLogin,
        BedrockSessionError::Banned,
    ))));
    errors.push(failed(&setup, id(4)).await);
    script_refresh(&setup, 5);
    bedrock.script_session(Script::Answer(Ok(BedrockSession {
        new_player: Some(true),
        ..bedrock_session("bedrock-session-5", at(T0 + DAY))
    })));
    errors.push(failed(&setup, id(5)).await);
    // Another player than the one it was linked with.
    script_refresh(&setup, 11);
    bedrock.script_session(Script::Answer(Ok(BedrockSession {
        player: Some(player(2)),
        ..bedrock_session("bedrock-session-11", at(T0 + DAY))
    })));
    errors.push(failed(&setup, id(11)).await);
    // A token that makes no login, and a session that failed.
    script_session(&setup, 6);
    bedrock.script_token(Script::Answer(Ok(
        Token::of(xuid(6), GAMERTAG, ends()).for_another_key()
    )));
    errors.push(failed(&setup, id(6)).await);
    script_refresh(&setup, 7);
    bedrock.script_session(Script::Answer(Err(BedrockSessionFailure {
        player: Some(player(1)),
        ..no_session(
            Endpoint::BedrockSession,
            BedrockSessionError::Failed(Failure::TimedOut),
        )
    })));
    errors.push(failed(&setup, id(7)).await);
    // A new token that couldn't be stored, and then could.
    script_refresh(&setup, 8);
    setup.store.fail_next_writes(1);
    errors.push(failed(&setup, id(8)).await);
    script_session(&setup, 9);
    script_token(&setup, 8);
    login(&setup, id(8)).await.unwrap();
    // A sign-in that can't be read.
    let sealed = setup
        .vault
        .seal(
            VaultPurpose::MsBedrockSignIn,
            id(10).into(),
            b"bedrock-not-a-record",
        )
        .unwrap();
    let unreadable = setup
        .link_bedrock_with_envelope(10, GAMERTAG, AccountStatus::Active, sealed)
        .await;
    errors.push(failed(&setup, unreadable).await);

    let lines: usize = ["bedrock", "flight", "sign_in"]
        .map(|module| {
            let target = format!("fleet_server::app::session_tokens::{module}");
            log_capture::count(&target, "account_id")
        })
        .iter()
        .sum();
    assert!(lines >= 7, "{lines} lines captured");
    secrets.extend(
        [
            "bedrock-refresh",
            "bedrock-access",
            "bedrock-session",
            "bedrock-not",
            "MCToken",
            GAMERTAG,
            "New Name",
        ]
        .map(str::to_owned),
    );
    for secret in &secrets {
        log_capture::check_absent(secret).unwrap();
    }
    let debug = format!("{:?} {:#?} {errors:?}", setup.service, setup.service);
    assert!(debug.contains("SessionTokenService"), "{debug}");
    for secret in &secrets {
        assert!(!debug.contains(secret), "a secret in {debug}");
    }
}

//! A Bedrock account's logins (Plan.md P18.54, ADR-0072), over the scripted
//! sign-in of `support::bedrock`:
//!
//! - [`login`]: a login's way, the kept session, the key pair and the name.
//! - [`refusals`]: what an account is stopped for, and the comparison of the
//!   token's Xbox ID with its own.
//! - [`later`]: every fault that passes, its backoff, the pause both editions
//!   share, and a stored sign-in that can't be read or replaced.
//! - [`time`]: the whole time a login may take.
//! - [`secrets`]: nothing secret of it reaches a log or a `Debug`.

mod later;
mod login;
mod refusals;
mod secrets;
mod time;

use chrono::{DateTime, Utc};
use fleet_core::account::AccountStatus;
use fleet_core::id::AccountId;
use fleet_core::mc::BedrockLogin;
use fleet_core::time::add;
use fleet_server::app::session_tokens::SessionTokenError;
use secrecy::ExposeSecret as _;

use crate::support::bedrock::{BedrockCall, Token, bedrock_session};
use crate::support::msauth::Script;
use crate::support::service::{DAY, Setup, T0, at, bounded, ms_tokens, xuid};

/// The accounts' gamertag.
const GAMERTAG: &str = "Afk Bot#1234";

/// When every scripted multiplayer token ends: past every time a test moves
/// the clock to, and less than the 30 days ahead that are believed.
fn ends() -> DateTime<Utc> {
    at(T0 + 20 * DAY)
}

/// Account `n`, active, whose row holds the refresh token
/// `bedrock-refresh-0`.
async fn link(setup: &Setup, n: u8) -> AccountId {
    setup.link_bedrock(n, GAMERTAG, AccountStatus::Active).await
}

/// Scripts a refresh to `bedrock-access-<n>` and `bedrock-refresh-<n>`.
fn script_refresh(setup: &Setup, n: u8) {
    setup.bedrock.script_refresh(Script::Answer(Ok(ms_tokens(
        &format!("bedrock-access-{n}"),
        &format!("bedrock-refresh-{n}"),
    ))));
}

/// Scripts a refresh and the session `bedrock-session-<n>`, which ends a day
/// from now.
fn script_session(setup: &Setup, n: u8) {
    script_refresh(setup, n);
    let ends = add(
        fleet_core::system::Clock::now(&*setup.clock),
        core::time::Duration::from_hours(24),
    );
    setup
        .bedrock
        .script_session(Script::Answer(Ok(bedrock_session(
            &format!("bedrock-session-{n}"),
            ends,
        ))));
}

/// Scripts a multiplayer token of account `n`.
fn script_token(setup: &Setup, n: u8) {
    setup
        .bedrock
        .script_token(Script::Answer(Ok(Token::of(xuid(n), GAMERTAG, ends()))));
}

/// What a request for a login of `id` gets.
async fn login(setup: &Setup, id: AccountId) -> Result<BedrockLogin, SessionTokenError> {
    bounded(setup.service.bedrock_login(id, false)).await
}

/// What the fake was asked for, in order, each call by the token it was sent:
/// `refresh-0` for a refresh, `access-1` for a session, `session-1` for a
/// multiplayer token.
fn asked(setup: &Setup) -> Vec<String> {
    setup
        .bedrock
        .calls()
        .into_iter()
        .map(|call| match call {
            BedrockCall::Refresh { refresh_token } => refresh_token.replace("bedrock-", ""),
            BedrockCall::Session { access_token, .. } => access_token.replace("bedrock-", ""),
            BedrockCall::MultiplayerToken { header, .. } => header.replace("MCToken bedrock-", ""),
            other => panic!("no login asks for {other:?}"),
        })
        .collect()
}

/// The keys that multiplayer tokens were asked for, in order.
fn keys_asked_with(setup: &Setup) -> Vec<Vec<u8>> {
    setup
        .bedrock
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            BedrockCall::MultiplayerToken { key, .. } => Some(key),
            _ => None,
        })
        .collect()
}

/// The text of `login`'s token.
fn token_of(login: &BedrockLogin) -> String {
    login.token.secret().expose_secret().to_owned()
}

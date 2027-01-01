//! What an answer of the Bedrock chain means, as pure functions, with the
//! rules of [`answers`](super::super::answers): nothing unchecked is kept,
//! and a refusal names the endpoint and the rule, never a value.
//!
//! What a refusal says about the **account** is kept apart from everything
//! else, because an account that's refused stays refused until its owner
//! acts:
//! - Xbox Live's known codes at the sign-in and at XSTS, where it's the
//!   account that is judged. The same codes at the device's step say nothing
//!   about it, and a code nobody knows may be about the request.
//! - `PlayFab`'s word about the account's player there: none, a banned one, or
//!   a deleted one.
//!
//! Everything else is a [`Failure`], which may pass.

use core::time::Duration;

use chrono::{DateTime, Utc};
use fleet_core::time::add;
use secrecy::{ExposeSecret as _, SecretString};
use sha2::{Digest as _, Sha256};

use super::super::answers::{
    Answer, XboxUser, parse, status_failure, unexpected, user_hash, xbox_token, xerr_in,
};
use super::super::wire::WireSecret;
use super::wire::{
    MultiplayerResult, PlayFabAnswer, PlayFabError, ServiceAnswer, ServiceError, SessionResult,
    SisuAnswer, XboxToken, XstsAnswer,
};
use crate::ports::bedrock_auth::{
    BedrockSession, BedrockSessionError, MultiplayerError, PlayerFingerprint, SessionHeader,
    SignedToken,
};
use crate::ports::msauth::{Endpoint, Failure, Rule, ServiceCode, XboxRefusal, check_token};

/// The least time a session must have left to be worth anything.
const LEAST_LEFT: Duration = Duration::from_secs(60);
/// The longest ID of a player that's taken. `PlayFab`'s have 16 characters.
const MAX_PLAYER_ID: usize = 64;
/// `PlayFab`'s errors about the account's own player, each with its number and
/// what it says: an Xbox account without a player, a banned player and a
/// deleted one. Its documentation lists all three under "never retry".
const ABOUT_THE_PLAYER: [(&str, u32, BedrockSessionError); 3] = [
    ("AccountNotFound", 1001, BedrockSessionError::NoPlayer),
    ("AccountBanned", 1002, BedrockSessionError::Banned),
    ("AccountDeleted", 1322, BedrockSessionError::Deleted),
];

/// The tokens the sign-in gives, for XSTS.
pub(in super::super) struct SignIn {
    /// The account's.
    pub(super) user: SecretString,
    /// The game's.
    pub(super) title: SecretString,
}

/// The device token. A refusal here is never the account's: nothing of it is
/// in the request.
pub(in super::super) fn device_token(answer: &Answer) -> Result<SecretString, Failure> {
    let endpoint = Endpoint::XboxDevice;
    if answer.status != 200 {
        return Err(match xbox_code(answer) {
            Some(code) => unexpected(endpoint, Rule::XboxCode(code)),
            None => status_failure(endpoint, answer.status),
        });
    }
    let wire: XboxToken = parse(endpoint, &answer.body)?;
    xbox_token(endpoint, wire.token)
}

/// The sign-in's tokens, or why Xbox Live refused the account.
pub(in super::super) fn sisu(answer: &Answer) -> Result<SignIn, BedrockSessionError> {
    let endpoint = Endpoint::XboxSisu;
    if answer.status != 200 {
        return Err(refused(endpoint, answer));
    }
    let wire: SisuAnswer = parse(endpoint, &answer.body)?;
    let named = |field, token: Option<XboxToken>| {
        let token = token.ok_or_else(|| unexpected(endpoint, Rule::Missing(field)))?;
        xbox_token(endpoint, token.token)
    };
    Ok(SignIn {
        user: named("UserToken", wire.user_token)?,
        title: named("TitleToken", wire.title_token)?,
    })
}

/// XSTS's token for `PlayFab` and the user hash, or why Xbox Live refused the
/// account.
pub(in super::super) fn xsts(answer: &Answer) -> Result<XboxUser, BedrockSessionError> {
    let endpoint = Endpoint::XstsPlayFab;
    if answer.status != 200 {
        return Err(refused(endpoint, answer));
    }
    let wire: XstsAnswer = parse(endpoint, &answer.body)?;
    Ok(XboxUser {
        token: xbox_token(endpoint, wire.token)?,
        user_hash: user_hash(endpoint, wire.display_claims)?,
    })
}

/// What the login at `PlayFab` gives.
pub(in super::super) struct PlayFabLogin {
    /// The session ticket.
    pub(super) ticket: SecretString,
    /// Whether it made the account's player, if it says so.
    pub(super) new_player: Option<bool>,
    /// Which player the account has.
    pub(super) player: PlayerFingerprint,
}

/// `PlayFab`'s login, or what it says of the account's player.
pub(in super::super) fn playfab(answer: &Answer) -> Result<PlayFabLogin, BedrockSessionError> {
    let endpoint = Endpoint::PlayFabLogin;
    if answer.status != 200 {
        let error =
            refusal_body(answer).and_then(|body| serde_json::from_slice::<PlayFabError>(body).ok());
        let Some(error) = error else {
            return Err(status_failure(endpoint, answer.status).into());
        };
        let code = error.error.as_deref();
        for (name, number, says) in ABOUT_THE_PLAYER {
            if code == Some(name) || error.error_code == Some(number) {
                return Err(says);
            }
        }
        return Err(service_failure(endpoint, answer.status, code, error.error_code).into());
    }
    let wire: PlayFabAnswer = parse(endpoint, &answer.body)?;
    let (ticket, id, new_player) = wire.data.map_or((None, None, None), |data| {
        (
            data.session_ticket,
            data.play_fab_id,
            data.newly_created.as_bool(),
        )
    });
    Ok(PlayFabLogin {
        ticket: checked(endpoint, "SessionTicket", ticket)?,
        new_player,
        player: player(endpoint, id)?,
    })
}

/// The fingerprint of the player `id`. An answer without one, or with a text
/// that is no ID, isn't understood: it never stands for a player.
fn player(endpoint: Endpoint, id: Option<String>) -> Result<PlayerFingerprint, Failure> {
    let id = id.ok_or_else(|| unexpected(endpoint, Rule::Missing("PlayFabId")))?;
    let an_id = (1..=MAX_PLAYER_ID).contains(&id.len())
        && id.bytes().all(|byte| byte.is_ascii_alphanumeric());
    if !an_id {
        return Err(unexpected(endpoint, Rule::Malformed("PlayFabId")));
    }
    let hash: [u8; PlayerFingerprint::LEN] = Sha256::digest(&id).into();
    Ok(PlayerFingerprint::from(hash))
}

/// A session at Minecraft's services. What `PlayFab` said of the player isn't
/// in its answer.
pub(in super::super) fn session(
    answer: &Answer,
    now: DateTime<Utc>,
) -> Result<BedrockSession, Failure> {
    let endpoint = Endpoint::BedrockSession;
    if answer.status != 200 {
        return Err(service_refusal(endpoint, answer));
    }
    let wire: ServiceAnswer<SessionResult> = parse(endpoint, &answer.body)?;
    let result = wire
        .result
        .ok_or_else(|| unexpected(endpoint, Rule::Missing("result")))?;
    let WireSecret(header) = result
        .authorization_header
        .ok_or_else(|| unexpected(endpoint, Rule::Missing("authorizationHeader")))?;
    let header = SessionHeader::try_from(header)
        .map_err(|_| unexpected(endpoint, Rule::Malformed("authorizationHeader")))?;
    let expires_at = instant(endpoint, result.valid_until.as_deref())?;
    if expires_at < add(now, LEAST_LEFT) {
        return Err(unexpected(endpoint, Rule::OutOfRange("validUntil")));
    }
    Ok(BedrockSession {
        header,
        expires_at,
        new_player: None,
        player: None,
    })
}

/// A multiplayer token, unchecked, or that the session is no longer taken.
pub(in super::super) fn multiplayer(answer: &Answer) -> Result<SignedToken, MultiplayerError> {
    let endpoint = Endpoint::MultiplayerToken;
    match answer.status {
        200 => {}
        401 => return Err(MultiplayerError::SessionRefused),
        _ => return Err(service_refusal(endpoint, answer).into()),
    }
    let wire: ServiceAnswer<MultiplayerResult> = parse(endpoint, &answer.body)?;
    let result = wire
        .result
        .ok_or_else(|| unexpected(endpoint, Rule::Missing("result")))?;
    Ok(SignedToken {
        token: checked(endpoint, "signedToken", result.signed_token)?,
        valid_until: instant(endpoint, result.valid_until.as_deref())?,
    })
}

/// Why Xbox Live refused at a step that judges the account.
fn refused(endpoint: Endpoint, answer: &Answer) -> BedrockSessionError {
    let Some(code) = xbox_code(answer) else {
        return status_failure(endpoint, answer.status).into();
    };
    match XboxRefusal::from_xerr(code) {
        XboxRefusal::Other { xerr } => unexpected(endpoint, Rule::XboxCode(xerr)).into(),
        known => BedrockSessionError::Xbox(known),
    }
}

/// Xbox Live's code in a refusal: from its header, or else from its body.
fn xbox_code(answer: &Answer) -> Option<u32> {
    let body = refusal_body(answer)?;
    answer.xerr.or_else(|| xerr_in(body))
}

/// A refusal's body: that of a 4xx but 429, whose status says it all.
fn refusal_body(answer: &Answer) -> Option<&[u8]> {
    (answer.status != 429 && (400..=499).contains(&answer.status)).then_some(&answer.body)
}

/// What Minecraft's services refused a request with.
fn service_refusal(endpoint: Endpoint, answer: &Answer) -> Failure {
    let error =
        refusal_body(answer).and_then(|body| serde_json::from_slice::<ServiceError>(body).ok());
    service_failure(
        endpoint,
        answer.status,
        error.as_ref().and_then(|error| error.code.as_deref()),
        None,
    )
}

/// The failure a service's own `code` names if it's a known one, or else its
/// `number`, or else its status. A code nobody knows is never kept.
fn service_failure(
    endpoint: Endpoint,
    status: u16,
    code: Option<&str>,
    number: Option<u32>,
) -> Failure {
    match code.map(ServiceCode::known) {
        Some(Some(code)) => unexpected(endpoint, Rule::ServiceCode(code)),
        None if number.is_none() => status_failure(endpoint, status),
        _ => unexpected(endpoint, Rule::AnotherCode { status, number }),
    }
}

/// A token field, checked like every token.
fn checked(
    endpoint: Endpoint,
    field: &'static str,
    token: Option<WireSecret>,
) -> Result<SecretString, Failure> {
    let WireSecret(text) = token.ok_or_else(|| unexpected(endpoint, Rule::Missing(field)))?;
    check_token(text.expose_secret()).map_err(|_| unexpected(endpoint, Rule::Malformed(field)))?;
    Ok(text)
}

/// A `validUntil`: a moment as RFC 3339 writes it.
fn instant(endpoint: Endpoint, text: Option<&str>) -> Result<DateTime<Utc>, Failure> {
    let text = text.ok_or_else(|| unexpected(endpoint, Rule::Missing("validUntil")))?;
    DateTime::parse_from_rfc3339(text)
        .map(|at| at.with_timezone(&Utc))
        .map_err(|_| unexpected(endpoint, Rule::Malformed("validUntil")))
}

//! A session grant's credentials. The Minecraft access token, or a Bedrock
//! login's token and key, leaves the generated message for a type that wipes
//! it at once, and the message's copy is wiped (ADR-0019, ADR-0067).

use core::mem;

use fleet_core::mc::{BedrockLogin, DeviceId, GrantedSession, LoginKey, SessionCredentials};
use fleet_core::value::{Gamertag, McUsername, McUuid, Xuid};
use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroize;

use super::{time_from_wire, time_to_wire, uuid_from_wire};
use crate::generated::session_grant::Session;
use crate::generated::{BedrockSession, OfflineSession, OnlineSession};
use crate::{ConvertError, Problem};

/// The longest access token the wire accepts: 16 KiB, the bound fleet-server's
/// Microsoft adapter puts on every token (ADR-0018).
pub(crate) const MAX_TOKEN_LEN: usize = 16 * 1024;

/// Writes credentials for a session grant.
pub(crate) fn session_to_wire(granted: GrantedSession) -> Result<Session, ConvertError> {
    Ok(match granted {
        GrantedSession::Bedrock(login) => Session::Bedrock(login_to_wire(login)?),
        GrantedSession::Java(SessionCredentials::Offline { username }) => {
            Session::Offline(OfflineSession {
                username: username.into(),
            })
        }
        GrantedSession::Java(SessionCredentials::Online {
            username,
            uuid,
            access_token,
            expires_at,
        }) => Session::Online(OnlineSession {
            username: username.into(),
            uuid: uuid.as_bytes().to_vec(),
            access_token: access_token.expose_secret().to_owned(),
            expires_at_unix_ms: Some(time_to_wire(
                "OnlineSession.expires_at_unix_ms",
                expires_at,
            )?),
        }),
    })
}

/// Reads a session grant's credentials.
pub(crate) fn session_from_wire(session: Session) -> Result<GrantedSession, ConvertError> {
    match session {
        Session::Bedrock(session) => login_from_wire(&session).map(GrantedSession::Bedrock),
        Session::Offline(offline) => Ok(GrantedSession::Java(SessionCredentials::Offline {
            username: username_from_wire("OfflineSession.username", &offline.username)?,
        })),
        Session::Online(mut online) => {
            const UUID: &str = "OnlineSession.uuid";
            // The token leaves the message first, so every path below drops it
            // as a `SecretString`; the message's `Drop` wipes what's left.
            let access_token = token_from_wire(&mut online.access_token)?;
            let username = username_from_wire("OnlineSession.username", &online.username)?;
            let uuid = uuid_from_wire(UUID, &online.uuid)?;
            McUuid::try_from(uuid).map_err(|_| ConvertError::new(UUID, Problem::Nil))?;
            let expires_at = time_from_wire(
                "OnlineSession.expires_at_unix_ms",
                online.expires_at_unix_ms,
            )?;
            Ok(GrantedSession::Java(SessionCredentials::Online {
                username,
                uuid,
                access_token,
                expires_at,
            }))
        }
    }
}

const LOGIN_ENDS: &str = "BedrockSession.expires_at_unix_ms";

/// Writes a Bedrock login. The message wipes its copies of the token and the
/// key when it's dropped.
fn login_to_wire(login: BedrockLogin) -> Result<BedrockSession, ConvertError> {
    let expires_at_unix_ms = Some(time_to_wire(LOGIN_ENDS, login.expires_at)?);
    Ok(BedrockSession {
        multiplayer_token: login.token.secret().expose_secret().to_owned(),
        login_key: login.key.secret().expose_secret().to_vec(),
        device_id: login.device_id.get().as_bytes().to_vec(),
        gamertag: login.gamertag.into(),
        xuid: login.xuid.get(),
        expires_at_unix_ms,
    })
}

/// Reads a Bedrock login. The token and the key are copied into the types
/// that wipe them; the message, dropped by the caller, wipes its own copies
/// on every path.
fn login_from_wire(session: &BedrockSession) -> Result<BedrockLogin, ConvertError> {
    const DEVICE: &str = "BedrockSession.device_id";
    Ok(BedrockLogin {
        token: session
            .multiplayer_token
            .parse()
            .map_err(|e| login_error("BedrockSession.multiplayer_token", e))?,
        key: LoginKey::try_from(session.login_key.as_slice())
            .map_err(|e| login_error("BedrockSession.login_key", e))?,
        device_id: DeviceId::try_from(uuid_from_wire(DEVICE, &session.device_id)?)
            .map_err(|_| ConvertError::new(DEVICE, Problem::Nil))?,
        gamertag: Gamertag::try_from(session.gamertag.as_str())
            .map_err(|e| login_error("BedrockSession.gamertag", e))?,
        xuid: Xuid::try_from(session.xuid)
            .map_err(|_| ConvertError::new("BedrockSession.xuid", Problem::Missing))?,
        expires_at: time_from_wire(LOGIN_ENDS, session.expires_at_unix_ms)?,
    })
}

/// What's wrong with a login's `field`. No problem holds the value.
fn login_error(field: &'static str, problem: impl Into<Problem>) -> ConvertError {
    ConvertError::new(field, problem.into())
}

fn username_from_wire(field: &'static str, name: &str) -> Result<McUsername, ConvertError> {
    McUsername::try_from(name).map_err(|e| ConvertError::new(field, e.into()))
}

/// Moves the token out of the message into a `SecretString` and wipes the
/// message's copy: 1 byte to 16 KiB of visible ASCII, as Minecraft's tokens are.
fn token_from_wire(raw: &mut String) -> Result<SecretString, ConvertError> {
    let mut raw = mem::take(raw);
    let valid =
        (1..=MAX_TOKEN_LEN).contains(&raw.len()) && raw.bytes().all(|byte| byte.is_ascii_graphic());
    // `from(&str)` allocates exactly the token's length, so no copy is left in
    // a buffer that grew.
    let token = valid.then(|| SecretString::from(raw.as_str()));
    raw.zeroize();
    token.ok_or(ConvertError::new(
        "OnlineSession.access_token",
        Problem::InvalidToken,
    ))
}

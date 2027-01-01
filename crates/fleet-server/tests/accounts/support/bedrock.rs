//! [`FakeBedrockAuth`]: the [`BedrockAuthProvider`] for the account services'
//! tests (ADR-0072), and [`CountedKeys`], the keys they sign in with. The
//! fake is scripted as [`FakeMicrosoftAuth`](super::msauth::FakeMicrosoftAuth)
//! is: a queue of [`Script`]s for each method, and a log of its calls.
//!
//! - A multiplayer token is scripted as a [`Token`], which says what stands in
//!   it. The fake writes it for the key it was asked with, as Minecraft's
//!   service does, so that what comes back really passes
//!   [`SignedToken::into_login`], or really doesn't.
//! - [`CountedKeys`] makes real keys from seeded randomness and records the
//!   devices it made: how often an account gets a new one is part of what the
//!   services promise.
//!
//! Nothing here reaches a network, and every value is invented.

use core::fmt::{self, Write as _};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use fleet_core::mc::DeviceId;
use fleet_server::infra::msauth::BedrockKeySource;
use fleet_server::ports::bedrock_auth::{
    BedrockAuthProvider, BedrockDevice, BedrockKeys, BedrockSession, BedrockSessionError,
    BedrockSessionFailure, DeviceKey, KeyError, LoginPair, LoginPublicKey, MultiplayerError,
    PlayerFingerprint, SessionHeader, SignedToken,
};
use fleet_server::ports::msauth::{
    DeviceCode, DeviceFlow, Endpoint, Failure, MicrosoftTokens, MsAccessToken, PollOutcome,
    RefreshError, RefreshToken,
};
use fleet_testkit::system::SeededRandom;
use secrecy::{ExposeSecret as _, SecretString};
use serde_json::{Value, json};

use super::msauth::{Script, answer, next};

/// A call the fake received, with the secrets it got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BedrockCall {
    StartDeviceFlow,
    Poll {
        device_code: String,
    },
    Refresh {
        refresh_token: String,
    },
    Session {
        access_token: String,
        device: Device,
    },
    MultiplayerToken {
        header: String,
        key: Vec<u8>,
    },
}

/// A [`BedrockDevice`] a test can compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Device {
    pub(crate) key: [u8; DeviceKey::LEN],
    pub(crate) id: DeviceId,
}

impl From<&BedrockDevice> for Device {
    fn from(device: &BedrockDevice) -> Self {
        Self {
            key: *device.key.secret().expose_secret(),
            id: device.id,
        }
    }
}

/// What a multiplayer token says. Its `valid_until` is its end, too.
#[derive(Debug, Clone)]
pub(crate) struct Token {
    /// The claims but the key, which the fake puts in.
    claims: Value,
    /// A key other than the one it's asked with.
    other_key: bool,
    ends: DateTime<Utc>,
}

impl Token {
    /// A token of the account `xuid`, named `gamertag`, that ends at `ends`.
    pub(crate) fn of(xuid: impl fmt::Display, gamertag: &str, ends: DateTime<Utc>) -> Self {
        Self {
            claims: json!({
                "xid": xuid.to_string(),
                "xname": gamertag,
                "exp": ends.timestamp(),
            }),
            other_key: false,
            ends,
        }
    }

    /// The same with `claim` as `value`.
    pub(crate) fn with(mut self, claim: &str, value: Value) -> Self {
        self.claims[claim] = value;
        self
    }

    /// The same, signed for a key nobody asked with.
    pub(crate) fn for_another_key(mut self) -> Self {
        self.other_key = true;
        self
    }

    /// The token as the service answers it for `key`.
    fn signed_for(mut self, key: &LoginPublicKey) -> SignedToken {
        let mut der = *key.as_der();
        if self.other_key {
            der[LoginPublicKey::LEN - 1] ^= 1;
        }
        self.claims["cpk"] = json!(STANDARD.encode(der));
        let parts = [
            r#"{"alg":"RS256"}"#.to_owned(),
            self.claims.to_string(),
            "not a signature".to_owned(),
        ];
        SignedToken {
            token: SecretString::from(parts.map(|part| URL_SAFE_NO_PAD.encode(part)).join(".")),
            valid_until: self.ends,
        }
    }
}

#[derive(Debug, Default)]
struct Scripts {
    start: VecDeque<Script<Result<DeviceFlow, Failure>>>,
    poll: VecDeque<Script<Result<PollOutcome, Failure>>>,
    refresh: VecDeque<Script<Result<MicrosoftTokens, RefreshError>>>,
    session: VecDeque<Script<Result<BedrockSession, BedrockSessionFailure>>>,
    token: VecDeque<Script<Result<Token, MultiplayerError>>>,
    calls: Vec<BedrockCall>,
}

/// The fake; see the [module docs](self).
#[derive(Debug, Default)]
pub(crate) struct FakeBedrockAuth {
    scripts: Mutex<Scripts>,
}

impl FakeBedrockAuth {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn script_start(&self, script: Script<Result<DeviceFlow, Failure>>) {
        self.lock().start.push_back(script);
    }

    pub(crate) fn script_poll(&self, script: Script<Result<PollOutcome, Failure>>) {
        self.lock().poll.push_back(script);
    }

    pub(crate) fn script_refresh(&self, script: Script<Result<MicrosoftTokens, RefreshError>>) {
        self.lock().refresh.push_back(script);
    }

    pub(crate) fn script_session(
        &self,
        script: Script<Result<BedrockSession, BedrockSessionFailure>>,
    ) {
        self.lock().session.push_back(script);
    }

    pub(crate) fn script_token(&self, script: Script<Result<Token, MultiplayerError>>) {
        self.lock().token.push_back(script);
    }

    /// Every call so far, in order.
    pub(crate) fn calls(&self) -> Vec<BedrockCall> {
        self.lock().calls.clone()
    }

    /// The scripts, poison-tolerantly: a test that panicked in a call leaves
    /// them usable.
    fn lock(&self) -> MutexGuard<'_, Scripts> {
        self.scripts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl BedrockAuthProvider for FakeBedrockAuth {
    async fn start_device_flow(&self) -> Result<DeviceFlow, Failure> {
        let script = {
            let mut scripts = self.lock();
            scripts.calls.push(BedrockCall::StartDeviceFlow);
            next(&mut scripts.start, "FakeBedrockAuth::start_device_flow")
        };
        answer(script).await
    }

    async fn poll(&self, code: &DeviceCode) -> Result<PollOutcome, Failure> {
        let script = {
            let mut scripts = self.lock();
            scripts.calls.push(BedrockCall::Poll {
                device_code: code.expose_secret().to_owned(),
            });
            next(&mut scripts.poll, "FakeBedrockAuth::poll")
        };
        answer(script).await
    }

    async fn refresh(&self, token: &RefreshToken) -> Result<MicrosoftTokens, RefreshError> {
        let script = {
            let mut scripts = self.lock();
            scripts.calls.push(BedrockCall::Refresh {
                refresh_token: token.expose_secret().to_owned(),
            });
            next(&mut scripts.refresh, "FakeBedrockAuth::refresh")
        };
        answer(script).await
    }

    async fn bedrock_session(
        &self,
        access: &MsAccessToken,
        device: &BedrockDevice,
    ) -> Result<BedrockSession, BedrockSessionFailure> {
        let script = {
            let mut scripts = self.lock();
            scripts.calls.push(BedrockCall::Session {
                access_token: access.expose_secret().to_owned(),
                device: device.into(),
            });
            next(&mut scripts.session, "FakeBedrockAuth::bedrock_session")
        };
        answer(script).await
    }

    async fn multiplayer_token(
        &self,
        session: &BedrockSession,
        key: &LoginPublicKey,
    ) -> Result<SignedToken, MultiplayerError> {
        let script = {
            let mut scripts = self.lock();
            scripts.calls.push(BedrockCall::MultiplayerToken {
                header: session.header.expose_secret().to_owned(),
                key: key.as_der().to_vec(),
            });
            next(&mut scripts.token, "FakeBedrockAuth::multiplayer_token")
        };
        answer(script).await.map(|token| token.signed_for(key))
    }
}

/// Real keys from seeded randomness, and the devices made so far.
#[derive(Debug)]
pub(crate) struct CountedKeys {
    source: BedrockKeySource,
    /// The keys' own randomness: a test can fail a key without failing an ID
    /// or a seal.
    pub(crate) random: SeededRandom,
    devices: Mutex<Vec<Device>>,
}

impl CountedKeys {
    pub(crate) fn new(seed: u64) -> Self {
        let random = SeededRandom::new(seed);
        Self {
            source: BedrockKeySource::new(Arc::new(random.clone())),
            random,
            devices: Mutex::default(),
        }
    }

    /// Every device made so far, in order.
    pub(crate) fn devices(&self) -> Vec<Device> {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Device>> {
        self.devices.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl BedrockKeys for CountedKeys {
    fn device(&self) -> Result<BedrockDevice, KeyError> {
        let device = self.source.device()?;
        self.lock().push((&device).into());
        Ok(device)
    }

    fn login_pair(&self) -> Result<LoginPair, KeyError> {
        self.source.login_pair()
    }
}

// --- Invented values ---------------------------------------------------------

/// A player at `PlayFab`. Every scripted account has the first. Its bytes are
/// one byte that no other invented value is made of, so any part of it shows
/// it.
pub(crate) fn player(n: u8) -> PlayerFingerprint {
    PlayerFingerprint::from([0xa0 + n; PlayerFingerprint::LEN])
}

/// How a part of `player(n)` would look in a text.
pub(crate) fn player_written(n: u8) -> [String; 5] {
    written(&player(n).as_bytes()[..6])
}

/// `bytes` as they would look in a text: in hex, as a list of numbers, or in
/// base64.
pub(crate) fn written(bytes: &[u8]) -> [String; 5] {
    let hex = bytes.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    });
    let numbers: Vec<String> = bytes.iter().map(u8::to_string).collect();
    [
        hex.to_uppercase(),
        hex,
        numbers.join(", "),
        numbers.join(","),
        STANDARD.encode(bytes),
    ]
}

/// A session whose header carries `token`, for a player that was there
/// already, `player(1)`.
pub(crate) fn bedrock_session(token: &str, expires_at: DateTime<Utc>) -> BedrockSession {
    BedrockSession {
        header: SessionHeader::try_from(SecretString::from(format!("MCToken {token}"))).unwrap(),
        expires_at,
        new_player: Some(false),
        player: Some(player(1)),
    }
}

/// A session that ended with `error` at `endpoint`, before anybody could say
/// whether a player was made.
pub(crate) fn no_session(endpoint: Endpoint, error: BedrockSessionError) -> BedrockSessionFailure {
    BedrockSessionFailure {
        endpoint,
        error,
        new_player: None,
        player: None,
    }
}

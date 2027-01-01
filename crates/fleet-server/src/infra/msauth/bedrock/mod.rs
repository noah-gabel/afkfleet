//! [`ReqwestBedrockAuth`]: a Bedrock account's sign-in (Plan.md P18.54;
//! ADR-0067), the [`BedrockAuthProvider`] over Microsoft's, Xbox Live's,
//! `PlayFab`'s and Minecraft's HTTP APIs.
//!
//! It takes the way spike S7 measured, `MinecraftAuth`'s at
//! `440023fcd79e`, and sends every request itself, through the client and
//! the reader Java's adapter has: https only, no redirect, no proxy, every
//! answer capped and every call bounded.
//!
//! | Request | Where | Gives |
//! |---|---|---|
//! | 1, signed | `device.auth.xboxlive.com` | the device token |
//! | 2, signed | `sisu.xboxlive.com` | the account's token and the game's |
//! | 3 | `xsts.auth.xboxlive.com` | a token `PlayFab` takes |
//! | 4 | `20ca2.playfabapi.com` | `PlayFab`'s session ticket |
//! | 5 | `authorization.franchise.minecraft-services.net` | the session |
//! | 6, a connection's | the same | the multiplayer token |
//!
//! **Each host is written here.** Minecraft has a service that names its
//! other services' addresses; it's never asked, and no answer's address is
//! ever followed, so nothing a service says can move a token elsewhere.
//!
//! Its private modules:
//! - `keys`: the device's and a connection's key pairs.
//! - `signing`: the signature Xbox Live asks for on requests 1 and 2.
//! - `wire`: the requests and answers as JSON.
//! - `answers`: what an answer means, as pure functions.

pub(super) mod answers;
mod keys;
mod signing;
mod wire;

use core::fmt;
use core::future::Future;
use std::sync::Arc;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, Utc};
use fleet_core::mc::DeviceId;
use fleet_core::system::Clock;
use reqwest::RequestBuilder;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use secrecy::{ExposeSecret as _, SecretString};
use tokio::time::Instant;
use zeroize::Zeroizing;

use self::answers::{PlayFabLogin, SignIn};
pub use self::keys::BedrockKeySource;
use self::signing::Signer;
use self::wire::{
    DeviceProperties, DeviceRequest, MultiplayerRequest, PlayFabInfo, PlayFabRequest,
    SessionDevice, SessionRequest, SessionUser, SisuRequest, XstsProperties, XstsRequest,
};
use super::answers::XboxUser;
use super::client::{self, BuildError, HttpClient, Timeouts};
use super::oauth::OAuth;
use super::{JSON, bounded, exchange, failed, json_body};
use crate::ports::bedrock_auth::{
    BedrockAuthProvider, BedrockDevice, BedrockSession, BedrockSessionError, BedrockSessionFailure,
    KeyError, LoginPublicKey, MultiplayerError, SessionHeader, SignedToken,
};
use crate::ports::msauth::{
    DeviceCode, DeviceFlow, Endpoint, Failure, MicrosoftTokens, MsAccessToken, PollOutcome,
    RefreshError, RefreshToken, Rule,
};

/// The game version the session's request names: the one spike S7 measured.
/// `docs/releasing.md` says when it's raised.
const GAME_VERSION: &str = "1.26.70";
/// The game's title at `PlayFab`. Every linked account's record holds the
/// fingerprint of its player there. Under another title it may have another
/// one, and every account would be refused as one without a player. So whoever
/// changes this says in the same change what becomes of the stored
/// fingerprints (ADR-0072, L17).
const PLAYFAB_TITLE: &str = "20CA2";
/// The memory the session's request says its device has: 32 GiB, as measured.
const MEMORY: u64 = 32 * 1024 * 1024 * 1024;

/// The path of request 1, which its signature covers.
const DEVICE_PATH: &str = "/device/authenticate";
/// The path of request 2, which its signature covers.
const SISU_PATH: &str = "/authorize";

/// Which of the game's own apps the sign-in names itself as. A refresh token
/// belongs to the app it was given to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BedrockClient {
    /// Minecraft on Android: the one the spike measured, and the server's.
    Android,
    /// Minecraft on the Nintendo Switch: `prismarine-auth`'s, only to compare
    /// in the user's own check, where it failed as Android's (Plan.md P18.54).
    Nintendo,
}

impl BedrockClient {
    /// The app's client ID at Microsoft.
    #[must_use]
    pub const fn client_id(self) -> &'static str {
        match self {
            Self::Android => "0000000048183522",
            Self::Nintendo => "00000000441cc96b",
        }
    }

    /// The kind of device Xbox Live is told of.
    const fn device_type(self) -> &'static str {
        match self {
            Self::Android => "Android",
            Self::Nintendo => "Nintendo",
        }
    }

    /// The device's version, which only `prismarine-auth` sends, with a
    /// serial number.
    const fn device_version(self) -> Option<&'static str> {
        match self {
            Self::Android => None,
            Self::Nintendo => Some("0.0.0"),
        }
    }
}

/// Where each request goes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Endpoints {
    device_code: String,
    token: String,
    device: String,
    sisu: String,
    xsts: String,
    playfab: String,
    session: String,
    multiplayer: String,
}

impl Endpoints {
    /// The real services.
    fn services() -> Self {
        Self::on(|host| format!("https://{host}"))
    }

    /// The same paths on `base`, the tests' fake.
    #[cfg(test)]
    fn at(base: &str) -> Self {
        Self::on(|_| base.to_owned())
    }

    /// Each path behind what `origin` makes of its host.
    fn on(origin: impl Fn(&str) -> String) -> Self {
        let live = origin("login.live.com");
        let minecraft = origin("authorization.franchise.minecraft-services.net");
        Self {
            device_code: format!("{live}/oauth20_connect.srf"),
            token: format!("{live}/oauth20_token.srf"),
            device: format!("{}{DEVICE_PATH}", origin("device.auth.xboxlive.com")),
            sisu: format!("{}{SISU_PATH}", origin("sisu.xboxlive.com")),
            xsts: format!("{}/xsts/authorize", origin("xsts.auth.xboxlive.com")),
            playfab: format!("{}/Client/LoginWithXbox", origin("20ca2.playfabapi.com")),
            session: format!("{minecraft}/api/v1.0/session/start"),
            multiplayer: format!("{minecraft}/api/v1.0/multiplayer/session/start"),
        }
    }
}

/// The Bedrock adapter; its module says which requests it sends, and where.
pub struct ReqwestBedrockAuth {
    client: HttpClient,
    app: BedrockClient,
    endpoints: Endpoints,
    timeouts: Timeouts,
    clock: Arc<dyn Clock>,
}

/// Nothing but the name: no URL, and no token ever lives in it.
impl fmt::Debug for ReqwestBedrockAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReqwestBedrockAuth").finish_non_exhaustive()
    }
}

impl ReqwestBedrockAuth {
    /// The adapter for the real services, https only, as `app`, with the time
    /// from `clock`.
    ///
    /// # Errors
    /// [`BuildError`] if reqwest can't set up TLS.
    pub fn new(app: BedrockClient, clock: Arc<dyn Clock>) -> Result<Self, BuildError> {
        Self::build(app, Endpoints::services(), Timeouts::MICROSOFT, true, clock)
    }

    /// The adapter for the tests' fake: `endpoints` on plain http, with
    /// shorter `timeouts`. It exists only in test builds.
    #[cfg(test)]
    fn with_endpoints(
        app: BedrockClient,
        endpoints: Endpoints,
        timeouts: Timeouts,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, BuildError> {
        Self::build(app, endpoints, timeouts, false, clock)
    }

    fn build(
        app: BedrockClient,
        endpoints: Endpoints,
        timeouts: Timeouts,
        https_only: bool,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, BuildError> {
        Ok(Self {
            client: client::build(&timeouts, https_only)?,
            app,
            endpoints,
            timeouts,
            clock,
        })
    }

    /// Microsoft's sign-in as this adapter's app.
    fn oauth(&self) -> OAuth<'_> {
        OAuth {
            client: &self.client,
            device_code_url: &self.endpoints.device_code,
            token_url: &self.endpoints.token,
            client_id: self.app.client_id(),
            bound: self.timeouts.call,
            clock: self.clock.as_ref(),
        }
    }

    /// A POST of the JSON `body` to `url`.
    fn post(&self, url: &str, body: Vec<u8>) -> RequestBuilder {
        self.client
            .post(url)
            .header(CONTENT_TYPE, JSON)
            .header(ACCEPT, JSON)
            .body(body)
    }

    /// The `Signature` of `body` to `path`, at the server's time.
    fn signature(
        &self,
        endpoint: Endpoint,
        signer: &Signer,
        path: &str,
        body: &[u8],
    ) -> Result<String, BedrockSessionError> {
        signer
            .header(self.clock.now(), path, body)
            .map_err(|error| unsigned(endpoint, error))
    }

    /// Request 1: the device token.
    async fn device_token(
        &self,
        signer: &Signer,
        device: DeviceId,
    ) -> Result<SecretString, BedrockSessionError> {
        let endpoint = Endpoint::XboxDevice;
        let id = format!("{{{}}}", device.get().hyphenated());
        let version = self.app.device_version();
        let body = json_body(
            endpoint,
            &DeviceRequest {
                properties: DeviceProperties {
                    device_type: self.app.device_type(),
                    id: &id,
                    serial_number: version.map(|_| id.as_str()),
                    version,
                    auth_method: "ProofOfPossession",
                    proof_key: signer.proof_key(),
                },
                relying_party: "http://auth.xboxlive.com",
                token_type: "JWT",
            },
        )?;
        let signature = self.signature(endpoint, signer, DEVICE_PATH, &body)?;
        let request = self
            .post(&self.endpoints.device, body)
            .header("x-xbl-contract-version", "1")
            .header("Signature", signature);
        Ok(exchange(endpoint, request, answers::device_token).await?)
    }

    /// Request 2: the account's sign-in to the game.
    async fn sign_in(
        &self,
        signer: &Signer,
        access: &MsAccessToken,
        device: &SecretString,
    ) -> Result<SignIn, BedrockSessionError> {
        let endpoint = Endpoint::XboxSisu;
        let ticket = Zeroizing::new(format!("t={}", access.expose_secret()));
        let body = json_body(
            endpoint,
            &SisuRequest {
                sandbox: "RETAIL",
                use_modern_gamertag: true,
                app_id: self.app.client_id(),
                access_token: &ticket,
                device_token: device.expose_secret(),
                proof_key: signer.proof_key(),
                relying_party: "https://multiplayer.minecraft.net/",
            },
        )?;
        let signature = self.signature(endpoint, signer, SISU_PATH, &body)?;
        let request = self
            .post(&self.endpoints.sisu, body)
            .header("Signature", signature);
        exchange(endpoint, request, answers::sisu).await
    }

    /// Request 3: a token `PlayFab` takes.
    async fn authorized_for_playfab(
        &self,
        device: &SecretString,
        sign_in: &SignIn,
    ) -> Result<XboxUser, BedrockSessionError> {
        let endpoint = Endpoint::XstsPlayFab;
        let body = json_body(
            endpoint,
            &XstsRequest {
                properties: XstsProperties {
                    sandbox_id: "RETAIL",
                    device_token: device.expose_secret(),
                    user_tokens: [sign_in.user.expose_secret()],
                    title_token: sign_in.title.expose_secret(),
                },
                relying_party: "https://b980a380.minecraft.playfabapi.com/",
                token_type: "JWT",
            },
        )?;
        let request = self
            .post(&self.endpoints.xsts, body)
            .header("x-xbl-contract-version", "1");
        exchange(endpoint, request, answers::xsts).await
    }

    /// Request 4: the login at `PlayFab`, which never makes a new player.
    async fn playfab_login(&self, xbox: &XboxUser) -> Result<PlayFabLogin, BedrockSessionError> {
        let endpoint = Endpoint::PlayFabLogin;
        let identity = Zeroizing::new(format!(
            "XBL3.0 x={};{}",
            xbox.user_hash,
            xbox.token.expose_secret()
        ));
        let body = json_body(
            endpoint,
            &PlayFabRequest {
                create_account: false,
                info_request_parameters: PlayFabInfo {
                    get_player_profile: true,
                    get_user_account_info: true,
                },
                title_id: PLAYFAB_TITLE,
                xbox_token: &identity,
            },
        )?;
        let request = self.post(&self.endpoints.playfab, body);
        exchange(endpoint, request, answers::playfab).await
    }

    /// Request 5: the session at Minecraft's services.
    async fn start_session(
        &self,
        ticket: &SecretString,
        device: DeviceId,
    ) -> Result<BedrockSession, Failure> {
        let endpoint = Endpoint::BedrockSession;
        let id = device.get().simple().to_string();
        let body = json_body(
            endpoint,
            &SessionRequest {
                device: SessionDevice {
                    application_type: "MinecraftPE",
                    game_version: GAME_VERSION,
                    id: &id,
                    memory: MEMORY,
                    hardware_memory_tier: 5,
                    platform: "Windows10",
                    play_fab_title_id: PLAYFAB_TITLE,
                    store_platform: "uwp.store",
                    kind: "Windows10",
                },
                user: SessionUser {
                    language: "en",
                    region_code: "US",
                    language_code: "en-US",
                    token_type: "PlayFab",
                    token: ticket.expose_secret(),
                },
            },
        )?;
        let now: DateTime<Utc> = self.clock.now();
        let request = self.post(&self.endpoints.session, body);
        exchange(endpoint, request, |answer| answers::session(answer, now)).await
    }
}

/// Runs `step`, a session's request to `endpoint`, until the whole session's
/// bound `ends`. Running out of time drops the request in flight and logs its
/// one line.
async fn one_of<T>(
    endpoint: Endpoint,
    ends: Instant,
    step: impl Future<Output = Result<T, BedrockSessionError>> + Send,
) -> Result<T, BedrockSessionFailure> {
    tokio::time::timeout_at(ends, step)
        .await
        .unwrap_or_else(|_| Err(failed(endpoint, None, Failure::TimedOut.into())))
        .map_err(|error| ended(endpoint, error))
}

/// A session that ended at `endpoint`, before anything was said of a new
/// player.
const fn ended(endpoint: Endpoint, error: BedrockSessionError) -> BedrockSessionFailure {
    BedrockSessionFailure {
        endpoint,
        error,
        new_player: None,
        player: None,
    }
}

/// Logs that the device's key couldn't sign a request, and returns why.
fn unsigned(endpoint: Endpoint, error: KeyError) -> BedrockSessionError {
    failed(endpoint, None, error.into())
}

/// `header` as a header's value, marked so that nothing prints it.
fn authorization(header: &SessionHeader) -> Result<HeaderValue, Failure> {
    let mut value =
        HeaderValue::from_str(header.expose_secret()).map_err(|_| Failure::Unexpected {
            endpoint: Endpoint::MultiplayerToken,
            rule: Rule::Malformed("authorizationHeader"),
        })?;
    value.set_sensitive(true);
    Ok(value)
}

#[async_trait]
impl BedrockAuthProvider for ReqwestBedrockAuth {
    async fn start_device_flow(&self) -> Result<DeviceFlow, Failure> {
        self.oauth().start_device_flow().await
    }

    async fn poll(&self, code: &DeviceCode) -> Result<PollOutcome, Failure> {
        self.oauth().poll(code).await
    }

    async fn refresh(&self, token: &RefreshToken) -> Result<MicrosoftTokens, RefreshError> {
        self.oauth().refresh(token).await
    }

    async fn bedrock_session(
        &self,
        access: &MsAccessToken,
        device: &BedrockDevice,
    ) -> Result<BedrockSession, BedrockSessionFailure> {
        let ends = Instant::now() + self.timeouts.session;
        let signer = Signer::new(&device.key).map_err(|error| {
            let endpoint = Endpoint::XboxDevice;
            ended(endpoint, unsigned(endpoint, error))
        })?;
        let step = self.device_token(&signer, device.id);
        let device_token = one_of(Endpoint::XboxDevice, ends, step).await?;
        let step = self.sign_in(&signer, access, &device_token);
        let sign_in = one_of(Endpoint::XboxSisu, ends, step).await?;
        let step = self.authorized_for_playfab(&device_token, &sign_in);
        let xbox = one_of(Endpoint::XstsPlayFab, ends, step).await?;
        let step = self.playfab_login(&xbox);
        let PlayFabLogin {
            ticket,
            new_player,
            player,
        } = one_of(Endpoint::PlayFabLogin, ends, step).await?;
        let step = async { Ok(self.start_session(&ticket, device.id).await?) };
        match one_of(Endpoint::BedrockSession, ends, step).await {
            Ok(session) => Ok(BedrockSession {
                new_player,
                player: Some(player),
                ..session
            }),
            Err(failure) => Err(BedrockSessionFailure {
                new_player,
                player: Some(player),
                ..failure
            }),
        }
    }

    async fn multiplayer_token(
        &self,
        session: &BedrockSession,
        key: &LoginPublicKey,
    ) -> Result<SignedToken, MultiplayerError> {
        bounded("multiplayer_token", self.timeouts.call, async {
            let endpoint = Endpoint::MultiplayerToken;
            let public_key = STANDARD.encode(key.as_der());
            let body = json_body(
                endpoint,
                &MultiplayerRequest {
                    public_key: &public_key,
                },
            )?;
            let request = self
                .post(&self.endpoints.multiplayer, body)
                .header(AUTHORIZATION, authorization(&session.header)?);
            exchange(endpoint, request, answers::multiplayer).await
        })
        .await
    }
}

#[cfg(test)]
mod tests;

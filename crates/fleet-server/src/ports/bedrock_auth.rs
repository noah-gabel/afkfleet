//! The Bedrock account port (Plan.md P18.54; ADR-0067):
//! [`BedrockAuthProvider`] signs a Bedrock account in, up to the token one
//! connection to a Bedrock server logs in with. Java's is
//! [`msauth`](super::msauth), whose tokens, flow and [`Failure`] it shares:
//! the account behind both is a Microsoft account.
//!
//! The way there:
//! 1. Microsoft's device-code flow, as for Java.
//! 2. [`BedrockAuthProvider::bedrock_session`]: Xbox Live, `PlayFab` and
//!    Minecraft's Bedrock services, up to a [`BedrockSession`]. It lasts for
//!    hours.
//! 3. [`BedrockAuthProvider::multiplayer_token`]: for each connection, a
//!    token signed for that connection's key, which
//!    [`SignedToken::into_login`] checks and makes the login of.
//!
//! Two kinds of key pairs, which [`BedrockKeys`] makes:
//! - **The device's,** on P-256: Xbox Live ties an account's tokens to a
//!   device, which proves itself by signing the requests that ask for them.
//!   An account keeps its [`BedrockDevice`] from one login to the next. Its
//!   key never leaves the server.
//! - **A connection's,** on P-384: Minecraft's service signs a multiplayer
//!   token for its public half, and whoever logs in with that token signs
//!   with the private one. A [`LoginPair`] is made for one connection and
//!   never kept.
//!
//! The refresh token, the access token and the [`SessionHeader`] never leave
//! the server either. A bot's agent gets the multiplayer token and its key,
//! as it gets Java's session token (security rule 6).

mod player;
mod signed_token;

use core::fmt;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use fleet_core::account::RefusalReason;
use fleet_core::mc::{DeviceId, LoginKey};
use fleet_core::system::RandomError;
use secrecy::{ExposeSecret as _, SecretBox, SecretString};

use super::msauth::{
    DeviceCode, DeviceFlow, Endpoint, Failure, MicrosoftTokens, MsAccessToken, PollOutcome,
    RefreshError, RefreshToken, Rule, XboxRefusal, check_token,
};

pub use self::player::PlayerFingerprint;
pub use self::signed_token::{LoginTokenError, MadeLogin, SignedToken};

/// Why bytes aren't a [`DeviceKey`]. It never holds a byte of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DeviceKeyError {
    /// Not [`DeviceKey::LEN`] bytes.
    #[error("a P-256 private key has {expected} bytes, not {len}", expected = DeviceKey::LEN)]
    WrongLength {
        /// How many there were.
        len: usize,
    },
    /// The number is 0, or not below the curve's order.
    #[error("the number isn't a private key of P-256")]
    OutOfRange,
}

/// The private key of a [`BedrockDevice`], on the curve P-256: the private
/// number as 32 bytes, the highest first. The bytes are wiped when the key is
/// dropped.
#[derive(Debug)]
pub struct DeviceKey(SecretBox<[u8; Self::LEN]>);

impl DeviceKey {
    /// The length of a P-256 private key.
    pub const LEN: usize = 32;

    /// The key's bytes, still wrapped as a secret.
    #[must_use]
    pub const fn secret(&self) -> &SecretBox<[u8; Self::LEN]> {
        &self.0
    }

    /// Copies the bytes into a box of their own, and nowhere else.
    fn boxed(bytes: &[u8; Self::LEN]) -> Self {
        let mut boxed = Box::new([0; Self::LEN]);
        boxed.copy_from_slice(bytes);
        Self(SecretBox::new(boxed))
    }
}

impl Clone for DeviceKey {
    fn clone(&self) -> Self {
        Self::boxed(self.0.expose_secret())
    }
}

impl TryFrom<&[u8]> for DeviceKey {
    type Error = DeviceKeyError;

    /// Copies the key; the caller wipes the bytes it was read from.
    fn try_from(bytes: &[u8]) -> Result<Self, DeviceKeyError> {
        let number: &[u8; Self::LEN] = bytes
            .try_into()
            .map_err(|_| DeviceKeyError::WrongLength { len: bytes.len() })?;
        if is_private_key(number) {
            Ok(Self::boxed(number))
        } else {
            Err(DeviceKeyError::OutOfRange)
        }
    }
}

/// P-256's order (`n` in SP 800-186), the first number that's no private key,
/// the highest byte first.
const P256_ORDER: [u8; DeviceKey::LEN] = [
    0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63, 0x25, 0x51,
];

/// Whether `number` is one of P-256's private keys: from 1 to below the
/// order. It subtracts byte by byte and reads every byte whatever they hold,
/// so its time says nothing about the key, as fleet-core's check of a
/// [`LoginKey`].
fn is_private_key(number: &[u8; DeviceKey::LEN]) -> bool {
    let (borrow, any) =
        number
            .iter()
            .zip(&P256_ORDER)
            .rev()
            .fold((0_u16, 0_u8), |(borrow, any), (byte, order)| {
                let left = u16::from(*byte)
                    .wrapping_sub(u16::from(*order))
                    .wrapping_sub(borrow);
                ((left >> 8) & 1, any | *byte)
            });
    // Below the order exactly when the subtraction borrows at the end.
    borrow == 1 && any != 0
}

/// The device a Bedrock account signs in from: its own, made once and kept
/// for the account's life.
///
/// The ID isn't secret: every server the account's bot joins reads it. The
/// key is, and only this server ever has it.
#[derive(Clone)]
pub struct BedrockDevice {
    /// The key it signs its requests to Xbox Live with.
    pub key: DeviceKey,
    /// Its ID.
    pub id: DeviceId,
}

/// Opaque: which device an account signs in from never reaches a log.
impl fmt::Debug for BedrockDevice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BedrockDevice").finish_non_exhaustive()
    }
}

/// The public half of a [`LoginPair`], in the one encoding Minecraft's
/// service takes and its token repeats: a DER `SubjectPublicKeyInfo` of a
/// P-384 point, written uncompressed.
#[derive(Clone, PartialEq, Eq)]
pub struct LoginPublicKey([u8; Self::LEN]);

impl LoginPublicKey {
    /// The encoding's length: 23 bytes that name the curve, and the point's
    /// 97.
    pub const LEN: usize = 120;

    /// The public key `der` encodes.
    #[must_use]
    pub const fn new(der: [u8; Self::LEN]) -> Self {
        Self(der)
    }

    /// The encoded key.
    #[must_use]
    pub const fn as_der(&self) -> &[u8; Self::LEN] {
        &self.0
    }
}

/// Opaque: it isn't secret, and no log needs it.
impl fmt::Debug for LoginPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LoginPublicKey(..)")
    }
}

/// The key pair of one connection.
#[derive(Debug)]
pub struct LoginPair {
    /// The private half, which goes to the bot's agent with the token.
    pub key: LoginKey,
    /// The public half, which the token is made for.
    pub public: LoginPublicKey,
}

/// Why a key couldn't be made or used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    /// The random source failed.
    #[error(transparent)]
    Random(#[from] RandomError),
    /// The random source gave only numbers that are no private key: a real
    /// one never does.
    #[error("the random source gave no number that is a private key")]
    NoNumber,
    /// The crypto library refused a key.
    #[error("the crypto library refused a key")]
    Refused,
}

/// Makes the keys a Bedrock account logs in with.
pub trait BedrockKeys: Send + Sync + fmt::Debug {
    /// A new device, for an account that has none.
    ///
    /// # Errors
    /// A [`KeyError`].
    fn device(&self) -> Result<BedrockDevice, KeyError>;

    /// A new pair, for one connection.
    ///
    /// # Errors
    /// A [`KeyError`].
    fn login_pair(&self) -> Result<LoginPair, KeyError>;
}

/// Why a text isn't a [`SessionHeader`]. It never repeats the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a session header is `MCToken` and a token")]
pub struct SessionHeaderError;

/// What a request to Minecraft's Bedrock services is authorized with, as
/// they gave it: `MCToken`, a space and a token. Whoever has it is the
/// account there, so it stays on the server.
#[derive(Clone)]
pub struct SessionHeader(SecretString);

impl SessionHeader {
    /// What stands in front of the token.
    const SCHEME: &'static str = "MCToken ";

    /// The header's whole text, for the one request that sends it.
    #[must_use]
    pub fn expose_secret(&self) -> &str {
        self.0.expose_secret()
    }
}

impl TryFrom<SecretString> for SessionHeader {
    type Error = SessionHeaderError;

    fn try_from(text: SecretString) -> Result<Self, SessionHeaderError> {
        let token = text
            .expose_secret()
            .strip_prefix(Self::SCHEME)
            .ok_or(SessionHeaderError)?;
        check_token(token).map_err(|_| SessionHeaderError)?;
        Ok(Self(text))
    }
}

/// Opaque: the token never reaches a log.
impl fmt::Debug for SessionHeader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionHeader(..)")
    }
}

/// An account's session at Minecraft's Bedrock services: what a
/// multiplayer token is asked for with, for every connection until it ends.
#[derive(Debug, Clone)]
pub struct BedrockSession {
    /// What authorizes the requests.
    pub header: SessionHeader,
    /// When it ends, as the service says it: at least a minute ahead. It
    /// isn't bounded, so whoever keeps a session bounds how long.
    pub expires_at: DateTime<Utc>,
    /// Whether `PlayFab`'s login made the account's player just then, if its
    /// answer says so. It's asked never to.
    pub new_player: Option<bool>,
    /// The account's player there. Without one the session can't be used:
    /// [`SessionStart::read`] refuses it.
    pub player: Option<PlayerFingerprint>,
}

/// A Bedrock session that couldn't be started: at which request, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BedrockSessionFailure {
    /// The request it ended at. A [`Failure`] names it only where an answer
    /// came that can't be used.
    pub endpoint: Endpoint,
    /// Why it ended there.
    pub error: BedrockSessionError,
    /// What [`BedrockSession::new_player`] would say: a request behind
    /// `PlayFab`'s login can fail when the player is made.
    pub new_player: Option<bool>,
    /// The account's player, if `PlayFab` named it before the session ended.
    pub player: Option<PlayerFingerprint>,
}

/// The request's name, once, and why.
impl fmt::Display for BedrockSessionFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.error {
            BedrockSessionError::Failed(failure) => f.write_str(&failure.at(self.endpoint)),
            error => write!(f, "{}: {error}", self.endpoint),
        }
    }
}

impl core::error::Error for BedrockSessionFailure {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// Why a Bedrock session couldn't be started.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BedrockSessionError {
    /// Xbox Live refused the account, for a reason it names:
    /// [`XboxRefusal::Other`] never comes here. A code nobody knows may be
    /// about the request, so it's a [`Failure`].
    #[error("Xbox Live refused the account: {0}")]
    Xbox(XboxRefusal),
    /// The account has no player at `PlayFab`, as one that never started
    /// Minecraft Bedrock. The fleet never makes it one: the user opens the
    /// game once with the account.
    #[error("the account has no Bedrock player")]
    NoPlayer,
    /// `PlayFab` banned the account's player: its documentation says that
    /// every request fails then, and to never try again.
    #[error("the account's Bedrock player is banned")]
    Banned,
    /// The account's player at `PlayFab` was deleted. Its documentation says
    /// the same of it.
    #[error("the account's Bedrock player was deleted")]
    Deleted,
    /// The device's key couldn't sign.
    #[error("the device's key can't be used: {0}")]
    Key(#[from] KeyError),
    /// Anything else.
    #[error(transparent)]
    Failed(#[from] Failure),
}

/// What starting a session says about the account (ADR-0072, L13). Linking an
/// account and logging in with one both act on it, each in its own way.
#[derive(Debug, Clone)]
pub enum SessionStart {
    /// It can play, with this session.
    Session {
        /// The session.
        session: BedrockSession,
        /// Who it plays as.
        player: PlayerFingerprint,
    },
    /// `PlayFab` made it a player just then, whatever became of the session.
    /// Nobody asked for one, so the session is never used.
    NewPlayer,
    /// `PlayFab` has another player for it than when it was linked, whatever
    /// became of the session. That's one it made without our hearing of it,
    /// so the session is never used either.
    OtherPlayer,
    /// It can't play, and asking again doesn't change that.
    Refused {
        /// What its owner sees.
        reason: RefusalReason,
        /// Xbox Live's code, if that refused it.
        xerr: Option<u32>,
    },
    /// Nothing: the device's key or a service failed.
    Failed(BedrockSessionFailure),
}

impl SessionStart {
    /// What `started` says of an account that was `linked` with that player.
    /// While it's being linked there's none to compare with.
    #[must_use]
    pub fn read(
        started: Result<BedrockSession, BedrockSessionFailure>,
        linked: Option<&PlayerFingerprint>,
    ) -> Self {
        let (Ok(BedrockSession {
            new_player, player, ..
        })
        | Err(BedrockSessionFailure {
            new_player, player, ..
        })) = &started;
        // Before anything else the answer says: behind another player it's
        // all about that one.
        if *new_player == Some(true) {
            return Self::NewPlayer;
        }
        if let (Some(linked), Some(player)) = (linked, player)
            && linked != player
        {
            return Self::OtherPlayer;
        }
        let failure = match started {
            Ok(session) => match session.player.clone() {
                Some(player) => return Self::Session { session, player },
                // Nobody knows who it would play as. That's never a match.
                None => BedrockSessionFailure {
                    endpoint: Endpoint::PlayFabLogin,
                    error: BedrockSessionError::Failed(Failure::Unexpected {
                        endpoint: Endpoint::PlayFabLogin,
                        rule: Rule::Missing("PlayFabId"),
                    }),
                    new_player: session.new_player,
                    player: None,
                },
            },
            Err(failure) => failure,
        };
        let (reason, xerr) = match &failure.error {
            BedrockSessionError::Xbox(refusal) => refusal.reason(),
            // Both have no player to play as.
            BedrockSessionError::NoPlayer | BedrockSessionError::Deleted => {
                (RefusalReason::NoBedrockPlayer, None)
            }
            BedrockSessionError::Banned => (RefusalReason::BedrockBanned, None),
            BedrockSessionError::Key(_) | BedrockSessionError::Failed(_) => {
                return Self::Failed(failure);
            }
        };
        Self::Refused { reason, xerr }
    }
}

/// Why a multiplayer token couldn't be had.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MultiplayerError {
    /// The service no longer takes the session: a new one is needed. It says
    /// nothing about the account.
    #[error("Minecraft's services no longer take the session")]
    SessionRefused,
    /// Anything else.
    #[error(transparent)]
    Failed(#[from] Failure),
}

/// A Bedrock account's sign-in, step by step. Every call is bounded and
/// sends each request once: the callers own retries and backoff.
#[async_trait]
pub trait BedrockAuthProvider: Send + Sync + fmt::Debug {
    /// Starts a device-code flow.
    ///
    /// # Errors
    /// A [`Failure`].
    async fn start_device_flow(&self) -> Result<DeviceFlow, Failure>;

    /// Polls `code` once. Declined and expired flows are outcomes, not
    /// errors.
    ///
    /// # Errors
    /// A [`Failure`].
    async fn poll(&self, code: &DeviceCode) -> Result<PollOutcome, Failure>;

    /// Exchanges `token` for a new access token and the refresh token to
    /// store.
    ///
    /// # Errors
    /// [`RefreshError::InvalidGrant`] when Microsoft refuses the token, or a
    /// [`Failure`].
    async fn refresh(&self, token: &RefreshToken) -> Result<MicrosoftTokens, RefreshError>;

    /// Starts a session with `access`, from `device`: Xbox Live's device
    /// token, its sign-in, its authorization for `PlayFab`, `PlayFab`'s login
    /// and Minecraft's services. It never makes the account a player it
    /// hasn't.
    ///
    /// # Errors
    /// A [`BedrockSessionFailure`], which names the request it ended at:
    /// [`BedrockSessionError::Xbox`], [`BedrockSessionError::NoPlayer`],
    /// [`BedrockSessionError::Banned`], [`BedrockSessionError::Deleted`],
    /// [`BedrockSessionError::Key`], or a [`Failure`].
    async fn bedrock_session(
        &self,
        access: &MsAccessToken,
        device: &BedrockDevice,
    ) -> Result<BedrockSession, BedrockSessionFailure>;

    /// Asks with `session` for a token signed for `key`, one connection's.
    /// What comes back isn't checked: [`SignedToken::into_login`] is.
    ///
    /// # Errors
    /// [`MultiplayerError::SessionRefused`] when the service no longer takes
    /// the session, or a [`Failure`].
    async fn multiplayer_token(
        &self,
        session: &BedrockSession,
        key: &LoginPublicKey,
    ) -> Result<SignedToken, MultiplayerError>;
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;
    use crate::ports::msauth::MAX_TOKEN_BYTES;

    /// P-256's order (`n` in SP 800-186), the first number that's no private
    /// key.
    const N: [u8; DeviceKey::LEN] = [
        0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63,
        0x25, 0x51,
    ];

    /// The number `N` with its last byte changed by `by`.
    fn beside_the_order(by: i8) -> [u8; DeviceKey::LEN] {
        let mut number = N;
        let last = number.last_mut().unwrap();
        *last = last.checked_add_signed(by).unwrap();
        number
    }

    fn one() -> [u8; DeviceKey::LEN] {
        let mut number = [0; DeviceKey::LEN];
        *number.last_mut().unwrap() = 1;
        number
    }

    #[rstest]
    #[case::one(one())]
    #[case::any([0x5a; DeviceKey::LEN])]
    #[case::the_largest(beside_the_order(-1))]
    #[case::higher_only_in_a_lower_byte({
        let mut number = N;
        number[0] = 0xfe;
        number[31] = 0xff;
        number
    })]
    fn a_number_from_1_to_below_the_order_is_a_device_key(#[case] number: [u8; DeviceKey::LEN]) {
        let key = DeviceKey::try_from(number.as_slice()).unwrap();

        assert_eq!(key.secret().expose_secret(), &number);
        assert_eq!(key.clone().secret().expose_secret(), &number);
    }

    #[rstest]
    #[case::zero([0; DeviceKey::LEN])]
    #[case::the_order(N)]
    #[case::above_it(beside_the_order(1))]
    #[case::the_highest([0xff; DeviceKey::LEN])]
    fn another_number_is_no_device_key(#[case] number: [u8; DeviceKey::LEN]) {
        assert_eq!(
            DeviceKey::try_from(number.as_slice()).err(),
            Some(DeviceKeyError::OutOfRange)
        );
    }

    #[rstest]
    #[case::nothing(0)]
    #[case::too_short(31)]
    #[case::too_long(33)]
    #[case::a_login_keys_length(48)]
    fn a_device_key_has_32_bytes(#[case] len: usize) {
        assert_eq!(
            DeviceKey::try_from(vec![1; len].as_slice()).err(),
            Some(DeviceKeyError::WrongLength { len })
        );
    }

    #[test]
    fn no_debug_shows_a_key_or_a_device() {
        let device = BedrockDevice {
            key: DeviceKey::try_from([0x5a; DeviceKey::LEN].as_slice()).unwrap(),
            id: DeviceId::try_from(uuid::Uuid::from_u128(7)).unwrap(),
        };
        let pair = LoginPair {
            key: LoginKey::try_from([0x5a; LoginKey::LEN].as_slice()).unwrap(),
            public: LoginPublicKey::new([0x5b; LoginPublicKey::LEN]),
        };

        assert_eq!(format!("{device:?}"), "BedrockDevice { .. }");
        assert_eq!(
            format!("{pair:?}"),
            "LoginPair { key: LoginKey(SecretBox<[u8; 48]>([REDACTED])), public: LoginPublicKey(..) }"
        );
        assert_eq!(
            format!("{:?}", device.key),
            "DeviceKey(SecretBox<[u8; 32]>([REDACTED]))"
        );
    }

    // --- The session -------------------------------------------------------

    fn secret(text: &str) -> SecretString {
        SecretString::from(text.to_owned())
    }

    #[test]
    fn a_session_header_is_kept_as_it_came() {
        let header = SessionHeader::try_from(secret("MCToken abc.def-1")).unwrap();

        assert_eq!(header.expose_secret(), "MCToken abc.def-1");
    }

    #[rstest]
    #[case::nothing("")]
    #[case::another_scheme("Bearer abc")]
    #[case::the_schemes_case("mctoken abc")]
    #[case::no_token("MCToken ")]
    #[case::no_space("MCTokenabc")]
    #[case::two_tokens("MCToken abc def")]
    #[case::a_line_break("MCToken abc\r\nHost: example.com")]
    #[case::non_ascii("MCToken abcé")]
    #[case::too_long(&format!("MCToken {}", "x".repeat(MAX_TOKEN_BYTES + 1)))]
    fn another_text_is_no_session_header(#[case] text: &str) {
        assert_eq!(
            SessionHeader::try_from(secret(text)).err(),
            Some(SessionHeaderError)
        );
    }

    #[test]
    fn no_debug_shows_a_session() {
        let at = DateTime::from_timestamp(1_700_000_000, 0).unwrap();
        let session = BedrockSession {
            header: SessionHeader::try_from(secret("MCToken afkfleet-port-session-marker"))
                .unwrap(),
            expires_at: at,
            new_player: Some(false),
            player: Some([0x5a; 32].into()),
        };

        assert_eq!(
            format!("{session:?}"),
            format!(
                "BedrockSession {{ header: SessionHeader(..), expires_at: {at:?}, new_player: Some(false), player: Some(PlayerFingerprint(..)) }}"
            )
        );
    }

    // --- What a start says of the account ------------------------------------

    fn player(n: u8) -> PlayerFingerprint {
        PlayerFingerprint::from([n; PlayerFingerprint::LEN])
    }

    fn failure(error: BedrockSessionError, new_player: Option<bool>) -> BedrockSessionFailure {
        BedrockSessionFailure {
            endpoint: Endpoint::PlayFabLogin,
            error,
            new_player,
            player: None,
        }
    }

    #[rstest]
    #[case::xbox(
        BedrockSessionError::Xbox(XboxRefusal::ChildAccount),
        XboxRefusal::ChildAccount.reason()
    )]
    #[case::no_player(
        BedrockSessionError::NoPlayer,
        (RefusalReason::NoBedrockPlayer, None)
    )]
    #[case::deleted(
        BedrockSessionError::Deleted,
        (RefusalReason::NoBedrockPlayer, None)
    )]
    #[case::banned(
        BedrockSessionError::Banned,
        (RefusalReason::BedrockBanned, None)
    )]
    fn a_refusal_of_the_account_has_its_reason(
        #[case] error: BedrockSessionError,
        #[case] expected: (RefusalReason, Option<u32>),
        #[values(None, Some(false))] new_player: Option<bool>,
    ) {
        let said = SessionStart::read(Err(failure(error, new_player)), Some(&player(1)));

        let SessionStart::Refused { reason, xerr } = said else {
            panic!("no refusal: {said:?}");
        };
        assert_eq!((reason, xerr), expected);
    }

    #[rstest]
    #[case::key(BedrockSessionError::Key(KeyError::Refused))]
    #[case::failed(BedrockSessionError::Failed(Failure::RateLimited))]
    fn a_fault_says_nothing_of_the_account(
        #[case] error: BedrockSessionError,
        #[values(None, Some(false))] new_player: Option<bool>,
    ) {
        let fault = failure(error, new_player);

        let said = SessionStart::read(Err(fault.clone()), Some(&player(1)));

        let SessionStart::Failed(kept) = said else {
            panic!("no fault: {said:?}");
        };
        assert_eq!(kept, fault);
    }

    fn session(new_player: Option<bool>) -> BedrockSession {
        BedrockSession {
            header: SessionHeader::try_from(secret("MCToken abc")).unwrap(),
            expires_at: DateTime::from_timestamp(1_700_000_000, 0).unwrap(),
            new_player,
            player: Some(player(1)),
        }
    }

    #[rstest]
    fn a_session_without_a_new_player_is_one_to_use(
        #[values(None, Some(false))] new_player: Option<bool>,
    ) {
        for linked in [None, Some(&player(1))] {
            let said = SessionStart::read(Ok(session(new_player)), linked);

            assert!(
                matches!(&said, SessionStart::Session { player: it, .. } if *it == player(1)),
                "{said:?}"
            );
        }
    }

    /// A player the account wasn't linked with was made, whatever else is
    /// said, and also if nothing is said of a new one.
    #[rstest]
    #[case::with_a_session(Ok(session(Some(false))))]
    #[case::with_nothing_said(Ok(session(None)))]
    #[case::behind_a_fault(Err(BedrockSessionFailure {
        player: Some(player(1)),
        ..failure(BedrockSessionError::Failed(Failure::TimedOut), Some(false))
    }))]
    #[case::behind_a_refusal(Err(BedrockSessionFailure {
        player: Some(player(1)),
        ..failure(BedrockSessionError::Xbox(XboxRefusal::ChildAccount), None)
    }))]
    fn another_player_than_the_linked_one_counts_before_anything_else(
        #[case] started: Result<BedrockSession, BedrockSessionFailure>,
    ) {
        let said = SessionStart::read(started, Some(&player(2)));

        assert!(matches!(said, SessionStart::OtherPlayer), "{said:?}");
    }

    #[test]
    fn a_session_of_nobody_named_is_a_fault_and_never_a_match() {
        for linked in [None, Some(&player(1))] {
            let unnamed = BedrockSession {
                player: None,
                ..session(Some(false))
            };

            let said = SessionStart::read(Ok(unnamed), linked);

            let SessionStart::Failed(failure) = said else {
                panic!("no fault: {said:?}");
            };
            assert_eq!(failure.to_string(), "playfab login: `PlayFabId` is missing");
        }
    }

    /// Whatever else was said: a refusal would name a reason that isn't the
    /// account's, and a passing fault would be asked again and find the player.
    #[rstest]
    #[case::with_a_session(Ok(session(Some(true))))]
    #[case::behind_a_fault(Err(failure(
        BedrockSessionError::Failed(Failure::TimedOut),
        Some(true)
    )))]
    #[case::behind_a_refusal(Err(failure(
        BedrockSessionError::Xbox(XboxRefusal::ChildAccount),
        Some(true)
    )))]
    fn a_new_player_counts_before_anything_else(
        #[case] started: Result<BedrockSession, BedrockSessionFailure>,
    ) {
        for linked in [None, Some(&player(1))] {
            let said = SessionStart::read(started.clone(), linked);

            assert!(matches!(said, SessionStart::NewPlayer), "{said:?}");
        }
    }

    // --- Texts -------------------------------------------------------------

    #[rstest]
    #[case::xbox(
        BedrockSessionError::Xbox(XboxRefusal::Banned),
        "Xbox Live refused the account: banned from Xbox Live"
    )]
    #[case::no_player(BedrockSessionError::NoPlayer, "the account has no Bedrock player")]
    #[case::banned(BedrockSessionError::Banned, "the account's Bedrock player is banned")]
    #[case::deleted(
        BedrockSessionError::Deleted,
        "the account's Bedrock player was deleted"
    )]
    #[case::key(
        BedrockSessionError::Key(KeyError::Refused),
        "the device's key can't be used: the crypto library refused a key"
    )]
    #[case::failed(
        BedrockSessionError::Failed(Failure::TimedOut),
        "Microsoft didn't answer in time"
    )]
    fn each_session_error_has_its_text(#[case] error: BedrockSessionError, #[case] text: &str) {
        assert_eq!(error.to_string(), text);
    }

    /// Five requests, each to a host of its own, can end a session: the text says
    /// which.
    #[rstest]
    #[case::xbox(
        Endpoint::XstsPlayFab,
        BedrockSessionError::Xbox(XboxRefusal::Banned),
        "xsts playfab: Xbox Live refused the account: banned from Xbox Live"
    )]
    #[case::no_player(
        Endpoint::PlayFabLogin,
        BedrockSessionError::NoPlayer,
        "playfab login: the account has no Bedrock player"
    )]
    #[case::failed(
        Endpoint::PlayFabLogin,
        BedrockSessionError::Failed(Failure::Unreachable),
        "playfab login: Microsoft's servers can't be reached"
    )]
    #[case::named_already(
        Endpoint::PlayFabLogin,
        BedrockSessionError::Failed(Failure::Unexpected {
            endpoint: Endpoint::PlayFabLogin,
            rule: Rule::Status(403),
        }),
        "playfab login: status 403"
    )]
    fn a_session_failures_text_names_its_request_once(
        #[case] endpoint: Endpoint,
        #[case] error: BedrockSessionError,
        #[case] text: &str,
    ) {
        let failure = BedrockSessionFailure {
            endpoint,
            error,
            new_player: None,
            player: None,
        };

        assert_eq!(failure.to_string(), text);
        let source = core::error::Error::source(&failure).unwrap();
        assert!(text.ends_with(&source.to_string()));
    }

    #[rstest]
    #[case::refused(
        MultiplayerError::SessionRefused,
        "Minecraft's services no longer take the session"
    )]
    #[case::failed(
        MultiplayerError::Failed(Failure::RateLimited),
        "Microsoft is rate limiting the server"
    )]
    fn each_multiplayer_error_has_its_text(#[case] error: MultiplayerError, #[case] text: &str) {
        assert_eq!(error.to_string(), text);
    }
}

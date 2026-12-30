//! [`BedrockLogin`]: what one connection to a Bedrock server logs in with
//! (ADR-0067).
//!
//! The server makes it for one connection and hands it to the bot's agent,
//! as it does a Java session (security rule 6). It's a type of its own, so
//! nothing that runs a Java session can take one.
//!
//! Its two secrets are the [`MultiplayerToken`], which Minecraft's service
//! signed, and the [`LoginKey`] that token was signed for. Each is worth
//! nothing without the other, and both together are the account on any
//! Bedrock server until the token ends.

use core::fmt;
use core::str::FromStr;

use chrono::{DateTime, Utc};
use secrecy::{ExposeSecret, SecretBox, SecretString};
use uuid::Uuid;

use crate::value::Gamertag;

/// Why a text isn't a [`MultiplayerToken`]. It never repeats the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a multiplayer token is 1 to {max} visible ASCII characters", max = MultiplayerToken::MAX_LEN)]
pub struct MultiplayerTokenError;

/// The multiplayer token: what Minecraft's service signed for one
/// connection's key, exactly as it gave it.
///
/// Only the server it goes to reads what's in it, so its form is the
/// service's to choose. It's checked to be a token at all: 1 to
/// [`MultiplayerToken::MAX_LEN`] visible ASCII characters, so no space, line
/// break or other control character.
#[derive(Debug, Clone)]
pub struct MultiplayerToken(SecretString);

impl MultiplayerToken {
    /// The longest token, in characters: the bound a Java session's has.
    pub const MAX_LEN: usize = 16 * 1024;

    /// Returns the token, still wrapped as a secret.
    #[must_use]
    pub const fn secret(&self) -> &SecretString {
        &self.0
    }
}

impl FromStr for MultiplayerToken {
    type Err = MultiplayerTokenError;

    /// Copies the token, once it's checked, into memory of exactly its size;
    /// the caller wipes the text it was read from.
    fn from_str(text: &str) -> Result<Self, MultiplayerTokenError> {
        let fits = (1..=Self::MAX_LEN).contains(&text.len());
        if fits && text.bytes().all(|byte| byte.is_ascii_graphic()) {
            Ok(Self(SecretString::from(text)))
        } else {
            Err(MultiplayerTokenError)
        }
    }
}

/// Why bytes aren't a [`LoginKey`]. It never holds a byte of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LoginKeyError {
    /// Not [`LoginKey::LEN`] bytes.
    #[error("a P-384 private key has {expected} bytes, not {len}", expected = LoginKey::LEN)]
    WrongLength {
        /// How many there were.
        len: usize,
    },
    /// The number is 0, or not below the curve's order.
    #[error("the number isn't a private key of P-384")]
    OutOfRange,
}

/// The private key of one connection's pair, on the curve P-384.
///
/// Its one encoding is the private number itself, as 48 bytes, the highest
/// first, with zeros in front to fill them: `d` in FIPS 186-5, and the
/// `privateKey` of SEC 1. The public key isn't beside it, because the number
/// gives it, and [`MultiplayerToken`] names it. The bytes are wiped when the
/// key is dropped.
#[derive(Debug)]
pub struct LoginKey(SecretBox<[u8; LoginKey::LEN]>);

impl LoginKey {
    /// The length of a P-384 private key.
    pub const LEN: usize = 48;

    /// Returns the key's bytes, still wrapped as a secret.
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

impl Clone for LoginKey {
    fn clone(&self) -> Self {
        Self::boxed(self.0.expose_secret())
    }
}

impl TryFrom<&[u8]> for LoginKey {
    type Error = LoginKeyError;

    /// Copies the key; the caller wipes the bytes it was read from.
    fn try_from(bytes: &[u8]) -> Result<Self, LoginKeyError> {
        let number: &[u8; Self::LEN] = bytes
            .try_into()
            .map_err(|_| LoginKeyError::WrongLength { len: bytes.len() })?;
        if is_private_key(number) {
            Ok(Self::boxed(number))
        } else {
            Err(LoginKeyError::OutOfRange)
        }
    }
}

/// The order of P-384's base point (`n` in SP 800-186): a private key is a
/// number from 1 to below it.
const P384_ORDER: [u8; LoginKey::LEN] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xc7, 0x63, 0x4d, 0x81, 0xf4, 0x37, 0x2d, 0xdf,
    0x58, 0x1a, 0x0d, 0xb2, 0x48, 0xb0, 0xa7, 0x7a, 0xec, 0xec, 0x19, 0x6a, 0xcc, 0xc5, 0x29, 0x73,
];

/// Whether `number` is a private key of P-384.
///
/// It reads every byte whatever the others are, so how long it takes says
/// nothing about the key. It subtracts the order from the number, the lowest
/// byte first: a borrow that's left over at the end means the number is the
/// smaller.
fn is_private_key(number: &[u8; LoginKey::LEN]) -> bool {
    let (borrow, bits) = number.iter().zip(&P384_ORDER).rev().fold(
        (0_u16, 0_u8),
        |(borrow, bits), (byte, order)| {
            let difference = u16::from(*byte)
                .wrapping_sub(u16::from(*order))
                .wrapping_sub(borrow);
            (difference >> 15, bits | byte)
        },
    );
    borrow == 1 && bits != 0
}

/// The error for the nil UUID, which names no device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a device ID is never the nil UUID")]
pub struct NilDeviceIdError;

/// The device a Bedrock login says it comes from: any UUID but the nil one.
///
/// It isn't secret. An account keeps its own from one login to the next, so
/// the server says it with each (spike S7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DeviceId(Uuid);

impl DeviceId {
    /// Returns the UUID.
    #[must_use]
    pub const fn get(self) -> Uuid {
        self.0
    }
}

impl TryFrom<Uuid> for DeviceId {
    type Error = NilDeviceIdError;

    fn try_from(id: Uuid) -> Result<Self, NilDeviceIdError> {
        if id.is_nil() {
            return Err(NilDeviceIdError);
        }
        Ok(Self(id))
    }
}

/// What a bot logs in to a Bedrock server with, for one connection
/// (ADR-0067).
///
/// Its `Debug` shows when it ends and nothing else: not the secrets, and not
/// whose account it is.
#[derive(Clone)]
pub struct BedrockLogin {
    /// The token Minecraft's service signed for this connection's key.
    pub token: MultiplayerToken,
    /// The private key of this connection's pair.
    pub key: LoginKey,
    /// The device the login comes from.
    pub device_id: DeviceId,
    /// The account's name as the server will see it, for the bot's own
    /// scripts. The login works without one: the server and the translator
    /// read the name in the token. So a name nobody could read is `None`,
    /// never a reason to refuse the login (ADR-0071).
    pub gamertag: Option<Gamertag>,
    /// When the token ends.
    pub expires_at: DateTime<Utc>,
}

impl fmt::Debug for BedrockLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BedrockLogin")
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
pub(super) mod tests {
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

    /// A placeholder, not a real token.
    const TOKEN: &str = "not-a-real.multiplayer.token";
    const GAMERTAG: &str = "AfkBot1";
    const DEVICE: Uuid = Uuid::from_u128(0x0123_4567_89ab_4def_8123_4567_89ab_cdef);

    /// P-384's order (`n` in SP 800-186), the first number that's no private
    /// key.
    const N: &str = "ffffffffffffffffffffffffffffffffffffffffffffffffc7634d81f4372ddf581a0db248b0a77aecec196accc52973";

    /// The bytes `hex` spells.
    fn bytes(hex: &str) -> Vec<u8> {
        hex.as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    /// The key whose number is `number`.
    fn small(number: u8) -> Vec<u8> {
        let mut key = vec![0; LoginKey::LEN];
        *key.last_mut().unwrap() = number;
        key
    }

    pub(in crate::mc) fn login() -> BedrockLogin {
        BedrockLogin {
            token: TOKEN.parse().unwrap(),
            key: LoginKey::try_from([0x5A; LoginKey::LEN].as_slice()).unwrap(),
            device_id: DeviceId::try_from(DEVICE).unwrap(),
            gamertag: Some(GAMERTAG.parse().unwrap()),
            expires_at: DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
        }
    }

    #[rstest]
    #[case::one_character("t".to_owned())]
    #[case::a_signed_token("eyJhbGciOi.eyJ4aWQi_-.c2lnbmF0dXJl".to_owned())]
    #[case::the_edges_of_visible_ascii("!~".to_owned())]
    #[case::longest("t".repeat(MultiplayerToken::MAX_LEN))]
    fn a_token_is_kept_as_it_was_given(#[case] text: String) {
        let token: MultiplayerToken = text.parse().unwrap();

        assert_eq!(token.secret().expose_secret(), text);
        assert_eq!(token.clone().secret().expose_secret(), text);
    }

    #[rstest]
    #[case::empty(String::new())]
    #[case::too_long("t".repeat(MultiplayerToken::MAX_LEN + 1))]
    #[case::a_space("a b".to_owned())]
    #[case::a_line_break("token\n".to_owned())]
    #[case::a_nul("to\0ken".to_owned())]
    #[case::delete("token\u{7f}".to_owned())]
    #[case::not_ascii("tökén".to_owned())]
    fn what_no_token_can_be_is_refused(#[case] text: String) {
        assert_eq!(
            text.parse::<MultiplayerToken>().err(),
            Some(MultiplayerTokenError)
        );
    }

    #[rstest]
    #[case::one(small(1))]
    #[case::zeros_in_front(small(0x7f))]
    #[case::any([0x5A; LoginKey::LEN].to_vec())]
    #[case::the_largest({
        let mut key = bytes(N);
        *key.last_mut().unwrap() -= 1;
        key
    })]
    #[case::higher_only_in_a_lower_byte({
        let mut key = bytes(N);
        key[0] = 0xfe;
        key[47] = 0xff;
        key
    })]
    fn a_number_from_1_to_below_the_order_is_a_key(#[case] number: Vec<u8>) {
        let key = LoginKey::try_from(number.as_slice()).unwrap();

        assert_eq!(key.secret().expose_secret().as_slice(), number);
        assert_eq!(key.clone().secret().expose_secret().as_slice(), number);
    }

    #[rstest]
    #[case::zero(small(0))]
    #[case::the_order(bytes(N))]
    #[case::one_above_the_order({
        let mut key = bytes(N);
        *key.last_mut().unwrap() += 1;
        key
    })]
    #[case::the_highest_number(vec![0xff; LoginKey::LEN])]
    fn a_number_out_of_range_is_no_key(#[case] number: Vec<u8>) {
        assert_eq!(number.len(), LoginKey::LEN);
        assert_eq!(
            LoginKey::try_from(number.as_slice()).err(),
            Some(LoginKeyError::OutOfRange)
        );
    }

    #[rstest]
    #[case::empty(0)]
    #[case::a_p256_keys_length(32)]
    #[case::one_short(47)]
    #[case::one_over(49)]
    #[case::the_public_keys_length(97)]
    fn a_key_of_another_length_is_refused(#[case] len: usize) {
        assert_eq!(
            LoginKey::try_from(vec![1; len].as_slice()).err(),
            Some(LoginKeyError::WrongLength { len })
        );
    }

    #[test]
    fn a_device_id_is_any_uuid_but_nil() {
        assert_eq!(DeviceId::try_from(DEVICE).map(DeviceId::get), Ok(DEVICE));
        assert_eq!(DeviceId::try_from(Uuid::nil()), Err(NilDeviceIdError));
    }

    /// Every way a byte of the key could show in an output.
    fn key_forms() -> [String; 3] {
        ["5a5a", "5A5A", "90, 90"].map(str::to_owned)
    }

    #[test]
    fn a_logins_debug_shows_when_it_ends_and_nothing_else() {
        assert_eq!(
            format!("{:?}", login()),
            "BedrockLogin { expires_at: 2027-01-15T08:00:00Z, .. }"
        );
    }

    #[test]
    fn no_secret_and_no_identity_shows_in_any_debug() {
        let granted = crate::mc::GrantedSession::from(login());
        for output in [
            format!("{:?}", login()),
            format!("{:#?}", login()),
            format!("{granted:?}"),
            format!("{granted:#?}"),
        ] {
            assert!(!output.contains(TOKEN), "{output}");
            for form in key_forms() {
                assert!(!output.contains(&form), "{output}");
            }
            assert!(!output.contains(GAMERTAG), "{output}");
            assert!(!output.contains(&DEVICE.to_string()), "{output}");
        }
    }

    #[test]
    fn the_secret_parts_redact_themselves_alone() {
        let login = login();
        for output in [format!("{:?}", login.token), format!("{:?}", login.key)] {
            assert!(output.contains("[REDACTED]"), "{output}");
            assert!(!output.contains(TOKEN), "{output}");
            for form in key_forms() {
                assert!(!output.contains(&form), "{output}");
            }
        }
    }

    #[test]
    fn no_error_says_what_was_refused() {
        let token = format!("{TOKEN} x").parse::<MultiplayerToken>();
        let short = LoginKey::try_from([0x5A; 47].as_slice());
        let high = LoginKey::try_from([0xff; LoginKey::LEN].as_slice());

        let token = token.err().unwrap().to_string();
        let short = short.err().unwrap().to_string();
        let high = high.err().unwrap().to_string();

        assert_eq!(
            token,
            "a multiplayer token is 1 to 16384 visible ASCII characters"
        );
        assert_eq!(short, "a P-384 private key has 48 bytes, not 47");
        assert_eq!(high, "the number isn't a private key of P-384");
        assert_eq!(
            NilDeviceIdError.to_string(),
            "a device ID is never the nil UUID"
        );
    }

    proptest! {
        /// Below the order is what comparing the numbers byte by byte, the
        /// highest first, says.
        #[test]
        fn a_key_is_a_number_from_1_to_below_the_order(
            high in proptest::sample::select(vec![0x00_u8, 0x7f, 0xc7, 0xfe, 0xff]),
            same in 0..=LoginKey::LEN,
            rest in proptest::collection::vec(any::<u8>(), LoginKey::LEN),
        ) {
            let order = bytes(N);
            let mut number = rest;
            // The first `same` bytes are the order's, so that both sides of
            // it come up.
            number[..same].copy_from_slice(&order[..same]);
            if let Some(byte) = number.get_mut(same) {
                *byte = high;
            }

            let expected = number < order && number.iter().any(|byte| *byte != 0);

            prop_assert_eq!(LoginKey::try_from(number.as_slice()).is_ok(), expected);
        }

        #[test]
        fn no_length_of_a_key_panics(number in proptest::collection::vec(any::<u8>(), 0..=100)) {
            if let Ok(key) = LoginKey::try_from(number.as_slice()) {
                prop_assert_eq!(key.secret().expose_secret().as_slice(), number.as_slice());
            }
        }
    }
}

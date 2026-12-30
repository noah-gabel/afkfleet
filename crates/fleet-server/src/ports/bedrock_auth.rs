//! The Bedrock account port (Plan.md P18.54; ADR-0067): what a Bedrock
//! account's sign-in needs beside Java's ([`msauth`](super::msauth)).
//!
//! Two kinds of key pairs:
//! - **The device's,** on P-256: Xbox Live ties an account's tokens to a
//!   device, which proves itself by signing the requests that ask for them.
//!   An account keeps its [`BedrockDevice`] from one login to the next. Its
//!   key never leaves the server.
//! - **A connection's,** on P-384: Minecraft's service signs a multiplayer
//!   token for its public half, and whoever logs in with that token signs
//!   with the private one. A [`LoginPair`] is made for one connection and
//!   never kept.
//!
//! [`BedrockKeys`] makes both.

use core::fmt;

use fleet_core::mc::{DeviceId, LoginKey};
use fleet_core::system::RandomError;
use secrecy::{ExposeSecret as _, SecretBox};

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

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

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
}

//! [`BedrockKeySource`]: the [`BedrockKeys`] on aws-lc-rs, the crypto library
//! the server's TLS runs on already.
//!
//! A private key is a number drawn through the [`SecureRandom`] port, as
//! every secret is: aws-lc-rs's own `generate` draws from a source of its
//! own. The library only works out the public half.
//!
//! aws-lc-rs keeps a private key without its public half as an *agreement*
//! key; nothing here agrees on anything with it.

use core::fmt;
use std::sync::Arc;

use aws_lc_rs::agreement::{Algorithm, ECDH_P384, PrivateKey, PublicKey};
use aws_lc_rs::encoding::{AsDer as _, PublicKeyX509Der};
use fleet_core::mc::{DeviceId, LoginKey};
use fleet_core::system::SecureRandom;
use secrecy::ExposeSecret as _;
use zeroize::Zeroizing;

use crate::ports::bedrock_auth::{
    BedrockDevice, BedrockKeys, DeviceKey, KeyError, LoginPair, LoginPublicKey,
};

/// How often a number is drawn before the source counts as broken. About one
/// in four billion is no key of P-256, and of P-384 far fewer.
const DRAWS: usize = 4;

/// The keys over the OS's randomness (production) or a seeded source
/// (tests).
#[derive(Debug, Clone)]
pub struct BedrockKeySource {
    random: Arc<dyn SecureRandom>,
}

impl BedrockKeySource {
    /// Keys drawn from `random`.
    #[must_use]
    pub fn new(random: Arc<dyn SecureRandom>) -> Self {
        Self { random }
    }

    /// Draws `N` bytes until `read` takes them for a key, at most [`DRAWS`]
    /// times. The bytes are wiped.
    fn drawn<const N: usize, T, E: fmt::Debug>(
        &self,
        read: impl Fn(&[u8]) -> Result<T, E>,
    ) -> Result<T, KeyError> {
        let mut bytes = Zeroizing::new([0_u8; N]);
        for _ in 0..DRAWS {
            self.random.fill(bytes.as_mut_slice())?;
            if let Ok(key) = read(bytes.as_slice()) {
                return Ok(key);
            }
        }
        Err(KeyError::NoNumber)
    }
}

impl BedrockKeys for BedrockKeySource {
    fn device(&self) -> Result<BedrockDevice, KeyError> {
        let key = self.drawn::<{ DeviceKey::LEN }, _, _>(|bytes| DeviceKey::try_from(bytes))?;
        // A version 4 UUID, the random kind. Its marks make it never nil.
        let mut id = [0; 16];
        self.random.fill(&mut id)?;
        let id = uuid::Builder::from_random_bytes(id).into_uuid();
        let id = DeviceId::try_from(id).map_err(|_| KeyError::NoNumber)?;
        Ok(BedrockDevice { key, id })
    }

    fn login_pair(&self) -> Result<LoginPair, KeyError> {
        let key = self.drawn::<{ LoginKey::LEN }, _, _>(|bytes| LoginKey::try_from(bytes))?;
        let public = public_half(&ECDH_P384, key.secret().expose_secret())?;
        let der: PublicKeyX509Der<'_> = public.as_der().map_err(|_| KeyError::Refused)?;
        let der = der.as_ref().try_into().map_err(|_| KeyError::Refused)?;
        Ok(LoginPair {
            key,
            public: LoginPublicKey::new(der),
        })
    }
}

/// The public half of the private `number` on `curve`.
pub(super) fn public_half(curve: &'static Algorithm, number: &[u8]) -> Result<PublicKey, KeyError> {
    PrivateKey::from_private_key(curve, number)
        .map_err(|_| KeyError::Refused)?
        .compute_public_key()
        .map_err(|_| KeyError::Refused)
}

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicUsize, Ordering};

    use fleet_core::system::RandomError;
    use fleet_testkit::system::SeededRandom;

    use super::*;

    /// RFC 6979, A.2.6: a published key pair of P-384.
    const NUMBER: &str = "6B9D3DAD2E1B8C1C05B19875B6659F4DE23C3B667BF297BA9AA47740787137D896D5724E4C70A825F872C9EA60D2EDF5";
    const X: &str = "EC3A4E415B4E19A4568618029F427FA5DA9A8BC4AE92E02E06AAE5286B300C64DEF8F0EA9055866064A254515480BC13";
    const Y: &str = "8015D9B72D7D57244EA8EF9AC0C621896708A59367F9DFB9F54CA84B3F1C9DB1288B231C3AE0D4FE7344FD2533264720";
    /// What names the curve in the encoding (RFC 5480), up to the point:
    /// `id-ecPublicKey` and `secp384r1`, and a point written uncompressed.
    const NAMES_P384: &str = "3076301006072A8648CE3D020106052B8104002203620004";

    fn bytes(hex: &str) -> Vec<u8> {
        hex.as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    /// Gives bytes that are no key's number `first` times, then `then`.
    #[derive(Debug)]
    struct Repeating {
        first: usize,
        given: AtomicUsize,
        then: Vec<u8>,
    }

    impl Repeating {
        fn new(first: usize, then: &[u8]) -> Arc<Self> {
            Arc::new(Self {
                first,
                given: AtomicUsize::new(0),
                then: then.to_vec(),
            })
        }
    }

    impl SecureRandom for Repeating {
        fn fill(&self, dest: &mut [u8]) -> Result<(), RandomError> {
            if self.given.fetch_add(1, Ordering::Relaxed) < self.first {
                dest.fill(0xff);
            } else {
                for (byte, given) in dest.iter_mut().zip(&self.then) {
                    *byte = *given;
                }
            }
            Ok(())
        }
    }

    fn seeded(seed: u64) -> BedrockKeySource {
        BedrockKeySource::new(Arc::new(SeededRandom::new(seed)))
    }

    #[test]
    fn a_login_pairs_public_half_is_the_one_its_number_gives() {
        let source = BedrockKeySource::new(Repeating::new(0, &bytes(NUMBER)));

        let pair = source.login_pair().unwrap();

        assert_eq!(pair.key.secret().expose_secret().as_slice(), bytes(NUMBER));
        assert_eq!(
            pair.public.as_der().as_slice(),
            bytes(&format!("{NAMES_P384}{X}{Y}"))
        );
    }

    #[test]
    fn two_connections_never_share_a_pair() {
        let source = seeded(1);

        let first = source.login_pair().unwrap();
        let second = source.login_pair().unwrap();

        assert_ne!(
            first.key.secret().expose_secret(),
            second.key.secret().expose_secret()
        );
        assert_ne!(first.public, second.public);
    }

    #[test]
    fn two_devices_share_neither_a_key_nor_an_id() {
        let source = seeded(2);

        let first = source.device().unwrap();
        let second = source.device().unwrap();

        assert_ne!(
            first.key.secret().expose_secret(),
            second.key.secret().expose_secret()
        );
        assert_ne!(first.id, second.id);
    }

    #[test]
    fn a_devices_id_is_a_random_uuid() {
        let id = seeded(3).device().unwrap().id.get();

        assert_eq!(id.get_version(), Some(uuid::Version::Random));
        assert_eq!(id.get_variant(), uuid::Variant::RFC4122);
    }

    #[test]
    fn a_number_that_is_no_key_is_drawn_again() {
        let pair = BedrockKeySource::new(Repeating::new(DRAWS - 1, &bytes(NUMBER)))
            .login_pair()
            .unwrap();
        let device = BedrockKeySource::new(Repeating::new(DRAWS - 1, &[0x5a; 32]))
            .device()
            .unwrap();

        assert_eq!(pair.key.secret().expose_secret().as_slice(), bytes(NUMBER));
        assert_eq!(device.key.secret().expose_secret(), &[0x5a; 32]);
    }

    #[test]
    fn a_source_that_gives_no_key_ends_after_a_few_draws() {
        let source = BedrockKeySource::new(Repeating::new(DRAWS, &bytes(NUMBER)));

        assert_eq!(source.login_pair().err(), Some(KeyError::NoNumber));

        let source = BedrockKeySource::new(Repeating::new(DRAWS, &[0x5a; 32]));

        assert_eq!(source.device().err(), Some(KeyError::NoNumber));
    }

    #[test]
    fn a_failing_random_source_makes_no_key() {
        let random = Arc::new(SeededRandom::new(4));
        let source = BedrockKeySource::new(Arc::clone(&random) as Arc<dyn SecureRandom>);

        random.fail_next(RandomError::Unavailable);
        assert_eq!(
            source.login_pair().err(),
            Some(KeyError::Random(RandomError::Unavailable))
        );
        random.fail_next(RandomError::Unavailable);
        assert_eq!(
            source.device().err(),
            Some(KeyError::Random(RandomError::Unavailable))
        );
        // The key was drawn, its ID wasn't.
        random.fail_after(1, RandomError::Unavailable);
        assert_eq!(
            source.device().err(),
            Some(KeyError::Random(RandomError::Unavailable))
        );
    }
}

//! [`Signer`]: the signature Xbox Live asks for on a request, made with the
//! device's key ("proof of possession").
//!
//! The form is `MinecraftAuth`'s (`SignedXblPostRequest` at `440023fcd79e`),
//! which prismarine-auth shares: ECDSA on P-256 with SHA-256 over a version,
//! the time, the method, the path, an authorization header (none here) and
//! the body. The `Signature` header holds the version, the time and the
//! signature, as base64.
//!
//! The time is the server's clock. Xbox Live refuses a request whose time is
//! off, so a host with a wrong clock fails at the first signed step.

use aws_lc_rs::agreement::ECDH_P256;
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use secrecy::ExposeSecret as _;
use serde::Serialize;
use zeroize::Zeroizing;

use super::keys::public_half;
use crate::ports::bedrock_auth::{DeviceKey, KeyError};

/// The only version of the signature there is.
const POLICY_VERSION: i32 = 1;
/// The seconds from Windows' epoch (1601) to Unix's.
const WINDOWS_EPOCH: i64 = 11_644_473_600;
/// Windows counts time in steps of 100 ns.
const STEPS_A_SECOND: i64 = 10_000_000;
/// The length of a coordinate of P-256.
const COORDINATE: usize = 32;

/// The device's public key, as a JSON web key: the device token is made for
/// it, and the signed requests name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ProofKey {
    kty: &'static str,
    alg: &'static str,
    crv: &'static str,
    #[serde(rename = "use")]
    usage: &'static str,
    x: String,
    y: String,
}

/// Signs a device's requests. Its `Debug` shows nothing.
pub(super) struct Signer {
    pair: EcdsaKeyPair,
    proof: ProofKey,
}

impl core::fmt::Debug for Signer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Signer(..)")
    }
}

impl Signer {
    /// The signer with the device's `key`.
    pub(super) fn new(key: &DeviceKey) -> Result<Self, KeyError> {
        let number = key.secret().expose_secret();
        let public = public_half(&ECDH_P256, number)?;
        // The point, uncompressed: a 4, then both coordinates.
        let point = public.as_ref();
        let (x, y) = point
            .strip_prefix(&[4])
            .and_then(|coordinates| coordinates.split_at_checked(COORDINATE))
            .filter(|(_, y)| y.len() == COORDINATE)
            .ok_or(KeyError::Refused)?;
        let proof = ProofKey {
            kty: "EC",
            alg: "ES256",
            crv: "P-256",
            usage: "sig",
            x: URL_SAFE_NO_PAD.encode(x),
            y: URL_SAFE_NO_PAD.encode(y),
        };
        let pair = EcdsaKeyPair::from_private_key_and_public_key(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            number,
            point,
        )
        .map_err(|_| KeyError::Refused)?;
        Ok(Self { pair, proof })
    }

    /// The device's public key.
    pub(super) const fn proof_key(&self) -> &ProofKey {
        &self.proof
    }

    /// The `Signature` header of a POST of `body` to `path` at `now`.
    pub(super) fn header(
        &self,
        now: DateTime<Utc>,
        path: &str,
        body: &[u8],
    ) -> Result<String, KeyError> {
        let time = windows_time(now);
        // aws-lc-rs asks for a random source by ring's signature and ignores
        // it: AWS-LC draws a signature's own number itself.
        let signature = self
            .pair
            .sign(&SystemRandom::new(), &signed(time, path, body))
            .map_err(|_| KeyError::Refused)?;
        let mut header = Vec::with_capacity(4 + 8 + signature.as_ref().len());
        header.extend_from_slice(&POLICY_VERSION.to_be_bytes());
        header.extend_from_slice(&time.to_be_bytes());
        header.extend_from_slice(signature.as_ref());
        Ok(STANDARD.encode(header))
    }
}

/// `now` in Windows' count, in whole seconds as the libraries send it. A
/// clock far outside any real year stops at the count's end.
const fn windows_time(now: DateTime<Utc>) -> i64 {
    now.timestamp()
        .saturating_add(WINDOWS_EPOCH)
        .saturating_mul(STEPS_A_SECOND)
}

/// What the signature covers. The body holds tokens, so it's wiped, and its
/// buffer never grows, which would leave a copy behind.
fn signed(time: i64, path: &str, body: &[u8]) -> Zeroizing<Vec<u8>> {
    let version = POLICY_VERSION.to_be_bytes();
    let time = time.to_be_bytes();
    // No `Authorization` header is ever sent beside a signature.
    let parts: [&[u8]; 6] = [&version, &time, b"POST", path.as_bytes(), b"", body];
    let length = parts.iter().map(|part| part.len() + 1).sum();
    let mut signed = Zeroizing::new(Vec::with_capacity(length));
    for part in parts {
        signed.extend_from_slice(part);
        signed.push(0);
    }
    signed
}

#[cfg(test)]
mod tests {
    use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};

    use super::*;

    /// RFC 6979, A.2.5: a published key pair of P-256.
    const NUMBER: &str = "C9AFA9D845BA75166B5C215767B1D6934E50C3DB36E89B127B8A622B120F6721";
    const X: &str = "60FED4BA255A9D31C961EB74C6356D68C049B8923B61FA6CE669622E60F29FB6";
    const Y: &str = "7903FE1008B8BC99A41AE9E95628BC64F2F1B20C2D7E9F5177A3C294D4462299";

    fn bytes(hex: &str) -> Vec<u8> {
        hex.as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    fn signer() -> Signer {
        Signer::new(&DeviceKey::try_from(bytes(NUMBER).as_slice()).unwrap()).unwrap()
    }

    /// 2023-11-14 22:13:20 UTC and a half second, which the count leaves out.
    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_700_000_000, 500_000_000).unwrap()
    }

    /// [`now`] in Windows' count, worked out by hand.
    const NOW: i64 = 133_444_736_000_000_000;

    #[test]
    fn the_proof_key_is_the_devices_public_half() {
        assert_eq!(
            serde_json::to_value(signer().proof_key()).unwrap(),
            serde_json::json!({
                "kty": "EC",
                "alg": "ES256",
                "crv": "P-256",
                "use": "sig",
                "x": URL_SAFE_NO_PAD.encode(bytes(X)),
                "y": URL_SAFE_NO_PAD.encode(bytes(Y)),
            })
        );
    }

    #[test]
    fn the_time_is_windows_count_in_whole_seconds() {
        assert_eq!(windows_time(now()), NOW);
    }

    #[test]
    fn the_signed_bytes_are_laid_out_as_xbox_reads_them() {
        let mut expected = vec![0, 0, 0, 1, 0];
        expected.extend_from_slice(&NOW.to_be_bytes());
        expected.push(0);
        expected.extend_from_slice(b"POST\0/device/authenticate\0\0{\"a\":1}\0");

        assert_eq!(
            signed(NOW, "/device/authenticate", br#"{"a":1}"#).as_slice(),
            expected
        );
    }

    #[test]
    fn the_signature_header_holds_the_version_the_time_and_the_signature() {
        let header = signer().header(now(), "/authorize", b"{}").unwrap();

        let read = STANDARD.decode(header).unwrap();
        assert_eq!(read.len(), 4 + 8 + 64);
        assert_eq!(read[..4], [0, 0, 0, 1]);
        assert_eq!(read[4..12], NOW.to_be_bytes());
    }

    #[test]
    fn a_device_signature_verifies_with_the_public_key_sent() {
        let header = signer().header(now(), "/authorize", b"{}").unwrap();

        let read = STANDARD.decode(header).unwrap();
        let mut point = vec![4];
        point.extend(bytes(X));
        point.extend(bytes(Y));
        let key = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point);
        let signature = read.get(12..).unwrap();
        key.verify(&signed(NOW, "/authorize", b"{}"), signature)
            .unwrap();
        assert!(
            key.verify(&signed(NOW, "/authorize", b"{ }"), signature)
                .is_err(),
            "another body doesn't verify"
        );
    }

    #[test]
    fn a_signers_debug_shows_nothing() {
        assert_eq!(format!("{:?}", signer()), "Signer(..)");
    }
}

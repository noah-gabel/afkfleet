//! The targets over a Bedrock account's sign-in (P18.54): the answers of the
//! services it goes through, and the multiplayer token at its end. Both come
//! over TLS from Microsoft, and both are read as input all the same.

use core::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use fleet_core::mc::{DeviceId, LoginKey};
use fleet_core::time::add;
use fleet_server::infra::msauth::fuzzing::{STEPS, read_answer};
use fleet_server::ports::bedrock_auth::{LoginPair, LoginPublicKey, SignedToken};
use secrecy::{ExposeSecret as _, SecretString};
use uuid::Uuid;

use crate::lossy;

/// The statuses an answer is read with: the first byte picks one.
const STATUSES: [u16; 8] = [200, 200, 200, 400, 401, 403, 429, 503];

/// Xbox Live's codes in a refusal's header: the second byte picks one.
const CODES: [Option<u32>; 4] = [None, None, Some(2_148_916_227), Some(2_148_916_262)];

/// The least time a session and a token must have left.
const LEAST_LEFT: Duration = Duration::from_secs(60);

/// The longest text a refusal has: a service's own code has 64 characters at
/// most, and everything else in it is ours.
const LONGEST_REFUSAL: usize = 160;

/// The public key every token here is asked for with.
const PUBLIC_KEY: [u8; LoginPublicKey::LEN] = [0x5b; LoginPublicKey::LEN];

/// The moment everything here is read at.
const fn now() -> DateTime<Utc> {
    DateTime::<Utc>::UNIX_EPOCH
}

/// Any body as the answer to each of the sign-in's requests: no panic; a
/// session is one only with a header that can't end a line, and with a minute
/// left; and a refusal's text, which is logged, is short and plain whatever
/// the service wrote.
///
/// The first two bytes pick the status and Xbox Live's code; the rest is the
/// body.
///
/// # Panics
/// When a property breaks.
pub fn bedrock_answer(data: &[u8]) {
    let (&[status, code], body) = data.split_first_chunk::<2>().unwrap_or((&[0, 0], data));
    let status = STATUSES.get(usize::from(status) % STATUSES.len());
    let code = CODES.get(usize::from(code) % CODES.len());
    for step in 0..STEPS {
        match read_answer(
            step,
            status.copied().unwrap_or(200),
            code.copied().flatten(),
            body,
            now(),
        ) {
            Ok(None) => {}
            Ok(Some(session)) => {
                assert!(
                    session
                        .header
                        .expose_secret()
                        .strip_prefix("MCToken ")
                        .is_some_and(|token| token.bytes().all(|byte| byte.is_ascii_graphic())),
                    "a session's header isn't its scheme and one token"
                );
                assert!(
                    session.expires_at >= add(now(), LEAST_LEFT),
                    "a session with less than a minute left was taken"
                );
            }
            Err(refusal) => assert!(
                !refusal.is_empty()
                    && refusal.len() <= LONGEST_REFUSAL
                    && refusal.bytes().all(|byte| (b' '..=b'~').contains(&byte)),
                "a refusal's text isn't short and plain"
            ),
        }
    }
}

/// Any text as a multiplayer token, and any claims in the middle of one: no
/// panic; and a login is made only from the very text, for the key that was
/// asked for, with an end between a minute and 30 days ahead.
///
/// # Panics
/// When a property breaks.
pub fn bedrock_token(data: &[u8]) {
    login_from(&lossy(data));
    login_from(&format!("e30.{}.c2ln", URL_SAFE_NO_PAD.encode(data)));
}

/// Whether `text` makes a login, once its properties were checked.
fn login_from(text: &str) -> bool {
    let key = LoginKey::try_from([0x5a; LoginKey::LEN].as_slice());
    let device = DeviceId::try_from(Uuid::from_u128(1));
    assert!(key.is_ok() && device.is_ok(), "the target's pair builds");
    let (Ok(key), Ok(device)) = (key, device) else {
        return false;
    };
    let token = SignedToken {
        token: SecretString::from(text.to_owned()),
        valid_until: add(now(), Duration::from_hours(4)),
    };
    let pair = LoginPair {
        key,
        public: LoginPublicKey::new(PUBLIC_KEY),
    };
    let Ok(made) = token.into_login(pair, device, now()) else {
        return false;
    };
    assert_eq!(
        made.login.token.secret().expose_secret(),
        text,
        "the login's token isn't the one that was read"
    );
    let claims = text
        .split('.')
        .nth(1)
        .and_then(|part| URL_SAFE_NO_PAD.decode(part).ok())
        .and_then(|json| serde_json::from_slice::<serde_json::Value>(&json).ok())
        .unwrap_or_default();
    let named = claims.get("cpk").or_else(|| claims.get(0));
    assert!(
        named.and_then(serde_json::Value::as_str) == Some(&STANDARD.encode(PUBLIC_KEY)),
        "a login was made from a token for another key"
    );
    let left = add(now(), LEAST_LEFT)..=add(now(), Duration::from_hours(4));
    assert!(
        left.contains(&made.login.expires_at),
        "a login's end isn't between a minute and the service's own end"
    );
    true
}

/// The seeds of this module's targets; none for another name.
pub(crate) fn seeds(name: &str) -> Option<Vec<Vec<u8>>> {
    let answers = [
        r#"{"Token":"t","DisplayClaims":{"xui":[{"uhs":"1"}]}}"#,
        r#"{"UserToken":{"Token":"u"},"TitleToken":{"Token":"t"}}"#,
        r#"{"code":200,"data":{"SessionTicket":"s"}}"#,
        r#"{"result":{"authorizationHeader":"MCToken a.b.c","validUntil":"1970-01-02T00:00:00Z"}}"#,
        r#"{"result":{"signedToken":"a.b.c","validUntil":"1970-01-01T04:00:00Z"}}"#,
        // A header that would end its line, and a session that's over soon.
        r#"{"result":{"authorizationHeader":"MCToken a\r\nb","validUntil":"1970-01-02T00:00:00Z"}}"#,
        r#"{"result":{"authorizationHeader":"MCToken a.b.c","validUntil":"1970-01-01T00:00:30Z"}}"#,
    ];
    let refusals = [
        r#"{"Identity":"0","XErr":2148916233,"Message":""}"#,
        r#"{"code":400,"error":"AccountNotFound","errorCode":1001}"#,
        r#"{"namespace":"a","code":"Unauthorized","message":"m"}"#,
        // Codes that are none: free text.
        r#"{"code":400,"error":"no player\nof this name","errorCode":1}"#,
        r#"{"namespace":"a","code":"AfkBot1 isn't\r\nallowed","message":"m"}"#,
    ];
    match name {
        "bedrock_answer" => Some(
            answers
                .into_iter()
                .map(|body| (0, body))
                .chain(refusals.into_iter().flat_map(|body| [(3, body), (4, body)]))
                .map(|(status, body)| [&[status, 0], body.as_bytes()].concat())
                .chain([vec![4, 2], vec![4, 3], vec![6, 0], vec![7, 0]])
                .collect(),
        ),
        "bedrock_token" => {
            let claims = |key: &[u8], exp: u32| {
                format!(
                    r#"{{"cpk":"{}","xid":"2535400000000001","xname":"AfkBot1","exp":{exp}}}"#,
                    STANDARD.encode(key)
                )
            };
            let good = claims(&PUBLIC_KEY, 7_200);
            Some(vec![
                format!("e30.{}.c2ln", URL_SAFE_NO_PAD.encode(&good)).into_bytes(),
                good.into_bytes(),
                // For another key, and one that's over soon.
                claims(&[0x5c; LoginPublicKey::LEN], 7_200).into_bytes(),
                claims(&PUBLIC_KEY, 30).into_bytes(),
                b"a.b.c.d".to_vec(),
                br#"{"cpk":1}"#.to_vec(),
            ])
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_of_each_target_is_a_good_one() {
        let good = seeds("bedrock_token").unwrap();

        assert!(login_from(&lossy(&good[0])));
        assert!(login_from(&format!(
            "e30.{}.c2ln",
            URL_SAFE_NO_PAD.encode(&good[1])
        )));
        let sessions = seeds("bedrock_answer")
            .unwrap()
            .iter()
            .filter(|seed| {
                seed[0] == 0
                    && read_answer(4, 200, None, &seed[2..], now()).is_ok_and(|read| read.is_some())
            })
            .count();
        assert_eq!(sessions, 1);
    }

    #[test]
    fn another_name_has_no_seeds_here() {
        assert!(seeds("vault_envelope").is_none());
    }
}

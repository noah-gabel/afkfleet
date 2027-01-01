//! [`SignedToken`]: a multiplayer token as Minecraft's service gave it, and
//! [`SignedToken::into_login`], the one way it becomes what a bot logs in
//! with.
//!
//! The check is here and not in an adapter, so that no adapter and no test's
//! fake can hand on a token that nobody looked at. What it looks for is what
//! would otherwise show only at a Bedrock server, as a kick without a
//! reason, or as another account's bot:
//! - the token is for this connection's key, so the key signs for it
//! - it has not ended, and ends at a believable time
//! - it names an Xbox ID, which the caller compares with the account's
//! - its claims can be read whole, also the ones nothing here needs. Each one
//!   the login needs is there once, so whoever reads the token next reads the
//!   same there. Another claim may be there twice: nothing here goes by it
//!
//! **The token's signature isn't checked.** It came over TLS from the service
//! that signed it, and the Bedrock server it goes to checks it. Nothing here
//! may be used to decide whether to believe a token that came from elsewhere.

use core::fmt;
use core::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use fleet_core::mc::{BedrockLogin, DeviceId, MultiplayerToken};
use fleet_core::time::add;
use fleet_core::value::{Gamertag, Xuid};
use secrecy::{ExposeSecret as _, SecretString};
use serde::Deserialize;
use serde_json::Value;
use zeroize::{Zeroize as _, Zeroizing};

use super::LoginPair;

/// The least time a token must have left: a connection takes a few seconds,
/// and a server's clock may be ahead.
const LEAST_LEFT: Duration = Duration::from_secs(60);
/// The most it may have. The service's tokens last for hours; one that says
/// otherwise wasn't understood.
const MOST_LEFT: Duration = Duration::from_hours(30 * 24);

/// Why a [`SignedToken`] isn't a login for the connection it was asked for.
/// It names the claim, never its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LoginTokenError {
    /// Empty, too long, or with a character no token has.
    #[error("the multiplayer token isn't a token")]
    NotAToken,
    /// Not three parts, each with something in it.
    #[error("the multiplayer token doesn't have three parts")]
    Parts,
    /// The middle part isn't the JSON object the claims are, or it can't be
    /// read whole.
    #[error("the multiplayer token's claims can't be read")]
    Claims,
    /// A claim the login needs is missing.
    #[error("the multiplayer token has no `{0}`")]
    Missing(&'static str),
    /// A claim isn't what it should be.
    #[error("the multiplayer token's `{0}` is malformed")]
    Malformed(&'static str),
    /// The token is signed for another key than this connection's.
    #[error("the multiplayer token is for another key")]
    OtherKey,
    /// It ends in less than a minute, or in more than 30 days.
    #[error("the multiplayer token's end isn't believable")]
    End,
}

/// A multiplayer token as the service gave it: nothing in it is checked yet.
pub struct SignedToken {
    /// The token's text.
    pub token: SecretString,
    /// When the service says it ends.
    pub valid_until: DateTime<Utc>,
}

/// Only the end: whose token it is never reaches a log.
impl fmt::Debug for SignedToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignedToken")
            .field("valid_until", &self.valid_until)
            .finish_non_exhaustive()
    }
}

/// A login made from a token, and the account the token names.
pub struct MadeLogin {
    /// What the bot logs in with.
    pub login: BedrockLogin,
    /// The Xbox ID in the token. The caller hands the login on only if it's
    /// the account's own.
    pub xuid: Xuid,
}

/// Opaque: whose login it is never reaches a log.
impl fmt::Debug for MadeLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MadeLogin").finish_non_exhaustive()
    }
}

/// The claims a login needs, all optional, so that a missing one is named.
/// It has no `Debug`: it says whose token it is.
#[derive(Deserialize)]
struct Claims {
    /// The key the token is for, as the request named it.
    cpk: Option<String>,
    /// The account's Xbox ID.
    xid: Option<String>,
    /// The account's name. It's any JSON at all, because a value that is no
    /// name never refuses a login ([`BedrockLogin::gamertag`]). Bytes that
    /// are no JSON do, here as anywhere in the claims.
    #[serde(default)]
    xname: Value,
    /// When it ends, in seconds since 1970.
    exp: Option<i64>,
}

impl SignedToken {
    /// The login this token makes with `pair`, the one it was asked for, from
    /// `device`, at `now`. It ends when the token does: at the earlier of the
    /// two times the service gave.
    ///
    /// # Errors
    /// A [`LoginTokenError`]: the token is dropped, and nothing of it is
    /// kept.
    pub fn into_login(
        self,
        pair: LoginPair,
        device: DeviceId,
        now: DateTime<Utc>,
    ) -> Result<MadeLogin, LoginTokenError> {
        let token: MultiplayerToken = self
            .token
            .expose_secret()
            .parse()
            .map_err(|_| LoginTokenError::NotAToken)?;
        let claims = Claims::of(token.secret().expose_secret())?;

        let key = claims.cpk.ok_or(LoginTokenError::Missing("cpk"))?;
        if key != STANDARD.encode(pair.public.as_der()) {
            return Err(LoginTokenError::OtherKey);
        }
        let xuid = claims
            .xid
            .ok_or(LoginTokenError::Missing("xid"))?
            .parse::<Xuid>()
            .map_err(|_| LoginTokenError::Malformed("xid"))?;
        let exp = claims.exp.ok_or(LoginTokenError::Missing("exp"))?;
        let exp = DateTime::from_timestamp(exp, 0).ok_or(LoginTokenError::Malformed("exp"))?;
        let expires_at = exp.min(self.valid_until);
        // The token's own end is bounded whatever the service says beside it:
        // a Bedrock server goes by that one, so it's how long a login that got
        // into wrong hands works.
        if expires_at < add(now, LEAST_LEFT) || exp > add(now, MOST_LEFT) {
            return Err(LoginTokenError::End);
        }

        Ok(MadeLogin {
            login: BedrockLogin {
                token,
                key: pair.key,
                device_id: device,
                gamertag: claims
                    .xname
                    .as_str()
                    .and_then(|name| Gamertag::try_from(name).ok()),
                expires_at,
            },
            xuid,
        })
    }
}

impl Claims {
    /// The claims in `token`: its middle part, base64url without padding.
    fn of(token: &str) -> Result<Self, LoginTokenError> {
        let mut parts = token.split('.');
        let (Some(header), Some(claims), Some(signature), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(LoginTokenError::Parts);
        };
        if [header, claims, signature].contains(&"") {
            return Err(LoginTokenError::Parts);
        }
        // It says whose token it is, so the buffer is wiped, as is what's
        // read whole from it, and it never grows, which would leave a copy
        // behind.
        let mut json = Zeroizing::new(vec![0; claims.len()]);
        let length = URL_SAFE_NO_PAD
            .decode_slice(claims, json.as_mut_slice())
            .map_err(|_| LoginTokenError::Claims)?;
        let json = json.get(..length).ok_or(LoginTokenError::Claims)?;
        // Read whole first. serde skips a claim it has no field for without
        // reading it, so a byte that is no text, half a character or a number
        // nobody can hold would pass unseen there; and it takes a list for an
        // object. The second reading refuses a claim the login needs that's
        // there twice; the first takes the last of any other.
        let mut whole: Value = serde_json::from_slice(json).map_err(|_| LoginTokenError::Claims)?;
        let is_object = whole.is_object();
        wipe(&mut whole);
        if !is_object {
            return Err(LoginTokenError::Claims);
        }
        serde_json::from_slice(json).map_err(|_| LoginTokenError::Claims)
    }
}

/// Overwrites every text in `json`, the names of its fields too. What
/// `serde_json` holds while it reads can't be reached: a text with an escape
/// in it goes through a buffer of its own, and what it had read of claims it
/// then refuses is let go as it is.
fn wipe(json: &mut Value) {
    match json {
        Value::String(text) => text.zeroize(),
        Value::Array(items) => {
            items.iter_mut().for_each(wipe);
            items.clear();
        }
        Value::Object(fields) => {
            for (mut name, mut value) in core::mem::take(fields) {
                name.zeroize();
                wipe(&mut value);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use fleet_core::mc::LoginKey;
    use proptest::collection::vec;
    use proptest::prelude::*;
    use rstest::rstest;
    use serde_json::json;
    use uuid::Uuid;

    use super::super::LoginPublicKey;
    use super::*;

    const XID: &str = "2535400000000001";
    const PUBLIC: [u8; LoginPublicKey::LEN] = [0x5b; LoginPublicKey::LEN];
    /// The end [`claims`] name: four hours from [`now`].
    const FOUR_HOURS: u64 = 4 * 3_600;

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_700_000_000, 0).unwrap()
    }

    fn after(secs: u64) -> DateTime<Utc> {
        add(now(), Duration::from_secs(secs))
    }

    fn pair() -> LoginPair {
        LoginPair {
            key: LoginKey::try_from([0x5a; LoginKey::LEN].as_slice()).unwrap(),
            public: LoginPublicKey::new(PUBLIC),
        }
    }

    fn device() -> DeviceId {
        DeviceId::try_from(Uuid::from_u128(7)).unwrap()
    }

    /// The claims of a real token, as the libraries read them, invented.
    fn claims() -> Value {
        json!({
            "ipt": "PlayFab",
            "tid": "20CA2",
            "mid": "AF1EE7B3D50C4A21",
            "pfcd": "20CA2",
            "cpk": STANDARD.encode(PUBLIC),
            "xid": XID,
            "xname": "Afk Bot1",
            "aud": "api://auth-minecraft-services/multiplayer",
            "iss": "https://authorization.franchise.minecraft-services.net/",
            "iat": 1_700_000_000,
            "exp": 1_700_000_000 + FOUR_HOURS,
        })
    }

    fn with(name: &str, value: Value) -> Value {
        let mut claims = claims();
        claims[name] = value;
        claims
    }

    fn text(claims: &Value) -> String {
        format!(
            "{}.{}.{}",
            URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256"}"#),
            URL_SAFE_NO_PAD.encode(claims.to_string()),
            URL_SAFE_NO_PAD.encode("not a signature")
        )
    }

    fn read_until(text: &str, valid_until: DateTime<Utc>) -> Result<MadeLogin, LoginTokenError> {
        SignedToken {
            token: SecretString::from(text.to_owned()),
            valid_until,
        }
        .into_login(pair(), device(), now())
    }

    fn read(text: &str) -> Result<MadeLogin, LoginTokenError> {
        read_until(text, after(FOUR_HOURS))
    }

    #[test]
    fn a_token_for_our_key_becomes_a_login() {
        let text = text(&claims());

        let made = read(&text).unwrap();

        assert_eq!(made.xuid.to_string(), XID);
        assert_eq!(made.login.token.secret().expose_secret(), text);
        assert_eq!(
            made.login.key.secret().expose_secret(),
            &[0x5a; LoginKey::LEN]
        );
        assert_eq!(made.login.device_id, device());
        assert_eq!(made.login.gamertag.unwrap().as_str(), "Afk Bot1");
        assert_eq!(made.login.expires_at, after(FOUR_HOURS));
    }

    #[rstest]
    #[case::another_key(json!(STANDARD.encode([0x5c; LoginPublicKey::LEN])))]
    #[case::a_part_of_ours(json!(STANDARD.encode(&PUBLIC[..60])))]
    #[case::nothing(json!(""))]
    #[case::no_base64(json!("not a key"))]
    fn a_token_whose_key_isnt_ours_is_refused(#[case] key: Value) {
        assert_eq!(
            read(&text(&with("cpk", key))).err(),
            Some(LoginTokenError::OtherKey)
        );
    }

    #[rstest]
    #[case::the_claims(600, 7_200, 600)]
    #[case::the_services(7_200, 600, 600)]
    #[case::the_least(60, 7_200, 60)]
    #[case::the_most(30 * 86_400, 31 * 86_400, 30 * 86_400)]
    fn the_logins_end_is_the_earlier_of_the_two(
        #[case] exp: u64,
        #[case] valid_until: u64,
        #[case] end: u64,
    ) {
        let text = text(&with("exp", json!(1_700_000_000 + exp)));

        let made = read_until(&text, after(valid_until)).unwrap();

        assert_eq!(made.login.expires_at, after(end));
    }

    #[rstest]
    #[case::ended(json!(1_699_999_999), FOUR_HOURS)]
    #[case::too_soon(json!(1_700_000_059), FOUR_HOURS)]
    #[case::too_soon_by_the_service(json!(1_700_014_400), 59)]
    #[case::before_1970(json!(-1), FOUR_HOURS)]
    #[case::too_far(json!(1_700_000_000 + 31 * 86_400), 31 * 86_400)]
    #[case::too_far_whatever_the_service_says(json!(1_700_000_000 + 30 * 86_400 + 1), FOUR_HOURS)]
    fn an_end_that_isnt_believable_is_refused(#[case] exp: Value, #[case] valid_until: u64) {
        assert_eq!(
            read_until(&text(&with("exp", exp)), after(valid_until)).err(),
            Some(LoginTokenError::End)
        );
    }

    #[test]
    fn an_end_no_calendar_has_is_malformed() {
        assert_eq!(
            read(&text(&with("exp", json!(i64::MAX)))).err(),
            Some(LoginTokenError::Malformed("exp"))
        );
    }

    #[rstest]
    #[case::one("abc")]
    #[case::two("abc.def")]
    #[case::four("abc.def.ghi.jkl")]
    #[case::an_empty_header(".def.ghi")]
    #[case::empty_claims("abc..ghi")]
    #[case::no_signature("abc.def.")]
    fn a_token_that_isnt_three_parts_is_refused(#[case] text: &str) {
        assert_eq!(read(text).err(), Some(LoginTokenError::Parts));
    }

    #[rstest]
    #[case::nothing("")]
    #[case::a_space("abc.d ef.ghi")]
    #[case::non_ascii("abc.dé.ghi")]
    #[case::too_long(&format!("abc.{}.ghi", "x".repeat(MultiplayerToken::MAX_LEN)))]
    fn a_text_that_is_no_token_is_refused(#[case] text: &str) {
        assert_eq!(read(text).err(), Some(LoginTokenError::NotAToken));
    }

    #[rstest]
    #[case::no_base64("abc.!!!!.ghi")]
    #[case::the_padded_alphabet("abc.e30=.ghi")]
    #[case::no_json("abc.YWJj.ghi")]
    #[case::no_object("abc.WzFd.ghi")]
    fn a_middle_part_that_isnt_claims_is_refused(#[case] text: &str) {
        assert_eq!(read(text).err(), Some(LoginTokenError::Claims));
    }

    #[rstest]
    #[case::the_key("cpk")]
    #[case::the_id("xid")]
    #[case::the_end("exp")]
    fn a_missing_claim_is_named(#[case] name: &'static str) {
        assert_eq!(
            read(&text(&with(name, Value::Null))).err(),
            Some(LoginTokenError::Missing(name))
        );
        let mut without = claims();
        without.as_object_mut().unwrap().remove(name).unwrap();
        assert_eq!(
            read(&text(&without)).err(),
            Some(LoginTokenError::Missing(name))
        );
    }

    #[rstest]
    #[case::nothing("")]
    #[case::zero("0")]
    #[case::a_name("AfkBot1")]
    #[case::a_zero_in_front("02535400000000001")]
    fn an_xbox_id_that_isnt_one_is_refused(#[case] xid: &str) {
        assert_eq!(
            read(&text(&with("xid", json!(xid)))).err(),
            Some(LoginTokenError::Malformed("xid"))
        );
    }

    #[rstest]
    #[case::missing(Value::Null)]
    #[case::empty(json!(""))]
    #[case::too_long(json!("a".repeat(Gamertag::MAX_LEN + 1)))]
    #[case::a_line_break(json!("Afk\nBot1"))]
    #[case::no_text(json!({ "a": [1, 2] }))]
    fn a_name_nobody_can_read_leaves_the_login_without_one(#[case] name: Value) {
        let made = read(&text(&with("xname", name))).unwrap();

        assert!(made.login.gamertag.is_none());
        assert_eq!(made.xuid.to_string(), XID);
    }

    /// What `claims`, as the bytes of the middle part, make at the moment
    /// they're good for: the fuzz target's.
    fn read_in_1970(claims: &[u8]) -> Result<MadeLogin, LoginTokenError> {
        let now = DateTime::UNIX_EPOCH;
        SignedToken {
            token: SecretString::from(format!("e30.{}.c2ln", URL_SAFE_NO_PAD.encode(claims))),
            valid_until: add(now, Duration::from_secs(FOUR_HOURS)),
        }
        .into_login(pair(), device(), now)
    }

    /// Good claims with `behind` as the bytes behind the last of them.
    fn claims_and(behind: &[u8]) -> Vec<u8> {
        let good = format!(
            r#"{{"cpk":"{}","xid":"{XID}","exp":7200"#,
            STANDARD.encode(PUBLIC)
        );
        [good.as_bytes(), behind].concat()
    }

    /// The input CI's fuzz job failed on (2026-12-31): the right key, and in
    /// a claim nobody knows a byte that is no text.
    #[test]
    fn claims_with_a_byte_that_is_no_text_are_refused() {
        let claims = [
            br#"{"cpk":""#,
            STANDARD.encode(PUBLIC).as_bytes(),
            br#"","xid":"2535400000000001","xna-me":"A{"#,
            b"\xf4{{{{{{{{{{*{{{{{{{{{{{{{{fkBot1",
            br#"","exp":7200}"#,
        ]
        .concat();
        assert_eq!((claims.len(), claims.get(207)), (252, Some(&0xf4)));

        assert_eq!(read_in_1970(&claims).err(), Some(LoginTokenError::Claims));
    }

    #[test]
    fn a_claim_nobody_knows_is_no_reason_to_refuse() {
        for behind in [
            &b"}"[..],
            r#","mid":"AF1EE7B3D50C4A21","more":{"a":[1.5,null,"\ud83d\ude00 Ä"]}}"#.as_bytes(),
        ] {
            assert!(read_in_1970(&claims_and(behind)).is_ok());
        }
    }

    /// serde skips a claim it has no field for without reading it, and takes
    /// a list for an object. Whoever reads the token next may not.
    #[rstest]
    #[case::a_byte_that_is_no_text(b",\"more\":\"\xf4\"}")]
    #[case::in_a_name(b",\"mo\xf4re\":1}")]
    #[case::deeper_in(b",\"more\":{\"a\":[\"\xc3\"]}}")]
    #[case::half_a_character(br#","more":"\ud800"}"#)]
    #[case::a_claim_that_is_there_twice(br#","cpk":"AAAA"}"#)]
    #[case::a_number_nobody_can_hold(b",\"more\":1e999}")]
    fn claims_nobody_can_read_whole_are_refused(#[case] behind: &[u8]) {
        assert_eq!(
            read_in_1970(&claims_and(behind)).err(),
            Some(LoginTokenError::Claims)
        );
    }

    #[test]
    fn claims_nested_without_an_end_are_refused() {
        let nested = |depth: usize| {
            let more = format!(r#","more":{}{}}}"#, "[".repeat(depth), "]".repeat(depth));
            read_in_1970(&claims_and(more.as_bytes()))
        };

        assert!(nested(100).is_ok());
        assert_eq!(nested(1_000).err(), Some(LoginTokenError::Claims));
    }

    /// What was read whole names the account too, so it's wiped like the
    /// buffer it came from.
    #[test]
    fn no_text_of_what_was_read_is_left() {
        let mut whole = json!({
            "xname": "AfkBot1",
            "aud": ["one", { "two": ["three", null] }],
            "exp": 7200,
        });
        let mut list = json!(["AfkBot1", 1, true]);
        let mut text = json!("AfkBot1");

        for json in [&mut whole, &mut list, &mut text] {
            wipe(json);
        }

        assert_eq!([whole, list, text], [json!({}), json!([]), json!("")]);
    }

    #[test]
    fn a_list_isnt_claims() {
        let list = json!([STANDARD.encode(PUBLIC), XID, "Afk Bot1", 7_200]);

        assert_eq!(
            read_in_1970(list.to_string().as_bytes()).err(),
            Some(LoginTokenError::Claims)
        );
    }

    #[test]
    fn no_debug_and_no_error_holds_a_value_of_the_token() {
        let token = SignedToken {
            token: SecretString::from("afkfleet-port-token-marker"),
            valid_until: now(),
        };
        let made = read(&text(&claims())).unwrap();

        assert_eq!(
            format!("{token:?}"),
            format!("SignedToken {{ valid_until: {:?}, .. }}", now())
        );
        assert_eq!(format!("{made:?}"), "MadeLogin { .. }");
        for (error, text) in [
            (
                LoginTokenError::NotAToken,
                "the multiplayer token isn't a token",
            ),
            (
                LoginTokenError::Parts,
                "the multiplayer token doesn't have three parts",
            ),
            (
                LoginTokenError::Claims,
                "the multiplayer token's claims can't be read",
            ),
            (
                LoginTokenError::Missing("cpk"),
                "the multiplayer token has no `cpk`",
            ),
            (
                LoginTokenError::Malformed("xid"),
                "the multiplayer token's `xid` is malformed",
            ),
            (
                LoginTokenError::OtherKey,
                "the multiplayer token is for another key",
            ),
            (
                LoginTokenError::End,
                "the multiplayer token's end isn't believable",
            ),
        ] {
            assert_eq!(error.to_string(), text);
        }
    }

    proptest! {
        #[test]
        fn any_text_is_read_or_refused_without_a_panic(text in any::<String>()) {
            prop_assert!(read(&text).is_err());
        }

        /// Whatever stands in a claim nobody knows: a login is made only from
        /// claims that can be read whole.
        #[test]
        fn a_login_comes_only_from_claims_that_can_be_read_whole(
            name in vec(any::<u8>(), 0..4),
            text in vec(any::<u8>(), 0..8),
        ) {
            let behind = [&b",\""[..], &name, b"\":\"", &text, b"\"}"].concat();
            let claims = claims_and(&behind);

            if read_in_1970(&claims).is_ok() {
                prop_assert!(serde_json::from_slice::<Value>(&claims).is_ok());
            }
        }

        #[test]
        fn any_claims_are_read_or_refused_without_a_panic(
            claims in prop_oneof![any::<String>(), "\\{\"(cpk|xid|exp|xname)\":[0-9a-z\"\\[\\]{}.eE+-]{0,40}\\}"],
            exp in prop_oneof![any::<i64>(), 1_699_999_000_i64..1_700_020_000],
        ) {
            let text = format!("abc.{}.ghi", URL_SAFE_NO_PAD.encode(claims));
            prop_assert!(read(&text).is_err());

            // Any end at all: a login is made only inside the bounds.
            let made = read(&self::text(&with("exp", json!(exp))));
            if let Ok(made) = made {
                prop_assert!((after(60)..=after(FOUR_HOURS)).contains(&made.login.expires_at));
            }
        }
    }
}

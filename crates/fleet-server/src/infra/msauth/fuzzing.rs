//! What the fuzz target over a Bedrock sign-in's answers runs (P18.54,
//! ADR-0030): the adapter's private readers.
//!
//! Only fleet-fuzz turns on the `fuzzing` feature this module is behind: no
//! production build has it.

use chrono::{DateTime, Utc};
use zeroize::Zeroizing;

use super::answers::Answer;
use super::bedrock::answers;
use crate::ports::bedrock_auth::BedrockSession;

/// How many requests the chain has: [`read_answer`]'s steps.
pub const STEPS: u8 = 6;

/// Reads an answer to the chain's request `step`, counted from 0, as the
/// adapter does behind its capped reader: the session a started one gives,
/// nothing for another good answer, or the refusal's text, as a log and the
/// user's check would show it.
///
/// # Errors
/// The refusal's text.
pub fn read_answer(
    step: u8,
    status: u16,
    xerr: Option<u32>,
    body: &[u8],
    now: DateTime<Utc>,
) -> Result<Option<BedrockSession>, String> {
    let answer = Answer {
        status,
        xerr,
        body: Zeroizing::new(body.to_vec()),
    };
    match step {
        0 => answers::device_token(&answer)
            .map(|_| None)
            .map_err(|failure| failure.to_string()),
        1 => answers::sisu(&answer)
            .map(|_| None)
            .map_err(|error| error.to_string()),
        2 => answers::xsts(&answer)
            .map(|_| None)
            .map_err(|error| error.to_string()),
        3 => answers::playfab(&answer)
            .map(|_| None)
            .map_err(|error| error.to_string()),
        4 => answers::session(&answer, now)
            .map(Some)
            .map_err(|failure| failure.to_string()),
        _ => answers::multiplayer(&answer)
            .map(|_| None)
            .map_err(|error| error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use core::time::Duration;

    use fleet_core::time::add;
    use rstest::rstest;

    use super::*;

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_700_000_000, 0).unwrap()
    }

    #[rstest]
    #[case::the_device(0, "xbox device: `Token` is missing")]
    #[case::the_sign_in(1, "xbox sisu: `UserToken` is missing")]
    #[case::xsts(2, "xsts playfab: `Token` is missing")]
    #[case::playfab(3, "playfab login: `SessionTicket` is missing")]
    #[case::the_session(4, "bedrock session: `result` is missing")]
    #[case::the_token(5, "multiplayer token: `result` is missing")]
    fn every_step_is_read_by_its_own_reader(#[case] step: u8, #[case] refusal: &str) {
        assert_eq!(
            read_answer(step, 200, None, b"{}", now()).err().as_deref(),
            Some(refusal)
        );
    }

    #[test]
    fn a_started_session_is_handed_on() {
        let body = br#"{"result":{"authorizationHeader":"MCToken x","validUntil":"2023-11-15T22:13:20Z"}}"#;

        let session = read_answer(4, 200, None, body, now()).unwrap().unwrap();

        assert_eq!(session.expires_at, add(now(), Duration::from_hours(24)));
    }

    #[test]
    fn a_code_beside_a_refusal_is_read() {
        assert_eq!(
            read_answer(1, 401, Some(2_148_916_227), b"", now()).err(),
            Some("Xbox Live refused the account: banned from Xbox Live".to_owned())
        );
    }
}

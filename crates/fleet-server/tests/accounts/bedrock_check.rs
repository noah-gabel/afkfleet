//! The user's hands-on check of a Bedrock account's sign-in (Plan.md P18.54):
//! the real adapter against Microsoft, Xbox Live, `PlayFab` and Minecraft's
//! services, with the user's own account.
//!
//! **It needs the user's real account, so only the user runs it**, with
//! `just test-ms-account-bedrock`; the AI never does.
//!
//! What it finds out is what no library's source says: whether an account
//! with a player gets through a login that never makes one, and what an
//! account without one is answered; how long the session and a token last;
//! and which form the name in the token has.
//!
//! - **It keeps everything in memory:** no database, no file, no folder.
//! - **It prints fixed texts,** with yes or no, a range, a rounded time or a
//!   label of our own. A failure is behind the name of its request. An error
//!   code of a service is printed only if it's a known one, any other as
//!   "another code" with the answer's status; a code that is a number, Xbox
//!   Live's and `PlayFab`'s, as that number. Never a token, a key, the name
//!   or the Xbox ID.
//! - Every log line, at every level and from every target, is captured in
//!   memory and searched for every value the run saw.
//! - **Its last lines are the result** ([`conclude`]), which goes by the
//!   gravest of the run's failures ([`Says`]). An account that `PlayFab`
//!   doesn't let in is never a pass: if it has played, the user stops the
//!   work there. So only an answer about the account says that. A refusal
//!   that doesn't tell whether it's the account says so, and a fault that may
//!   pass only says to run the check again.
//!
//! It signs in as the game's Android app, as the server does. The Switch's is
//! only for a second run, to compare, where the first one failed, so getting
//! through as that one is no pass.
//!
//! [`whole`] is all of it, over the port. So the tests below run the code
//! the user runs, against [`Scripted`], and look for its values in what was
//! printed.
//!
//! The one wait is for the user's answer, at Microsoft's interval, 8 minutes
//! at most, as [`manual`](super::manual)'s. The whole run ends within
//! [`BOUND`], and says its result then too.

use core::fmt;
use core::sync::atomic::{AtomicUsize, Ordering};
use core::time::Duration;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use fleet_core::system::Clock;
use fleet_core::time::{add, elapsed};
use fleet_core::value::{Gamertag, Xuid};
use fleet_server::infra::msauth::{BedrockClient, BedrockKeySource, ReqwestBedrockAuth};
use fleet_server::infra::system::{OsRandom, SystemClock};
use fleet_server::ports::bedrock_auth::{
    BedrockAuthProvider, BedrockDevice, BedrockKeys, BedrockSession, BedrockSessionError,
    BedrockSessionFailure, LoginPublicKey, MultiplayerError, SessionHeader, SignedToken,
};
use fleet_server::ports::msauth::{
    DeviceCode, DeviceFlow, Endpoint, Failure, MicrosoftTokens, MsAccessToken, PollInterval,
    PollOutcome, RefreshError, RefreshToken, Rule, ServiceCode, UserCode, VerificationUri,
    XboxRefusal,
};
use fleet_testkit::log_capture;
use fleet_testkit::system::{ManualClock, SeededRandom};
use rstest::rstest;
use secrecy::{ExposeSecret as _, SecretString};
use serde_json::{Value, json};
use tokio::time::Instant;

use crate::manual::{WAIT, Waited, describe, wait_for_answer};

/// The environment variable the recipe says which of the game's apps in.
const CLIENT: &str = "AFKFLEET_BEDROCK_CLIENT";

/// Microsoft's OAuth codes that are printed: the ones this sign-in could
/// meet. Any other is "another code": it's a text Microsoft chose. `PlayFab`'s
/// and Minecraft's never get here as anything but a known one
/// ([`ServiceCode`]).
const KNOWN_OAUTH: [&str; 6] = [
    "invalid_client",
    "invalid_request",
    "invalid_scope",
    "server_error",
    "temporarily_unavailable",
    "unauthorized_client",
];

/// The most a run takes: less than the 10 minutes after which nextest ends a
/// test, so that the slowest one still says its result.
const BOUND: Duration = Duration::from_secs(570);

/// `PlayFab`'s codes for a fault that may pass: the six its documentation
/// calls safe to retry, and those of Xbox Live's faults and of rate limits.
const MAY_PASS: [&str; 10] = [
    "APIClientRequestRateLimitExceeded",
    "APIConcurrentRequestLimitExceeded",
    "ConcurrentEditError",
    "DataUpdateRateExceeded",
    "DownstreamServiceUnavailable",
    "ExpiredXboxLiveToken",
    "FailedLoginAttemptRateLimitExceeded",
    "ServiceUnavailable",
    "XboxInaccessible",
    "XboxServiceTooManyRequests",
];

/// `PlayFab`'s codes for a fault of the request or of the title, or of what
/// `PlayFab` and Xbox Live have set up between them: they don't judge the
/// account. Whatever is in neither list doesn't say.
const NOT_THE_ACCOUNT: [&str; 19] = [
    "APIRequestsDisabledForTitle",
    "EncryptionKeyMissing",
    "EvaluationModePlayerCountExceeded",
    "InvalidAPIEndpoint",
    "InvalidContentType",
    "InvalidEntityType",
    "InvalidIdentityProviderId",
    "InvalidParams",
    "InvalidRequest",
    "InvalidTitleId",
    "InvalidXboxLiveToken",
    "NotAuthenticated",
    "NotAuthorizedByTitle",
    "OverLimit",
    "RequestViewConstraintParamsNotAllowed",
    "SignedRequestNotAllowed",
    "TitleDeleted",
    "XboxRejectedXSTSExchangeRequest",
    "XboxXASSExchangeFailure",
];

/// What a failure says, from the least grave on. The gravest of a run's is
/// its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Says {
    /// Nothing about the account: it may pass, or it's the check's own.
    RunAgain,
    /// A service refused a step.
    Refused,
    /// Xbox Live refused the device, the first request that's signed with
    /// this PC's time: a wrong clock comes first.
    DeviceRefused,
    /// `PlayFab` refused the login, and its answer doesn't say whether it's
    /// the account.
    Unclear,
    /// `PlayFab` refused the account, for another reason than a missing
    /// player.
    NotLetIn,
    /// `PlayFab` knows no player of the account.
    NoPlayer,
    /// `PlayFab` made the account a new player, which it's asked never to.
    PlayerMade,
}

/// A value the run saw, as it's looked for in the logs.
enum Seen {
    /// Found anywhere in a line.
    Secret(String),
    /// Found only as a whole word: a name can be an everyday one.
    Name(String),
}

impl Seen {
    fn text(&self) -> &str {
        match self {
            Self::Secret(text) | Self::Name(text) => text,
        }
    }

    /// Where it's in the logs, as a text that holds no value.
    fn leak(&self) -> Option<String> {
        match self {
            Self::Secret(text) => log_capture::check_absent(text)
                .err()
                .map(|leak| leak.to_string()),
            Self::Name(name) => log_capture::find(|line| holds_word(line, name))
                .err()
                .map(|leak| format!("the name: {leak}")),
        }
    }
}

/// Whether `word` is in `line` with no letter and no digit on either side.
fn holds_word(line: &str, word: &str) -> bool {
    line.char_indices().any(|(at, _)| {
        line[at..].strip_prefix(word).is_some_and(|behind| {
            let around = [line[..at].chars().next_back(), behind.chars().next()];
            !around.into_iter().flatten().any(char::is_alphanumeric)
        })
    })
}

/// What the check says, line by line, and what it must never say. It has no
/// `Debug`, which would print what it saw.
#[derive(Default)]
struct Report {
    lines: Vec<String>,
    /// What the gravest failure says; without one, the run is a pass.
    gravest: Option<Says>,
    /// What `PlayFab` said at the first login of whether the player is new.
    new_player: Option<bool>,
    /// Every value the run saw.
    seen: Vec<Seen>,
}

impl Report {
    fn say(&mut self, line: impl Into<String>) {
        let line = line.into();
        println!("{line}");
        self.lines.push(line);
    }

    fn fail(&mut self, step: &str, says: Says, why: impl fmt::Display) {
        self.gravest = self.gravest.max(Some(says));
        self.say(format!("{step}: FAIL ({why})"));
    }

    /// Says that `PlayFab` knows a player of the account, by whether it
    /// `is_new`.
    fn player(&mut self, is_new: Option<bool>) {
        let step = "player at PlayFab";
        self.new_player = is_new;
        match is_new {
            Some(false) => self.say(format!("{step}: yes, and not a new one")),
            Some(true) => self.fail(
                step,
                Says::PlayerMade,
                "PlayFab made a new one, although it was asked for none",
            ),
            None => self.say(format!(
                "{step}: yes; its answer doesn't say whether it's a new one"
            )),
        }
    }

    /// Notes a value to look for in the logs. An empty one is in every line.
    fn saw(&mut self, value: &str) {
        self.note(Seen::Secret(value.to_owned()));
    }

    fn saw_name(&mut self, name: &str) {
        self.note(Seen::Name(name.to_owned()));
    }

    fn note(&mut self, seen: Seen) {
        if !seen.text().is_empty() {
            self.seen.push(seen);
        }
    }

    fn saw_tokens(&mut self, tokens: &MicrosoftTokens) {
        self.saw(tokens.access.expose_secret());
        self.saw(tokens.refresh.expose_secret());
    }

    /// Looks for every value the run saw in every captured log line. A find
    /// is told by its target and how often, which tells an everyday name in a
    /// library's line from a leak.
    fn search_logs(&mut self) {
        let step = "nothing seen is in a log line";
        let leaks: BTreeSet<String> = self.seen.iter().filter_map(Seen::leak).collect();
        if leaks.is_empty() {
            self.say(format!("{step}: pass"));
        } else {
            let leaks = Vec::from_iter(leaks).join("; ");
            self.fail(step, Says::RunAgain, leaks);
        }
    }
}

/// Which of the game's apps signs in: Android's, unless `choice` names the
/// Switch's.
fn client(choice: Option<&str>) -> Result<BedrockClient, String> {
    match choice {
        None | Some("android") => Ok(BedrockClient::Android),
        Some("nintendo") => Ok(BedrockClient::Nintendo),
        Some(_) => Err(format!("{CLIENT} is android or nintendo, nothing else")),
    }
}

/// A whole run: the check, the search of the logs, and the result, which a
/// run that's cut off at [`BOUND`] says too.
async fn whole(
    provider: &dyn BedrockAuthProvider,
    keys: &dyn BedrockKeys,
    clock: &dyn Clock,
    app: BedrockClient,
    report: &mut Report,
) {
    let steps = check(provider, keys, clock, report);
    if tokio::time::timeout(BOUND, steps).await.is_err() {
        let (minutes, seconds) = (BOUND.as_secs() / 60, BOUND.as_secs() % 60);
        let why = format!("not done within {minutes} min {seconds} s");
        report.fail("the whole check", Says::RunAgain, why);
    }
    report.search_logs();
    conclude(report, app);
}

/// The check's steps. It ends early where the rest needs what a step didn't
/// give.
async fn check(
    provider: &dyn BedrockAuthProvider,
    keys: &dyn BedrockKeys,
    clock: &dyn Clock,
    report: &mut Report,
) {
    let Some(tokens) = sign_in(provider, clock, report).await else {
        return;
    };
    let device = match keys.device() {
        Ok(device) => device,
        Err(error) => return report.fail("a device's key", Says::RunAgain, error),
    };
    let id = device.id.get();
    report.saw(&STANDARD.encode(device.key.secret().expose_secret()));
    report.saw(&id.hyphenated().to_string());
    report.saw(&id.simple().to_string());

    let step = "Minecraft session";
    let session = match provider.bedrock_session(&tokens.access, &device).await {
        Ok(session) => session,
        // The fact alone: what it means depends on whether the account has
        // played, which only the user knows ([`conclude`]). It's no pass.
        Err(failure) if failure.error == BedrockSessionError::NoPlayer => {
            report.gravest = Some(Says::NoPlayer);
            return report.say("player at PlayFab: NONE (PlayFab answered AccountNotFound)");
        }
        Err(failure) => {
            // The one request behind `PlayFab`'s login.
            if failure.endpoint == Endpoint::BedrockSession {
                report.player(failure.new_player);
            }
            return report.fail(step, session_says(&failure), failure);
        }
    };
    report.saw(session.header.expose_secret());
    report.player(session.new_player);
    let left = about(elapsed(clock.now(), session.expires_at));
    report.say(format!("{step}: pass, good for {left}"));

    // The fleet will sign in from an account's one device again and again. The
    // account got in a moment ago, so nothing here says that it doesn't.
    let step = "the same device once more";
    let made = "PlayFab made a new player, although it was asked for none";
    match provider.bedrock_session(&tokens.access, &device).await {
        Ok(again) => {
            report.saw(again.header.expose_secret());
            if again.new_player == Some(true) {
                report.fail(step, Says::PlayerMade, made);
            } else if again.player != session.player {
                // The server would refuse the account over it.
                report.fail(step, Says::RunAgain, "PlayFab named another player");
            } else {
                report.say(format!("{step}: pass"));
            }
        }
        Err(failure) => {
            if failure.new_player == Some(true) {
                report.fail(step, Says::PlayerMade, made);
            }
            let says = session_says(&failure).min(Says::Refused);
            report.fail(step, says, failure);
        }
    }

    first_token(provider, keys, clock, &session, &device, report).await;
}

/// The sign-in at Microsoft and one refresh: the tokens to go on with.
async fn sign_in(
    provider: &dyn BedrockAuthProvider,
    clock: &dyn Clock,
    report: &mut Report,
) -> Option<MicrosoftTokens> {
    let step = "sign-in";
    let flow = match provider.start_device_flow().await {
        Ok(flow) => flow,
        Err(failure) => {
            report.fail(step, says(&failure), label(Endpoint::DeviceCode, &failure));
            return None;
        }
    };
    report.saw(flow.code.expose_secret());
    report.saw(flow.user_code.as_str());
    let now = clock.now();
    let wait = elapsed(now, flow.expires_at).min(WAIT);
    report.say(format!(
        "Open {} and enter the code {}, then approve the sign-in.",
        flow.verification_uri.as_str(),
        flow.user_code.as_str()
    ));
    report.say(format!(
        "Waiting until {} UTC.",
        add(now, wait).format("%H:%M:%S")
    ));
    let poll = async |code: &DeviceCode| provider.poll(code).await;
    let first = match wait_for_answer(poll, &flow, Instant::now() + wait).await.0 {
        Waited::Outcome(PollOutcome::Authorized(tokens)) => tokens,
        Waited::Failed(failure) => {
            report.fail(step, says(&failure), label(Endpoint::Poll, &failure));
            return None;
        }
        other => {
            report.fail(step, Says::RunAgain, describe(&other));
            return None;
        }
    };
    report.saw_tokens(&first);
    report.say(format!("{step}: pass"));

    let step = "refresh";
    match provider.refresh(&first.refresh).await {
        Ok(second) => {
            report.saw_tokens(&second);
            let new = second.refresh.expose_secret() != first.refresh.expose_secret();
            report.say(format!("{step}: pass (a new refresh token: {})", yes(new)));
            Some(second)
        }
        Err(RefreshError::Failed(failure)) => {
            report.fail(step, says(&failure), label(Endpoint::Refresh, &failure));
            None
        }
        Err(refused @ RefreshError::InvalidGrant) => {
            report.fail(step, Says::Refused, refused);
            None
        }
    }
}

/// One connection's token, what's in it, and a second one for another
/// connection.
async fn first_token(
    provider: &dyn BedrockAuthProvider,
    keys: &dyn BedrockKeys,
    clock: &dyn Clock,
    session: &BedrockSession,
    device: &BedrockDevice,
    report: &mut Report,
) {
    let step = "multiplayer token";
    let pair = match keys.login_pair() {
        Ok(pair) => pair,
        Err(error) => return report.fail("a connection's key", Says::RunAgain, error),
    };
    let ours = STANDARD.encode(pair.public.as_der());
    report.saw(&STANDARD.encode(pair.key.secret().expose_secret()));
    report.saw(&ours);
    let token = match provider.multiplayer_token(session, &pair.public).await {
        Ok(token) => token,
        Err(error) => return report.fail(step, token_says(&error), token_label(&error)),
    };
    report.saw(token.token.expose_secret());
    let claims = claims(token.token.expose_secret());
    let own_end = claims["exp"]
        .as_i64()
        .and_then(|exp| DateTime::from_timestamp(exp, 0));
    let own_end = own_end.map_or_else(|| "none".to_owned(), |end| compared(end, token.valid_until));
    let left = about(elapsed(clock.now(), token.valid_until));
    report.say(format!(
        "{step}: pass, good for {left}; its own end: {own_end}"
    ));
    for id in ["xid", "mid"] {
        if let Some(id) = claims[id].as_str() {
            report.saw(id);
        }
    }
    if let Some(name) = claims["xname"].as_str() {
        report.saw_name(name);
    }
    report.say(format!(
        "its key is ours: {}",
        yes(claims["cpk"] == ours.as_str())
    ));
    report.say(match claims["xname"].as_str() {
        None => "its name: none".to_owned(),
        Some(name) => format!(
            "its name: {}; a # in it: {}; only letters, digits and spaces: {}; our reader takes it: {}",
            length(name),
            yes(name.contains('#')),
            yes(name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b' ')),
            yes(Gamertag::try_from(name).is_ok())
        ),
    });
    let id = claims["xid"]
        .as_str()
        .is_some_and(|xid| xid.parse::<Xuid>().is_ok());
    report.say(format!("its Xbox ID: our reader takes it: {}", yes(id)));
    let step = "our check of the whole token";
    match token.into_login(pair, device.id, clock.now()) {
        Ok(_) => report.say(format!("{step}: pass")),
        Err(error) => report.fail(step, Says::RunAgain, error),
    }

    let step = "a second token from the same session";
    let pair = match keys.login_pair() {
        Ok(pair) => pair,
        Err(error) => return report.fail("a connection's key", Says::RunAgain, error),
    };
    report.saw(&STANDARD.encode(pair.key.secret().expose_secret()));
    match provider.multiplayer_token(session, &pair.public).await {
        Ok(token) => {
            report.saw(token.token.expose_secret());
            match token.into_login(pair, device.id, clock.now()) {
                Ok(_) => report.say(format!("{step}: pass")),
                Err(error) => report.fail(step, Says::RunAgain, error),
            }
        }
        Err(error) => report.fail(step, token_says(&error), token_label(&error)),
    }
}

/// Says what the whole run means, last of all. The check can't know whether
/// the account has played, so where it isn't let in, the result says what
/// that means for one that has: it's what the user stops the work for.
fn conclude(report: &mut Report, app: BedrockClient) {
    const HAS_PLAYED: &str = "  If this account HAS played Minecraft Bedrock: it DOES NOT GET \
                              THROUGH this way. Stop here: nothing more is built until you have \
                              decided.";
    const THE_CLOCK: &str = "  First look at this PC's clock. If it's wrong, set it right and run \
                             `just test-ms-account-bedrock` again.";
    let lines: &[&str] = match (report.gravest, app) {
        (None, BedrockClient::Android) if report.new_player == Some(false) => {
            &["RESULT: PASS. This account gets through, and no player was made for it."]
        }
        (None, BedrockClient::Android) => &[
            "RESULT: PASS. This account gets through. PlayFab's answer doesn't say whether it \
             made a player; the check asked for none.",
        ],
        (None, BedrockClient::Nintendo) => &[
            "RESULT: ONLY AS THE SWITCH'S APP. This account gets through that way, but it isn't \
             how the server signs in. Show both reports.",
        ],
        (Some(Says::PlayerMade), _) => &[
            "RESULT: A PLAYER WAS MADE. PlayFab made a new one for this account, although the \
             check asked for none (see the FAIL line).",
            "  Stop here and show this report: nothing more is built until you have decided.",
        ],
        (Some(Says::NoPlayer), _) => &[
            "RESULT: NO PLAYER. PlayFab knows none of this account, and the check made none.",
            HAS_PLAYED,
            "  If it has never played: that is the right answer, and the app will say: Open \
             Minecraft Bedrock once with this account, then try again.",
        ],
        (Some(Says::NotLetIn), _) => &[
            "RESULT: PLAYFAB DID NOT LET THIS ACCOUNT IN, for another reason than a missing \
             player (see the FAIL line).",
            HAS_PLAYED,
        ],
        (Some(Says::Unclear), _) => &[
            "RESULT: PLAYFAB REFUSED, and its answer doesn't say whether it's the account (see \
             the FAIL line).",
            "  Show this report before you decide anything.",
        ],
        (Some(Says::RunAgain), _) => &[
            "RESULT: RUN IT AGAIN. What failed says nothing about the account (see the FAIL line).",
            "  Run the same check again later. If the same line fails again, show both reports.",
        ],
        (Some(Says::DeviceRefused), BedrockClient::Android) => &[
            "RESULT: FAILED. Xbox Live refused a request that is signed with this PC's time (see \
             the FAIL line).",
            THE_CLOCK,
            "  Only if it was right, to compare: run `just test-ms-account-bedrock nintendo` \
             once, and show both reports.",
        ],
        (Some(Says::DeviceRefused), BedrockClient::Nintendo) => &[
            "RESULT: FAILED as the Switch's app. Xbox Live refused a request that is signed with \
             this PC's time (see the FAIL line).",
            THE_CLOCK,
            "  If it was right: show both reports.",
        ],
        (Some(Says::Refused), BedrockClient::Android) => &[
            "RESULT: FAILED. A service refused a step (see the FAIL line).",
            "  Only now, to compare: run `just test-ms-account-bedrock nintendo` once, and show \
             both reports.",
        ],
        (Some(Says::Refused), BedrockClient::Nintendo) => &[
            "RESULT: FAILED as the Switch's app. A service refused a step (see the FAIL line). \
             Show both reports.",
        ],
    };
    for line in lines {
        report.say(*line);
    }
}

/// The claims in `token`, or nothing where they can't be read.
fn claims(token: &str) -> Value {
    token
        .split('.')
        .nth(1)
        .and_then(|part| URL_SAFE_NO_PAD.decode(part).ok())
        .and_then(|json| serde_json::from_slice(&json).ok())
        .unwrap_or_default()
}

const fn yes(yes: bool) -> &'static str {
    if yes { "yes" } else { "no" }
}

/// Where the token's own `end` lies beside the one the service told.
fn compared(end: DateTime<Utc>, told: DateTime<Utc>) -> String {
    if (end - told).abs() <= chrono::TimeDelta::minutes(1) {
        "the same".to_owned()
    } else if end < told {
        format!("{} earlier", about(elapsed(end, told)))
    } else {
        format!("{} later", about(elapsed(told, end)))
    }
}

/// `duration` as a rough text: whole hours from 90 minutes on, else in steps
/// of 5 minutes.
fn about(duration: Duration) -> String {
    let minutes = duration.as_secs() / 60;
    if minutes >= 90 {
        format!("about {} h", (minutes + 30) / 60)
    } else {
        format!("about {} min", (minutes + 2) / 5 * 5)
    }
}

/// How long a name is, as a range.
fn length(name: &str) -> &'static str {
    match name.chars().count() {
        0..=15 => "15 characters or fewer",
        16..=32 => "16 to 32",
        _ => "over 32",
    }
}

/// `failure` at `endpoint` as a fixed text, with the request's name and the
/// status it came with where no code says more. An OAuth code is named only if
/// it's a known one.
fn label(endpoint: Endpoint, failure: &Failure) -> String {
    match failure {
        Failure::Unexpected {
            rule: Rule::OAuthCode(code),
            ..
        } if !KNOWN_OAUTH.contains(&code.as_str()) => format!("{endpoint}: another code"),
        _ => failure.at(endpoint),
    }
}

/// What `failure` says. Only a 4xx refuses anything, and not each of them:
/// `PlayFab`'s documentation says of 408, 409 and 429 to try again.
fn says(failure: &Failure) -> Says {
    let Failure::Unexpected { endpoint, rule } = failure else {
        return Says::RunAgain;
    };
    let refused = match rule {
        Rule::Status(status) | Rule::AnotherCode { status, .. } => {
            matches!(*status, 400..=499) && !matches!(*status, 408 | 409 | 429)
        }
        Rule::ServiceCode(code) if NOT_THE_ACCOUNT.contains(&code.as_str()) => {
            return Says::Refused;
        }
        Rule::ServiceCode(code) => !MAY_PASS.contains(&code.as_str()),
        Rule::OAuthCode(code) => {
            !["server_error", "temporarily_unavailable"].contains(&code.as_str())
        }
        Rule::XboxCode(_) | Rule::UnreadableXboxError | Rule::UnreadableOAuthError => true,
        // An answer that isn't what the adapter reads.
        Rule::BodyTooLarge
        | Rule::NotJson
        | Rule::Missing(_)
        | Rule::OutOfRange(_)
        | Rule::Malformed(_)
        | Rule::LinkNotAllowed => false,
    };
    match endpoint {
        _ if !refused => Says::RunAgain,
        Endpoint::PlayFabLogin => Says::Unclear,
        Endpoint::XboxDevice => Says::DeviceRefused,
        _ => Says::Refused,
    }
}

fn session_says(failure: &BedrockSessionFailure) -> Says {
    match &failure.error {
        BedrockSessionError::NoPlayer => Says::NoPlayer,
        BedrockSessionError::Banned | BedrockSessionError::Deleted => Says::NotLetIn,
        BedrockSessionError::Xbox(_) => Says::Refused,
        BedrockSessionError::Key(_) => Says::RunAgain,
        BedrockSessionError::Failed(failure) => says(failure),
    }
}

fn token_says(error: &MultiplayerError) -> Says {
    match error {
        MultiplayerError::SessionRefused => Says::Refused,
        MultiplayerError::Failed(failure) => says(failure),
    }
}

fn token_label(error: &MultiplayerError) -> String {
    match error {
        MultiplayerError::Failed(failure) => label(Endpoint::MultiplayerToken, failure),
        MultiplayerError::SessionRefused => error.to_string(),
    }
}

#[tokio::test]
async fn manual_bedrock_sign_in() {
    let choice = std::env::var(CLIENT).ok();
    let app = client(choice.as_deref()).unwrap();
    // Another test in this process may have installed it already.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    log_capture::install().unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let provider = ReqwestBedrockAuth::new(app, Arc::clone(&clock)).unwrap();
    let keys = BedrockKeySource::new(Arc::new(OsRandom));
    let mut report = Report::default();

    whole(&provider, &keys, clock.as_ref(), app, &mut report).await;
    assert!(is_pass(&report, app), "not a pass: see RESULT above");
}

/// Whether the run ends green: only as the app the server signs in as.
fn is_pass(report: &Report, app: BedrockClient) -> bool {
    report.gravest.is_none() && app == BedrockClient::Android
}

// --- The tests of what it prints -----------------------------------------------

// The values of a run, invented: markers that no line may hold.
const FLOW_CODE: &str = "afkfleet-check-device-code";
const USER_CODE: &str = "B7X4KDLQ";
const ACCESS: &str = "afkfleet-check-access-token";
const REFRESH: &str = "afkfleet-check-refresh-token";
const NEW_ACCESS: &str = "afkfleet-check-new-access-token";
const NEW_REFRESH: &str = "afkfleet-check-new-refresh-token";
const SESSION: &str = "afkfleet-check-session-token";
const NAME: &str = "AfkMarker Name";
const XID: &str = "2535498765432101";
const PLAYER: &str = "AF1EE7B3D50C4A21";

fn start() -> DateTime<Utc> {
    DateTime::from_timestamp(1_700_000_000, 0).unwrap()
}

fn after(minutes: u64) -> DateTime<Utc> {
    add(start(), Duration::from_mins(minutes))
}

fn secret(text: &str) -> SecretString {
    SecretString::from(text.to_owned())
}

/// What a call of [`Scripted`] answers; it's handed how often the call was
/// made before.
type Answers<T> = Box<dyn Fn(usize) -> T + Send + Sync>;

/// A provider that answers what it's told, and signs a token for whichever
/// key it's asked for.
struct Scripted {
    start: Answers<Result<(), Failure>>,
    poll: Answers<Result<PollOutcome, Failure>>,
    refresh: Answers<Result<MicrosoftTokens, RefreshError>>,
    session: Answers<Result<BedrockSession, BedrockSessionFailure>>,
    token: Answers<Result<(), MultiplayerError>>,
    /// Claims that stand in the token in place of the good ones.
    claims: Value,
    /// Bytes behind the last claim, instead of the end of the object.
    behind_the_claims: Option<&'static [u8]>,
    /// How long each call behind the sign-in takes.
    delay: Duration,
    /// How often the sign-in was polled.
    polls: AtomicUsize,
    /// How often a session was asked for.
    sessions: AtomicUsize,
    /// Every key a token was asked for.
    asked: Mutex<Vec<String>>,
}

impl fmt::Debug for Scripted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scripted").finish_non_exhaustive()
    }
}

fn tokens(access: &str, refresh: &str) -> MicrosoftTokens {
    MicrosoftTokens {
        access: MsAccessToken::try_from(secret(access)).unwrap(),
        access_expires_at: after(60),
        refresh: RefreshToken::try_from(secret(refresh)).unwrap(),
    }
}

fn session() -> BedrockSession {
    BedrockSession {
        header: SessionHeader::try_from(secret(&format!("MCToken {SESSION}"))).unwrap(),
        expires_at: after(23 * 60 + 10),
        new_player: Some(false),
        player: Some([1; 32].into()),
    }
}

/// A session whose login said `new_player`.
fn session_with(new_player: Option<bool>) -> BedrockSession {
    BedrockSession {
        new_player,
        ..session()
    }
}

/// A session that wasn't started: it ended at `endpoint`.
fn ended(endpoint: Endpoint, error: impl Into<BedrockSessionError>) -> BedrockSessionFailure {
    BedrockSessionFailure {
        endpoint,
        error: error.into(),
        new_player: (endpoint == Endpoint::BedrockSession).then_some(false),
        player: (endpoint == Endpoint::BedrockSession).then(|| [1; 32].into()),
    }
}

/// An account that `PlayFab` knows no player of.
fn no_player() -> BedrockSessionFailure {
    ended(Endpoint::PlayFabLogin, BedrockSessionError::NoPlayer)
}

impl Default for Scripted {
    /// An account that plays Bedrock.
    fn default() -> Self {
        Self {
            start: Box::new(|_| Ok(())),
            poll: Box::new(|_| Ok(PollOutcome::Authorized(tokens(ACCESS, REFRESH)))),
            refresh: Box::new(|_| Ok(tokens(NEW_ACCESS, NEW_REFRESH))),
            session: Box::new(|_| Ok(session())),
            token: Box::new(|_| Ok(())),
            claims: json!({}),
            behind_the_claims: None,
            delay: Duration::ZERO,
            polls: AtomicUsize::new(0),
            sessions: AtomicUsize::new(0),
            asked: Mutex::default(),
        }
    }
}

#[async_trait]
impl BedrockAuthProvider for Scripted {
    async fn start_device_flow(&self) -> Result<DeviceFlow, Failure> {
        (self.start)(0)?;
        Ok(DeviceFlow {
            code: DeviceCode::try_from(secret(FLOW_CODE)).unwrap(),
            user_code: UserCode::try_from(USER_CODE).unwrap(),
            verification_uri: VerificationUri::try_from("https://www.microsoft.com/link").unwrap(),
            expires_at: after(15),
            interval: PollInterval::DEFAULT,
        })
    }

    async fn poll(&self, _code: &DeviceCode) -> Result<PollOutcome, Failure> {
        (self.poll)(self.polls.fetch_add(1, Ordering::Relaxed))
    }

    async fn refresh(&self, _token: &RefreshToken) -> Result<MicrosoftTokens, RefreshError> {
        tokio::time::sleep(self.delay).await;
        (self.refresh)(0)
    }

    async fn bedrock_session(
        &self,
        _access: &MsAccessToken,
        _device: &BedrockDevice,
    ) -> Result<BedrockSession, BedrockSessionFailure> {
        tokio::time::sleep(self.delay).await;
        (self.session)(self.sessions.fetch_add(1, Ordering::Relaxed))
    }

    async fn multiplayer_token(
        &self,
        _session: &BedrockSession,
        key: &LoginPublicKey,
    ) -> Result<SignedToken, MultiplayerError> {
        tokio::time::sleep(self.delay).await;
        let mut asked = self.asked.lock().unwrap();
        (self.token)(asked.len())?;
        let key = STANDARD.encode(key.as_der());
        let mut claims = json!({
            "cpk": key,
            "xid": XID,
            "xname": NAME,
            "mid": PLAYER,
            "exp": after(240).timestamp(),
        });
        for (name, value) in self.claims.as_object().unwrap() {
            claims[name] = value.clone();
        }
        asked.push(key);
        let mut claims = claims.to_string().into_bytes();
        if let Some(behind) = self.behind_the_claims {
            claims.pop();
            claims.extend_from_slice(behind);
        }
        Ok(SignedToken {
            token: secret(&format!(
                "eyJhbGciOiJSUzI1NiJ9.{}.c2lnbmF0dXJl",
                URL_SAFE_NO_PAD.encode(claims)
            )),
            valid_until: after(240),
        })
    }
}

/// Runs the check's steps against `scripted`.
async fn run(scripted: &Scripted) -> Report {
    let mut report = Report::default();
    let keys = BedrockKeySource::new(Arc::new(SeededRandom::new(5)));

    check(scripted, &keys, &ManualClock::new(start()), &mut report).await;

    assert_nothing_is_shown(&report, scripted);
    report
}

/// Runs everything the user's run does against `scripted`, as `app`.
async fn run_whole(scripted: &Scripted, app: BedrockClient) -> Report {
    let mut report = Report::default();
    let keys = BedrockKeySource::new(Arc::new(SeededRandom::new(5)));

    whole(
        scripted,
        &keys,
        &ManualClock::new(start()),
        app,
        &mut report,
    )
    .await;

    assert_nothing_is_shown(&report, scripted);
    report
}

/// Holds that nothing of the run is in a line, but for the code the user has
/// to enter, in the one that says so.
fn assert_nothing_is_shown(report: &Report, scripted: &Scripted) {
    let mut values: Vec<String> = [
        FLOW_CODE,
        ACCESS,
        REFRESH,
        NEW_ACCESS,
        NEW_REFRESH,
        SESSION,
        NAME,
        "AfkMarker",
        XID,
        PLAYER,
    ]
    .map(str::to_owned)
    .into();
    values.extend(scripted.asked.lock().unwrap().iter().cloned());
    for seen in &report.seen {
        // An everyday name is in a line as a word of our own.
        if let Seen::Secret(text) = seen {
            values.push(text.clone());
        }
    }
    for value in values {
        let holding: Vec<usize> = report
            .lines
            .iter()
            .enumerate()
            .filter_map(|(at, line)| line.contains(&value).then_some(at))
            .collect();
        let shown: &[usize] = if value == USER_CODE { &[0] } else { &[] };
        assert_eq!(holding, shown, "{value} is in {:#?}", report.lines);
    }
}

/// The lines behind the one that names the code.
fn lines(report: &Report) -> Vec<&str> {
    let mut lines = report.lines.iter().map(String::as_str);
    assert_eq!(
        lines.next(),
        Some(
            "Open https://www.microsoft.com/link and enter the code B7X4KDLQ, then approve the sign-in."
        )
    );
    assert_eq!(lines.next(), Some("Waiting until 22:21:20 UTC."));
    lines.collect()
}

const SIGNED_IN: [&str; 2] = ["sign-in: pass", "refresh: pass (a new refresh token: yes)"];

#[tokio::test(start_paused = true)]
async fn an_account_with_a_player_goes_through_the_whole_check() {
    let scripted = Scripted::default();

    let report = run(&scripted).await;

    assert_eq!(report.gravest, None);
    assert_eq!(
        lines(&report),
        [
            "sign-in: pass",
            "refresh: pass (a new refresh token: yes)",
            "player at PlayFab: yes, and not a new one",
            "Minecraft session: pass, good for about 23 h",
            "the same device once more: pass",
            "multiplayer token: pass, good for about 4 h; its own end: the same",
            "its key is ours: yes",
            "its name: 15 characters or fewer; a # in it: no; only letters, digits and spaces: yes; our reader takes it: yes",
            "its Xbox ID: our reader takes it: yes",
            "our check of the whole token: pass",
            "a second token from the same session: pass",
        ]
    );
    let asked = scripted.asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    assert_ne!(asked[0], asked[1], "each connection has a pair of its own");
}

#[tokio::test(start_paused = true)]
async fn the_checks_report_never_holds_a_value_it_read() {
    let report = run(&Scripted::default()).await;

    // `run` looked for every value in every line. Here: that the check knows
    // each of them too, since the logs are searched for what it knows.
    for value in [
        FLOW_CODE,
        USER_CODE,
        ACCESS,
        REFRESH,
        NEW_ACCESS,
        NEW_REFRESH,
        NAME,
        XID,
        PLAYER,
    ] {
        assert!(
            report.seen.iter().any(|seen| seen.text() == value),
            "{value} isn't looked for in the logs"
        );
    }
    assert!(report.seen.iter().any(|seen| seen.text().contains(SESSION)));
    // The device's key and its ID, two pairs, and two tokens.
    assert!(
        report.seen.len() >= 9 + 1 + 3 + 2 + 2,
        "{}",
        report.seen.len()
    );
}

#[tokio::test(start_paused = true)]
async fn an_account_without_a_player_ends_the_check_with_an_answer() {
    let report = run(&Scripted {
        session: Box::new(|_| Err(no_player())),
        ..Scripted::default()
    })
    .await;

    assert_eq!(
        report.gravest,
        Some(Says::NoPlayer),
        "a green end would hide an account that has played"
    );
    assert_eq!(
        lines(&report)[2..],
        ["player at PlayFab: NONE (PlayFab answered AccountNotFound)"]
    );
}

/// The result's lines of a run against `scripted`, as `app`.
async fn result(scripted: &Scripted, app: BedrockClient) -> Vec<String> {
    let mut lines = run_whole(scripted, app).await.lines;
    let at = lines
        .iter()
        .position(|line| line.starts_with("RESULT"))
        .unwrap();
    lines.split_off(at)
}

/// A provider whose every session is refused with `error`.
fn refusing(failure: impl Fn() -> BedrockSessionFailure + Send + Sync + 'static) -> Scripted {
    Scripted {
        session: Box::new(move |_| Err(failure())),
        ..Scripted::default()
    }
}

const RUN_IT_AGAIN: [&str; 2] = [
    "RESULT: RUN IT AGAIN. What failed says nothing about the account (see the FAIL line).",
    "  Run the same check again later. If the same line fails again, show both reports.",
];

#[tokio::test(start_paused = true)]
async fn the_result_of_an_account_that_gets_through_is_a_pass() {
    assert_eq!(
        result(&Scripted::default(), BedrockClient::Android).await,
        ["RESULT: PASS. This account gets through, and no player was made for it."]
    );
}

/// An account that has played and isn't let in is what the user stops the
/// work for, so the result says it for both kinds of account.
#[rstest]
#[case::android(BedrockClient::Android)]
#[case::the_switch(BedrockClient::Nintendo)]
#[tokio::test(start_paused = true)]
async fn the_result_without_a_player_says_what_it_means_for_an_account_that_has_played(
    #[case] app: BedrockClient,
) {
    let scripted = Scripted {
        session: Box::new(|_| Err(no_player())),
        ..Scripted::default()
    };

    assert_eq!(
        result(&scripted, app).await,
        [
            "RESULT: NO PLAYER. PlayFab knows none of this account, and the check made none.",
            "  If this account HAS played Minecraft Bedrock: it DOES NOT GET THROUGH this way. Stop here: nothing more is built until you have decided.",
            "  If it has never played: that is the right answer, and the app will say: Open Minecraft Bedrock once with this account, then try again.",
        ]
    );
}

#[rstest]
#[tokio::test(start_paused = true)]
async fn the_result_of_a_refusal_that_is_about_the_account_says_it_too(
    #[values(BedrockSessionError::Banned, BedrockSessionError::Deleted)] error: BedrockSessionError,
) {
    let scripted = refusing(move || ended(Endpoint::PlayFabLogin, error.clone()));

    assert_eq!(
        result(&scripted, BedrockClient::Android).await,
        [
            "RESULT: PLAYFAB DID NOT LET THIS ACCOUNT IN, for another reason than a missing player (see the FAIL line).",
            "  If this account HAS played Minecraft Bedrock: it DOES NOT GET THROUGH this way. Stop here: nothing more is built until you have decided.",
        ]
    );
}

/// The user stops the work for an account that isn't let in, so no answer may
/// say so that could be about anything else.
#[rstest]
#[case::a_code_nobody_knows(|| Rule::AnotherCode { status: 400, number: Some(1499) })]
#[case::one_without_a_number(|| Rule::AnotherCode { status: 401, number: None })]
#[case::forbidden(|| Rule::Status(403))]
#[case::no_such_page(|| Rule::Status(404))]
#[case::too_large(|| Rule::Status(413))]
#[case::too_long_an_address(|| Rule::Status(414))]
#[case::no_new_players(|| known("PlayerCreationDisabled"))]
#[case::a_bad_login(|| known("NotAuthorized"))]
#[case::nothing_of_that_name(|| known("ProfileDoesNotExist"))]
#[case::playfab_doesnt_know(|| known("UnknownError"))]
#[tokio::test(start_paused = true)]
async fn a_refusal_that_doesnt_say_whether_its_the_account_has_a_result_of_its_own(
    #[case] rule: fn() -> Rule,
) {
    for app in [BedrockClient::Android, BedrockClient::Nintendo] {
        let scripted = refusing(move || at_playfab(rule()));

        assert_eq!(
            result(&scripted, app).await,
            [
                "RESULT: PLAYFAB REFUSED, and its answer doesn't say whether it's the account (see the FAIL line).",
                "  Show this report before you decide anything.",
            ]
        );
    }
}

/// What may pass, or is no refusal at all, wherever it happens: the user
/// must neither stop the work for it nor sign in a second time as another
/// app.
#[rstest]
#[case::rate_limited(|| ended(Endpoint::XboxSisu, Failure::RateLimited))]
#[case::a_server_error(|| ended(Endpoint::PlayFabLogin, Failure::Unavailable { status: 503 }))]
#[case::no_answer_in_time(|| ended(Endpoint::XstsPlayFab, Failure::TimedOut))]
#[case::no_connection(|| ended(Endpoint::PlayFabLogin, Failure::Unreachable))]
#[case::the_device_without_one(|| ended(Endpoint::XboxDevice, Failure::Unreachable))]
#[case::a_busy_device(|| at(Endpoint::XboxDevice, Rule::Status(408)))]
#[case::a_certificate(|| ended(Endpoint::BedrockSession, Failure::Certificate))]
#[case::playfabs_rate_limit(|| at_playfab(known("APIClientRequestRateLimitExceeded")))]
#[case::playfabs_other_limit(|| at_playfab(known("APIConcurrentRequestLimitExceeded")))]
#[case::playfabs_login_limit(|| at_playfab(known("FailedLoginAttemptRateLimitExceeded")))]
#[case::two_edits_at_once(|| at_playfab(known("ConcurrentEditError")))]
#[case::too_many_updates(|| at_playfab(known("DataUpdateRateExceeded")))]
#[case::xboxs_rate_limit(|| at_playfab(known("XboxServiceTooManyRequests")))]
#[case::playfab_unavailable(|| at_playfab(known("ServiceUnavailable")))]
#[case::a_service_behind_playfab(|| at_playfab(known("DownstreamServiceUnavailable")))]
#[case::playfab_without_xbox(|| at_playfab(known("XboxInaccessible")))]
#[case::a_token_that_ran_out(|| at_playfab(known("ExpiredXboxLiveToken")))]
#[case::a_request_timeout(|| at_playfab(Rule::Status(408)))]
#[case::a_conflict(|| at_playfab(Rule::AnotherCode { status: 409, number: Some(1499) }))]
#[case::a_redirect(|| at_playfab(Rule::Status(302)))]
#[case::an_answer_without_a_ticket(|| at_playfab(Rule::Missing("SessionTicket")))]
#[case::an_answer_nobody_can_read(|| at_playfab(Rule::NotJson))]
#[case::the_session_unread(|| at(Endpoint::BedrockSession, Rule::Malformed("validUntil")))]
#[tokio::test(start_paused = true)]
async fn the_result_of_a_fault_that_may_pass_is_to_run_it_again(
    #[case] error: fn() -> BedrockSessionFailure,
) {
    for app in [BedrockClient::Android, BedrockClient::Nintendo] {
        assert_eq!(result(&refusing(error), app).await, RUN_IT_AGAIN);
    }
}

#[rstest]
#[case::declined(|| Ok(PollOutcome::Declined))]
#[case::expired(|| Ok(PollOutcome::Expired))]
#[case::never_answered(|| Ok(PollOutcome::Pending))]
#[case::no_connection(|| Err(Failure::Unreachable))]
#[case::microsofts_fault(
    || Err(failure(Endpoint::Poll, Rule::OAuthCode("server_error".parse().unwrap())))
)]
#[case::microsoft_unavailable(
    || Err(failure(Endpoint::Poll, Rule::OAuthCode("temporarily_unavailable".parse().unwrap())))
)]
#[tokio::test(start_paused = true)]
async fn the_result_of_a_sign_in_that_wasnt_finished_is_to_run_it_again(
    #[case] poll: fn() -> Result<PollOutcome, Failure>,
) {
    let scripted = Scripted {
        poll: Box::new(move |_| poll()),
        ..Scripted::default()
    };

    assert_eq!(
        result(&scripted, BedrockClient::Android).await,
        RUN_IT_AGAIN
    );
}

#[rstest]
#[case::xbox(|| {
    ended(Endpoint::XstsPlayFab, BedrockSessionError::Xbox(XboxRefusal::ChildAccount))
})]
#[case::an_xbox_code(|| at(Endpoint::XstsPlayFab, Rule::XboxCode(2_148_916_262)))]
#[case::before_playfab(|| at(Endpoint::XboxSisu, Rule::Status(400)))]
#[case::the_request_at_playfab(|| at_playfab(known("InvalidParams")))]
#[case::the_provider_at_playfab(|| at_playfab(known("InvalidIdentityProviderId")))]
#[case::the_form_at_playfab(|| at_playfab(known("InvalidRequest")))]
#[case::the_title_at_playfab(|| at_playfab(known("InvalidTitleId")))]
#[case::the_token_at_playfab(|| at_playfab(known("InvalidXboxLiveToken")))]
#[case::no_such_title(|| at_playfab(known("TitleDeleted")))]
#[case::a_refused_exchange(|| at_playfab(known("XboxRejectedXSTSExchangeRequest")))]
#[case::a_failed_exchange(|| at_playfab(known("XboxXASSExchangeFailure")))]
#[case::a_key_of_the_titles(|| at_playfab(known("EncryptionKeyMissing")))]
#[case::a_title_on_trial(|| at_playfab(known("EvaluationModePlayerCountExceeded")))]
#[case::a_view_we_may_not_ask(|| at_playfab(known("RequestViewConstraintParamsNotAllowed")))]
#[case::a_signature_it_doesnt_take(|| at_playfab(known("SignedRequestNotAllowed")))]
#[case::a_title_without_requests(|| at_playfab(known("APIRequestsDisabledForTitle")))]
#[case::another_address(|| at_playfab(known("InvalidAPIEndpoint")))]
#[case::the_content_type(|| at_playfab(known("InvalidContentType")))]
#[case::the_entity_type(|| at_playfab(known("InvalidEntityType")))]
#[case::no_ticket(|| at_playfab(known("NotAuthenticated")))]
#[case::the_titles_policy(|| at_playfab(known("NotAuthorizedByTitle")))]
#[case::the_titles_limits(|| at_playfab(known("OverLimit")))]
#[case::behind_playfab(|| at(Endpoint::BedrockSession, Rule::Status(403)))]
#[case::playfabs_word_from_another_service(
    || at(Endpoint::BedrockSession, known("AccountBanned"))
)]
#[case::a_code_behind_playfab(
    || at(Endpoint::BedrockSession, Rule::AnotherCode { status: 400, number: None })
)]
#[tokio::test(start_paused = true)]
async fn only_the_result_of_a_services_refusal_names_the_switchs_app(
    #[case] error: fn() -> BedrockSessionFailure,
) {
    assert_eq!(
        result(&refusing(error), BedrockClient::Android).await,
        [
            "RESULT: FAILED. A service refused a step (see the FAIL line).",
            "  Only now, to compare: run `just test-ms-account-bedrock nintendo` once, and show both reports.",
        ]
    );
    assert_eq!(
        result(&refusing(error), BedrockClient::Nintendo).await,
        [
            "RESULT: FAILED as the Switch's app. A service refused a step (see the FAIL line). Show both reports."
        ]
    );
}

/// A wrong clock fails there, and as the Switch's app just the same: a second
/// sign-in would tell nothing.
#[rstest]
#[case::by_a_status(|| at(Endpoint::XboxDevice, Rule::Status(400)))]
#[case::by_a_code(|| at(Endpoint::XboxDevice, Rule::XboxCode(2_148_916_227)))]
#[tokio::test(start_paused = true)]
async fn the_result_of_a_refused_device_names_the_clock_first(
    #[case] error: fn() -> BedrockSessionFailure,
) {
    assert_eq!(
        result(&refusing(error), BedrockClient::Android).await,
        [
            "RESULT: FAILED. Xbox Live refused a request that is signed with this PC's time (see the FAIL line).",
            "  First look at this PC's clock. If it's wrong, set it right and run `just test-ms-account-bedrock` again.",
            "  Only if it was right, to compare: run `just test-ms-account-bedrock nintendo` once, and show both reports.",
        ]
    );
    assert_eq!(
        result(&refusing(error), BedrockClient::Nintendo).await,
        [
            "RESULT: FAILED as the Switch's app. Xbox Live refused a request that is signed with this PC's time (see the FAIL line).",
            "  First look at this PC's clock. If it's wrong, set it right and run `just test-ms-account-bedrock` again.",
            "  If it was right: show both reports.",
        ]
    );
}

/// The server signs in as Android's app, so this is no pass, and the run
/// doesn't end green either.
#[tokio::test(start_paused = true)]
async fn the_result_of_getting_through_as_the_switchs_app_is_no_pass() {
    let scripted = Scripted::default();

    assert_eq!(
        result(&scripted, BedrockClient::Nintendo).await,
        [
            "RESULT: ONLY AS THE SWITCH'S APP. This account gets through that way, but it isn't how the server signs in. Show both reports."
        ]
    );
    let report = run_whole(&scripted, BedrockClient::Nintendo).await;
    assert!(!is_pass(&report, BedrockClient::Nintendo));
    assert!(is_pass(&report, BedrockClient::Android));
}

// --- A new player --------------------------------------------------------------

const A_PLAYER_WAS_MADE: [&str; 2] = [
    "RESULT: A PLAYER WAS MADE. PlayFab made a new one for this account, although the check asked for none (see the FAIL line).",
    "  Stop here and show this report: nothing more is built until you have decided.",
];

/// The check goes on: it sends what it always sends.
#[tokio::test(start_paused = true)]
async fn a_player_that_was_made_is_a_stop_for_either_app() {
    for app in [BedrockClient::Android, BedrockClient::Nintendo] {
        let scripted = Scripted {
            session: Box::new(|_| Ok(session_with(Some(true)))),
            ..Scripted::default()
        };

        let report = run_whole(&scripted, app).await;

        let lines = lines(&report);
        assert_eq!(
            lines[2..5],
            [
                "player at PlayFab: FAIL (PlayFab made a new one, although it was asked for none)",
                "Minecraft session: pass, good for about 23 h",
                "the same device once more: FAIL (PlayFab made a new player, although it was asked for none)",
            ]
        );
        assert_eq!(lines[lines.len() - 2..], A_PLAYER_WAS_MADE);
        assert_eq!(scripted.asked.lock().unwrap().len(), 2);
        assert!(!is_pass(&report, app));
    }
}

#[rstest]
#[case::behind_a_refusal(
    |_| Err(BedrockSessionFailure {
        new_player: Some(true),
        ..at(Endpoint::BedrockSession, Rule::Status(403))
    })
)]
#[case::the_second_time(
    |before| Ok(session_with(Some(before == 1)))
)]
#[case::the_second_time_behind_a_fault(
    |before| if before == 0 {
        Ok(session())
    } else {
        Err(BedrockSessionFailure {
            new_player: Some(true),
            ..ended(Endpoint::BedrockSession, Failure::TimedOut)
        })
    }
)]
#[tokio::test(start_paused = true)]
async fn a_player_that_was_made_is_the_result_whatever_fails_behind_it(
    #[case] session: fn(usize) -> Result<BedrockSession, BedrockSessionFailure>,
) {
    let scripted = Scripted {
        session: Box::new(session),
        ..Scripted::default()
    };

    assert_eq!(
        result(&scripted, BedrockClient::Android).await,
        A_PLAYER_WAS_MADE
    );
}

/// The second session's own token is looked for in the logs, and its own
/// failure is said, as if no player had been made.
#[tokio::test(start_paused = true)]
async fn a_player_made_the_second_time_hides_nothing_else() {
    const SECOND: &str = "afkfleet-check-second-session";
    let started = run(&Scripted {
        session: Box::new(|before| {
            let header = [SESSION, SECOND][before];
            Ok(BedrockSession {
                header: SessionHeader::try_from(secret(&format!("MCToken {header}"))).unwrap(),
                ..session_with(Some(before == 1))
            })
        }),
        ..Scripted::default()
    })
    .await;
    let failed = run(&Scripted {
        session: Box::new(|before| {
            if before == 0 {
                Ok(session())
            } else {
                Err(BedrockSessionFailure {
                    new_player: Some(true),
                    ..at(Endpoint::BedrockSession, Rule::Status(403))
                })
            }
        }),
        ..Scripted::default()
    })
    .await;

    assert!(started.seen.iter().any(|seen| seen.text().contains(SECOND)));
    assert_eq!(
        lines(&failed)[4..6],
        [
            "the same device once more: FAIL (PlayFab made a new player, although it was asked for none)",
            "the same device once more: FAIL (bedrock session: status 403)",
        ]
    );
}

/// A bot plays only as the player its account was linked with, so the check
/// says whether `PlayFab` names the same one twice.
#[tokio::test(start_paused = true)]
async fn another_player_the_second_time_is_no_pass() {
    let scripted = Scripted {
        session: Box::new(|before| {
            Ok(BedrockSession {
                player: Some([[1; 32], [2; 32]][before].into()),
                ..session()
            })
        }),
        ..Scripted::default()
    };

    let report = run_whole(&scripted, BedrockClient::Android).await;

    assert_eq!(
        lines(&report)[4],
        "the same device once more: FAIL (PlayFab named another player)"
    );
    assert!(!is_pass(&report, BedrockClient::Android));
}

/// "No player was made" is measured, or it isn't said.
#[tokio::test(start_paused = true)]
async fn a_pass_says_so_where_playfab_didnt_tell_whether_a_player_is_new() {
    let scripted = Scripted {
        session: Box::new(|_| Ok(session_with(None))),
        ..Scripted::default()
    };

    let report = run_whole(&scripted, BedrockClient::Android).await;

    let lines = lines(&report);
    assert_eq!(
        lines[2],
        "player at PlayFab: yes; its answer doesn't say whether it's a new one"
    );
    assert_eq!(
        lines[lines.len() - 1],
        "RESULT: PASS. This account gets through. PlayFab's answer doesn't say whether it made a player; the check asked for none."
    );
    assert!(is_pass(&report, BedrockClient::Android));
}

#[rstest]
#[case::the_sign_in(Scripted {
    poll: Box::new(|_| {
        Err(failure(Endpoint::Poll, Rule::OAuthCode("invalid_client".parse().unwrap())))
    }),
    ..Scripted::default()
})]
#[case::the_refresh(Scripted {
    refresh: Box::new(|_| Err(RefreshError::InvalidGrant)),
    ..Scripted::default()
})]
#[case::a_token(Scripted {
    token: Box::new(|_| Err(MultiplayerError::SessionRefused)),
    ..Scripted::default()
})]
#[tokio::test(start_paused = true)]
async fn a_refusal_at_any_other_step_is_one_too(#[case] scripted: Scripted) {
    let lines = result(&scripted, BedrockClient::Android).await;

    assert_eq!(
        lines[0],
        "RESULT: FAILED. A service refused a step (see the FAIL line)."
    );
}

/// The account got in a moment before, so the second time can't say that it
/// doesn't.
#[rstest]
#[case::banned(|| ended(Endpoint::PlayFabLogin, BedrockSessionError::Banned))]
#[case::no_player(no_player)]
#[case::unclear(|| at_playfab(Rule::Status(403)))]
#[case::the_device(|| at(Endpoint::XboxDevice, Rule::Status(400)))]
#[tokio::test(start_paused = true)]
async fn a_second_session_never_says_that_the_account_isnt_let_in(
    #[case] error: fn() -> BedrockSessionFailure,
) {
    let scripted = Scripted {
        session: Box::new(move |before| {
            if before == 0 {
                Ok(session())
            } else {
                Err(error())
            }
        }),
        ..Scripted::default()
    };

    let lines = result(&scripted, BedrockClient::Android).await;

    assert_eq!(
        lines[0],
        "RESULT: FAILED. A service refused a step (see the FAIL line)."
    );
}

#[tokio::test(start_paused = true)]
async fn the_gravest_failure_makes_the_result() {
    let scripted =
        |session_fails: fn() -> BedrockSessionFailure, token_fails: fn() -> Failure| Scripted {
            session: Box::new(move |before| {
                if before == 0 {
                    Ok(session())
                } else {
                    Err(session_fails())
                }
            }),
            token: Box::new(move |_| Err(token_fails().into())),
            ..Scripted::default()
        };
    let refused = || failure(Endpoint::MultiplayerToken, Rule::Status(403));

    for scripted in [
        scripted(|| ended(Endpoint::XboxSisu, Failure::TimedOut), refused),
        scripted(
            || at(Endpoint::XboxSisu, Rule::Status(403)),
            || Failure::TimedOut,
        ),
    ] {
        let lines = result(&scripted, BedrockClient::Android).await;
        assert_eq!(
            lines[0],
            "RESULT: FAILED. A service refused a step (see the FAIL line)."
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_token_our_own_check_refuses_is_no_services_refusal() {
    let scripted = Scripted {
        claims: json!({ "cpk": "AAAA" }),
        ..Scripted::default()
    };

    assert_eq!(
        result(&scripted, BedrockClient::Android).await,
        RUN_IT_AGAIN
    );
}

/// The check reads the token itself, to print what's in it. What it can't
/// read, the server's own check mustn't take either: the name in it would be
/// looked for in no log line, and the run would be a pass.
#[rstest]
#[case::a_byte_that_is_no_text(b",\"more\":\"\xf4\"}")]
#[case::half_a_character(br#","more":"\ud800"}"#)]
#[tokio::test(start_paused = true)]
async fn a_token_the_check_cant_read_is_no_pass(#[case] behind: &'static [u8]) {
    let scripted = Scripted {
        behind_the_claims: Some(behind),
        ..Scripted::default()
    };

    let lines = run_whole(&scripted, BedrockClient::Android).await.lines;

    let refused =
        "our check of the whole token: FAIL (the multiplayer token's claims can't be read)";
    assert!(lines.iter().any(|line| line == refused), "{lines:#?}");
    assert_eq!(lines[lines.len() - 2..], RUN_IT_AGAIN);
}

// --- The search of the logs -------------------------------------------------

/// The line about the logs, of a run whose account has `name`.
async fn logs_line(name: &str) -> String {
    let scripted = Scripted {
        claims: json!({ "xname": name }),
        ..Scripted::default()
    };
    let lines = run_whole(&scripted, BedrockClient::Android).await.lines;
    let mut lines = lines
        .into_iter()
        .filter(|line| line.starts_with("nothing seen is in a log line"));
    let line = lines.next().unwrap();
    assert_eq!(lines.next(), None);
    line
}

#[rstest]
#[case::an_empty_name("", "client=ready")]
#[case::inside_a_longer_word("Host", "a line of LocalHost and Hostname, HostÄ and 3Host")]
#[case::another_case("Client", "the client is ready")]
#[tokio::test(start_paused = true)]
async fn an_everyday_name_raises_no_false_alarm(#[case] name: &str, #[case] logged: &str) {
    log_capture::install().unwrap();
    tracing::trace!(target: "check_probe", "{logged}");

    assert_eq!(logs_line(name).await, "nothing seen is in a log line: pass");
}

#[rstest]
#[case::alone("AfkMarker")]
#[case::in_a_field("name=AfkMarker other")]
#[case::in_json(r#"{"xname":"AfkMarker"}"#)]
#[case::between_underscores("user_AfkMarker_joined")]
#[case::behind_a_longer_word("NotAfkMarker, but AfkMarker")]
#[case::overlapping("AfkMarkerAfkMarker AfkMarker")]
#[tokio::test(start_paused = true)]
async fn a_logged_name_is_found_as_a_word_of_its_own(#[case] logged: &str) {
    log_capture::install().unwrap();
    tracing::trace!(target: "check_probe", "{logged}");

    // The line says where and how often, never what.
    assert_eq!(
        logs_line("AfkMarker").await,
        "nothing seen is in a log line: FAIL (the name: a secret appeared in the captured logs (check_probe: 1))"
    );
}

#[tokio::test(start_paused = true)]
async fn a_logged_token_is_found_inside_a_longer_text_and_the_result_is_to_run_it_again() {
    log_capture::install().unwrap();
    tracing::debug!(target: "check_probe", "x{NEW_ACCESS}y");
    tracing::debug!(target: "check_probe", "id{XID}, {NEW_ACCESS}");

    let lines = run_whole(&Scripted::default(), BedrockClient::Android)
        .await
        .lines;

    let at = lines.len() - 3;
    assert_eq!(
        lines[at],
        "nothing seen is in a log line: FAIL (a secret appeared in the captured logs (check_probe: 1); a secret appeared in the captured logs (check_probe: 2))"
    );
    assert_eq!(lines[at + 1..], RUN_IT_AGAIN);
}

// --- The slowest run ----------------------------------------------------------

/// Someone who approves in the last seconds: the sign-in is polled every 5 s.
fn approved_at_the_end(delay: Duration) -> Scripted {
    Scripted {
        poll: Box::new(|before| {
            Ok(if before < 95 {
                PollOutcome::Pending
            } else {
                PollOutcome::Authorized(tokens(ACCESS, REFRESH))
            })
        }),
        delay,
        ..Scripted::default()
    }
}

#[tokio::test(start_paused = true)]
async fn the_slowest_run_ends_in_time_and_says_its_result() {
    let begun = Instant::now();

    let lines = run_whole(
        &approved_at_the_end(Duration::from_secs(60)),
        BedrockClient::Android,
    )
    .await
    .lines;

    assert_eq!(begun.elapsed(), BOUND);
    let at = lines.len() - 4;
    assert_eq!(
        lines[at..],
        [
            "the whole check: FAIL (not done within 9 min 30 s)",
            "nothing seen is in a log line: pass",
            RUN_IT_AGAIN[0],
            RUN_IT_AGAIN[1],
        ]
    );
    // nextest ends a test after 10 minutes (`.config/nextest.toml`).
    assert!(BOUND + Duration::from_secs(20) <= Duration::from_mins(10));
}

#[tokio::test(start_paused = true)]
async fn an_approval_in_the_last_seconds_still_gets_through() {
    let begun = Instant::now();

    let lines = result(
        &approved_at_the_end(Duration::from_secs(5)),
        BedrockClient::Android,
    )
    .await;

    assert_eq!(
        begun.elapsed(),
        Duration::from_mins(8) + Duration::from_secs(25)
    );
    assert_eq!(
        lines,
        ["RESULT: PASS. This account gets through, and no player was made for it."]
    );
}

#[rstest]
#[case::xbox(
    || ended(Endpoint::XstsPlayFab, BedrockSessionError::Xbox(XboxRefusal::ChildAccount)),
    &["Minecraft session: FAIL (xsts playfab: Xbox Live refused the account: a child's account must be added to a Microsoft family)"]
)]
#[case::a_known_code(
    || at_playfab(known("PlayerCreationDisabled")),
    &["Minecraft session: FAIL (playfab login: service code PlayerCreationDisabled)"]
)]
#[case::another_code(
    || at_playfab(Rule::AnotherCode { status: 400, number: Some(1499) }),
    &["Minecraft session: FAIL (playfab login: another code 1499, status 400)"]
)]
#[case::another_code_without_a_number(
    || at_playfab(Rule::AnotherCode { status: 400, number: None }),
    &["Minecraft session: FAIL (playfab login: another code, status 400)"]
)]
#[case::behind_playfab(
    || at(Endpoint::BedrockSession, Rule::Status(403)),
    &[
        "player at PlayFab: yes, and not a new one",
        "Minecraft session: FAIL (bedrock session: status 403)",
    ]
)]
#[case::no_answer_behind_playfab(
    || ended(Endpoint::BedrockSession, Failure::TimedOut),
    &[
        "player at PlayFab: yes, and not a new one",
        "Minecraft session: FAIL (bedrock session: Microsoft didn't answer in time)",
    ]
)]
#[tokio::test(start_paused = true)]
async fn a_refused_session_is_named_by_a_fixed_text(
    #[case] error: fn() -> BedrockSessionFailure,
    #[case] expected: &[&str],
) {
    let report = run(&refusing(error)).await;

    assert!(report.gravest.is_some());
    let lines = lines(&report);
    assert_eq!(lines[..2], SIGNED_IN);
    assert_eq!(lines[2..], *expected);
}

/// Five requests are behind the line of a session, and none of these failures
/// says by itself which one it was.
#[rstest]
#[tokio::test(start_paused = true)]
async fn a_failure_that_could_be_any_requests_is_said_with_its_name(
    #[values(
        (Endpoint::XboxDevice, "xbox device"),
        (Endpoint::XboxSisu, "xbox sisu"),
        (Endpoint::XstsPlayFab, "xsts playfab"),
        (Endpoint::PlayFabLogin, "playfab login"),
        (Endpoint::BedrockSession, "bedrock session")
    )]
    request: (Endpoint, &str),
    #[values(
        (Failure::Unreachable, "Microsoft's servers can't be reached"),
        (Failure::Certificate, "Microsoft's TLS certificate was refused"),
        (Failure::TimedOut, "Microsoft didn't answer in time"),
        (Failure::RateLimited, "Microsoft is rate limiting the server"),
        (Failure::Unavailable { status: 503 }, "Microsoft answered with server error 503")
    )]
    failure: (Failure, &str),
) {
    let ((endpoint, name), (failure, text)) = (request, failure);

    let report = run(&refusing(move || ended(endpoint, failure.clone()))).await;

    assert_eq!(
        *lines(&report).last().unwrap(),
        format!("Minecraft session: FAIL ({name}: {text})")
    );
}

#[rstest]
#[case::the_start(
    Scripted { start: Box::new(|_| Err(Failure::Unreachable)), ..Scripted::default() },
    "sign-in: FAIL (device code: Microsoft's servers can't be reached)"
)]
#[case::a_poll(
    Scripted { poll: Box::new(|_| Err(Failure::Certificate)), ..Scripted::default() },
    "sign-in: FAIL (poll: Microsoft's TLS certificate was refused)"
)]
#[case::the_refresh(
    Scripted { refresh: Box::new(|_| Err(Failure::TimedOut.into())), ..Scripted::default() },
    "refresh: FAIL (refresh: Microsoft didn't answer in time)"
)]
#[case::a_token(
    Scripted { token: Box::new(|_| Err(Failure::RateLimited.into())), ..Scripted::default() },
    "multiplayer token: FAIL (multiplayer token: Microsoft is rate limiting the server)"
)]
#[tokio::test(start_paused = true)]
async fn so_does_a_failure_at_every_other_step(#[case] scripted: Scripted, #[case] line: &str) {
    let report = run_whole(&scripted, BedrockClient::Android).await;

    assert!(
        report.lines.iter().any(|said| said == line),
        "{:#?}",
        report.lines
    );
}

const fn failure(endpoint: Endpoint, rule: Rule) -> Failure {
    Failure::Unexpected { endpoint, rule }
}

/// A session that ended with an answer that breaks `rule`.
fn at(endpoint: Endpoint, rule: Rule) -> BedrockSessionFailure {
    ended(endpoint, failure(endpoint, rule))
}

fn at_playfab(rule: Rule) -> BedrockSessionFailure {
    at(Endpoint::PlayFabLogin, rule)
}

/// A service's known code.
fn known(code: &str) -> Rule {
    Rule::ServiceCode(ServiceCode::known(code).unwrap())
}

#[tokio::test(start_paused = true)]
async fn each_failure_is_printed_with_its_own_status() {
    let report = run(&Scripted {
        session: Box::new(|before| {
            if before == 0 {
                Ok(session())
            } else {
                Err(ended(
                    Endpoint::XboxSisu,
                    Failure::Unavailable { status: 503 },
                ))
            }
        }),
        token: Box::new(|before| {
            if before == 0 {
                Ok(())
            } else {
                Err(failure(
                    Endpoint::MultiplayerToken,
                    Rule::AnotherCode {
                        status: 403,
                        number: None,
                    },
                )
                .into())
            }
        }),
        ..Scripted::default()
    })
    .await;

    let lines = lines(&report);
    assert_eq!(
        lines[4],
        "the same device once more: FAIL (xbox sisu: Microsoft answered with server error 503)"
    );
    assert_eq!(
        lines[10],
        "a second token from the same session: FAIL (multiplayer token: another code, status 403)"
    );
}

#[rstest]
#[case::declined(|| Ok(PollOutcome::Declined), "sign-in: FAIL (declined)")]
#[case::expired(|| Ok(PollOutcome::Expired), "sign-in: FAIL (the code expired)")]
#[case::never_answered(
    || Ok(PollOutcome::Pending),
    "sign-in: FAIL (no answer by the deadline)"
)]
#[case::a_known_code(
    || Err(failure(Endpoint::Poll, Rule::OAuthCode("invalid_client".parse().unwrap()))),
    "sign-in: FAIL (poll: OAuth code invalid_client)"
)]
#[case::another_code(
    || Err(failure(Endpoint::Poll, Rule::OAuthCode("someones_name".parse().unwrap()))),
    "sign-in: FAIL (poll: another code)"
)]
#[tokio::test(start_paused = true)]
async fn a_sign_in_that_wasnt_approved_ends_the_check(
    #[case] poll: fn() -> Result<PollOutcome, Failure>,
    #[case] line: &str,
) {
    let report = run(&Scripted {
        poll: Box::new(move |_| poll()),
        ..Scripted::default()
    })
    .await;

    assert!(report.gravest.is_some());
    assert_eq!(lines(&report), [line]);
}

#[rstest]
#[case::refused(
    || RefreshError::InvalidGrant,
    "refresh: FAIL (Microsoft refused the refresh token: the account must be linked again)"
)]
#[case::failed(
    || Failure::RateLimited.into(),
    "refresh: FAIL (refresh: Microsoft is rate limiting the server)"
)]
#[tokio::test(start_paused = true)]
async fn a_failed_refresh_ends_the_check(#[case] error: fn() -> RefreshError, #[case] line: &str) {
    let report = run(&Scripted {
        refresh: Box::new(move |_| Err(error())),
        ..Scripted::default()
    })
    .await;

    assert!(report.gravest.is_some());
    assert_eq!(lines(&report), ["sign-in: pass", line]);
}

#[tokio::test(start_paused = true)]
async fn what_fails_the_second_time_is_said_and_the_check_goes_on() {
    let report = run(&Scripted {
        session: Box::new(|before| {
            if before == 0 {
                Ok(session())
            } else {
                Err(ended(Endpoint::XstsPlayFab, Failure::TimedOut))
            }
        }),
        token: Box::new(|before| {
            if before == 0 {
                Ok(())
            } else {
                Err(MultiplayerError::SessionRefused)
            }
        }),
        ..Scripted::default()
    })
    .await;

    assert!(report.gravest.is_some());
    let lines = lines(&report);
    assert_eq!(
        lines[4],
        "the same device once more: FAIL (xsts playfab: Microsoft didn't answer in time)"
    );
    assert_eq!(lines[9], "our check of the whole token: pass");
    assert_eq!(
        lines[10],
        "a second token from the same session: FAIL (Minecraft's services no longer take the session)"
    );
}

#[tokio::test(start_paused = true)]
async fn a_first_token_that_isnt_given_ends_the_check() {
    let report = run(&Scripted {
        token: Box::new(|_| {
            Err(failure(
                Endpoint::MultiplayerToken,
                Rule::AnotherCode {
                    status: 403,
                    number: None,
                },
            )
            .into())
        }),
        ..Scripted::default()
    })
    .await;

    assert!(report.gravest.is_some());
    assert_eq!(
        lines(&report)[5..],
        ["multiplayer token: FAIL (multiplayer token: another code, status 403)"]
    );
}

#[rstest]
#[case::another_key(
    json!({ "cpk": "AAAA" }),
    1,
    "its key is ours: no",
    Some("our check of the whole token: FAIL (the multiplayer token is for another key)")
)]
#[case::a_modern_name(
    json!({ "xname": "AfkMarker Name#1234" }),
    2,
    "its name: 16 to 32; a # in it: yes; only letters, digits and spaces: no; our reader takes it: yes",
    None
)]
#[case::another_alphabet(
    json!({ "xname": "ÄfkMärker" }),
    2,
    "its name: 15 characters or fewer; a # in it: no; only letters, digits and spaces: no; our reader takes it: yes",
    None
)]
#[case::a_long_name(
    json!({ "xname": "AfkMarker Name that has more than 32" }),
    2,
    "its name: over 32; a # in it: no; only letters, digits and spaces: yes; our reader takes it: no",
    None
)]
#[case::no_name(json!({ "xname": null }), 2, "its name: none", None)]
#[case::another_id(
    json!({ "xid": "02535498765432101" }),
    3,
    "its Xbox ID: our reader takes it: no",
    Some("our check of the whole token: FAIL (the multiplayer token's `xid` is malformed)")
)]
#[case::an_earlier_end(
    json!({ "exp": 1_700_000_000 + 2 * 3_600 }),
    0,
    "multiplayer token: pass, good for about 4 h; its own end: about 2 h earlier",
    None
)]
#[case::a_later_end(
    json!({ "exp": 1_700_000_000 + 4 * 3_600 + 20 * 60 }),
    0,
    "multiplayer token: pass, good for about 4 h; its own end: about 20 min later",
    None
)]
#[case::no_end(
    json!({ "exp": null }),
    0,
    "multiplayer token: pass, good for about 4 h; its own end: none",
    Some("our check of the whole token: FAIL (the multiplayer token has no `exp`)")
)]
#[tokio::test(start_paused = true)]
async fn each_fact_about_the_token_is_said_by_a_fixed_text(
    #[case] claims: Value,
    #[case] at: usize,
    #[case] line: &str,
    #[case] refused: Option<&str>,
) {
    let report = run(&Scripted {
        claims,
        ..Scripted::default()
    })
    .await;

    let lines = lines(&report);
    assert_eq!(lines[5 + at], line);
    assert_eq!(report.gravest, refused.map(|_| Says::RunAgain));
    assert_eq!(
        lines[9],
        refused.unwrap_or("our check of the whole token: pass")
    );
}

#[rstest]
#[case::minutes(Duration::from_mins(52), "about 50 min")]
#[case::almost_nothing(Duration::from_secs(70), "about 0 min")]
#[case::the_last_in_minutes(Duration::from_mins(89), "about 90 min")]
#[case::the_first_in_hours(Duration::from_mins(90), "about 2 h")]
#[case::hours(Duration::from_mins(4 * 60 + 29), "about 4 h")]
#[case::a_day(Duration::from_hours(24), "about 24 h")]
fn a_time_is_rounded(#[case] duration: Duration, #[case] text: &str) {
    assert_eq!(about(duration), text);
}

#[rstest]
#[case::nothing_said(None, Some(BedrockClient::Android))]
#[case::androids(Some("android"), Some(BedrockClient::Android))]
#[case::the_switchs(Some("nintendo"), Some(BedrockClient::Nintendo))]
#[case::empty(Some(""), None)]
#[case::an_id(Some("0000000048183522"), None)]
#[case::another_case(Some("Android"), None)]
fn only_two_of_the_games_apps_can_be_chosen(
    #[case] choice: Option<&str>,
    #[case] app: Option<BedrockClient>,
) {
    assert_eq!(client(choice).ok(), app);
}

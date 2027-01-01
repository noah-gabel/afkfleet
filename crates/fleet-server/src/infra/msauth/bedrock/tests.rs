//! The Bedrock adapter against the Java adapter's local fake: what each
//! request holds, what each answer means, and that no value of the chain
//! reaches a log. Nothing here calls a real service.

use std::collections::HashMap;

use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use fleet_core::time::add;
use fleet_testkit::log_capture;
use fleet_testkit::system::ManualClock;
use rstest::rstest;
use serde_json::{Value, json};
use uuid::Uuid;

use super::super::tests::{
    Fake, Reply, Seen, after, device_answer, oauth_error, quick, secret, start, token_answer,
    within,
};
use super::super::{FAILED, oauth::SCOPE};
use super::*;
use crate::ports::bedrock_auth::{DeviceKey, PlayerFingerprint};
use crate::ports::msauth::{MAX_ANSWER_BYTES, XboxRefusal};
use core::time::Duration;

const FLOW: &str = "/oauth20_connect.srf";
const TOKEN: &str = "/oauth20_token.srf";
const XSTS_PATH: &str = "/xsts/authorize";
const PLAYFAB_PATH: &str = "/Client/LoginWithXbox";
const SESSION_PATH: &str = "/api/v1.0/session/start";
const MULTIPLAYER_PATH: &str = "/api/v1.0/multiplayer/session/start";

// Every value of the chain, invented. Each is a marker no log may hold.
const ACCESS: &str = "afkfleet-bedrock-access-token";
const REFRESH: &str = "afkfleet-bedrock-refresh-token";
const FLOW_CODE: &str = "afkfleet-bedrock-device-code";
const DEVICE: &str = "afkfleet-bedrock-device-token";
const USER: &str = "afkfleet-bedrock-user-token";
const TITLE: &str = "afkfleet-bedrock-title-token";
const OTHER: &str = "afkfleet-bedrock-unused-token";
const XSTS: &str = "afkfleet-bedrock-xsts-token";
const USER_HASH: &str = "7351234598761234";
const TICKET: &str = "afkfleet-bedrock-playfab-ticket";
const PLAYER: &str = "AF1EE7B3D50C4A21";
/// Values with the form of a service's code: an Xbox ID, and a gamertag of one
/// word.
const XBOX_ID: &str = "2535412345678901";
const GAMERTAG: &str = "AfkMarkerName";
const MINECRAFT: &str = "afkfleet-bedrock-session-token";
const SIGNED: &str = "afkfleet-bedrock-signed.multiplayer.token";
const DEVICE_ID: Uuid = Uuid::from_u128(0x5e2d_8c1b_9a7f_4e3d_8c6b_5a4f_3e2d_1c0b);
const DEVICE_NUMBER: [u8; DeviceKey::LEN] = [0x5a; DeviceKey::LEN];
const PUBLIC_KEY: [u8; LoginPublicKey::LEN] = [0xa5; LoginPublicKey::LEN];

/// One of the chain's six requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Device,
    Sisu,
    Xsts,
    PlayFab,
    Session,
    Multiplayer,
}

impl Step {
    const ALL: [Self; 6] = [
        Self::Device,
        Self::Sisu,
        Self::Xsts,
        Self::PlayFab,
        Self::Session,
        Self::Multiplayer,
    ];

    const fn path(self) -> &'static str {
        match self {
            Self::Device => DEVICE_PATH,
            Self::Sisu => SISU_PATH,
            Self::Xsts => XSTS_PATH,
            Self::PlayFab => PLAYFAB_PATH,
            Self::Session => SESSION_PATH,
            Self::Multiplayer => MULTIPLAYER_PATH,
        }
    }

    const fn endpoint(self) -> Endpoint {
        match self {
            Self::Device => Endpoint::XboxDevice,
            Self::Sisu => Endpoint::XboxSisu,
            Self::Xsts => Endpoint::XstsPlayFab,
            Self::PlayFab => Endpoint::PlayFabLogin,
            Self::Session => Endpoint::BedrockSession,
            Self::Multiplayer => Endpoint::MultiplayerToken,
        }
    }

    /// What the real service answers, as the libraries read it.
    fn good(self) -> Value {
        let until = |claims: Value, token: &str| {
            json!({
                "IssueInstant": "2023-11-14T22:13:20Z",
                "NotAfter": "2023-11-28T22:13:20Z",
                "Token": token,
                "DisplayClaims": claims,
            })
        };
        match self {
            Self::Device => until(json!({ "xdi": { "did": "F5", "dcs": "0" } }), DEVICE),
            Self::Sisu => json!({
                "DeviceToken": DEVICE,
                "TitleToken": until(json!({ "xti": { "tid": "1" } }), TITLE),
                "UserToken": until(json!({ "xui": [{ "uhs": USER_HASH }] }), USER),
                "AuthorizationToken": until(
                    json!({ "xui": [{ "gtg": "AfkBot1", "xid": "1", "uhs": USER_HASH }] }),
                    OTHER,
                ),
                "WebPage": "https://sisu.xboxlive.com/client/v32/default/view/index.html",
                "Sandbox": "RETAIL",
                "UseModernGamertag": true,
            }),
            Self::Xsts => until(json!({ "xui": [{ "uhs": USER_HASH }] }), XSTS),
            Self::PlayFab => json!({
                "code": 200,
                "status": "OK",
                "data": {
                    "SessionTicket": TICKET,
                    "PlayFabId": PLAYER,
                    "NewlyCreated": false,
                    "EntityToken": { "EntityToken": OTHER },
                },
            }),
            Self::Session => json!({
                "result": {
                    "authorizationHeader": format!("MCToken {MINECRAFT}"),
                    "validUntil": "2023-11-15T22:13:20.123Z",
                    "treatments": ["mc-one"],
                },
            }),
            Self::Multiplayer => json!({
                "result": {
                    "issuedAt": "2023-11-14T22:13:20Z",
                    "signedToken": SIGNED,
                    "validUntil": "2023-11-15T04:13:20Z",
                },
            }),
        }
    }
}

/// Why the chain ended, whichever call it ended in.
#[derive(Debug, PartialEq, Eq)]
enum ChainError {
    Session(BedrockSessionFailure),
    Multiplayer(MultiplayerError),
}

impl ChainError {
    /// The failure behind it, which most tests look at.
    fn failure(self) -> Failure {
        match self {
            Self::Session(BedrockSessionFailure {
                error: BedrockSessionError::Failed(failure),
                ..
            })
            | Self::Multiplayer(MultiplayerError::Failed(failure)) => failure,
            other => panic!("not a failure: {other:?}"),
        }
    }

    /// Why no session was started.
    fn session(self) -> BedrockSessionError {
        match self {
            Self::Session(failure) => failure.error,
            Self::Multiplayer(error) => panic!("there was a session: {error:?}"),
        }
    }

    /// The request it names.
    const fn endpoint(&self) -> Endpoint {
        match self {
            Self::Session(failure) => failure.endpoint,
            Self::Multiplayer(_) => Endpoint::MultiplayerToken,
        }
    }
}

fn adapter(fake: &Fake, timeouts: Timeouts, clock: &ManualClock) -> ReqwestBedrockAuth {
    adapter_as(BedrockClient::Android, fake, timeouts, clock)
}

fn adapter_as(
    app: BedrockClient,
    fake: &Fake,
    timeouts: Timeouts,
    clock: &ManualClock,
) -> ReqwestBedrockAuth {
    ReqwestBedrockAuth::with_endpoints(
        app,
        Endpoints::at(&fake.base()),
        timeouts,
        Arc::new(clock.clone()),
    )
    .unwrap()
}

fn device() -> BedrockDevice {
    BedrockDevice {
        key: DeviceKey::try_from(DEVICE_NUMBER.as_slice()).unwrap(),
        id: DeviceId::try_from(DEVICE_ID).unwrap(),
    }
}

/// The whole chain: a session, and one connection's token with it.
async fn chain(adapter: &ReqwestBedrockAuth) -> Result<SignedToken, ChainError> {
    let access = MsAccessToken::try_from(secret(ACCESS)).unwrap();
    let session = adapter
        .bedrock_session(&access, &device())
        .await
        .map_err(ChainError::Session)?;
    adapter
        .multiplayer_token(&session, &LoginPublicKey::new(PUBLIC_KEY))
        .await
        .map_err(ChainError::Multiplayer)
}

/// Scripts the good answers of every step before `step`.
fn script_until(fake: &Fake, step: Step) {
    for before in Step::ALL.into_iter().take_while(|before| *before != step) {
        fake.answer(before.path(), 200, &before.good().to_string());
    }
}

/// Runs the chain with good answers up to `step`, which gets `reply`; the
/// error it ends in, which must name `step`, and the paths that were asked.
async fn ending_at(step: Step, reply: Reply) -> (ChainError, Vec<String>) {
    ending_at_within(step, reply, quick()).await
}

async fn ending_at_within(
    step: Step,
    reply: Reply,
    timeouts: Timeouts,
) -> (ChainError, Vec<String>) {
    let fake = Fake::start().await;
    script_until(&fake, step);
    fake.reply(step.path(), reply);
    let clock = ManualClock::new(start());
    let error = within(chain(&adapter(&fake, timeouts, &clock)))
        .await
        .unwrap_err();
    assert_eq!(error.endpoint(), step.endpoint(), "{error:?}");
    (error, fake.paths())
}

fn paths_through(step: Step) -> Vec<String> {
    let mut paths: Vec<String> = Step::ALL
        .into_iter()
        .take_while(|before| *before != step)
        .map(|before| before.path().to_owned())
        .collect();
    paths.push(step.path().to_owned());
    paths
}

fn unexpected(step: Step, rule: Rule) -> Failure {
    Failure::Unexpected {
        endpoint: step.endpoint(),
        rule,
    }
}

async fn whole_chain(app: BedrockClient) -> (Vec<Seen>, SignedToken) {
    let fake = Fake::start().await;
    for step in Step::ALL {
        fake.answer(step.path(), 200, &step.good().to_string());
    }
    let clock = ManualClock::new(start());
    let token = chain(&adapter_as(app, &fake, quick(), &clock))
        .await
        .unwrap();
    (fake.seen(), token)
}

// --- Microsoft's sign-in ---------------------------------------------------

#[tokio::test]
async fn a_bedrock_flow_and_its_refresh_ask_as_the_games_android_app() {
    let fake = Fake::start().await;
    fake.answer(FLOW, 200, &device_answer(FLOW_CODE, "B7X4KDLQ"));
    fake.answer(TOKEN, 400, &oauth_error("authorization_pending"));
    fake.answer(TOKEN, 200, &token_answer(ACCESS, REFRESH));
    let clock = ManualClock::new(start());
    let adapter = adapter(&fake, quick(), &clock);

    let flow = adapter.start_device_flow().await.unwrap();
    let outcome = adapter.poll(&flow.code).await.unwrap();
    let sent = RefreshToken::try_from(secret("invented-old-refresh")).unwrap();
    let tokens = adapter.refresh(&sent).await.unwrap();

    assert_eq!(flow.expires_at, after(900));
    assert!(matches!(outcome, PollOutcome::Pending), "{outcome:?}");
    assert_eq!(tokens.access.expose_secret(), ACCESS);
    assert_eq!(tokens.refresh.expose_secret(), REFRESH);
    let seen = fake.seen();
    let form = |pairs: &[(&str, &str)]| -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    };
    assert_eq!(fake.paths(), [FLOW, TOKEN, TOKEN]);
    assert_eq!(
        seen[0].form(),
        form(&[
            ("scope", SCOPE),
            ("client_id", "0000000048183522"),
            ("response_type", "device_code"),
        ])
    );
    assert_eq!(seen[1].query.as_deref(), Some("client_id=0000000048183522"));
    assert_eq!(
        seen[1].form(),
        form(&[
            ("client_id", "0000000048183522"),
            ("device_code", FLOW_CODE),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
        ])
    );
    assert_eq!(
        seen[2].form(),
        form(&[
            ("scope", SCOPE),
            ("client_id", "0000000048183522"),
            ("grant_type", "refresh_token"),
            ("refresh_token", "invented-old-refresh"),
        ])
    );
}

#[tokio::test]
async fn a_refused_refresh_token_means_linking_again() {
    let fake = Fake::start().await;
    fake.answer(TOKEN, 400, &oauth_error("invalid_grant"));
    let clock = ManualClock::new(start());
    let sent = RefreshToken::try_from(secret(REFRESH)).unwrap();

    let error = adapter(&fake, quick(), &clock)
        .refresh(&sent)
        .await
        .unwrap_err();

    assert_eq!(error, RefreshError::InvalidGrant);
}

// --- What each request holds -----------------------------------------------

#[tokio::test]
async fn the_whole_chain_gives_a_multiplayer_token() {
    let (seen, token) = whole_chain(BedrockClient::Android).await;

    assert_eq!(token.token.expose_secret(), SIGNED);
    assert_eq!(token.valid_until, after(6 * 3_600));
    let paths: Vec<&str> = seen.iter().map(|seen| seen.path.as_str()).collect();
    assert_eq!(paths, Step::ALL.map(Step::path));
    for request in &seen {
        assert_eq!(request.method, "POST");
        assert_eq!(request.query, None);
        assert_eq!(request.header("content-type"), "application/json");
        assert_eq!(request.header("accept"), "application/json");
        assert!(!request.headers.contains_key("user-agent"));
    }
    let proof = seen[0].json()["Properties"]["ProofKey"].clone();
    assert_eq!(
        seen[0].json(),
        json!({
            "Properties": {
                "DeviceType": "Android",
                "Id": "{5e2d8c1b-9a7f-4e3d-8c6b-5a4f3e2d1c0b}",
                "AuthMethod": "ProofOfPossession",
                "ProofKey": {
                    "kty": "EC", "alg": "ES256", "crv": "P-256", "use": "sig",
                    "x": proof["x"], "y": proof["y"],
                },
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        })
    );
    assert_eq!(
        seen[1].json(),
        json!({
            "Sandbox": "RETAIL",
            "UseModernGamertag": true,
            "AppId": "0000000048183522",
            "AccessToken": format!("t={ACCESS}"),
            "DeviceToken": DEVICE,
            "ProofKey": proof,
            "RelyingParty": "https://multiplayer.minecraft.net/",
        })
    );
    assert_eq!(
        seen[2].json(),
        json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "DeviceToken": DEVICE,
                "UserTokens": [USER],
                "TitleToken": TITLE,
            },
            "RelyingParty": "https://b980a380.minecraft.playfabapi.com/",
            "TokenType": "JWT",
        })
    );
    assert_eq!(
        seen[3].json(),
        json!({
            "CreateAccount": false,
            "InfoRequestParameters": {
                "GetPlayerProfile": true,
                "GetUserAccountInfo": true,
            },
            "TitleId": "20CA2",
            "XboxToken": format!("XBL3.0 x={USER_HASH};{XSTS}"),
        })
    );
    assert_eq!(
        seen[4].json(),
        json!({
            "device": {
                "applicationType": "MinecraftPE",
                "gameVersion": "1.26.70",
                "id": "5e2d8c1b9a7f4e3d8c6b5a4f3e2d1c0b",
                "memory": 34_359_738_368_u64,
                "hardwareMemoryTier": 5,
                "platform": "Windows10",
                "playFabTitleId": "20CA2",
                "storePlatform": "uwp.store",
                "type": "Windows10",
            },
            "user": {
                "language": "en",
                "regionCode": "US",
                "languageCode": "en-US",
                "tokenType": "PlayFab",
                "token": TICKET,
            },
        })
    );
    assert_eq!(
        seen[5].json(),
        json!({ "publicKey": STANDARD.encode(PUBLIC_KEY) })
    );
    assert_eq!(
        seen[5].header("authorization"),
        format!("MCToken {MINECRAFT}")
    );
}

#[tokio::test]
async fn only_the_two_xbox_authentications_name_a_contract_version() {
    let (seen, _) = whole_chain(BedrockClient::Android).await;

    let versions: Vec<Option<&str>> = seen
        .iter()
        .map(|request| {
            request
                .headers
                .get("x-xbl-contract-version")
                .map(|version| version.to_str().unwrap())
        })
        .collect();
    assert_eq!(versions, [Some("1"), None, Some("1"), None, None, None]);
}

#[tokio::test]
async fn the_first_two_requests_are_signed_with_the_devices_key_and_no_other_is() {
    let (seen, _) = whole_chain(BedrockClient::Android).await;

    let proof = seen[0].json()["Properties"]["ProofKey"].clone();
    let mut point = vec![4];
    for coordinate in ["x", "y"] {
        point.extend(
            URL_SAFE_NO_PAD
                .decode(proof[coordinate].as_str().unwrap())
                .unwrap(),
        );
    }
    let key = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point);
    for request in &seen[..2] {
        let header = STANDARD.decode(request.header("signature")).unwrap();
        let (time, signature) = header.split_at(12);
        // 2023-11-14 22:13:20 UTC, the server's clock, in Windows' count.
        assert_eq!(time[..4], [0, 0, 0, 1]);
        assert_eq!(time[4..], 133_444_736_000_000_000_i64.to_be_bytes());
        let mut signed = vec![0, 0, 0, 1, 0];
        signed.extend(&time[4..]);
        signed.extend(b"\0POST\0");
        signed.extend(request.path.as_bytes());
        signed.extend(b"\0\0");
        signed.extend(&request.body);
        signed.push(0);
        key.verify(&signed, signature).unwrap();
    }
    for request in &seen[2..] {
        assert!(!request.headers.contains_key("signature"));
    }
}

#[tokio::test]
async fn each_step_sends_only_its_own_secrets() {
    let (seen, _) = whole_chain(BedrockClient::Android).await;

    let all = [
        ACCESS, DEVICE, USER, TITLE, OTHER, XSTS, USER_HASH, TICKET, PLAYER, MINECRAFT, SIGNED,
    ];
    let sent: Vec<Vec<&str>> = seen
        .iter()
        .map(|request| {
            let text = format!(
                "{} {:?} {}",
                request.path,
                request
                    .headers
                    .iter()
                    .map(|(name, value)| format!("{name}: {}", value.to_str().unwrap()))
                    .collect::<Vec<_>>(),
                String::from_utf8(request.body.clone()).unwrap()
            );
            for key in [
                STANDARD.encode(DEVICE_NUMBER),
                URL_SAFE_NO_PAD.encode(DEVICE_NUMBER),
                "5a5a5a5a".to_owned(),
            ] {
                assert!(!text.contains(&key), "the device's key is in {text}");
            }
            all.into_iter()
                .filter(|value| text.contains(value))
                .collect()
        })
        .collect();

    assert_eq!(
        sent,
        [
            vec![],
            vec![ACCESS, DEVICE],
            vec![DEVICE, USER, TITLE],
            vec![XSTS, USER_HASH],
            vec![TICKET],
            vec![MINECRAFT],
        ]
    );
}

#[tokio::test]
async fn the_playfab_login_never_asks_for_a_new_player() {
    for app in [BedrockClient::Android, BedrockClient::Nintendo] {
        let (seen, _) = whole_chain(app).await;

        assert_eq!(seen[3].path, PLAYFAB_PATH);
        assert_eq!(seen[3].json()["CreateAccount"], false);
    }
}

#[tokio::test]
async fn the_nintendo_app_is_named_with_its_device() {
    let (seen, _) = whole_chain(BedrockClient::Nintendo).await;

    let device = seen[0].json()["Properties"].clone();
    assert_eq!(device["DeviceType"], "Nintendo");
    assert_eq!(device["Version"], "0.0.0");
    assert_eq!(
        device["SerialNumber"],
        "{5e2d8c1b-9a7f-4e3d-8c6b-5a4f3e2d1c0b}"
    );
    assert_eq!(seen[1].json()["AppId"], "00000000441cc96b");
}

// --- Where each request goes -----------------------------------------------

#[test]
fn every_request_goes_to_a_host_written_here() {
    let endpoints = Endpoints::services();

    assert_eq!(
        endpoints,
        Endpoints {
            device_code: "https://login.live.com/oauth20_connect.srf".to_owned(),
            token: "https://login.live.com/oauth20_token.srf".to_owned(),
            device: "https://device.auth.xboxlive.com/device/authenticate".to_owned(),
            sisu: "https://sisu.xboxlive.com/authorize".to_owned(),
            xsts: "https://xsts.auth.xboxlive.com/xsts/authorize".to_owned(),
            playfab: "https://20ca2.playfabapi.com/Client/LoginWithXbox".to_owned(),
            session:
                "https://authorization.franchise.minecraft-services.net/api/v1.0/session/start"
                    .to_owned(),
            multiplayer:
                "https://authorization.franchise.minecraft-services.net/api/v1.0/multiplayer/session/start"
                    .to_owned(),
        }
    );
}

#[tokio::test]
async fn no_answer_changes_where_the_next_request_goes() {
    let elsewhere = Fake::start().await;
    let fake = Fake::start().await;
    for step in Step::ALL {
        let mut answer = step.good();
        let object = answer.as_object_mut().unwrap();
        for field in [
            "serviceUri",
            "ServiceUrl",
            "Redirect",
            "RedirectUrl",
            "WebPage",
            "playfabTitleUri",
        ] {
            object.insert(field.to_owned(), json!(elsewhere.base()));
        }
        fake.answer(step.path(), 200, &answer.to_string());
    }
    let clock = ManualClock::new(start());

    chain(&adapter(&fake, quick(), &clock)).await.unwrap();

    assert_eq!(fake.paths(), Step::ALL.map(Step::path));
    assert_eq!(elsewhere.paths(), Vec::<String>::new());
}

#[rstest]
#[tokio::test]
async fn a_redirect_is_never_followed_at_any_step(
    #[values(
        Step::Device,
        Step::Sisu,
        Step::Xsts,
        Step::PlayFab,
        Step::Session,
        Step::Multiplayer
    )]
    step: Step,
) {
    let (error, paths) = ending_at(step, Reply::RedirectTo("/elsewhere")).await;

    assert_eq!(error.failure(), unexpected(step, Rule::Status(302)));
    assert_eq!(paths, paths_through(step));
}

#[test]
fn the_production_adapter_builds_without_network() {
    let adapter =
        ReqwestBedrockAuth::new(BedrockClient::Android, Arc::new(ManualClock::new(start())))
            .unwrap();

    assert_eq!(adapter.endpoints, Endpoints::services());
    assert_eq!(adapter.timeouts, Timeouts::MICROSOFT);
    assert_eq!(format!("{adapter:?}"), "ReqwestBedrockAuth { .. }");
}

#[tokio::test]
async fn the_production_client_refuses_plain_http() {
    let fake = Fake::start().await;
    script_until(&fake, Step::Multiplayer);
    let adapter = ReqwestBedrockAuth {
        endpoints: Endpoints::at(&fake.base()),
        ..ReqwestBedrockAuth::new(BedrockClient::Android, Arc::new(ManualClock::new(start())))
            .unwrap()
    };

    let result = chain(&adapter).await;

    assert!(result.is_err(), "{result:?}");
    assert_eq!(fake.paths(), Vec::<String>::new());
}

// --- What each answer means ------------------------------------------------

#[rstest]
#[case::a_missing_page(404, |step| unexpected(step, Rule::Status(404)))]
#[case::rate_limited(429, |_| Failure::RateLimited)]
#[case::down(503, |_| Failure::Unavailable { status: 503 })]
#[case::another_success(204, |step| unexpected(step, Rule::Status(204)))]
#[tokio::test]
async fn each_steps_error_status_is_named_with_its_step(
    #[case] status: u16,
    #[case] failure: fn(Step) -> Failure,
    #[values(
        Step::Device,
        Step::Sisu,
        Step::Xsts,
        Step::PlayFab,
        Step::Session,
        Step::Multiplayer
    )]
    step: Step,
) {
    let (error, paths) = ending_at(step, Reply::Answer(status, String::new())).await;

    assert_eq!(error.failure(), failure(step));
    assert_eq!(paths, paths_through(step));
}

#[rstest]
#[tokio::test]
async fn each_step_refuses_a_body_that_isnt_its_json(
    #[values(
        Step::Device,
        Step::Sisu,
        Step::Xsts,
        Step::PlayFab,
        Step::Session,
        Step::Multiplayer
    )]
    step: Step,
    #[values("", "<html>", "[1]", "7")] body: &str,
) {
    let (error, _) = ending_at(step, Reply::Answer(200, body.to_owned())).await;

    assert_eq!(error.failure(), unexpected(step, Rule::NotJson));
}

#[rstest]
#[tokio::test]
async fn each_step_refuses_a_body_over_the_cap(
    #[values(
        Step::Device,
        Step::Sisu,
        Step::Xsts,
        Step::PlayFab,
        Step::Session,
        Step::Multiplayer
    )]
    step: Step,
) {
    let (error, _) = ending_at(step, Reply::Answer(200, " ".repeat(MAX_ANSWER_BYTES + 1))).await;

    assert_eq!(error.failure(), unexpected(step, Rule::BodyTooLarge));
}

#[rstest]
#[case::the_device_token(Step::Device, "/Token", "Token")]
#[case::the_users_answer(Step::Sisu, "/UserToken", "UserToken")]
#[case::the_users_token(Step::Sisu, "/UserToken/Token", "Token")]
#[case::the_titles_answer(Step::Sisu, "/TitleToken", "TitleToken")]
#[case::the_titles_token(Step::Sisu, "/TitleToken/Token", "Token")]
#[case::the_xsts_token(Step::Xsts, "/Token", "Token")]
#[case::the_claims(Step::Xsts, "/DisplayClaims", "uhs")]
#[case::the_users(Step::Xsts, "/DisplayClaims/xui", "uhs")]
#[case::the_user_hash(Step::Xsts, "/DisplayClaims/xui/0/uhs", "uhs")]
#[case::playfabs_data(Step::PlayFab, "/data", "SessionTicket")]
#[case::the_ticket(Step::PlayFab, "/data/SessionTicket", "SessionTicket")]
#[case::the_player(Step::PlayFab, "/data/PlayFabId", "PlayFabId")]
#[case::the_sessions_result(Step::Session, "/result", "result")]
#[case::the_header(Step::Session, "/result/authorizationHeader", "authorizationHeader")]
#[case::the_sessions_end(Step::Session, "/result/validUntil", "validUntil")]
#[case::the_tokens_result(Step::Multiplayer, "/result", "result")]
#[case::the_signed_token(Step::Multiplayer, "/result/signedToken", "signedToken")]
#[case::the_tokens_end(Step::Multiplayer, "/result/validUntil", "validUntil")]
#[tokio::test]
async fn each_step_refuses_a_missing_field(
    #[case] step: Step,
    #[case] pointer: &str,
    #[case] field: &'static str,
) {
    let mut answer = step.good();
    let (parent, name) = pointer.rsplit_once('/').unwrap();
    answer
        .pointer_mut(parent)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove(name)
        .unwrap();

    let (error, _) = ending_at(step, Reply::Answer(200, answer.to_string())).await;

    assert_eq!(error.failure(), unexpected(step, Rule::Missing(field)));
}

#[rstest]
#[case::the_device_token(Step::Device, "/Token", "two words", Rule::Malformed("Token"))]
#[case::the_users_token(Step::Sisu, "/UserToken/Token", "", Rule::Malformed("Token"))]
#[case::the_xsts_token(Step::Xsts, "/Token", "a\nb", Rule::Malformed("Token"))]
#[case::the_user_hash(Step::Xsts, "/DisplayClaims/xui/0/uhs", "1;x", Rule::Malformed("uhs"))]
#[case::the_ticket(
    Step::PlayFab,
    "/data/SessionTicket",
    "é",
    Rule::Malformed("SessionTicket")
)]
#[case::no_players_id(Step::PlayFab, "/data/PlayFabId", "", Rule::Malformed("PlayFabId"))]
#[case::no_id_of_a_player(
    Step::PlayFab,
    "/data/PlayFabId",
    "AF1E E7B3",
    Rule::Malformed("PlayFabId")
)]
#[case::another_scheme(
    Step::Session,
    "/result/authorizationHeader",
    "Bearer x",
    Rule::Malformed("authorizationHeader")
)]
#[case::no_date(
    Step::Session,
    "/result/validUntil",
    "tomorrow",
    Rule::Malformed("validUntil")
)]
#[case::an_end_too_soon(
    Step::Session,
    "/result/validUntil",
    "2023-11-14T22:14:19Z",
    Rule::OutOfRange("validUntil")
)]
#[case::the_signed_token(
    Step::Multiplayer,
    "/result/signedToken",
    "a b",
    Rule::Malformed("signedToken")
)]
#[case::the_tokens_end(
    Step::Multiplayer,
    "/result/validUntil",
    "1700000000",
    Rule::Malformed("validUntil")
)]
#[tokio::test]
async fn each_step_refuses_a_field_of_another_shape(
    #[case] step: Step,
    #[case] pointer: &str,
    #[case] value: &str,
    #[case] rule: Rule,
) {
    let mut answer = step.good();
    *answer.pointer_mut(pointer).unwrap() = json!(value);

    let (error, _) = ending_at(step, Reply::Answer(200, answer.to_string())).await;

    assert_eq!(error.failure(), unexpected(step, rule));
}

#[tokio::test]
async fn a_session_with_a_minute_left_is_taken_as_the_service_dates_it() {
    let fake = Fake::start().await;
    script_until(&fake, Step::Session);
    let mut answer = Step::Session.good();
    // Another offset than UTC's: the moment counts, not the text.
    *answer.pointer_mut("/result/validUntil").unwrap() = json!("2023-11-15T00:14:20.000+02:00");
    fake.answer(SESSION_PATH, 200, &answer.to_string());
    let clock = ManualClock::new(start());
    let access = MsAccessToken::try_from(secret(ACCESS)).unwrap();

    let session = adapter(&fake, quick(), &clock)
        .bedrock_session(&access, &device())
        .await
        .unwrap();

    assert_eq!(session.expires_at, add(start(), Duration::from_secs(60)));
}

// --- Refusals --------------------------------------------------------------

#[rstest]
#[case::banned("2148916227", XboxRefusal::Banned)]
#[case::no_profile("2148916233", XboxRefusal::NoXboxProfile)]
#[case::country("2148916235", XboxRefusal::CountryUnavailable)]
#[case::adult("2148916236", XboxRefusal::AdultVerification)]
#[case::adult_too("2148916237", XboxRefusal::AdultVerification)]
#[case::child("2148916238", XboxRefusal::ChildAccount)]
#[tokio::test]
async fn an_xbox_refusal_is_read_from_the_header_and_from_the_body(
    #[case] code: &'static str,
    #[case] refusal: XboxRefusal,
    #[values(Step::Sisu, Step::Xsts)] step: Step,
) {
    let expected = BedrockSessionError::Xbox(refusal);

    let (error, paths) = ending_at(step, Reply::Refuse(401, code, String::new())).await;
    assert_eq!(error.session(), expected);
    assert_eq!(paths, paths_through(step));

    let body = format!(r#"{{"Identity":"0","XErr":{code},"Message":""}}"#);
    let (error, _) = ending_at(step, Reply::Answer(403, body)).await;
    assert_eq!(error.session(), expected);
}

#[rstest]
#[tokio::test]
async fn an_xbox_code_nobody_knows_is_a_failure_that_may_pass(
    #[values(Step::Device, Step::Sisu, Step::Xsts)] step: Step,
) {
    let (error, _) = ending_at(step, Reply::Refuse(401, "2148916262", String::new())).await;

    assert_eq!(
        error.failure(),
        unexpected(step, Rule::XboxCode(2_148_916_262))
    );
}

#[tokio::test]
async fn a_refused_device_says_nothing_about_the_account() {
    let (error, _) = ending_at(
        Step::Device,
        Reply::Refuse(401, "2148916227", String::new()),
    )
    .await;

    assert_eq!(
        error.failure(),
        unexpected(Step::Device, Rule::XboxCode(2_148_916_227))
    );
}

#[rstest]
#[tokio::test]
async fn a_code_beside_a_rate_limit_or_a_fault_isnt_read(
    #[values(Step::Device, Step::Sisu, Step::Xsts)] step: Step,
) {
    let (error, _) = ending_at(step, Reply::Refuse(429, "2148916227", String::new())).await;
    assert_eq!(error.failure(), Failure::RateLimited);

    let (error, _) = ending_at(step, Reply::Refuse(503, "2148916227", String::new())).await;
    assert_eq!(error.failure(), Failure::Unavailable { status: 503 });
}

#[rstest]
#[case::a_text("not a number")]
#[case::too_large("4294967296")]
#[tokio::test]
async fn an_xbox_code_that_isnt_one_leaves_the_status(#[case] code: &'static str) {
    let (error, _) = ending_at(
        Step::Sisu,
        Reply::Refuse(401, code, r#"{"XErr":"text"}"#.to_owned()),
    )
    .await;

    assert_eq!(error.failure(), unexpected(Step::Sisu, Rule::Status(401)));
}

#[rstest]
#[case::as_playfab_writes_it(
    r#"{"code":400,"status":"BadRequest","error":"AccountNotFound","errorCode":1001,"errorMessage":"User not found"}"#
)]
#[case::by_its_number(r#"{"error":"NamedAnew","errorCode":1001}"#)]
#[case::by_its_name(r#"{"error":"AccountNotFound"}"#)]
#[tokio::test]
async fn an_account_without_a_player_is_told_apart(#[case] body: &str) {
    let (error, paths) = ending_at(Step::PlayFab, Reply::Answer(400, body.to_owned())).await;

    assert_eq!(error.session(), BedrockSessionError::NoPlayer);
    assert_eq!(paths, paths_through(Step::PlayFab));
}

/// `PlayFab` says of both never to try again, so whoever asks must be able to
/// tell them from a fault that passes.
#[rstest]
#[case::banned(
    r#"{"code":403,"status":"Forbidden","error":"AccountBanned","errorCode":1002,"errorMessage":"The account is banned"}"#,
    BedrockSessionError::Banned
)]
#[case::banned_by_its_number(
    r#"{"error":"NamedAnew","errorCode":1002}"#,
    BedrockSessionError::Banned
)]
#[case::banned_by_its_name(r#"{"error":"AccountBanned"}"#, BedrockSessionError::Banned)]
#[case::deleted(
    r#"{"code":400,"status":"BadRequest","error":"AccountDeleted","errorCode":1322}"#,
    BedrockSessionError::Deleted
)]
#[case::deleted_by_its_number(r#"{"errorCode":1322}"#, BedrockSessionError::Deleted)]
#[case::deleted_by_its_name(r#"{"error":"AccountDeleted"}"#, BedrockSessionError::Deleted)]
#[tokio::test]
async fn a_banned_and_a_deleted_player_are_told_apart(
    #[case] body: &str,
    #[case] expected: BedrockSessionError,
    #[values(400, 401, 403)] status: u16,
) {
    let (error, paths) = ending_at(Step::PlayFab, Reply::Answer(status, body.to_owned())).await;

    assert_eq!(error.session(), expected);
    assert_eq!(paths, paths_through(Step::PlayFab));
}

/// What the account is refused for is `PlayFab`'s word about its own player.
/// The same words from Minecraft's services, which nobody documents, and from
/// a `PlayFab` that's rate limiting or broken, refuse no account.
#[rstest]
#[case::the_session(Step::Session, 403)]
#[case::the_token(Step::Multiplayer, 403)]
#[case::a_rate_limit(Step::PlayFab, 429)]
#[case::a_broken_service(Step::PlayFab, 503)]
#[tokio::test]
async fn only_playfabs_own_refusal_says_that_a_player_is_banned(
    #[case] step: Step,
    #[case] status: u16,
    #[values("AccountBanned", "AccountDeleted", "AccountNotFound")] word: &str,
) {
    let body = format!(r#"{{"code":"{word}","error":"{word}","errorCode":1002}}"#);

    let (error, _) = ending_at(step, Reply::Answer(status, body)).await;

    let _: Failure = error.failure();
}

#[rstest]
#[case::playfabs(
    Step::PlayFab,
    r#"{"code":403,"error":"XboxInaccessible","errorCode":1339}"#,
    "XboxInaccessible"
)]
#[case::the_sessions(
    Step::Session,
    r#"{"namespace":"auth","code":"NotAuthorized","message":"text"}"#,
    "NotAuthorized"
)]
#[case::the_tokens(
    Step::Multiplayer,
    r#"{"code":"ServiceUnavailable"}"#,
    "ServiceUnavailable"
)]
#[tokio::test]
async fn a_known_error_of_a_service_is_a_failure_that_names_it(
    #[case] step: Step,
    #[case] body: &str,
    #[case] code: &str,
) {
    let (error, _) = ending_at(step, Reply::Answer(403, body.to_owned())).await;

    let failure = error.failure();
    let Failure::Unexpected {
        endpoint,
        rule: Rule::ServiceCode(named),
    } = failure
    else {
        panic!("no known code: {failure}");
    };
    assert_eq!((endpoint, named.as_str()), (step.endpoint(), code));
}

#[rstest]
#[case::playfabs(
    Step::PlayFab,
    r#"{"error":"someone@example.com isn't known","errorCode":1499}"#,
    Some(1499)
)]
#[case::playfabs_by_its_number_alone(Step::PlayFab, r#"{"errorCode":4294967295}"#, Some(u32::MAX))]
#[case::playfabs_with_a_codes_form(Step::PlayFab, r#"{"error":"AF1EE7B3D50C4A21"}"#, None)]
#[case::the_sessions(Step::Session, r#"{"code":"a token: abc.def.ghi"}"#, None)]
#[case::the_tokens(Step::Multiplayer, r#"{"code":"Forbidden","errorCode":7}"#, None)]
#[case::an_empty_one(Step::Multiplayer, r#"{"code":""}"#, None)]
#[tokio::test]
async fn a_service_code_nobody_knows_leaves_only_its_number(
    #[case] step: Step,
    #[case] body: &str,
    #[case] number: Option<u32>,
) {
    let (error, _) = ending_at(step, Reply::Answer(403, body.to_owned())).await;

    let rule = Rule::AnotherCode {
        status: 403,
        number,
    };
    assert_eq!(error.failure(), unexpected(step, rule));
}

#[rstest]
#[case::playfabs_number(Step::PlayFab, r#"{"error":7,"errorCode":"x"}"#)]
// An Xbox ID's length: no code has it.
#[case::a_number_too_long(Step::PlayFab, r#"{"errorCode":2535498765432101}"#)]
#[case::just_too_long(Step::PlayFab, r#"{"errorCode":4294967296}"#)]
#[case::the_sessions_number(Step::Session, r#"{"code":7}"#)]
#[case::the_tokens_answer_without_one(Step::Multiplayer, r#"{"message":"text"}"#)]
#[tokio::test]
async fn an_error_without_a_service_code_leaves_the_status(#[case] step: Step, #[case] body: &str) {
    let (error, _) = ending_at(step, Reply::Answer(403, body.to_owned())).await;

    assert_eq!(error.failure(), unexpected(step, Rule::Status(403)));
}

#[tokio::test]
async fn a_refused_minecraft_session_is_told_from_a_fault() {
    let (error, _) = ending_at(
        Step::Multiplayer,
        Reply::Answer(401, r#"{"code":"Unauthorized"}"#.to_owned()),
    )
    .await;

    assert_eq!(
        error,
        ChainError::Multiplayer(MultiplayerError::SessionRefused)
    );
}

// --- Bounds ----------------------------------------------------------------

#[rstest]
#[tokio::test]
async fn each_step_times_out(
    #[values(
        Step::Device,
        Step::Sisu,
        Step::Xsts,
        Step::PlayFab,
        Step::Session,
        Step::Multiplayer
    )]
    step: Step,
) {
    let timeouts = Timeouts {
        request: Duration::from_millis(250),
        ..quick()
    };

    let (error, paths) = ending_at_within(step, Reply::Hang, timeouts).await;

    assert_eq!(error.failure(), Failure::TimedOut);
    assert_eq!(paths, paths_through(step));
}

#[rstest]
#[tokio::test]
async fn the_whole_session_and_the_tokens_call_have_bounds_of_their_own(
    #[values(Step::Xsts, Step::Multiplayer)] step: Step,
) {
    let bound = Duration::from_millis(500);
    let timeouts = match step {
        Step::Multiplayer => Timeouts {
            call: bound,
            ..quick()
        },
        _ => Timeouts {
            session: bound,
            ..quick()
        },
    };

    let (error, _) = ending_at_within(step, Reply::Hang, timeouts).await;

    assert_eq!(error.failure(), Failure::TimedOut);
}

// --- A new player ------------------------------------------------------------

/// The SHA-256 of `PLAYER`, worked out elsewhere.
fn fingerprint() -> PlayerFingerprint {
    PlayerFingerprint::from([
        0x1d, 0x84, 0x4f, 0x97, 0x4f, 0x30, 0xc2, 0xba, 0x9a, 0xae, 0xca, 0x6c, 0xc6, 0x3d, 0xdb,
        0x7d, 0x4f, 0x5f, 0xa0, 0x4a, 0x25, 0x4f, 0xb8, 0xcb, 0xbe, 0x92, 0xbb, 0x98, 0xe6, 0xc8,
        0x75, 0x91,
    ])
}

/// `PlayFab`'s good answer with `said` as its `NewlyCreated`; without one for
/// `None`.
fn playfab_saying(said: Option<Value>) -> String {
    let mut answer = Step::PlayFab.good();
    let data = answer["data"].as_object_mut().unwrap();
    data.remove("NewlyCreated");
    if let Some(said) = said {
        data.insert("NewlyCreated".to_owned(), said);
    }
    answer.to_string()
}

/// The login never asks for one; only the answer can tell that none was made.
/// Whatever it says, it ends no login that went through.
#[rstest]
#[case::none(Some(json!(false)), Some(false))]
#[case::one(Some(json!(true)), Some(true))]
#[case::nothing_said(None, None)]
#[case::null(Some(json!(null)), None)]
#[case::another_shape(Some(json!("true")), None)]
#[tokio::test]
async fn what_playfab_says_of_a_new_player_comes_with_the_session_and_with_its_failure(
    #[case] said: Option<Value>,
    #[case] new_player: Option<bool>,
) {
    let fake = Fake::start().await;
    for (status, body) in [
        (200, Step::Session.good().to_string()),
        (503, String::new()),
    ] {
        script_until(&fake, Step::PlayFab);
        fake.answer(PLAYFAB_PATH, 200, &playfab_saying(said.clone()));
        fake.answer(SESSION_PATH, status, &body);
    }
    let adapter = adapter(&fake, quick(), &ManualClock::new(start()));
    let access = MsAccessToken::try_from(secret(ACCESS)).unwrap();

    let session = adapter.bedrock_session(&access, &device()).await.unwrap();
    assert_eq!(session.new_player, new_player);
    assert_eq!(session.player, Some(fingerprint()));

    let failure = adapter
        .bedrock_session(&access, &device())
        .await
        .unwrap_err();
    assert_eq!(failure.new_player, new_player);
    assert_eq!(failure.player, Some(fingerprint()));
    assert_eq!(failure.endpoint, Endpoint::BedrockSession);
}

/// The title and the stored fingerprints stand together: every linked
/// account's record holds its player's under this title (ADR-0072, L17). If
/// this fails because the title moved, or because a fingerprint is made in
/// another way, each of those accounts would be refused at its next login.
#[test]
fn the_title_and_a_players_fingerprint_stay_as_the_records_have_them() {
    assert_eq!(PLAYFAB_TITLE, "20CA2");
    let login = super::super::answers::Answer {
        status: 200,
        xerr: None,
        body: Step::PlayFab.good().to_string().into_bytes().into(),
    };

    let login = answers::playfab(&login).ok().unwrap();

    assert_eq!(login.player, fingerprint());
}

#[rstest]
#[tokio::test]
async fn a_failure_up_to_playfab_says_nothing_of_a_new_player(
    #[values(Step::Device, Step::Xsts, Step::PlayFab)] step: Step,
) {
    let (error, _) = ending_at(step, Reply::Answer(400, step.good().to_string())).await;

    let ChainError::Session(failure) = error else {
        panic!("there was a session: {error:?}");
    };
    assert_eq!(failure.new_player, None);
    assert_eq!(failure.player, None);
}

// --- Redaction -------------------------------------------------------------

#[test]
fn the_sessions_header_is_marked_so_that_nothing_prints_it() {
    let header = SessionHeader::try_from(secret(&format!("MCToken {MINECRAFT}"))).unwrap();

    let value = authorization(&header).unwrap();

    assert_eq!(value, format!("MCToken {MINECRAFT}").as_str());
    assert_eq!(format!("{value:?}"), "Sensitive");
}

#[tokio::test]
async fn no_value_of_the_chain_reaches_a_log_at_any_level() {
    log_capture::install().unwrap();
    let fake = Fake::start().await;
    let clock = ManualClock::new(start());
    let adapter = adapter(&fake, quick(), &clock);

    // The sign-in, and the whole chain.
    fake.answer(FLOW, 200, &device_answer(FLOW_CODE, "REDACT34"));
    fake.answer(TOKEN, 200, &token_answer(ACCESS, REFRESH));
    let flow = adapter.start_device_flow().await.unwrap();
    adapter.poll(&flow.code).await.unwrap();
    for step in Step::ALL {
        fake.answer(step.path(), 200, &step.good().to_string());
    }
    chain(&adapter).await.unwrap();

    // Every step failing with a body and requests that hold the values.
    let mut errors = Vec::new();
    for step in Step::ALL {
        for (status, body) in [
            (200, format!("not json {}", step.good())),
            (403, step.good().to_string()),
            (
                403,
                json!({ "error": SIGNED, "code": MINECRAFT, "errorMessage": PLAYER }).to_string(),
            ),
            // Values that have a code's form, as a player's ID, an Xbox ID
            // and a name without spaces do.
            (403, json!({ "error": PLAYER, "code": PLAYER }).to_string()),
            (
                400,
                json!({ "error": XBOX_ID, "code": XBOX_ID }).to_string(),
            ),
            (
                404,
                json!({ "error": GAMERTAG, "code": GAMERTAG }).to_string(),
            ),
            (
                400,
                json!({ "errorCode": XBOX_ID.parse::<u64>().unwrap() }).to_string(),
            ),
            (503, step.good().to_string()),
        ] {
            script_until(&fake, step);
            fake.answer(step.path(), status, &body);
            errors.push(chain(&adapter).await.unwrap_err());
        }
    }

    // The capture works: the failures' lines are there.
    assert!(log_capture::count("fleet_server::infra::msauth", FAILED) >= errors.len());
    let shown = format!("{errors:?} {:?} {:?} {adapter:?}", device(), flow);
    // The ID's fingerprint as the beginning of each way to write it.
    let [hex, upper, numbers, base64] = ["1d844f97", "1D844F97", "29, 132, 79", "HYRPl08w"];
    assert_eq!(&STANDARD.encode(fingerprint().as_bytes())[..8], base64);
    for value in [
        ACCESS,
        REFRESH,
        FLOW_CODE,
        "REDACT34",
        DEVICE,
        USER,
        TITLE,
        OTHER,
        XSTS,
        USER_HASH,
        TICKET,
        PLAYER,
        XBOX_ID,
        GAMERTAG,
        MINECRAFT,
        SIGNED,
        "5e2d8c1b-9a7f-4e3d-8c6b-5a4f3e2d1c0b",
        "5e2d8c1b9a7f4e3d8c6b5a4f3e2d1c0b",
        &STANDARD.encode(DEVICE_NUMBER),
        &STANDARD.encode(PUBLIC_KEY),
        hex,
        upper,
        numbers,
        base64,
    ] {
        log_capture::check_absent(value).unwrap();
        assert!(!shown.contains(value), "an error or a Debug shows {value}");
    }
}

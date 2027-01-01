//! The Bedrock chain's requests and answers as JSON.
//!
//! The requests are `MinecraftAuth`'s at `440023fcd79e`, the way spike S7
//! measured, but for one: the login at `PlayFab` never asks for a new
//! player. The answers keep only the fields the chain needs, all optional,
//! as [`wire`](super::super::wire)'s. None of these types has a `Debug`: they
//! never reach a log.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::super::wire::{DisplayClaims, WireSecret};
use super::signing::ProofKey;

/// Xbox Live's request for a device token.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct DeviceRequest<'a> {
    pub(super) properties: DeviceProperties<'a>,
    pub(super) relying_party: &'static str,
    pub(super) token_type: &'static str,
}

/// Its properties: the device, and the public key it proves itself with.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct DeviceProperties<'a> {
    pub(super) device_type: &'static str,
    pub(super) id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) serial_number: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) version: Option<&'static str>,
    pub(super) auth_method: &'static str,
    pub(super) proof_key: &'a ProofKey,
}

/// Xbox Live's request to sign the account in to the game (SISU).
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct SisuRequest<'a> {
    pub(super) sandbox: &'static str,
    pub(super) use_modern_gamertag: bool,
    pub(super) app_id: &'static str,
    pub(super) access_token: &'a str,
    pub(super) device_token: &'a str,
    pub(super) proof_key: &'a ProofKey,
    pub(super) relying_party: &'static str,
}

/// Xbox Live's request for a token `PlayFab` takes (XSTS).
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct XstsRequest<'a> {
    pub(super) properties: XstsProperties<'a>,
    pub(super) relying_party: &'static str,
    pub(super) token_type: &'static str,
}

/// Its properties: the three tokens the steps before gave.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct XstsProperties<'a> {
    pub(super) sandbox_id: &'static str,
    pub(super) device_token: &'a str,
    pub(super) user_tokens: [&'a str; 1],
    pub(super) title_token: &'a str,
}

/// `PlayFab`'s login with an Xbox identity.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct PlayFabRequest<'a> {
    /// Always false: an account that never started the game has no player,
    /// and a sign-in here doesn't make it one.
    pub(super) create_account: bool,
    pub(super) info_request_parameters: PlayFabInfo,
    pub(super) title_id: &'static str,
    pub(super) xbox_token: &'a str,
}

/// What `PlayFab` is asked to answer beside the login. Nothing reads it; the
/// game asks for it.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct PlayFabInfo {
    pub(super) get_player_profile: bool,
    pub(super) get_user_account_info: bool,
}

/// The request for a session at Minecraft's services.
#[derive(Serialize)]
pub(super) struct SessionRequest<'a> {
    pub(super) device: SessionDevice<'a>,
    pub(super) user: SessionUser<'a>,
}

/// The device it says it comes from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SessionDevice<'a> {
    pub(super) application_type: &'static str,
    pub(super) game_version: &'static str,
    pub(super) id: &'a str,
    pub(super) memory: u64,
    pub(super) hardware_memory_tier: u8,
    pub(super) platform: &'static str,
    pub(super) play_fab_title_id: &'static str,
    pub(super) store_platform: &'static str,
    #[serde(rename = "type")]
    pub(super) kind: &'static str,
}

/// Whose session it is: `PlayFab`'s ticket.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SessionUser<'a> {
    pub(super) language: &'static str,
    pub(super) region_code: &'static str,
    pub(super) language_code: &'static str,
    pub(super) token_type: &'static str,
    pub(super) token: &'a str,
}

/// The request for a multiplayer token.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MultiplayerRequest<'a> {
    pub(super) public_key: &'a str,
}

/// An Xbox answer of which only the token is used.
#[derive(Deserialize)]
pub(super) struct XboxToken {
    #[serde(rename = "Token")]
    pub(super) token: Option<WireSecret>,
}

/// The sign-in's answer. Its third token, for another service, isn't used.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct SisuAnswer {
    pub(super) user_token: Option<XboxToken>,
    pub(super) title_token: Option<XboxToken>,
}

/// XSTS's answer.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct XstsAnswer {
    pub(super) token: Option<WireSecret>,
    pub(super) display_claims: Option<DisplayClaims>,
}

/// `PlayFab`'s answer.
#[derive(Deserialize)]
pub(super) struct PlayFabAnswer {
    pub(super) data: Option<PlayFabData>,
}

/// What's in it.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct PlayFabData {
    pub(super) session_ticket: Option<WireSecret>,
    /// The ID of the account's player.
    pub(super) play_fab_id: Option<String>,
    /// Yes or no. Any JSON at all, since a login that went through doesn't
    /// end over it.
    #[serde(default)]
    pub(super) newly_created: Value,
}

/// `PlayFab`'s error: its name and its number say the same.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PlayFabError {
    pub(super) error: Option<String>,
    pub(super) error_code: Option<u32>,
}

/// An answer of Minecraft's services.
#[derive(Deserialize)]
pub(super) struct ServiceAnswer<T> {
    pub(super) result: Option<T>,
}

/// A started session.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SessionResult {
    pub(super) authorization_header: Option<WireSecret>,
    pub(super) valid_until: Option<String>,
}

/// A signed multiplayer token.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MultiplayerResult {
    pub(super) signed_token: Option<WireSecret>,
    pub(super) valid_until: Option<String>,
}

/// An error of Minecraft's services.
#[derive(Deserialize)]
pub(super) struct ServiceError {
    pub(super) code: Option<String>,
}

//! The bots' and modes' commands (Plan.md P11.9; ADR-0020, U32, U34, S73): the
//! reads the bot screens show, the bot's writes (its server, its mode, its
//! lifecycle calls), and its chat: the history, a line, and a command.

use fleet_api_types::app::{BotCommandResponse, BotLifecycleAct, BotRunAct, CommandError};
use fleet_api_types::bots::{BotModeRequest, BotPage, BotPatchRequest, BotResponse};
use fleet_api_types::chat::{ChatCommandRequest, ChatPage, ChatSendRequest, ChatSendResponse};
use fleet_api_types::modes::ModePage;
use fleet_api_types::screen::BotScreenResponse;
use fleet_api_types::{BotId, ModeId, SafeInt};

use super::Managed;

#[tauri::command]
pub(crate) async fn bots(
    state: Managed<'_>,
    before: Option<BotId>,
    limit: Option<u32>,
) -> Result<BotPage, CommandError> {
    state.bots(before, limit).await
}

#[tauri::command]
pub(crate) async fn bot(state: Managed<'_>, id: BotId) -> Result<BotResponse, CommandError> {
    state.bot(id).await
}

#[tauri::command]
pub(crate) async fn modes(
    state: Managed<'_>,
    before: Option<ModeId>,
    limit: Option<u32>,
) -> Result<ModePage, CommandError> {
    state.modes(before, limit).await
}

#[tauri::command]
pub(crate) async fn patch_bot(
    state: Managed<'_>,
    id: BotId,
    request: BotPatchRequest,
) -> Result<BotResponse, CommandError> {
    state.patch_bot(id, request).await
}

#[tauri::command]
pub(crate) async fn set_bot_mode(
    state: Managed<'_>,
    id: BotId,
    request: BotModeRequest,
) -> Result<BotResponse, CommandError> {
    state.set_bot_mode(id, request).await
}

/// `set_bot_running`: the bot should run, or be stopped. One command for both, as
/// `send_bot_lifecycle` is for its three: each command more makes the frame in which
/// Tauri builds its context larger, and clippy has a limit for it (ADR-0079).
#[tauri::command]
pub(crate) async fn set_bot_running(
    state: Managed<'_>,
    id: BotId,
    act: BotRunAct,
) -> Result<BotResponse, CommandError> {
    state.set_bot_running(id, act).await
}

/// `send_bot_lifecycle`: a restart, a reset or a resume, which the answer says
/// what became of (ADR-0020, S73).
#[tauri::command]
pub(crate) async fn send_bot_lifecycle(
    state: Managed<'_>,
    id: BotId,
    act: BotLifecycleAct,
) -> Result<BotCommandResponse, CommandError> {
    state.send_bot_lifecycle(id, act).await
}

#[tauri::command]
pub(crate) async fn bot_chat(
    state: Managed<'_>,
    id: BotId,
    before: Option<SafeInt>,
    limit: Option<u32>,
) -> Result<ChatPage, CommandError> {
    state.bot_chat(id, before, limit).await
}

#[tauri::command]
pub(crate) async fn bot_screen(
    state: Managed<'_>,
    id: BotId,
) -> Result<BotScreenResponse, CommandError> {
    state.bot_screen(id).await
}

#[tauri::command]
pub(crate) async fn send_chat(
    state: Managed<'_>,
    id: BotId,
    request: ChatSendRequest,
) -> Result<ChatSendResponse, CommandError> {
    state.send_chat(id, request).await
}

#[tauri::command]
pub(crate) async fn send_command(
    state: Managed<'_>,
    id: BotId,
    request: ChatCommandRequest,
) -> Result<ChatSendResponse, CommandError> {
    state.send_command(id, request).await
}

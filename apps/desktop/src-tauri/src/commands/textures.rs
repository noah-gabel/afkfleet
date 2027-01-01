//! The live view's textures (P18.9; ADR-0079): the state of them on this PC, the person's answer,
//! the download and its end, a file they pick, and a pack for the page to draw with. No argument
//! and no answer has a path, a file's name or an address: the page can only ask for what
//! [`crate::textures`] does by itself. None of them is about the fleet's server.
//!
//! The five that change something answer how things stand afterwards, a failure included, so each
//! of them succeeds; Tauri asks for a `Result` of every async command that takes the state.

use fleet_api_types::app::{CommandError, TexturePackRequest, TexturesStatus};
use tauri::State;
use tauri::ipc::Response;

use crate::textures::Textures;

/// `textures`: how things stand; see [`Textures::status`].
#[tauri::command]
pub(crate) async fn textures(
    textures: State<'_, Textures>,
) -> Result<TexturesStatus, CommandError> {
    Ok(textures.status().await)
}

/// `answer_textures`: the person's yes or no; see [`Textures::say`].
#[tauri::command]
pub(crate) async fn answer_textures(
    textures: State<'_, Textures>,
    wanted: bool,
) -> Result<TexturesStatus, CommandError> {
    Ok(textures.say(wanted).await)
}

/// `download_textures`: the jar from Mojang; see [`Textures::download`].
#[tauri::command]
pub(crate) async fn download_textures(
    textures: State<'_, Textures>,
) -> Result<TexturesStatus, CommandError> {
    Ok(textures.download().await)
}

/// `cancel_textures_download`: ends the download; see [`Textures::cancel_download`].
#[tauri::command]
pub(crate) async fn cancel_textures_download(
    textures: State<'_, Textures>,
) -> Result<TexturesStatus, CommandError> {
    Ok(textures.cancel_download().await)
}

/// `choose_textures_file`: the jar from a file the person picks; see [`Textures::choose_file`].
#[tauri::command]
pub(crate) async fn choose_textures_file(
    textures: State<'_, Textures>,
) -> Result<TexturesStatus, CommandError> {
    Ok(textures.choose_file().await)
}

/// `texture_pack`: a pack for the request's block states, as raw bytes; see [`Textures::pack`].
#[tauri::command]
pub(crate) async fn texture_pack(
    textures: State<'_, Textures>,
    request: TexturePackRequest,
) -> Result<Response, CommandError> {
    textures.pack(request).await.map(Response::new)
}

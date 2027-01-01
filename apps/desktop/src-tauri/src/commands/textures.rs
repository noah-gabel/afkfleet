//! The live view's textures (P18.9; ADR-0079): the state of them on this PC, what the person wants
//! done about them, and a pack for the page to draw with. No argument and no answer has a path, a
//! file's name or an address: the page can only ask for what [`crate::textures`] does by itself.
//! None of them is about the fleet's server.
//!
//! The first two answer how things stand, a failure included, so they always succeed; Tauri asks
//! for a `Result` of every async command that takes the state.

use fleet_api_types::app::{CommandError, TexturePackRequest, TexturesChange, TexturesStatus};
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

/// `change_textures`: the person's answer, the download and its end, or a file they pick; see
/// [`Textures::change`].
#[tauri::command]
pub(crate) async fn change_textures(
    textures: State<'_, Textures>,
    change: TexturesChange,
) -> Result<TexturesStatus, CommandError> {
    Ok(textures.change(change).await)
}

/// `texture_pack`: a pack for the request's block states, as raw bytes; see [`Textures::pack`].
#[tauri::command]
pub(crate) async fn texture_pack(
    textures: State<'_, Textures>,
    request: TexturePackRequest,
) -> Result<Response, CommandError> {
    textures.pack(request).await.map(Response::new)
}

//! The live events (Plan.md P11.8; ADR-0020, U29, S59): one long-running
//! command whose updates come over a `Channel`; and the watch of the bots'
//! live facts, whose frames come among them (Plan.md P18.7; ADR-0063).

use fleet_api_types::app::{CommandError, LiveUpdateMessage};
use fleet_api_types::facts::{WatchRequest, WatchResponse};
use tauri::ipc::Channel;

use super::Managed;

/// Forwards the session's live events to `updates` until the watch is
/// stopped (by a newer one, a server switch, or `updates` refusing an update,
/// after which it never delivers again: S64), or the session ends
/// (`no_session`), or the server's certificate is refused (`certificate`).
#[tauri::command]
pub(crate) async fn watch_events(
    state: Managed<'_>,
    updates: Channel<LiveUpdateMessage>,
) -> Result<(), CommandError> {
    state.watch_events(updates).await
}

/// Sets the session's whole watch of its bots' live facts, and answers each
/// bot's facts as they're known now. It's a lease: the UI sends it again while
/// it shows them. The `bot_facts` frames come through [`watch_events`].
#[tauri::command]
pub(crate) async fn watch_facts(
    state: Managed<'_>,
    request: WatchRequest,
) -> Result<WatchResponse, CommandError> {
    state.watch_facts(request).await
}

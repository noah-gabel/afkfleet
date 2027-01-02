//! What the app's window tells its live view: that it's out of sight, or
//! gone. The page has no right to ask a window anything (ADR-0081), so the
//! app looks for it.

use fleet_api_types::app::LiveViewEnd;
use tauri::{Runtime, Window, WindowEvent};

use super::Views;

/// What a look at the window needs from it.
pub(crate) trait Sight {
    /// Whether it's minimized: the one way the app's window goes out of
    /// sight, since the app never hides it.
    fn is_minimized(&self) -> tauri::Result<bool>;
}

impl<R: Runtime> Sight for Window<R> {
    fn is_minimized(&self) -> tauri::Result<bool> {
        Self::is_minimized(self)
    }
}

/// Tells `views` what `event` means for them. Windows resizes a window it
/// minimizes or restores, so nothing has to look again and again. A window
/// that doesn't answer counts as seen: then the page goes on as it was.
pub(crate) fn on_window_event(views: &Views, window: &impl Sight, event: &WindowEvent) {
    match event {
        WindowEvent::Resized(_) => views.show(!window.is_minimized().unwrap_or(false)),
        WindowEvent::Destroyed => views.end(LiveViewEnd::Closed),
        _ => {}
    }
}

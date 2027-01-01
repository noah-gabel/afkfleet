//! Windows' own dialog for the jar. Only real-OS wiring, like the app's
//! opener: no test opens a dialog.

use tauri::{AppHandle, Manager as _, Runtime};

use super::{JarPicker, Picked};

/// Windows' dialog over the app's main window, for `.jar` files.
#[derive(Debug)]
pub struct Dialog<R: Runtime>(AppHandle<R>);

impl<R: Runtime> Dialog<R> {
    /// The dialog over the main window of `app`.
    #[must_use]
    pub const fn new(app: AppHandle<R>) -> Self {
        Self(app)
    }
}

impl<R: Runtime> JarPicker for Dialog<R> {
    fn pick(&self) -> Picked<'_> {
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_title("Minecraft client jar")
            .add_filter("Minecraft client", &["jar"]);
        // Over the window, which takes no click until the dialog is closed.
        if let Some(window) = self.0.get_webview_window(crate::MAIN_WINDOW) {
            dialog = dialog.set_parent(&window);
        }
        Box::pin(async move {
            dialog
                .pick_file()
                .await
                .map(|file| file.path().to_path_buf())
        })
    }
}

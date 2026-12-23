//! What the engine does about a server's screen for a script that has no
//! `on_menu_open` (ADR-0052, G5; ADR-0061): closes it, and presses again what
//! the session let go of when it opened.
//!
//! **Each opening is one let-go.** The session names every screen by its
//! opening, counted up ([`ScreenId::opening`]). The engine can meet a screen
//! before its opening is heard, so it keeps the last one whose let-go the
//! script has got over: that one's opening, and any before it, is no news.
//! What was pressed since went down after them.

use fleet_core::script::menu::{Screen, ScreenId, ScreenKind, WindowId};

use super::Turn;

/// Whether `screen` is the server's: any but the bot's own inventory, which
/// only a script opens.
fn is_servers(screen: &Screen) -> bool {
    screen.kind() != ScreenKind::Inventory
}

impl Turn {
    /// Whether the script hasn't heard yet that the session let go of
    /// everything when `screen` opened.
    fn is_news(&self, screen: ScreenId) -> bool {
        self.lasting
            .over
            .is_none_or(|over| screen.opening() > over.opening())
    }

    /// A screen opened, `opened` if the caller says which, and the session
    /// let go of everything: a server's that's open now is closed, and what
    /// the script held is pressed again, also when the screen is gone.
    ///
    /// Nothing is pressed again after the bot's own inventory, which the
    /// script opened itself, and nothing happens at all for an opening that's
    /// no news.
    pub(crate) fn a_screen_opened(&mut self, opened: Option<ScreenId>) {
        if opened.is_some_and(|opened| !self.is_news(opened)) {
            return;
        }
        let held = self.let_go_for_a_screen();
        if opened.is_some() {
            self.lasting.over = opened;
        }
        match self.screen() {
            Some(screen) if is_servers(screen) => {
                self.lasting.over = Some(screen.id());
                // Never refused: a screen is open.
                let _ = self.close_screen();
            }
            Some(_) => return,
            None if opened.is_some_and(|opened| opened.window() == WindowId::INVENTORY) => return,
            None => {}
        }
        self.press_again(&held);
    }

    /// A hook is about to run, or an event came that the script has no hook
    /// for: a server's screen that's open now is closed first, and what the
    /// script held is pressed again, so the hook sees no screen and finds its
    /// hands free. The opening of that screen, heard after, is no news.
    ///
    /// The bot's own inventory is the script's, and stays. At the script's
    /// end nothing is pressed any more.
    pub(crate) fn close_before_a_hook(&mut self) {
        let Some(screen) = self.screen().filter(|screen| is_servers(screen)) else {
            return;
        };
        let screen = screen.id();
        let held = self.let_go_for_a_screen();
        self.lasting.over = Some(screen);
        // Never refused: a screen is open.
        let _ = self.close_screen();
        if !self.stopping {
            self.press_again(&held);
        }
    }

    /// The bot is in another session, which counts its screens from the start.
    pub(crate) const fn in_a_new_session(&mut self) {
        self.lasting.over = None;
    }
}

//! What the engine does about a server's screen for a script that has no
//! `on_menu_open` (ADR-0052, G5; ADR-0061): closes it, and presses again what
//! the session let go of when it opened.
//!
//! **Each opening is one let-go.** The session names every screen by its
//! opening, counted up ([`ScreenId::opening`]). The engine can meet a screen
//! before its opening is heard, so it keeps the last one whose let-go the
//! script has got over: that one's opening, and any before it, is no news.
//! What was pressed since went down after them.
//!
//! **An opening heard late lets go only of what was down when that screen
//! opened.** The session's events and the script's presses go opposite ways,
//! so an opening can be heard when its screen is long gone and the script has
//! pressed since. So whoever performs the script's presses says of each which
//! openings' screens were known to be gone when it was sent
//! ([`Turn::went_down`]): it went down after those, and their openings leave
//! it alone.

use fleet_core::script::Input;
use fleet_core::script::menu::{Screen, ScreenId, ScreenKind, WindowId};

use super::{Down, Turn};
use crate::action::Action;
use crate::instance::Presence;

/// Whether `screen` is the server's: any but the bot's own inventory, which
/// only a script opens.
fn is_servers(screen: &Screen) -> bool {
    screen.kind() != ScreenKind::Inventory
}

impl Turn {
    /// Whether the script hasn't heard yet that the session let go of
    /// everything when `screen` opened.
    const fn is_news(&self, screen: ScreenId) -> bool {
        screen.opening() > self.lasting.over
    }

    /// `screen` is still open: the session didn't take its close, so its
    /// opening is news again.
    pub(crate) const fn not_over(&mut self, screen: ScreenId) {
        if self.lasting.over == screen.opening() {
            self.lasting.over = self.lasting.over.saturating_sub(1);
        }
    }

    /// `input` is pressed: where it went down isn't known yet.
    pub(super) fn pressed_anew(&mut self, input: Input) {
        self.downs.retain(|down| down.input != input);
    }

    /// The session took the press of `input`, which was sent when `after` was
    /// the last opening whose screen was known to be gone.
    pub(crate) fn went_down(&mut self, input: Input, after: u64) {
        self.pressed_anew(input);
        self.downs.push(Down { input, after });
    }

    /// A screen opened, `opened` if the caller says which, and the session
    /// let go of everything: a server's that's open now is closed, and what
    /// the script held is pressed again, also when the screen is gone.
    ///
    /// **A screen that's gone let go only of what was down before it:** what
    /// the script pressed after it stays down.
    ///
    /// Nothing is pressed again after the bot's own inventory, which the
    /// script opened itself, and nothing happens at all for an opening that's
    /// no news.
    pub(crate) fn a_screen_opened(&mut self, opened: Option<ScreenId>) {
        if opened.is_some_and(|opened| !self.is_news(opened)) {
            return;
        }
        if let Some(opened) = opened {
            self.lasting.over = opened.opening();
            if self.screen().is_none() && opened.window() != WindowId::INVENTORY {
                self.a_screen_is_gone(opened);
                return;
            }
        }
        let held = self.let_go_for_a_screen();
        match self.screen() {
            Some(screen) if is_servers(screen) => {
                self.lasting.over = screen.id().opening();
                // Never refused: a screen is open.
                let _ = self.close_screen();
            }
            Some(_) => return,
            None if opened.is_some_and(|opened| opened.window() == WindowId::INVENTORY) => return,
            None => {}
        }
        self.press_again(&held);
    }

    /// `opened` was a screen that's gone by now: what was down when it opened
    /// is pressed again, and what went down after it stands.
    ///
    /// Of a press that isn't known to have gone out after it, nobody can say
    /// for certain that it went down before: the news that the screen was gone
    /// may have crossed it. So if such an input isn't pressed again at once,
    /// it's released, and the session holds nothing the script believes is up.
    /// Between worlds the session takes no release, and whatever puts the bot
    /// into the next one releases everything first.
    fn a_screen_is_gone(&mut self, opened: ScreenId) {
        let (after, before): (Vec<Down>, Vec<Down>) = self
            .downs
            .iter()
            .partition(|down| down.after >= opened.opening());
        let among = |downs: &[Down], input| downs.iter().any(|down| down.input == input);
        let releases = self.presence != Presence::NotInWorld;
        for held in self.let_go_but(|input| among(&after, input)) {
            self.press_again(&[held]);
            if releases && among(&before, held.input) && !self.is_held(held.input) {
                self.actions.push(Action::Release(held.input));
            }
        }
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
        let opening = screen.id().opening();
        let held = self.let_go_for_a_screen();
        self.lasting.over = opening;
        // Never refused: a screen is open.
        let _ = self.close_screen();
        if !self.stopping {
            self.press_again(&held);
        }
    }

    /// The bot is in another session, which counts its screens from the start.
    pub(crate) fn in_a_new_session(&mut self) {
        self.lasting.over = 0;
        self.downs.clear();
    }
}

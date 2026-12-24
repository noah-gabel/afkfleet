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
use fleet_core::script::menu::{Screen, ScreenId, ScreenKind};

use super::{Down, Turn};
use crate::action::Action;
use crate::instance::Presence;

/// Whether `screen` is the server's: any but the bot's own inventory, which
/// only a script opens. **The one rule for it, by the screen's kind:** a
/// server may give a screen of its own the inventory's number, 0, and nothing
/// below refuses it.
///
/// A screen that's gone has no kind any more, and needs none: what the bot's
/// own inventory let go of is known since it opened
/// ([`Instance::inventory_opened`](crate::Instance::inventory_opened)), so
/// whatever the script holds or is owed when a gone screen's opening is heard
/// is judged by when it went down alone.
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
        if let Some(opened) = opened {
            if !self.is_news(opened) {
                return;
            }
            self.lasting.over = opened.opening();
            if self.screen().is_none() {
                self.a_screen_is_gone(opened);
                return;
            }
        }
        let held = self.let_go_for_a_screen();
        let open = self.screen().map(|open| (open.id(), is_servers(open)));
        match open {
            Some((screen, true)) => self.close_for_the_script(screen),
            // The bot's own inventory.
            Some((_, false)) => return,
            None => {}
        }
        self.press_again(&held);
    }

    /// Closes `screen`, a server's that's open now: the script has got over
    /// it.
    fn close_for_the_script(&mut self, screen: ScreenId) {
        self.lasting.over = screen.opening();
        self.lasting.closed = Some(screen);
        // Never refused: a screen is open.
        let _ = self.close_screen();
    }

    /// Whether `screen` is the last server's screen the engine closed for the
    /// script.
    pub(crate) fn closed_for_the_script(&self, screen: ScreenId) -> bool {
        self.lasting.closed == Some(screen)
    }

    /// `opened` was a screen that's gone by now: what was down when it opened
    /// is pressed again, and what went down after it stands.
    ///
    /// Of a press that isn't known to have gone out after it, nobody can say
    /// for certain that it went down before: the news that the screen was gone
    /// may have crossed it. So if such an input isn't pressed again at once,
    /// it's released, and once the session has taken that release it holds
    /// nothing the script believes is up. One it doesn't take, too busy or too
    /// slow to answer, is skipped like any action of a script's and not tried
    /// again: then the input can stay down though the script reads it as up
    /// (ADR-0061).
    ///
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
        let screen = screen.id();
        let held = self.let_go_for_a_screen();
        self.close_for_the_script(screen);
        if !self.stopping {
            self.press_again(&held);
        }
    }

    /// The bot is in another session, which counts its screens from the start.
    pub(crate) const fn in_a_new_session(&mut self) {
        self.lasting.over = 0;
        self.lasting.closed = None;
    }
}

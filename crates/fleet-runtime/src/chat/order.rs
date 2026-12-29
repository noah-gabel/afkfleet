//! [`LineOrder`]: a chat line and the hotbar slot in the bot's hand, in the
//! order one hook or one tick's steps asked for them (Plan.md P18.36; ADR-0065's
//! amendment of 2026-12-27).
//!
//! A server runs a command with the item in the bot's hand. The session keeps
//! a line and a selection in order as they reach it, but a mode's line reaches
//! it through the bot's chat queue, another task, and a selection by itself. So
//! a selection waits here for the lines before it, and each line takes along
//! what it's [`Meant`] for: a later hook doesn't wait for this one's lines, nor
//! does a server that selects a slot by itself, or a proxy that moves the bot to
//! another server.

use fleet_core::mc::{Game, SessionError};
use fleet_core::mode::{HotbarSlot, ModeDefinition};
use tokio::sync::watch;

use super::queue::Queued;

/// What a mode's line is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Meant {
    /// The game the mode saw as it asked for the line. A proxy may move the bot
    /// before the line's turn comes, and the next server has other items in the
    /// same slots (Plan.md P18.37).
    pub(crate) game: Game,
    /// The hotbar slot, if the mode knew it.
    pub(crate) slot: Option<HotbarSlot>,
}

/// What the lines and the selections of one hook, or of one tick's steps, have
/// to do with each other. The next hook starts with a new one.
#[derive(Debug)]
pub(crate) struct LineOrder {
    /// The last line that went into the chat queue.
    line: Option<Queued>,
    /// Why the last selection wasn't made.
    unselected: Option<SessionError>,
    /// What a line asked for now is meant for.
    meant: Meant,
}

impl LineOrder {
    /// The order of a hook, or of a tick's steps, that saw `game` and begins
    /// with `slot` in the bot's hand.
    pub(crate) const fn with(game: Game, slot: Option<HotbarSlot>) -> Self {
        Self {
            line: None,
            unselected: None,
            meant: Meant { game, slot },
        }
    }

    /// `line` went into the chat queue.
    pub(crate) fn queued(&mut self, line: Queued) {
        self.line = Some(line);
    }

    /// Before a selection: waits until the lines asked for before it were sent
    /// or given up, since they're meant for the slot the bot has now.
    ///
    /// It has no timeout of its own: every line is bounded by the session, and
    /// a queue that closes ends them all. The caller drops it where its runner
    /// ends. Cancel-safe: a dropped wait can be waited for again.
    pub(crate) async fn lines_delivered(&mut self) {
        if let Some(line) = &mut self.line {
            line.delivered().await;
            self.line = None;
        }
    }

    /// What became of the selection of `slot`.
    pub(crate) fn selected(&mut self, slot: HotbarSlot, result: Result<(), SessionError>) {
        self.unselected = result.err();
        if result.is_ok() {
            self.meant.slot = Some(slot);
        }
    }

    /// What a line asked for now is meant for: the last slot selected here, else
    /// the one the bot had at the beginning, `None` where nobody knew it.
    pub(crate) const fn meant(&self) -> Meant {
        self.meant
    }

    /// The game all of it is for, the selections too.
    pub(crate) const fn game(&self) -> Game {
        self.meant.game
    }

    /// Why no line may be sent now: the selection it stands behind wasn't
    /// made, so it would go out with another item in the bot's hand.
    pub(crate) const fn refusal(&self) -> Option<SessionError> {
        self.unselected
    }
}

/// Waits until the bot's mode is another one than `definition`, or nobody can
/// change it any more. The change stays unread, for the runner that acts on it.
/// Cancel-safe: an equal mode that was told again is all it may have read.
pub(crate) async fn mode_changed(
    mode: &mut watch::Receiver<ModeDefinition>,
    definition: &ModeDefinition,
) {
    while mode.changed().await.is_ok() {
        let changed = *mode.borrow_and_update() != *definition;
        if changed {
            mode.mark_changed();
            return;
        }
    }
}

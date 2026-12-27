//! [`LineOrder`]: a chat line and the hotbar slot in the bot's hand, in the
//! order one hook or one tick's steps asked for them (Plan.md P18.36; ADR-0065's
//! amendment of 2026-12-27).
//!
//! A server runs a command with the item in the bot's hand. The session keeps
//! a line and a selection in order as they reach it, but a mode's line reaches
//! it through the bot's chat queue, another task, and a selection by itself.

use fleet_core::mc::SessionError;

use super::queue::Queued;

/// What the lines and the selections of one hook, or of one tick's steps, have
/// to do with each other. The next hook starts with a new one.
#[derive(Debug, Default)]
pub(crate) struct LineOrder {
    /// The last line that went into the chat queue.
    line: Option<Queued>,
    /// Why the last selection wasn't made.
    unselected: Option<SessionError>,
}

impl LineOrder {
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

    /// What became of a selection.
    pub(crate) fn selected(&mut self, result: Result<(), SessionError>) {
        self.unselected = result.err();
    }

    /// Why no line may be sent now: the selection it stands behind wasn't
    /// made, so it would go out with another item in the bot's hand.
    pub(crate) const fn refusal(&self) -> Option<SessionError> {
        self.unselected
    }
}

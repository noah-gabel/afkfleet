//! [`ViewReader`]: asks one session for its bot's view, for whoever watches it.

use core::convert::Infallible;
use std::sync::Arc;

use fleet_core::live_view::{Draft, ViewAsk};
use fleet_core::mc::{SessionError, SessionHandle};
use tokio::sync::watch as changes;
use tokio_util::sync::CancellationToken;
use tracing::debug;

use super::{Shared, Turn, VIEW_PACE};

/// One session's reader of the bot's view, run by the bot's actor.
///
/// **However it ends** (its session's end, a panic, its actor's end), dropping it voids what its
/// session made, unless a later reader has taken over.
pub(crate) struct ViewReader {
    shared: Arc<Shared>,
    /// Its number among the bot's readers.
    number: u64,
    /// Hears of a watch that begins or ends, and of a message that was taken.
    changed: changes::Receiver<()>,
    /// Whether the last look failed, so a session that keeps failing is one line of the log.
    failing: bool,
}

impl Drop for ViewReader {
    fn drop(&mut self) {
        let mut slot = self.shared.lock();
        if slot.reader == Some(self.number) {
            slot.reader = None;
            slot.unknown();
        }
    }
}

impl ViewReader {
    pub(super) fn new(shared: Arc<Shared>, number: u64) -> Self {
        let changed = shared.changed.subscribe();
        Self {
            shared,
            number,
            changed,
            failing: false,
        }
    }

    /// Asks `session` until `cancel`, the session's end.
    pub(crate) async fn run<S: SessionHandle>(mut self, session: S, cancel: CancellationToken) {
        tokio::select! {
            biased;
            // Both cancel-safe: a look that loses is dropped, and dropping the reader voids
            // whatever it may have made.
            () = cancel.cancelled() => {}
            never = self.read(&session) => match never {},
        }
    }

    async fn read<S: SessionHandle>(&mut self, session: &S) -> Infallible {
        loop {
            // Seen before the slot is read, so nothing that comes after it is missed.
            self.changed.mark_unchanged();
            let (watch, turn) = {
                let mut slot = self.shared.lock();
                (slot.watches, slot.turn())
            };
            match turn {
                Turn::Rest => {
                    // The sender is in what this holds, so it never closes.
                    let _ = self.changed.changed().await;
                    continue;
                }
                Turn::Wait => {}
                Turn::Ask(ask) => {
                    if let Some(draft) = self.look(session, ask).await {
                        self.made(watch, draft);
                        continue;
                    }
                }
            }
            tokio::time::sleep(VIEW_PACE).await;
        }
    }

    /// One look. Not bounded: the port bounds every session call by a timeout of its own, and the
    /// session's end drops this.
    async fn look<S: SessionHandle>(&mut self, session: &S, ask: ViewAsk) -> Option<Draft> {
        match session.view(ask).await {
            Ok(draft) => {
                self.failing = false;
                draft
            }
            Err(error) => {
                // A session that has ended is no fault.
                if !self.failing && error != SessionError::Closed {
                    debug!(%error, "a watched bot's view can't be read; its picture begins anew");
                }
                self.failing = true;
                let mut slot = self.shared.lock();
                if slot.reader == Some(self.number) {
                    slot.unknown();
                }
                None
            }
        }
    }

    /// Hands on a message made for the watch `number`, unless a later reader took over.
    fn made(&self, number: u64, draft: Draft) {
        let mut slot = self.shared.lock();
        if slot.reader == Some(self.number) {
            slot.made(number, draft);
        }
    }
}

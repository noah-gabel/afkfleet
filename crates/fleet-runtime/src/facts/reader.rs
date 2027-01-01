//! [`FactsReader`]: reads one session's bot for whoever watches it.

use core::convert::Infallible;
use std::sync::Arc;

use fleet_core::live::{LiveFacts, LiveParts};
use fleet_core::mc::{SessionError, SessionHandle};
use tokio::sync::watch as changes;
use tokio_util::sync::CancellationToken;
use tracing::debug;

use super::{FACTS_PACE, FACTS_PATIENCE, Shared};

/// One session's reader of the bot's live facts, run by the bot's actor.
///
/// While someone watches it asks the session for the watched parts, one look
/// at a time, [`FACTS_PACE`] after the last one's answer, or at once when a
/// new watch begins. While nobody does, it waits.
///
/// **However it ends** (its session's end, a panic, its actor's end),
/// dropping it says that nothing of the bot is known, unless a later reader
/// has taken over.
pub(crate) struct FactsReader {
    shared: Arc<Shared>,
    /// Its number among the bot's readers.
    number: u64,
    /// Hears of a watch that begins or ends.
    changed: changes::Receiver<()>,
    /// Whether the last look failed, so a session that keeps failing is one
    /// line of the log.
    failing: bool,
}

impl Drop for FactsReader {
    fn drop(&mut self) {
        let mut slot = self.shared.lock();
        if slot.reader == Some(self.number) {
            slot.reader = None;
            slot.unknown();
        }
    }
}

impl FactsReader {
    pub(super) fn new(shared: Arc<Shared>, number: u64) -> Self {
        let changed = shared.changed.subscribe();
        Self {
            shared,
            number,
            changed,
            failing: false,
        }
    }

    /// Reads `session`'s bot until `cancel`, the session's end.
    pub(crate) async fn run<S: SessionHandle>(mut self, session: S, cancel: CancellationToken) {
        tokio::select! {
            biased;
            // Both cancel-safe: a look that loses is dropped, and dropping the
            // reader says that nothing is known.
            () = cancel.cancelled() => {}
            never = self.read(&session) => match never {},
        }
    }

    async fn read<S: SessionHandle>(&mut self, session: &S) -> Infallible {
        loop {
            // Seen before the watch is read, so none that comes after it is
            // missed.
            self.changed.mark_unchanged();
            let Some((watch, parts)) = self.watched() else {
                // The sender is in what this holds, so it never closes.
                let _ = self.changed.changed().await;
                continue;
            };
            let facts = self.look(session, parts).await;
            self.tell(watch, facts);
            // Cancel-safe: `changed` marks nothing as seen when it loses.
            let _ = tokio::time::timeout(FACTS_PACE, self.changed.changed()).await;
        }
    }

    /// The bot's watch, by its number and parts.
    fn watched(&self) -> Option<(u64, LiveParts)> {
        let slot = self.shared.lock();
        let parts = slot.watched.as_ref()?.parts();
        Some((slot.watches, parts))
    }

    /// One look at the watched parts. A session that fails knows nothing;
    /// while one doesn't answer, whoever watches is told that nothing is
    /// known, and the look stays the only one.
    async fn look<S: SessionHandle>(&mut self, session: &S, parts: LiveParts) -> LiveFacts {
        let mut look = core::pin::pin!(session.facts(parts));
        let seen = loop {
            // Not bounded as a whole: the port bounds every session call by a
            // timeout of its own, and the session's end drops this.
            match tokio::time::timeout(FACTS_PATIENCE, look.as_mut()).await {
                Ok(seen) => break seen,
                // Said again each time, for a watch that came meanwhile; to
                // one that heard it, it's nothing new.
                Err(_) => self.unknown(),
            }
        };
        match seen {
            Ok(facts) => {
                self.failing = false;
                facts
            }
            Err(error) => {
                // A session that has ended is no fault.
                if !self.failing && error != SessionError::Closed {
                    debug!(%error, "a watched bot's facts can't be read; they're not known");
                }
                self.failing = true;
                LiveFacts::new()
            }
        }
    }

    /// Tells the watch `number` what was seen for it, unless a later watch or
    /// a later reader took over.
    fn tell(&self, number: u64, facts: LiveFacts) {
        let mut slot = self.shared.lock();
        if slot.reader != Some(self.number) {
            return;
        }
        if let Some(told) = slot.told(number) {
            told.tell(facts);
        }
    }

    /// Tells whoever watches now that nothing is known.
    fn unknown(&self) {
        let mut slot = self.shared.lock();
        if slot.reader == Some(self.number) {
            slot.unknown();
        }
    }
}

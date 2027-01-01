//! [`ViewWatch`]: one watch of a bot's view, as whoever asked for it reads it.

use core::fmt;
use core::future::poll_fn;
use core::task::{Context, Poll};
use std::sync::Arc;

use fleet_core::live_view::Ticket;

use super::{Shared, ViewNews};

/// A watch of one bot's live view (Plan.md P18.9; ADR-0076). Dropping it ends the watch.
///
/// - **The messages come in order and have to go out in order.** The first one begins a picture:
///   the watched part whole, in as many messages as it takes.
/// - **[`ViewNews::Nothing`]** says that the bot can't be read, and comes at once where there's no
///   session.
/// - **Each needs its fate:** [`sent`](Self::sent) once it went out, [`lost`](Self::lost) if it
///   never will. At most
///   [`MAX_IN_FLIGHT`](fleet_core::live_view::caps::MAX_IN_FLIGHT) may be open: until some are
///   known, no more come.
/// - **A message that isn't taken holds up the next,** which then tells more. So a slow way out
///   makes a view late and never grows a queue.
pub struct ViewWatch {
    shared: Arc<Shared>,
    /// Its number among the bot's watches.
    number: u64,
}

impl Drop for ViewWatch {
    fn drop(&mut self) {
        let ended = {
            let mut slot = self.shared.lock();
            if slot.watches == self.number {
                slot.hand_over();
                slot.watched.take()
            } else {
                None
            }
        };
        if ended.is_some() {
            self.shared.changed.send_replace(());
        }
    }
}

impl ViewWatch {
    pub(super) const fn new(shared: Arc<Shared>, number: u64) -> Self {
        Self { shared, number }
    }

    /// What's next; `None` when the watch has ended: a later one took its place, or the bot
    /// was removed.
    ///
    /// Cancel-safe: a message is taken only when it's returned.
    pub async fn next(&mut self) -> Option<ViewNews> {
        // Unbounded by design: of a bot without a session there's nothing to tell.
        poll_fn(|cx| self.poll_next(cx)).await
    }

    /// [`next`](Self::next), for a caller that polls.
    pub fn poll_next(&mut self, cx: &mut Context<'_>) -> Poll<Option<ViewNews>> {
        let taken = {
            let mut slot = self.shared.lock();
            let Some(watched) = slot.of(self.number) else {
                return Poll::Ready(None);
            };
            let Some(news) = watched.waiting.take() else {
                // Registered under the lock every step takes, so no wake is lost.
                watched.waker = Some(cx.waker().clone());
                return Poll::Pending;
            };
            news
        };
        self.shared.changed.send_replace(());
        Poll::Ready(Some(taken))
    }

    /// The message `ticket` went out, `deflated` to so many bytes: what that saved is the bot's
    /// to send again.
    pub fn sent(&mut self, ticket: Ticket, deflated: usize) {
        let mut slot = self.shared.lock();
        if slot.of(self.number).is_some() {
            slot.sent(ticket, deflated);
        }
    }

    /// The message `ticket` didn't go out and never will, **and neither may any that was taken
    /// after it:** what they told is told again.
    pub fn lost(&mut self, ticket: Ticket) {
        {
            let mut slot = self.shared.lock();
            if slot.of(self.number).is_none() {
                return;
            }
            slot.lost(ticket);
        }
        self.shared.changed.send_replace(());
    }

    /// Somebody needs a picture from its beginning: a viewer that came later, or missed a
    /// message. It comes when the encoder can afford one.
    pub fn anew(&mut self) {
        let mut slot = self.shared.lock();
        if slot.of(self.number).is_some() {
            slot.anew = true;
        }
    }
}

/// Never anything of a picture.
impl fmt::Debug for ViewWatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ViewWatch").finish_non_exhaustive()
    }
}

//! A bot's live view (Plan.md P18.9; ADR-0081): what the bot sees, as the
//! messages of the form `fleet-core` describes, inflated. `Client::open_live_view`
//! asks for one, and a [`LiveView`] is its socket.
//!
//! Its tickets and the access token it opens with never leave the client, as
//! the live events' ([`crate::events`]), and it opens, closes and comes back
//! by the same parts. No message's bytes are ever in a log or a `Debug`: they
//! say where a bot stands (ADR-0063).

mod inflate;
mod policy;
mod socket;
#[cfg(test)]
mod tests;

use core::fmt;
use core::time::Duration;
use std::sync::Arc;

use fleet_api_types::live_view::{LiveViewRefusal, LiveViewStatus};
use fleet_api_types::{BotId, Open};

use crate::error::ClientError;
use crate::session::Core;
use crate::store::SessionStore;
use crate::transport::ReqwestTransport;

/// What asking for a bot's live view answered.
#[derive(Debug)]
pub enum ViewOpening<S: SessionStore> {
    /// There's a place for it: its socket, which hasn't connected yet.
    Opened(LiveView<S>),
    /// There's no view now, for this reason. One this version doesn't know
    /// means "not now".
    Refused(Open<LiveViewRefusal>),
}

/// What a live view says next; see [`LiveView`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewUpdate {
    /// The next message of the picture.
    Message(ViewMessage),
    /// How the view stands now.
    Status(LiveViewStatus),
    /// The socket is down. The next `recv` waits `retry_in`, then connects
    /// again, and a new picture begins.
    Reconnecting {
        /// How long until the next connect: zero for the reconnect the
        /// access token's end asks for.
        retry_in: Duration,
    },
}

/// A message of the form, inflated: at most
/// [`LIVE_VIEW_INFLATED_MAX_BYTES`](fleet_api_types::live_view::LIVE_VIEW_INFLATED_MAX_BYTES).
/// Nothing here reads what's in it.
#[derive(Clone, PartialEq, Eq)]
pub struct ViewMessage(Vec<u8>);

impl ViewMessage {
    /// Its bytes, for whoever draws it.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

/// How many bytes it has; never one of them.
impl fmt::Debug for ViewMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ViewMessage")
            .field("bytes", &self.0.len())
            .finish()
    }
}

/// How a live view is over: every `recv` after says the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewEnd {
    /// Its consumer closed it.
    Closed,
    /// The session it belongs to ended.
    NoSession,
    /// The same person opened a view elsewhere.
    TakenOver,
    /// The person may no longer watch this bot, or it's gone.
    NotAllowed,
    /// The client read so slowly that the server let it go.
    TooSlow,
    /// There's no view any more, for this reason.
    Refused(Open<LiveViewRefusal>),
    /// The client and the server didn't understand each other: a message
    /// that's none, a code this version doesn't know, a refused certificate.
    Failed,
}

/// A bot's live view in a client's session, opened by
/// `Client::open_live_view`.
///
/// Its consumer drives it with [`LiveView::recv`], which connects, reads and
/// reconnects inside; the client spawns nothing for it. The first connect
/// spends the ticket the opening got, and each later one asks for a new one,
/// never taking over from a view that was opened elsewhere meanwhile. Then:
///
/// - **Each message** comes inflated. One that's too large, or no message at
///   all, ends the view.
/// - **How it stands** comes as the server says it.
/// - **An end of the socket** says `Reconnecting` with the wait before the
///   next connect, the live events' own (ADR-0020, S54), wherever only the
///   connection or the server's moment was at fault. Any other is over, and
///   stays so (ADR-0081).
/// - **It's over** at once when the session ends.
///
/// Pings are answered only while `recv` is polled: a consumer that has no
/// room for more stops polling it, and the server lets a view go that reads
/// too slowly. It waits for [`LiveView::session_ended`] meanwhile. `recv` is
/// cancel-safe: a wait, a connect and a frame half read all go on at the next
/// call.
pub struct LiveView<S: SessionStore> {
    view: socket::View<S, ReqwestTransport>,
}

impl<S: SessionStore> LiveView<S> {
    /// Asks for `bot`'s live view in `core`'s session.
    pub(crate) async fn open(
        core: Arc<Core<S, ReqwestTransport>>,
        bot: BotId,
        take_over: bool,
    ) -> Result<ViewOpening<S>, ClientError> {
        Ok(match socket::View::open(core, bot, take_over).await? {
            Ok(view) => ViewOpening::Opened(Self { view }),
            Err(why) => ViewOpening::Refused(why),
        })
    }

    /// The next update: connects, reads and reconnects inside. Cancel-safe.
    ///
    /// # Errors
    /// [`ViewEnd`] once the view is over, at this call and every one after.
    pub async fn recv(&mut self) -> Result<ViewUpdate, ViewEnd> {
        self.view.recv().await
    }

    /// Asks the server for a new picture from its beginning, because what
    /// came couldn't be read or drawn. It goes out while `recv` is polled, no
    /// more often than the server listens; until it has, asking again adds
    /// nothing. Without an open socket it does nothing, since a picture
    /// begins anew with every connect.
    pub fn ask_for_picture(&mut self) {
        self.view.ask_for_picture();
    }

    /// Waits until the session ended, for a consumer that doesn't poll
    /// `recv` now: the next `recv` then closes the view. Cancel-safe.
    pub async fn session_ended(&mut self) {
        self.view.session_ended().await;
    }

    /// Closes the view, within [`CLOSE_TIMEOUT`](crate::events::CLOSE_TIMEOUT).
    /// Answers how it was over: [`ViewEnd::Closed`], unless an end was
    /// decided before.
    pub async fn close(self) -> ViewEnd {
        self.view.close().await
    }
}

/// The server and the state's name; never a ticket, a token or a byte of a
/// message.
impl<S: SessionStore> fmt::Debug for LiveView<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.view.describe(f)
    }
}

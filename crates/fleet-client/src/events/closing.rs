//! How a socket of the client's closes: the live events' and a live view's
//! (ADR-0020, R81, R92; ADR-0081).

use core::time::Duration;

use futures_util::{SinkExt as _, StreamExt as _};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::time::{Instant, timeout_at};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

/// How long a socket's own close, and the drain after the server's, may take.
pub const CLOSE_TIMEOUT: Duration = Duration::from_secs(1);

/// How a socket closes.
#[derive(Clone, Copy)]
pub(crate) enum Close {
    /// The server closed it: read on until it's gone, so tungstenite's
    /// answer goes out.
    Drain,
    /// The client closes it: its 1000 is queued once, then flushed.
    Send { queued: bool },
}

/// Our own close, queued at its first step.
pub(crate) const SEND: Close = Close::Send { queued: false };

/// A socket that closes, until it has or [`CLOSE_TIMEOUT`] has passed since
/// that was decided.
pub(crate) struct Shutting<X> {
    socket: WebSocketStream<X>,
    until: Instant,
    how: Close,
}

impl<X> Shutting<X>
where
    X: AsyncRead + AsyncWrite + Unpin,
{
    /// `socket`, which closes as `how` says from now on.
    pub(crate) fn new(socket: WebSocketStream<X>, how: Close) -> Self {
        Self {
            socket,
            until: Instant::now() + CLOSE_TIMEOUT,
            how,
        }
    }

    /// Closes the socket, or gives up at its deadline. Cancel-safe: a call
    /// dropped midway goes on where it stopped at the next.
    pub(crate) async fn close(&mut self) {
        let _ = timeout_at(self.until, self.closing()).await;
    }

    async fn closing(&mut self) {
        match &mut self.how {
            Close::Drain => while self.socket.next().await.is_some() {},
            Close::Send { queued } => {
                if !*queued {
                    if self
                        .socket
                        .feed(Message::Close(Some(normal())))
                        .await
                        .is_err()
                    {
                        return;
                    }
                    *queued = true;
                }
                // tokio-tungstenite's `poll_close` only flushes a close
                // that's queued already, at every call.
                let _ = futures_util::SinkExt::close(&mut self.socket).await;
            }
        }
    }
}

/// The client's own close: 1000, normal.
fn normal() -> CloseFrame {
    CloseFrame {
        code: CloseCode::Normal,
        reason: "".into(),
    }
}

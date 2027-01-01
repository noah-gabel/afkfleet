//! [`Entrance`] and [`HandOver`]: what an agent with a translator gives
//! fleet-mc for one Bedrock session (ADR-0082).
//!
//! A Bedrock bot's azalea joins the translator, which plays Bedrock on the
//! server for it (ADR-0067). Before that the agent has to open its gate to
//! the server and bring the bot's login to the translator. fleet-agent does
//! that and fleet-mc joins, and what's here is all that passes between the
//! two.

use core::any::Any;
use core::fmt;
use core::pin::Pin;
use std::net::SocketAddr;

use fleet_core::disconnect::DisconnectReason;
use secrecy::SecretString;

/// A bot's login on its way to the translator: it gives the way in, or why the
/// session ends before it began.
///
/// It may take as long as the connect time, so it belongs behind the session
/// that's already returned, on its host thread: an actor that waited for it
/// couldn't stop its bot. Dropping it gives the hand-over up, and whatever it
/// had opened closes.
pub type HandOver = Pin<Box<dyn Future<Output = Result<Entrance, DisconnectReason>> + Send>>;

/// The way into the translator for one session whose login is there.
///
/// The gate to the server stays open as long as this lives, so the session
/// keeps it to its end. Its `Debug` shows neither the host nor what's kept
/// open.
pub struct Entrance {
    address: SocketAddr,
    host: SecretString,
    /// Only kept: dropping it closes what it holds.
    _open: Box<dyn Any + Send>,
}

impl Entrance {
    /// The way in at `address`, one address for the whole attempt, under the
    /// name `host`. `open` is whatever has to live as long as the session.
    #[must_use]
    pub fn new(address: SocketAddr, host: SecretString, open: impl Any + Send) -> Self {
        Self {
            address,
            host,
            _open: Box::new(open),
        }
    }

    /// The translator's address. It's dialled as it is: the agent's target
    /// check judges the bot's server, and this isn't one.
    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// The server's name to give in the handshake: the one-time key under
    /// which the translator holds the login. Whoever knows it can take the
    /// login's place, so it's in no log line, address or span.
    #[must_use]
    pub const fn host(&self) -> &SecretString {
        &self.host
    }
}

impl fmt::Debug for Entrance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entrance")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use fleet_core::disconnect::ConnectFailure;
    use secrecy::ExposeSecret as _;

    use super::*;

    /// A placeholder, not a real key.
    const KEY: &str = "not-a-real-one-time-key";

    fn entrance(open: impl Any + Send) -> Entrance {
        Entrance::new(
            "192.0.2.10:25568".parse().unwrap(),
            SecretString::from(KEY),
            open,
        )
    }

    #[test]
    fn whats_open_closes_only_with_the_way_in() {
        let gate = Arc::new(());

        let entrance = entrance(Arc::clone(&gate));
        assert_eq!(Arc::strong_count(&gate), 2);
        drop(entrance);

        assert_eq!(Arc::strong_count(&gate), 1);
    }

    #[test]
    fn the_one_time_key_is_in_no_debug_output() {
        let entrance = entrance(KEY);

        assert_eq!(entrance.host().expose_secret(), KEY);
        for shown in [format!("{entrance:?}"), format!("{entrance:#?}")] {
            assert!(shown.contains("192.0.2.10:25568"), "{shown}");
            assert!(!shown.contains(KEY), "{shown}");
        }
    }

    /// The type parts 2 and 3 meet at: it goes to another thread, and it can
    /// say why there's no session.
    #[tokio::test]
    async fn a_hand_over_gives_the_way_in_or_why_there_is_none() {
        let ended = DisconnectReason::ConnectFailed {
            failure: ConnectFailure::Refused,
        };
        let why = ended.clone();
        let taken: HandOver = Box::pin(async { Ok(entrance(())) });
        let refusal: HandOver = Box::pin(async { Err(why) });

        let way_in = tokio::spawn(taken).await.unwrap().unwrap();

        assert_eq!(way_in.address().port(), 25568);
        assert_eq!(tokio::spawn(refusal).await.unwrap().unwrap_err(), ended);
    }
}

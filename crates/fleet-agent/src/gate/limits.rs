//! What reading for a gate may cost: how much is read, kept and dialled, each
//! number in one place with why it's that one (ADR-0067, C1).
//!
//! How long a single value may be (a version, a connection's number, an ICE
//! password) isn't here: it belongs to the value's form and stands beside its
//! reader, in [`request`](super::request) and [`answer`](super::answer).

use core::time::Duration;

/// How much a gate reads and keeps, whatever it's sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The largest head of a request of the translator's, in bytes.
    pub head_bytes: usize,
    /// The largest offer, in bytes. The login's token in it may have 16 KiB
    /// by itself (`MultiplayerToken::MAX_LEN`), and it's written there in
    /// Base64.
    pub offer_bytes: usize,
    /// The largest answer of a server's, in bytes. An honest one has one or
    /// two KiB.
    pub answer_bytes: usize,
    /// The most addresses an offer or an answer may name. One more refuses
    /// all of it: 32 is the most the transport lets a server announce.
    pub named_addresses: usize,
    /// The most addresses of an answer that are dialled. The game uses one of
    /// them, and each costs two sockets.
    pub relays: usize,
    /// The most addresses taken from a lookup of the server's name.
    pub server_addresses: usize,
    /// The longest a lookup of the server's name may take.
    pub lookup: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            head_bytes: 8 * 1024,
            offer_bytes: 32 * 1024,
            answer_bytes: 16 * 1024,
            named_addresses: 32,
            relays: 8,
            server_addresses: 16,
            lookup: Duration::from_secs(5),
        }
    }
}

#[cfg(test)]
mod tests {
    use fleet_core::mc::MultiplayerToken;

    use super::*;

    #[test]
    fn the_defaults_are_the_plans() {
        assert_eq!(
            Limits::default(),
            Limits {
                head_bytes: 8 * 1024,
                offer_bytes: 32 * 1024,
                answer_bytes: 16 * 1024,
                named_addresses: 32,
                relays: 8,
                server_addresses: 16,
                lookup: Duration::from_secs(5),
            }
        );
    }

    /// The offer carries the token in Base64, inside a text of its own.
    #[test]
    fn an_offer_with_the_longest_token_fits() {
        let in_base64 = MultiplayerToken::MAX_LEN.div_ceil(3) * 4;

        assert!(Limits::default().offer_bytes > in_base64 + 4 * 1024);
    }
}

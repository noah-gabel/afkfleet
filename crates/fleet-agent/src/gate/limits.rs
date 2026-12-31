//! What a gate may cost: how much is read, kept and dialled, and how long each
//! wait may be, every number in one place with why it's that one (ADR-0073,
//! K3).
//!
//! How long a single value may be (a version, a connection's number, an ICE
//! password) isn't here: it belongs to the value's form and stands beside its
//! reader, in [`request`](super::request) and [`answer`](super::answer). Nor
//! is the head of a server's reply, which hyper bounds by itself: at 100
//! headers and some 400 KiB.

use core::time::Duration;

/// How much a gate reads and keeps, whatever it's sent, and how long it waits.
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
    /// The longest a lookup of the server's name may take. There is one when
    /// the gate opens, one for the question and one for an offer over HTTPS.
    pub lookup: Duration,
    /// The longest one try to connect to the server may take, its TLS
    /// included. Its name was looked up before: that has a limit of its own
    /// and isn't in here.
    pub connect: Duration,
    /// How long an open gate waits for the translator's first connection.
    pub wait: Duration,
    /// How long all may take from that connection to the server's answer. The
    /// translator gives it 8 s, so a gate that's over sooner is the one that
    /// says why.
    pub exchange: Duration,
    /// The longest writing a reply to the translator may take.
    pub reply: Duration,
    /// The most connections of the translator's a gate serves. An honest
    /// attempt needs two, or three with one that tries TLS.
    pub connections: usize,
    /// The largest datagram that's passed on. The transport keeps to what a
    /// network carries in one piece, some 1,500 bytes.
    pub datagram_bytes: usize,
    /// The most datagrams that go to one address before it has answered, over
    /// all the relays of a gate to its ports. With [`Self::relays`] addresses
    /// that's 256 for one gate.
    pub unanswered: usize,
    /// How long either side of a relay may be silent.
    pub silence: Duration,
    /// The most failed reads in a row before a relay ends: more than the
    /// closed port of a peer that never answered can cause.
    pub faults: usize,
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
            connect: Duration::from_secs(3),
            wait: Duration::from_secs(20),
            exchange: Duration::from_secs(7),
            reply: Duration::from_secs(1),
            connections: 8,
            datagram_bytes: 2_048,
            unanswered: 32,
            silence: Duration::from_secs(60),
            faults: 128,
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
                connect: Duration::from_secs(3),
                wait: Duration::from_secs(20),
                exchange: Duration::from_secs(7),
                reply: Duration::from_secs(1),
                connections: 8,
                datagram_bytes: 2_048,
                unanswered: 32,
                silence: Duration::from_secs(60),
                faults: 128,
            }
        );
    }

    /// The translator gives the whole handshake 8 s. The gate's own end comes
    /// first, so that the bot hears its reason and not a timeout.
    #[test]
    fn a_gate_is_over_before_the_translator_gives_up() {
        let limits = Limits::default();

        assert!(limits.exchange + limits.reply <= Duration::from_secs(8));
        assert!(limits.connect < limits.exchange);
    }

    /// The closed port of a peer that never answered fails once for each
    /// datagram that went there. That alone ends no relay.
    #[test]
    fn a_silent_peers_closed_port_breaks_no_relay() {
        let limits = Limits::default();

        assert!(limits.unanswered < limits.faults);
    }

    /// The offer carries the token in Base64, inside a text of its own.
    #[test]
    fn an_offer_with_the_longest_token_fits() {
        let in_base64 = MultiplayerToken::MAX_LEN.div_ceil(3) * 4;

        assert!(Limits::default().offer_bytes > in_base64 + 4 * 1024);
    }
}

//! The translator's offer, with the translator's address taken out of it
//! (ADR-0067, C1).
//!
//! The server needs no address of the client's: it answers where the first
//! packets come from, and those come from the gate. So nothing of the
//! translator's network has to leave it. The translator's library writes its
//! address in three places: a line for each candidate, and the best of them
//! again in `m=` and `c=`.
//!
//! **The login's signature stays valid.** It covers the `a=fingerprint` lines,
//! which go on as they came, as `a=identity` does. Of the other lines only
//! those a data channel needs go on: an address in a line nobody here knows
//! would leave with it.

use core::fmt;

use secrecy::{ExposeSecret as _, SecretString};
use zeroize::Zeroizing;

use super::limits::Limits;
use super::sdp::{self, CandidateLine, Line};

/// The lines the gate writes itself, once each, whatever came in them. A data
/// channel needs nothing of theirs, and each has room for an address.
const WRITTEN_ANEW: [(char, &str); 4] = [
    ('o', "o=- 1 1 IN IP4 0.0.0.0"),
    ('s', "s=-"),
    ('t', "t=0 0"),
    ('c', "c=IN IP4 0.0.0.0"),
];

/// The attributes that go on to the server, as they came.
const PASSED_ON: [&str; 13] = [
    "group",
    "msid-semantic",
    "ice-options",
    "ice-lite",
    "ice-ufrag",
    "ice-pwd",
    "fingerprint",
    "identity",
    "setup",
    "mid",
    "sctp-port",
    "max-message-size",
    "end-of-candidates",
];

/// An offer as it may go to a server.
pub struct Offer {
    /// It carries the bot's login.
    text: SecretString,
    ports: Vec<u16>,
}

/// Why the translator's offer goes no further.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OfferError {
    /// Longer than a gate reads.
    #[error("the translator's offer is longer than {max} bytes")]
    TooLarge {
        /// The limit.
        max: usize,
    },
    /// Not a session description.
    #[error("what the translator sent isn't an offer")]
    NotAnOffer,
    /// It names more addresses than a gate reads.
    #[error("the translator's offer names more than {max} addresses")]
    TooManyAddresses {
        /// The limit.
        max: usize,
    },
    /// It names no UDP port of the translator's, so nothing could come from
    /// it.
    #[error("the translator's offer names no UDP port of its own")]
    NoPort,
}

impl Offer {
    /// Reads what the translator sent, and takes its addresses out.
    ///
    /// # Errors
    /// [`OfferError`], which says what's wrong with it and nothing it holds.
    pub fn read(bytes: &[u8], limits: &Limits) -> Result<Self, OfferError> {
        if bytes.len() > limits.offer_bytes {
            return Err(OfferError::TooLarge {
                max: limits.offer_bytes,
            });
        }
        let text = core::str::from_utf8(bytes).map_err(|_| OfferError::NotAnOffer)?;
        // Room for all that goes on, so that it never grows and leaves a copy.
        let mut out = Zeroizing::new(String::with_capacity(room_for(bytes.len())));
        out.push_str("v=0\r\n");
        let mut ports: Vec<u16> = Vec::new();
        let mut candidates = 0;
        let mut channels = 0;
        let mut written = Vec::new();
        for line in sdp::lines(text).ok_or(OfferError::NotAnOffer)? {
            match line {
                Line::Media(value) => {
                    sdp::channel_port(value).ok_or(OfferError::NotAnOffer)?;
                    channels += 1;
                    write_line(&mut out, &["m=", sdp::CHANNEL])?;
                }
                Line::Attribute("candidate", value) => {
                    candidates += 1;
                    if candidates > limits.named_addresses {
                        return Err(OfferError::TooManyAddresses {
                            max: limits.named_addresses,
                        });
                    }
                    let port = value
                        .and_then(CandidateLine::read)
                        .filter(|candidate| candidate.kind == "host")
                        .map(|candidate| candidate.port);
                    ports.extend(port.filter(|port| !ports.contains(port)));
                }
                Line::Attribute(name, value) if PASSED_ON.contains(&name) => match value {
                    Some(value) => write_line(&mut out, &["a=", name, ":", value])?,
                    None => write_line(&mut out, &["a=", name])?,
                },
                Line::Other(Some(letter), _) => {
                    if let Some((_, anew)) = WRITTEN_ANEW.iter().find(|(it, _)| *it == letter) {
                        if written.contains(&letter) {
                            return Err(OfferError::NotAnOffer);
                        }
                        written.push(letter);
                        write_line(&mut out, &[anew])?;
                    }
                }
                Line::Attribute(..) | Line::Other(None, _) => {}
            }
        }
        if channels != 1 {
            return Err(OfferError::NotAnOffer);
        }
        if ports.is_empty() {
            return Err(OfferError::NoPort);
        }
        Ok(Self {
            // A copy of just its length. Made of the `String` itself, it would
            // be shrunk, which may move it and leave the old one unwiped.
            text: SecretString::from(out.as_str()),
            ports,
        })
    }

    /// The offer for the server.
    #[must_use]
    pub const fn text(&self) -> &SecretString {
        &self.text
    }

    /// The UDP ports the translator will send from. A gate listens to no
    /// other.
    #[must_use]
    pub fn ports(&self) -> &[u16] {
        &self.ports
    }
}

/// The room for what goes on of an offer of `bytes`. A line that goes on grows
/// by one byte at most, its end, so all of them together by less than they
/// had. Those the gate writes itself come once each and have no more than 256
/// bytes together.
const fn room_for(bytes: usize) -> usize {
    bytes.saturating_mul(2).saturating_add(256)
}

/// Writes one line of `parts`. A control character in one is refused: another
/// reader could take it for a line's end.
fn write_line(out: &mut String, parts: &[&str]) -> Result<(), OfferError> {
    for part in parts {
        if part.chars().any(char::is_control) {
            return Err(OfferError::NotAnOffer);
        }
        out.push_str(part);
    }
    out.push_str("\r\n");
    Ok(())
}

/// How long it is, never what it says: it carries the bot's login.
impl fmt::Debug for Offer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Offer")
            .field("bytes", &self.text.expose_secret().len())
            .field("ports", &self.ports.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::super::samples::{FINGERPRINT, OFFER, TRANSLATOR};
    use super::*;

    fn read(text: &str) -> Result<Offer, OfferError> {
        Offer::read(text.as_bytes(), &Limits::default())
    }

    fn sent(text: &str) -> String {
        read(text).unwrap().text().expose_secret().to_owned()
    }

    /// [`OFFER`] with `from` replaced by `to`; `from` stands in it.
    fn with(from: &str, to: &str) -> String {
        assert!(OFFER.contains(from), "{from}");
        OFFER.replace(from, to)
    }

    #[test]
    fn an_offer_goes_on_without_the_translators_address() {
        let expected = OFFER
            .replace(
                "o=rtc 1181923068 0 IN IP4 127.0.0.1",
                "o=- 1 1 IN IP4 0.0.0.0",
            )
            .replace("a=sendrecv\r\n", "")
            .replace("m=application 47000", "m=application 9")
            .replace("c=IN IP4 172.30.9.3", "c=IN IP4 0.0.0.0")
            .replace(
                "a=candidate:1 1 UDP 2122317823 172.30.9.3 47000 typ host\r\n",
                "",
            );

        assert_eq!(sent(OFFER), expected);
    }

    #[rstest]
    #[case::as_the_library_writes_it(OFFER.to_owned())]
    #[case::ipv6(OFFER.replace("IP4 172.30.9.3", "IP6 fd00::3").replace(TRANSLATOR, "fd00::3"))]
    #[case::a_line_of_its_own(with(
        "a=mid:0\r\n",
        "a=mid:0\r\na=rtcp:47000 IN IP4 172.30.9.3\r\n"
    ))]
    #[case::in_the_origins_name(with("o=rtc 1181923068", "o=172.30.9.3 47000"))]
    #[case::a_second_network(with(
        "a=end-of",
        "a=candidate:2 1 UDP 5 10.0.0.3 47000 typ host\r\na=x-base:10.0.0.3\r\na=end-of"
    ))]
    #[case::behind_a_reflexive_one(with(
        "a=end-of",
        "a=candidate:2 1 UDP 5 8.8.8.8 47000 typ srflx raddr 172.30.9.3 rport 47000\r\na=end-of"
    ))]
    #[case::a_local_name(with(
        "a=end-of",
        "a=candidate:2 1 UDP 5 translator.local 47000 typ host\r\na=x-base:translator.local\r\na=end-of"
    ))]
    fn the_translators_address_is_in_no_line_of_the_offer(#[case] text: String) {
        let sent = sent(&text);

        for hidden in [
            TRANSLATOR,
            "fd00::3",
            "10.0.0.3",
            "8.8.8.8",
            "translator.local",
            "47000",
            "candidate:",
        ] {
            assert!(!sent.contains(hidden), "{hidden}: {sent}");
        }
        assert!(sent.contains("a=ice-pwd:abcdefghijklmnopqrstuv\r\n"));
    }

    /// The library writes its data channels with a direction. RFC 8841, 9.2,
    /// has none for them and says it must be ignored, so nothing is lost.
    #[test]
    fn the_channels_direction_is_dropped_from_an_offer() {
        assert!(OFFER.contains("a=mid:0\r\na=sendrecv\r\n"));

        assert_eq!(sent(OFFER), sent(&with("a=sendrecv\r\n", "")));
        assert!(!sent(OFFER).contains("sendrecv"));
    }

    #[rstest]
    #[case::origin("o=- 2 2 IN IP4 10.0.0.3")]
    #[case::name("s=-")]
    #[case::time("t=0 0")]
    #[case::address("c=IN IP4 10.0.0.3")]
    fn a_line_the_gate_writes_itself_may_come_once_only(#[case] line: &str) {
        let twice = with("a=mid:0\r\n", &format!("a=mid:0\r\n{line}\r\n"));

        assert_eq!(read(&twice).unwrap_err(), OfferError::NotAnOffer);
    }

    /// The shortest line that goes on grows most: its end becomes two bytes.
    #[test]
    fn a_full_offer_goes_on_no_longer_than_its_buffer() {
        let line = "a=mid\n";
        let room = Limits::default().offer_bytes - OFFER.len();
        let full = format!("{OFFER}{}", line.repeat(room / line.len()));

        let sent = sent(&full);

        assert!(sent.len() > full.len(), "{} of {}", sent.len(), full.len());
        assert!(sent.len() <= room_for(full.len()), "{}", sent.len());
    }

    #[test]
    fn the_fingerprints_and_the_identity_stay_byte_for_byte() {
        // Whatever stands in them, an address of the translator's too.
        let identity = format!("a=identity:{TRANSLATOR}/+==");
        let text = with("a=identity:LOGINTOKEN", &identity);

        let sent = sent(&text);

        assert!(sent.contains(&format!(
            "\r\na=fingerprint:sha-256 {FINGERPRINT}\r\n{identity}\r\n"
        )));
    }

    /// A flag has no colon, and an empty value keeps its own.
    #[test]
    fn a_line_goes_on_with_its_colon_as_it_came() {
        let text = with("a=identity:LOGINTOKEN", "a=identity:\r\na=ice-lite");

        assert!(sent(&text).contains("\r\na=identity:\r\na=ice-lite\r\n"));
    }

    #[test]
    fn the_ports_the_translator_names_are_known() {
        let text = with(
            "a=end-of",
            "a=candidate:2 1 udp 5 10.0.0.3 47001 typ host\r\n\
             a=candidate:3 1 UDP 5 10.0.0.4 47001 typ host\r\n\
             a=candidate:4 1 TCP 5 10.0.0.3 9 typ host tcptype active\r\n\
             a=candidate:5 1 UDP 5 8.8.8.8 40000 typ srflx raddr 10.0.0.3 rport 47001\r\n\
             a=candidate:6 1 UDP 5 10.0.0.5 0 typ host\r\na=end-of",
        );

        assert_eq!(read(&text).unwrap().ports(), [47000, 47001]);
    }

    #[rstest]
    #[case::no_candidate("a=candidate:1 1 UDP 2122317823 172.30.9.3 47000 typ host\r\n", "")]
    #[case::tcp_alone(" UDP ", " TCP ")]
    #[case::port_zero("172.30.9.3 47000 typ", "172.30.9.3 0 typ")]
    fn an_offer_that_names_no_port_of_the_translators_is_refused(
        #[case] from: &str,
        #[case] to: &str,
    ) {
        assert_eq!(read(&with(from, to)).unwrap_err(), OfferError::NoPort);
    }

    #[rstest]
    #[case::nothing(String::new())]
    #[case::json("{\"sdp\":\"v=0\"}".to_owned())]
    #[case::the_first_line_alone("v=0\r\n".to_owned())]
    #[case::no_channel(with("m=application 47000 UDP/DTLS/SCTP webrtc-datachannel\r\n", ""))]
    #[case::a_channel_without_a_port(with(
        "m=application 47000 UDP/DTLS/SCTP webrtc-datachannel",
        "m=application"
    ))]
    #[case::a_control_character(with("a=mid:0", "a=mid:0\u{0}"))]
    #[case::a_line_break_of_its_own(with("a=mid:0", "a=mid:0\ra=x:1"))]
    fn what_isnt_an_offer_is_refused(#[case] text: String) {
        assert_eq!(read(&text).unwrap_err(), OfferError::NotAnOffer);
    }

    #[test]
    fn bytes_that_arent_text_are_no_offer() {
        assert_eq!(
            Offer::read(b"v=0\r\nm=\xff\r\n", &Limits::default()).unwrap_err(),
            OfferError::NotAnOffer
        );
    }

    #[test]
    fn an_offer_over_a_limit_is_refused() {
        let line = "a=candidate:1 1 UDP 5 172.30.9.3 47000 typ host\r\n";
        let named = with("a=end-of", &format!("{}a=end-of", line.repeat(32)));
        let long = with("LOGINTOKEN", &"x".repeat(32 * 1024));

        assert_eq!(
            read(&named).unwrap_err(),
            OfferError::TooManyAddresses { max: 32 }
        );
        assert_eq!(
            read(&long).unwrap_err(),
            OfferError::TooLarge { max: 32 * 1024 }
        );
    }

    #[test]
    fn no_debug_and_no_error_repeats_a_part_of_the_offer() {
        let offer = read(OFFER).unwrap();
        let refused = read(&with("a=mid:0", "a=mid:LOGINTOKEN\u{0}")).unwrap_err();

        let said = format!("{offer:?} {refused:?} {refused}");

        for hidden in [
            "LOGINTOKEN",
            "AbCd",
            "abcdefghij",
            "AA:BB",
            TRANSLATOR,
            "47000",
        ] {
            assert!(!said.contains(hidden), "{hidden}: {said}");
        }
    }
}

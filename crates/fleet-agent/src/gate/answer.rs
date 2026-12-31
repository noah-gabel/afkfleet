//! The server's answer: read into a type, and written anew for the
//! translator (ADR-0067, C1).
//!
//! A filter would have to know every line that does harm; a writer needs to
//! know only the good ones. So [`Answer::read`] takes the parts a data
//! channel needs, each in its bounded form, and [`Answer::written`] writes a
//! text of the gate's own with them. Every other line ends here, the server's
//! `a=identity` among them.
//!
//! The addresses the answer names are only read here: [`super::address`]
//! judges them, and what's written names the gate's own ports in their place.

use core::fmt;
use core::num::NonZeroU16;
use std::net::SocketAddr;

use super::error::{Fault, Part, Refusal};
use super::limits::Limits;
use super::sdp::{self, CandidateLine, Line};

/// A server's answer to an offer, as far as a gate understands it.
pub struct Answer {
    ice_user: String,
    ice_password: String,
    ice_options: Option<String>,
    /// The server answers checks and starts none (`a=ice-lite`).
    ice_lite: bool,
    fingerprints: Vec<Fingerprint>,
    setup: Setup,
    mid: String,
    sctp_port: Option<NonZeroU16>,
    max_message_size: Option<u32>,
    candidates: Vec<Candidate>,
}

/// The hash of the certificate the server will show, which binds the
/// connection to this answer.
struct Fingerprint {
    algorithm: Algorithm,
    /// Pairs of hexadecimal digits with `:` between them, in capitals.
    value: String,
}

/// The hashes a fingerprint may be made with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Algorithm {
    Sha256,
    Sha384,
    Sha512,
}

/// Which side opens the encrypted connection. An answer has to choose.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Setup {
    Active,
    Passive,
}

/// One address an answer names, not judged yet.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    priority: u32,
    place: Place,
}

/// Where a [`Candidate`] points.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// An IP address and a port, for UDP.
    Address(SocketAddr),
    /// A name. It isn't kept, so nothing can look it up.
    Name,
    /// Nothing the game can use: another protocol than UDP, port 0, another
    /// component, or a line that can't be read.
    Unusable,
}

/// A port of the gate's, written in the place of an address that was judged
/// and may be dialled.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Relay {
    /// The priority the server gave the address.
    pub priority: u32,
    /// Where the translator finds the gate's port.
    pub address: SocketAddr,
}

impl Answer {
    /// Reads a server's answer.
    ///
    /// # Errors
    /// [`Refusal::TooLarge`] and [`Refusal::TooManyAddresses`] over
    /// `limits`, and [`Refusal::NotAnAnswer`] for anything that isn't the
    /// answer to an offer of one data channel.
    pub fn read(bytes: &[u8], limits: &Limits) -> Result<Self, Refusal> {
        if bytes.len() > limits.answer_bytes {
            return Err(Refusal::TooLarge {
                max: limits.answer_bytes,
            });
        }
        let text = core::str::from_utf8(bytes).map_err(|_| Refusal::NotAnAnswer(Fault::NotText))?;
        let mut parts = Parts::default();
        for line in sdp::lines(text).ok_or(Refusal::NotAnAnswer(Fault::NotADescription))? {
            match line {
                Line::Media(value) => parts.media(value)?,
                Line::Attribute("candidate", value) => {
                    if parts.candidates.len() == limits.named_addresses {
                        return Err(Refusal::TooManyAddresses {
                            max: limits.named_addresses,
                        });
                    }
                    parts
                        .candidates
                        .push(Candidate::read(value.unwrap_or_default()));
                }
                Line::Attribute(name, value) => {
                    parts.attribute(name, value.unwrap_or_default())?;
                }
                Line::Other(..) => {}
            }
        }
        parts.answer().map_err(Refusal::NotAnAnswer)
    }

    /// The addresses it names, in its order.
    #[must_use]
    pub fn candidates(&self) -> &[Candidate] {
        &self.candidates
    }

    /// The answer the translator gets: the server's parts in the gate's own
    /// words, with `relays` as the only addresses.
    #[must_use]
    pub fn written(&self, relays: &[Relay]) -> String {
        let mut text = format!(
            "v=0\r\n\
             o=- 1 1 IN IP4 0.0.0.0\r\n\
             s=-\r\n\
             t=0 0\r\n\
             a=group:BUNDLE {mid}\r\n\
             {lite}\
             m={channel}\r\n\
             c=IN IP4 0.0.0.0\r\n\
             a=mid:{mid}\r\n\
             a=setup:{setup}\r\n\
             a=ice-ufrag:{user}\r\n\
             a=ice-pwd:{password}\r\n",
            mid = self.mid,
            lite = if self.ice_lite { "a=ice-lite\r\n" } else { "" },
            channel = sdp::CHANNEL,
            setup = self.setup.as_str(),
            user = self.ice_user,
            password = self.ice_password,
        );
        let options = self
            .ice_options
            .iter()
            .map(|it| format!("ice-options:{it}"));
        let fingerprints = self
            .fingerprints
            .iter()
            .map(|it| format!("fingerprint:{} {}", it.algorithm.as_str(), it.value));
        let port = self.sctp_port.iter().map(|it| format!("sctp-port:{it}"));
        let size = self
            .max_message_size
            .iter()
            .map(|it| format!("max-message-size:{it}"));
        let candidates = relays.iter().zip(1..).map(|(relay, number): (_, u32)| {
            format!(
                "candidate:{number} 1 UDP {} {} {} typ host",
                relay.priority,
                relay.address.ip(),
                relay.address.port()
            )
        });
        let last = core::iter::once("end-of-candidates".to_owned());
        for attribute in options
            .chain(fingerprints)
            .chain(port)
            .chain(size)
            .chain(candidates)
            .chain(last)
        {
            text.push_str("a=");
            text.push_str(&attribute);
            text.push_str("\r\n");
        }
        text
    }
}

/// An answer's parts while it's read.
#[derive(Default)]
struct Parts {
    /// Whether its data channel was described yet.
    channel: bool,
    ice_user: Option<String>,
    ice_password: Option<String>,
    ice_options: Option<String>,
    ice_lite: bool,
    fingerprints: Vec<Fingerprint>,
    setup: Option<Setup>,
    mid: Option<String>,
    sctp_port: Option<NonZeroU16>,
    max_message_size: Option<u32>,
    candidates: Vec<Candidate>,
}

impl Parts {
    /// Takes an `m=` line.
    fn media(&mut self, value: &str) -> Result<(), Refusal> {
        if self.channel || sdp::channel_port(value).is_none() {
            return Err(Refusal::NotAnAnswer(Fault::NotOneChannel));
        }
        self.channel = true;
        Ok(())
    }

    /// Takes an `a=` line. One that a data channel doesn't need is left out.
    fn attribute(&mut self, name: &str, value: &str) -> Result<(), Refusal> {
        match name {
            "ice-ufrag" => once(&mut self.ice_user, ice(value, 4), Part::IceUser),
            "ice-pwd" => once(&mut self.ice_password, ice(value, 22), Part::IcePassword),
            "ice-options" => once(&mut self.ice_options, options(value), Part::IceOptions),
            "setup" => once(&mut self.setup, Setup::read(value), Part::Setup),
            "mid" => once(&mut self.mid, mid(value), Part::Mid),
            "sctp-port" => once(&mut self.sctp_port, sdp::number(value), Part::SctpPort),
            "max-message-size" => once(
                &mut self.max_message_size,
                sdp::number(value),
                Part::MaxMessageSize,
            ),
            "fingerprint" => self.fingerprint(value),
            // The translator's library reads it for the session only.
            "ice-lite" => {
                self.ice_lite |= !self.channel;
                Ok(())
            }
            _ => Ok(()),
        }
        .map_err(Refusal::NotAnAnswer)
    }

    /// Takes a fingerprint: one for each hash. A hash the gate doesn't know
    /// proves nothing, so it's left out.
    fn fingerprint(&mut self, value: &str) -> Result<(), Fault> {
        const PART: Part = Part::Fingerprint;
        let (algorithm, value) = value.split_once(' ').ok_or(Fault::Malformed(PART))?;
        let Some(algorithm) = Algorithm::read(algorithm) else {
            return Ok(());
        };
        let value = algorithm.value(value).ok_or(Fault::Malformed(PART))?;
        match self
            .fingerprints
            .iter()
            .find(|it| it.algorithm == algorithm)
        {
            None => self.fingerprints.push(Fingerprint { algorithm, value }),
            Some(known) if known.value == value => {}
            Some(_) => return Err(Fault::Repeated(PART)),
        }
        Ok(())
    }

    /// The answer, once every line was read.
    fn answer(self) -> Result<Answer, Fault> {
        if !self.channel {
            return Err(Fault::NotOneChannel);
        }
        let ice_user = self.ice_user.ok_or(Fault::Missing(Part::IceUser))?;
        let ice_password = self.ice_password.ok_or(Fault::Missing(Part::IcePassword))?;
        if self.fingerprints.is_empty() {
            return Err(Fault::Missing(Part::Fingerprint));
        }
        Ok(Answer {
            ice_user,
            ice_password,
            ice_options: self.ice_options,
            ice_lite: self.ice_lite,
            fingerprints: self.fingerprints,
            setup: self.setup.ok_or(Fault::Missing(Part::Setup))?,
            mid: self.mid.unwrap_or_else(|| "0".to_owned()),
            sctp_port: self.sctp_port,
            max_message_size: self.max_message_size,
            candidates: self.candidates,
        })
    }
}

/// Puts `value` into `slot`. The same value may come twice, once for the
/// session and once for the channel.
fn once<T: PartialEq>(slot: &mut Option<T>, value: Option<T>, part: Part) -> Result<(), Fault> {
    let value = value.ok_or(Fault::Malformed(part))?;
    match slot {
        Some(known) if *known != value => return Err(Fault::Repeated(part)),
        _ => *slot = Some(value),
    }
    Ok(())
}

/// A user or a password for the connectivity checks: at least `least` letters,
/// digits and the few signs that libraries put in (RFC 8445 has `+` and `/`).
fn ice(value: &str, least: usize) -> Option<String> {
    let known = |byte: u8| byte.is_ascii_alphanumeric() || b"+/-_=#".contains(&byte);
    ((least..=256).contains(&value.len()) && value.bytes().all(known)).then(|| value.to_owned())
}

/// The options of the connectivity checks: words, with commas or spaces
/// between them.
fn options(value: &str) -> Option<String> {
    let known = |byte: u8| byte.is_ascii_alphanumeric() || b"+/-, ".contains(&byte);
    ((1..=64).contains(&value.len()) && value.bytes().all(known)).then(|| value.to_owned())
}

/// The channel's name: a token (RFC 8866, 9).
fn mid(value: &str) -> Option<String> {
    let known = |byte: u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`{|}~".contains(&byte);
    ((1..=32).contains(&value.len()) && value.bytes().all(known)).then(|| value.to_owned())
}

impl Setup {
    /// An answer has to choose, so `actpass` is none.
    fn read(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "passive" => Some(Self::Passive),
            _ => None,
        }
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Passive => "passive",
        }
    }
}

impl Algorithm {
    const ALL: [Self; 3] = [Self::Sha256, Self::Sha384, Self::Sha512];

    fn read(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|known| known.as_str().eq_ignore_ascii_case(name))
    }

    const fn as_str(self) -> &'static str {
        match self {
            Self::Sha256 => "sha-256",
            Self::Sha384 => "sha-384",
            Self::Sha512 => "sha-512",
        }
    }

    /// How many bytes its hash has.
    const fn bytes(self) -> usize {
        match self {
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Sha512 => 64,
        }
    }

    /// `text` in capitals, if it's a hash of this kind.
    fn value(self, text: &str) -> Option<String> {
        let is_pair =
            |pair: &str| pair.len() == 2 && pair.bytes().all(|byte| byte.is_ascii_hexdigit());
        (text.split(':').count() == self.bytes() && text.split(':').all(is_pair))
            .then(|| text.to_ascii_uppercase())
    }
}

/// That it is one: the priority is the server's own number.
impl fmt::Debug for Relay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Relay").finish_non_exhaustive()
    }
}

/// What it has, never what it says: it's a stranger's text.
impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answer")
            .field("candidates", &self.candidates.len())
            .finish_non_exhaustive()
    }
}

impl Candidate {
    /// Reads what follows `a=candidate:`. A line that can't be read is
    /// [`Place::Unusable`]: it's counted like any other.
    pub(super) fn read(value: &str) -> Self {
        let Some(line) = CandidateLine::read(value) else {
            return Self {
                priority: 0,
                place: Place::Unusable,
            };
        };
        Self {
            priority: line.priority,
            place: line.address.parse().map_or(Place::Name, |address| {
                Place::Address(SocketAddr::new(address, line.port))
            }),
        }
    }

    /// How much the server prefers it: more is better.
    #[must_use]
    pub const fn priority(&self) -> u32 {
        self.priority
    }

    /// Where it points.
    #[must_use]
    pub const fn place(&self) -> Place {
        self.place
    }
}

impl fmt::Debug for Candidate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Candidate")
            .field("place", &self.place)
            .finish_non_exhaustive()
    }
}

/// Which kind it is, never the address.
impl fmt::Debug for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Address(_) => "Address",
            Self::Name => "Name",
            Self::Unusable => "Unusable",
        })
    }
}

#[cfg(test)]
mod tests {
    use core::fmt::Write as _;

    use rstest::rstest;

    use super::super::samples::{ANSWER, FINGERPRINT};
    use super::*;

    fn read(text: &str) -> Result<Answer, Refusal> {
        Answer::read(text.as_bytes(), &Limits::default())
    }

    fn relay(priority: u32, address: &str) -> Relay {
        Relay {
            priority,
            address: address.parse().unwrap(),
        }
    }

    fn place(address: &str) -> Place {
        Place::Address(address.parse().unwrap())
    }

    /// [`ANSWER`] with `from` replaced by `to`; `from` stands in it.
    fn with(from: &str, to: &str) -> String {
        assert!(ANSWER.contains(from), "{from}");
        ANSWER.replace(from, to)
    }

    /// [`ANSWER`] without the lines that start with `prefix`.
    fn without(prefix: &str) -> String {
        assert!(ANSWER.contains(prefix), "{prefix}");
        ANSWER
            .split_inclusive('\n')
            .filter(|line| !line.starts_with(prefix))
            .collect()
    }

    /// [`ANSWER`] with `count` addresses more.
    fn with_more_addresses(count: usize) -> String {
        let more = "a=candidate:9 1 UDP 1 8.8.8.8 19133 typ host\r\n".repeat(count);
        with("a=end-of-candidates", &format!("{more}a=end-of-candidates"))
    }

    fn fault(result: Result<Answer, Refusal>) -> Fault {
        match result {
            Err(Refusal::NotAnAnswer(fault)) => fault,
            other => panic!("expected a fault, got {other:?}"),
        }
    }

    #[test]
    fn an_answer_is_written_anew_with_our_ports_in_place_of_the_servers() {
        let answer = read(ANSWER).unwrap();

        let written = answer.written(&[
            relay(2_122_317_823, "172.30.9.2:51000"),
            relay(1_686_109_951, "[fd00::2]:51001"),
        ]);

        assert_eq!(
            written,
            format!(
                "v=0\r\n\
                 o=- 1 1 IN IP4 0.0.0.0\r\n\
                 s=-\r\n\
                 t=0 0\r\n\
                 a=group:BUNDLE 0\r\n\
                 m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n\
                 c=IN IP4 0.0.0.0\r\n\
                 a=mid:0\r\n\
                 a=setup:active\r\n\
                 a=ice-ufrag:WxYz\r\n\
                 a=ice-pwd:zyxwvutsrqponmlkjihgfe\r\n\
                 a=ice-options:ice2,trickle\r\n\
                 a=fingerprint:sha-256 {FINGERPRINT}\r\n\
                 a=sctp-port:5000\r\n\
                 a=max-message-size:262144\r\n\
                 a=candidate:1 1 UDP 2122317823 172.30.9.2 51000 typ host\r\n\
                 a=candidate:2 1 UDP 1686109951 fd00::2 51001 typ host\r\n\
                 a=end-of-candidates\r\n"
            )
        );
    }

    /// The priority is the server's own number.
    #[test]
    fn no_debug_shows_a_relays_priority_or_port() {
        let said = format!("{:?}", relay(2_122_317_823, "172.30.9.2:51000"));

        assert!(said.contains("Relay"), "{said}");
        for hidden in ["2122317823", "51000"] {
            assert!(!said.contains(hidden), "{hidden}: {said}");
        }
    }

    /// The library writes its data channels with a direction. RFC 8841, 9.2,
    /// has none for them and says it must be ignored, so nothing is lost.
    #[test]
    fn the_channels_direction_is_dropped_from_an_answer() {
        assert!(ANSWER.contains("a=mid:0\r\na=sendrecv\r\n"));

        let written = read(ANSWER).unwrap().written(&[]);

        assert!(!written.contains("sendrecv"), "{written}");
        assert_eq!(written, read(&without("a=sendrecv")).unwrap().written(&[]));
    }

    #[test]
    fn the_addresses_are_read_in_the_answers_order() {
        let answer = read(ANSWER).unwrap();

        let named: Vec<_> = answer
            .candidates()
            .iter()
            .map(|candidate| (candidate.priority(), candidate.place()))
            .collect();

        assert_eq!(
            named,
            [
                (2_122_317_823, place("8.8.8.8:19133")),
                (1_686_109_951, place("8.8.4.4:40000")),
            ]
        );
    }

    #[test]
    fn the_identity_and_unknown_lines_are_dropped() {
        let text = with(
            "a=mid:0\r\n",
            "a=mid:0\r\na=rtcp:9 IN IP4 10.0.0.9\r\nb=AS:30\r\na=x-unknown:HELLO\r\n\
             a=remote-candidates:1 10.0.0.9 22\r\na=extmap:1 urn:example\r\n",
        );

        let written = read(&text).unwrap().written(&[]);

        for gone in [
            "SERVERIDENTITY",
            "identity",
            "10.0.0.9",
            "HELLO",
            "b=",
            "extmap",
        ] {
            assert!(!written.contains(gone), "{gone}: {written}");
        }
        assert!(written.contains("a=ice-ufrag:WxYz\r\n"), "{written}");
        assert_eq!(written, read(ANSWER).unwrap().written(&[]));
    }

    #[test]
    fn a_reflexive_candidates_inner_address_is_dropped() {
        let answer = read(ANSWER).unwrap();

        let written = answer.written(&[relay(1, "172.30.9.2:51000")]);

        assert!(!written.contains("10.0.0.5"), "{written}");
        assert!(!written.contains("raddr"), "{written}");
        assert_eq!(answer.candidates().len(), 2);
    }

    /// The guide's own example, which a server built on libwebrtc writes: the
    /// fingerprint stands behind `m=`, and lines the gate doesn't know are in
    /// it.
    #[test]
    fn an_answer_in_the_guides_form_is_read() {
        let text = format!(
            "v=0\no=- 987654321 2 IN IP4 127.0.0.1\ns=-\nt=0 0\na=group:BUNDLE 0\n\
             a=extmap-allow-mixed\na=msid-semantic: WMS\n\
             m=application 9 UDP/DTLS/SCTP webrtc-datachannel\nc=IN IP4 0.0.0.0\n\
             a=ice-ufrag:wxyz\na=ice-pwd:zyxwvutsrqponmlkjihgfedcb\na=ice-options:trickle\n\
             a=fingerprint:sha-256 {FINGERPRINT}\na=identity:SERVERIDENTITY\na=setup:active\n\
             a=mid:0\na=sctp-port:5000\na=max-message-size:262144\n\
             a=candidate:1 1 udp 2130706431 10.0.0.50 23456 typ host\na=end-of-candidates\n"
        );

        let answer = read(&text).unwrap();

        assert_eq!(answer.candidates().len(), 1);
        assert_eq!(answer.candidates()[0].place(), place("10.0.0.50:23456"));
        assert!(
            answer
                .written(&[])
                .contains("a=ice-pwd:zyxwvutsrqponmlkjihgfedcb\r\n")
        );
    }

    #[test]
    fn what_is_written_reads_back_the_same() {
        let relays = [relay(7, "172.30.9.2:51000"), relay(3, "[fd00::2]:51001")];
        let written = read(ANSWER).unwrap().written(&relays);

        let again = read(&written).unwrap();

        assert_eq!(again.written(&relays), written);
        assert_eq!(
            again
                .candidates()
                .iter()
                .map(Candidate::place)
                .collect::<Vec<_>>(),
            [place("172.30.9.2:51000"), place("[fd00::2]:51001")]
        );
    }

    #[rstest]
    #[case::ice_user("a=ice-ufrag", Part::IceUser)]
    #[case::ice_password("a=ice-pwd", Part::IcePassword)]
    #[case::fingerprint("a=fingerprint", Part::Fingerprint)]
    #[case::setup("a=setup", Part::Setup)]
    fn an_answer_without_a_part_it_needs_is_refused(#[case] prefix: &str, #[case] part: Part) {
        assert_eq!(fault(read(&without(prefix))), Fault::Missing(part));
    }

    /// What only some servers name.
    #[test]
    fn an_answer_without_its_optional_parts_is_read() {
        let mut text = ANSWER.to_owned();
        for prefix in [
            "a=ice-options",
            "a=mid",
            "a=sctp-port",
            "a=max-message-size",
        ] {
            text = text
                .split_inclusive('\n')
                .filter(|line| !line.starts_with(prefix))
                .collect();
        }

        let written = read(&text).unwrap().written(&[]);

        assert!(written.contains("a=group:BUNDLE 0\r\n"), "{written}");
        assert!(written.contains("a=mid:0\r\n"), "{written}");
        for gone in ["ice-options", "sctp-port", "max-message-size"] {
            assert!(!written.contains(gone), "{gone}: {written}");
        }
    }

    #[rstest]
    #[case::ice_user("a=ice-ufrag:Other", Part::IceUser)]
    #[case::ice_password("a=ice-pwd:aaaaaaaaaaaaaaaaaaaaaaaa", Part::IcePassword)]
    #[case::ice_options("a=ice-options:other", Part::IceOptions)]
    #[case::setup("a=setup:passive", Part::Setup)]
    #[case::mid("a=mid:1", Part::Mid)]
    #[case::sctp_port("a=sctp-port:5001", Part::SctpPort)]
    #[case::max_message_size("a=max-message-size:1", Part::MaxMessageSize)]
    #[case::fingerprint(
        "a=fingerprint:sha-256 00:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99",
        Part::Fingerprint
    )]
    fn a_part_with_two_values_is_refused(#[case] second: &str, #[case] part: Part) {
        let text = format!("{ANSWER}{second}\r\n");

        assert_eq!(fault(read(&text)), Fault::Repeated(part));
    }

    /// A server may say a thing for the session and for the channel.
    #[test]
    fn a_part_said_twice_alike_is_read_once() {
        let text = format!(
            "{ANSWER}a=ice-ufrag:WxYz\r\na=setup:active\r\na=mid:0\r\n\
             a=fingerprint:SHA-256 {}\r\n",
            FINGERPRINT.to_ascii_lowercase()
        );

        let written = read(&text).unwrap().written(&[]);

        assert_eq!(written.matches("a=ice-ufrag:WxYz\r\n").count(), 1);
        assert_eq!(written, read(ANSWER).unwrap().written(&[]));
    }

    #[test]
    fn a_fingerprint_of_each_known_hash_is_kept() {
        let long = ["0A"; 64].join(":");
        let text = format!("{ANSWER}a=fingerprint:sha-512 {long}\r\na=fingerprint:sha-1 0A\r\n");

        let written = read(&text).unwrap().written(&[]);

        assert!(
            written.contains(&format!(
                "a=fingerprint:sha-256 {FINGERPRINT}\r\na=fingerprint:sha-512 {long}\r\n"
            )),
            "{written}"
        );
        assert!(!written.contains("sha-1 "), "{written}");
    }

    #[rstest]
    #[case::a_short_user("a=ice-ufrag:WxYz", "a=ice-ufrag:abc", Part::IceUser)]
    #[case::a_long_user("a=ice-ufrag:WxYz", &format!("a=ice-ufrag:{}", "a".repeat(257)), Part::IceUser)]
    #[case::a_user_with_a_space("a=ice-ufrag:WxYz", "a=ice-ufrag:Wx Yz", Part::IceUser)]
    #[case::a_user_with_a_line_break_of_its_own(
        "a=ice-ufrag:WxYz",
        "a=ice-ufrag:WxYz\ra=candidate:9",
        Part::IceUser
    )]
    #[case::a_short_password("zyxwvutsrqponmlkjihgfe", "zyxwvutsrqponmlkjihgf", Part::IcePassword)]
    #[case::a_password_in_another_script(
        "zyxwvutsrqponmlkjihgfe",
        "ⓐyxwvutsrqponmlkjihgfe",
        Part::IcePassword
    )]
    #[case::options_with_a_quote("ice2,trickle", "\"trickle\"", Part::IceOptions)]
    #[case::long_options("ice2,trickle", &"a".repeat(65), Part::IceOptions)]
    #[case::a_cut_fingerprint(":77:88:99\r\n", ":77:88:9\r\n", Part::Fingerprint)]
    #[case::a_short_fingerprint(":77:88:99\r\n", ":77:88\r\n", Part::Fingerprint)]
    #[case::a_fingerprint_that_isnt_hex(":77:88:99\r\n", ":77:88:9G\r\n", Part::Fingerprint)]
    #[case::a_fingerprint_with_more_behind(":77:88:99\r\n", ":77:88:99 x\r\n", Part::Fingerprint)]
    #[case::a_setup_that_leaves_the_choice("a=setup:active", "a=setup:actpass", Part::Setup)]
    #[case::a_mid_with_a_space("a=mid:0", "a=mid:0 1", Part::Mid)]
    #[case::a_long_mid("a=mid:0", &format!("a=mid:{}", "0".repeat(33)), Part::Mid)]
    #[case::an_empty_mid("a=mid:0", "a=mid:", Part::Mid)]
    #[case::port_zero("a=sctp-port:5000", "a=sctp-port:0", Part::SctpPort)]
    #[case::a_port_too_high("a=sctp-port:5000", "a=sctp-port:70000", Part::SctpPort)]
    #[case::a_signed_port("a=sctp-port:5000", "a=sctp-port:+5000", Part::SctpPort)]
    #[case::a_size_that_isnt_a_number("262144", "many", Part::MaxMessageSize)]
    fn a_part_that_isnt_of_its_form_is_refused(
        #[case] from: &str,
        #[case] to: &str,
        #[case] part: Part,
    ) {
        assert_eq!(fault(read(&with(from, to))), Fault::Malformed(part));
    }

    #[rstest]
    #[case::nothing("", Fault::NotADescription)]
    #[case::blank_lines("\r\n\r\n", Fault::NotADescription)]
    #[case::a_page("<!DOCTYPE html><html></html>", Fault::NotADescription)]
    #[case::json("{\"error\":\"v=0\"}", Fault::NotADescription)]
    #[case::another_version(&ANSWER.replace("v=0", "v=1"), Fault::NotADescription)]
    #[case::the_first_line_alone("v=0\r\n", Fault::NotOneChannel)]
    #[case::control_characters("v=0\r\n\u{0}\u{1}\u{2}\r\n", Fault::NotOneChannel)]
    #[case::cut_in_the_password(ANSWER.split_once("lkjihgfe").unwrap().0, Fault::Malformed(Part::IcePassword))]
    #[case::no_channel(&without("m="), Fault::NotOneChannel)]
    #[case::two_channels(
        &format!("{ANSWER}m=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n"),
        Fault::NotOneChannel
    )]
    #[case::sound(&with("m=application", "m=audio"), Fault::NotOneChannel)]
    #[case::another_format(&with("webrtc-datachannel", "5000"), Fault::NotOneChannel)]
    #[case::a_channel_turned_down(&with("m=application 19133", "m=application 0"), Fault::NotOneChannel)]
    fn nonsense_is_not_an_answer(#[case] text: &str, #[case] expected: Fault) {
        assert_eq!(fault(read(text)), expected);
    }

    #[test]
    fn bytes_that_arent_text_are_not_an_answer() {
        let result = Answer::read(b"v=0\r\n\xff\xfe\r\n", &Limits::default());

        assert_eq!(fault(result), Fault::NotText);
    }

    #[test]
    fn a_server_that_only_answers_checks_says_so_for_the_session() {
        let lite = with("a=group:BUNDLE 0\r\n", "a=group:BUNDLE 0\r\na=ice-lite\r\n");
        let elsewhere = with("a=mid:0\r\n", "a=mid:0\r\na=ice-lite\r\n");

        assert!(
            read(&lite)
                .unwrap()
                .written(&[])
                .contains("a=group:BUNDLE 0\r\na=ice-lite\r\nm=")
        );
        // The translator's library reads it only in front of the channel.
        assert!(!read(&elsewhere).unwrap().written(&[]).contains("ice-lite"));
    }

    #[rstest]
    #[case::ipv4("1 1 UDP 5 8.8.8.8 19132 typ host", 5, Some("8.8.8.8:19132"))]
    #[case::ipv6(
        "1 1 udp 5 2606:4700::1111 19132 typ host",
        5,
        Some("[2606:4700::1111]:19132")
    )]
    #[case::more_behind_it(
        "a+/ 1 UDP 5 8.8.8.8 1 typ relay raddr 1.1.1.1 rport 9 x y",
        5,
        Some("8.8.8.8:1")
    )]
    fn a_candidate_that_can_be_used_keeps_its_address(
        #[case] value: &str,
        #[case] priority: u32,
        #[case] address: Option<&str>,
    ) {
        let candidate = Candidate::read(value);

        assert_eq!(Some(candidate.place()), address.map(place));
        assert_eq!(candidate.priority(), priority);
    }

    #[rstest]
    #[case::a_name("1 1 UDP 5 paper 25565 typ host", Place::Name)]
    #[case::a_local_name("1 1 UDP 5 0f1e.local 25565 typ host", Place::Name)]
    #[case::an_ipv4_as_one_number("1 1 UDP 5 2130706433 22 typ host", Place::Name)]
    #[case::an_ipv4_in_octal("1 1 UDP 5 0177.0.0.1 22 typ host", Place::Name)]
    #[case::an_ipv6_with_a_zone("1 1 UDP 5 fe80::1%eth0 22 typ host", Place::Name)]
    #[case::an_ipv6_in_brackets("1 1 UDP 5 [::1] 22 typ host", Place::Name)]
    #[case::tcp("1 1 TCP 5 8.8.8.8 9 typ host tcptype active", Place::Unusable)]
    #[case::port_zero("1 1 UDP 5 8.8.8.8 0 typ host", Place::Unusable)]
    #[case::a_port_too_high("1 1 UDP 5 8.8.8.8 65536 typ host", Place::Unusable)]
    #[case::a_port_by_name("1 1 UDP 5 8.8.8.8 http typ host", Place::Unusable)]
    #[case::another_component("1 2 UDP 5 8.8.8.8 9 typ host", Place::Unusable)]
    #[case::no_number_as_priority("1 1 UDP x 8.8.8.8 9 typ host", Place::Unusable)]
    #[case::a_priority_too_high("1 1 UDP 4294967296 8.8.8.8 9 typ host", Place::Unusable)]
    #[case::no_type("1 1 UDP 5 8.8.8.8 9", Place::Unusable)]
    #[case::another_word_for_the_type("1 1 UDP 5 8.8.8.8 9 kind host", Place::Unusable)]
    #[case::empty("", Place::Unusable)]
    fn a_candidate_the_game_cant_use_is_only_counted(#[case] value: &str, #[case] expected: Place) {
        assert_eq!(Candidate::read(value).place(), expected);
    }

    #[test]
    fn exactly_32_addresses_are_read() {
        let answer = read(&with_more_addresses(30)).unwrap();

        assert_eq!(answer.candidates().len(), 32);
    }

    #[rstest]
    #[case::one_more(31)]
    #[case::hundreds(300)]
    fn more_than_32_addresses_refuse_the_answer(#[case] more: usize) {
        let limits = Limits {
            answer_bytes: 1024 * 1024,
            ..Limits::default()
        };

        let result = Answer::read(with_more_addresses(more).as_bytes(), &limits);

        assert_eq!(result.unwrap_err(), Refusal::TooManyAddresses { max: 32 });
    }

    /// Thousands of addresses don't even fit.
    #[test]
    fn thousands_of_addresses_refuse_the_answer() {
        assert_eq!(
            read(&with_more_addresses(5_000)).unwrap_err(),
            Refusal::TooLarge { max: 16 * 1024 }
        );
    }

    #[test]
    fn an_answer_may_have_as_many_bytes_as_the_limit_and_no_more() {
        let limit = Limits::default().answer_bytes;
        let padding = limit - ANSWER.len() - "a=x:\r\n".len();
        let fits = format!("{ANSWER}a=x:{}\r\n", "x".repeat(padding));

        assert_eq!(fits.len(), limit);
        assert!(read(&fits).is_ok());
        assert_eq!(
            read(&format!("{fits}\n")).unwrap_err(),
            Refusal::TooLarge { max: limit }
        );
    }

    /// Neither the type nor the refusals it's read into say anything it said.
    #[test]
    fn no_debug_and_no_error_repeats_a_part_of_the_answer() {
        let answer = read(ANSWER).unwrap();
        let refused = [
            with("a=mid:0", "a=mid:SECRET PART"),
            with("a=setup:active", "a=setup:SECRET"),
            format!("{ANSWER}a=ice-ufrag:SECRET\r\n"),
            "SECRET".to_owned(),
        ]
        .map(|text| read(&text).unwrap_err());

        let mut said = format!("{answer:?} {:?}", answer.candidates());
        for refusal in refused {
            let _ = write!(said, " {refusal:?} {refusal}");
        }

        for hidden in [
            "SECRET",
            "WxYz",
            "zyxwv",
            "AA:BB",
            "SERVERIDENTITY",
            "8.8.8.8",
            "8.8.4.4",
            "19133",
        ] {
            assert!(!said.contains(hidden), "{hidden}: {said}");
        }
    }
}

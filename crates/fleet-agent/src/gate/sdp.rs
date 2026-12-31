//! The form of a session description (RFC 8866), as far as [`super::offer`]
//! and [`super::answer`] share it: its lines, its one data channel, and a
//! candidate's fields. What a line means is theirs.

//!
//! **A line is the sender's text:** the login's token, an address. So neither
//! type here shows more in its `Debug` than which kind it is.

use core::fmt;
use core::str::FromStr;

/// What follows `m=` for the one data channel. The port is a filler: the
/// candidates say where to send.
pub(super) const CHANNEL: &str = "application 9 UDP/DTLS/SCTP webrtc-datachannel";

/// One line of a description, without its end.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Line<'a> {
    /// `m=`, with what follows it.
    Media(&'a str),
    /// `a=<name>:<value>`; a flag has no value, not even an empty one.
    Attribute(&'a str, Option<&'a str>),
    /// Any other, with its one letter and what follows the `=`. The letter is
    /// `None` for a line that has no such form.
    Other(Option<char>, &'a str),
}

/// The kind alone. An attribute's name is the sender's text as well.
impl fmt::Debug for Line<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Media(_) => "Media",
            Self::Attribute(..) => "Attribute",
            Self::Other(..) => "Other",
        })
    }
}

/// The lines behind `v=0`, the blank ones left out; `None` if the text
/// doesn't begin with that.
pub(super) fn lines(text: &str) -> Option<impl Iterator<Item = Line<'_>>> {
    let mut lines = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line));
    (lines.next() == Some("v=0")).then(|| lines.filter(|line| !line.is_empty()).map(read))
}

fn read(line: &str) -> Line<'_> {
    let mut letters = line.chars();
    match (letters.next(), letters.next()) {
        (Some('m'), Some('=')) => Line::Media(letters.as_str()),
        (Some('a'), Some('=')) => match letters.as_str().split_once(':') {
            Some((name, value)) => Line::Attribute(name, Some(value)),
            None => Line::Attribute(letters.as_str(), None),
        },
        (Some(letter), Some('=')) => Line::Other(Some(letter), letters.as_str()),
        _ => Line::Other(None, line),
    }
}

/// The port in an `m=` line that describes a data channel, and nothing else.
/// Port 0 turns the channel down, so it's `None` too.
pub(super) fn channel_port(value: &str) -> Option<u16> {
    let mut fields = value.split(' ');
    let is = |field: Option<&str>, expected: &str| field == Some(expected);
    let application = is(fields.next(), "application");
    let port = fields.next().and_then(number).filter(|port| *port > 0)?;
    let rest = is(fields.next(), "UDP/DTLS/SCTP") && is(fields.next(), "webrtc-datachannel");
    (application && rest && fields.next().is_none()).then_some(port)
}

/// A number in digits alone: no sign, no space.
pub(super) fn number<T: FromStr>(text: &str) -> Option<T> {
    text.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| text.parse().ok())
        .flatten()
}

/// What a candidate of the game's kind says: UDP, component 1, and a port.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct CandidateLine<'a> {
    /// How much its sender prefers it.
    pub(super) priority: u32,
    /// An IP address or a name, as it was written.
    pub(super) address: &'a str,
    /// Never 0.
    pub(super) port: u16,
    /// `host`, or how else it was learned.
    pub(super) kind: &'a str,
}

/// That it is one, never where it points.
impl fmt::Debug for CandidateLine<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CandidateLine").finish_non_exhaustive()
    }
}

impl<'a> CandidateLine<'a> {
    /// Reads what follows `a=candidate:`. `None` for one the game can't use.
    pub(super) fn read(value: &'a str) -> Option<Self> {
        let mut fields = value.split_ascii_whitespace();
        let _foundation = fields.next()?;
        let component = fields.next()?;
        let transport = fields.next()?;
        let priority = number(fields.next()?)?;
        let address = fields.next()?;
        let port = number(fields.next()?).filter(|port| *port > 0)?;
        let typ = fields.next()?;
        let kind = fields.next()?;
        (component == "1" && transport.eq_ignore_ascii_case("UDP") && typ == "typ").then_some(
            Self {
                priority,
                address,
                port,
                kind,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[test]
    fn lines_are_told_apart_by_their_letter() {
        let read: Vec<_> = lines("v=0\r\ns=-\n\r\nm=x 1\r\na=mid:0:1\na=ice-lite\r\nnonsense\r\n")
            .unwrap()
            .collect();

        assert_eq!(
            read,
            [
                Line::Other(Some('s'), "-"),
                Line::Media("x 1"),
                Line::Attribute("mid", Some("0:1")),
                Line::Attribute("ice-lite", None),
                Line::Other(None, "nonsense"),
            ]
        );
    }

    /// An offer's lines carry the login and the translator's address, and a
    /// line of another form may be all text.
    #[test]
    fn no_debug_shows_a_part_of_a_line() {
        let text = "v=0\r\na=identity:LOGINTOKEN\r\na=LOGINTOKEN\r\nc=IN IP4 172.30.9.3\r\n\
                    m=LOGINTOKEN 47000\r\nLOGINTOKEN 172.30.9.3\r\n";
        let read: Vec<_> = lines(text).unwrap().collect();
        let candidate = CandidateLine::read("1 1 UDP 47000 172.30.9.3 47000 typ LOGINTOKEN");

        let said = format!("{read:?} {candidate:?}");

        for hidden in ["LOGINTOKEN", "identity", "172.30.9.3", "47000"] {
            assert!(!said.contains(hidden), "{hidden}: {said}");
        }
        for told in ["Attribute", "Media", "Other", "CandidateLine"] {
            assert!(said.contains(told), "{told}: {said}");
        }
    }

    #[rstest]
    #[case::nothing("")]
    #[case::another_version("v=1\r\n")]
    #[case::a_line_before_it("\r\nv=0\r\n")]
    #[case::more_in_the_line("v=0 \r\n")]
    fn a_text_that_begins_otherwise_has_no_lines(#[case] text: &str) {
        assert!(lines(text).is_none());
    }

    #[rstest]
    #[case::digits("65535", Some(65535))]
    #[case::leading_zeros("007", Some(7))]
    #[case::too_high("65536", None)]
    #[case::a_plus("+7", None)]
    #[case::a_space(" 7", None)]
    #[case::nothing("", None)]
    fn a_number_is_digits_alone(#[case] text: &str, #[case] expected: Option<u16>) {
        assert_eq!(number(text), expected);
    }

    #[rstest]
    #[case::the_channel("application 19133 UDP/DTLS/SCTP webrtc-datachannel", Some(19133))]
    #[case::the_one_that_is_written(CHANNEL, Some(9))]
    #[case::turned_down("application 0 UDP/DTLS/SCTP webrtc-datachannel", None)]
    #[case::sound("audio 9 UDP/DTLS/SCTP webrtc-datachannel", None)]
    #[case::over_tcp("application 9 TCP/DTLS/SCTP webrtc-datachannel", None)]
    #[case::one_more("application 9 UDP/DTLS/SCTP webrtc-datachannel 5000", None)]
    fn only_a_data_channel_has_a_port(#[case] value: &str, #[case] expected: Option<u16>) {
        assert_eq!(channel_port(value), expected);
    }
}

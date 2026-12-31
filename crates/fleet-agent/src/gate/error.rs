//! Why a gate doesn't open, and why it ends (ADR-0073).
//!
//! A text here says what was wrong and how often, never what a server or the
//! translator sent, so each can be logged and shown as it is.

use core::fmt;
use std::io;
use std::net::IpAddr;

use super::address::AddressRefusal;
use super::offer::OfferError;
use super::request::RequestError;

/// Why no gate was opened, or why its server can't be dialled any more. The
/// login that was fetched for this attempt went nowhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OpenError {
    /// The server's name leads to no address.
    #[error("the server's name can't be resolved")]
    Unresolvable,
    /// The lookup of the server's name took too long.
    #[error("the lookup of the server's name took too long")]
    TimedOut,
    /// No address of the server's may be dialled.
    #[error("the server's address may not be dialled: {refusal}")]
    Blocked {
        /// The first of them, for the log's one line about it. The text
        /// leaves it out.
        address: IpAddr,
        /// Why that one is refused.
        refusal: AddressRefusal,
    },
    /// The agent can't reach any address of the server's, as an IPv6 one from
    /// a host that has none.
    #[error("the agent has no way to the server's address")]
    NoRoute,
    /// The agent has no way to the translator.
    #[error("the agent has no way to the translator: {0}")]
    NoTranslator(io::ErrorKind),
    /// The gate got no port.
    #[error("the gate can't listen: {0}")]
    NotListening(io::ErrorKind),
}

impl OpenError {
    /// The server's `address` is the agent's own.
    pub(super) const fn ours(address: IpAddr) -> Self {
        Self::Blocked {
            address,
            refusal: AddressRefusal::Ours,
        }
    }
}

/// Why a gate is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GateEnd {
    /// The translator never came.
    #[error("the translator never used the gate")]
    NeverUsed,
    /// The translator's own part went wrong.
    #[error(transparent)]
    Translator(TranslatorFault),
    /// The server's part did: the bot can't join it.
    #[error(transparent)]
    Refused(Refusal),
    /// The game went on until one side sent nothing any more.
    #[error("the translator or the server sent nothing any more")]
    Silent,
    /// The agent stops, or the bot's session is over.
    #[error("the gate was stopped")]
    Stopped,
    /// The agent's own sockets failed.
    #[error("the gate's own sockets failed: {0}")]
    Broken(io::ErrorKind),
}

impl GateEnd {
    /// Every word [`Self::as_str`] says.
    pub(super) const REASONS: [&str; 6] = [
        "never_used",
        "translator",
        "refused",
        "silent",
        "stopped",
        "broken",
    ];

    /// One word for it, for a log's field and a metric's label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        let [never_used, translator, refused, silent, stopped, broken] = Self::REASONS;
        match self {
            Self::NeverUsed => never_used,
            Self::Translator(_) => translator,
            Self::Refused(_) => refused,
            Self::Silent => silent,
            Self::Stopped => stopped,
            Self::Broken(_) => broken,
        }
    }

    /// The status that tells the translator; none for a connection that's
    /// gone.
    pub(super) const fn status(self) -> Option<u16> {
        match self {
            Self::Translator(TranslatorFault::Request(error)) => error.status(),
            Self::Translator(TranslatorFault::Offer(OfferError::TooLarge { .. })) => Some(413),
            Self::Translator(_) => Some(400),
            Self::Refused(refusal) => Some(refusal.status()),
            Self::NeverUsed | Self::Silent | Self::Stopped | Self::Broken(_) => Some(503),
        }
    }
}

impl From<RequestError> for GateEnd {
    fn from(error: RequestError) -> Self {
        Self::Translator(TranslatorFault::Request(error))
    }
}

/// What went wrong on the translator's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TranslatorFault {
    /// It asked for something a gate doesn't serve.
    #[error(transparent)]
    Request(RequestError),
    /// Its offer goes no further.
    #[error(transparent)]
    Offer(OfferError),
    /// It came and didn't go on in time.
    #[error("the translator took too long")]
    TooSlow,
    /// It connected again and again.
    #[error("the translator connected too often")]
    TooManyConnections,
}

/// Why a bot can't join its server: it can't be asked, it says no, or its
/// answer is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// Its name leads elsewhere by now, or nowhere.
    #[error("the server can't be dialled any more: {0}")]
    NotDialled(OpenError),
    /// Nothing takes the connection.
    #[error("the server can't be reached")]
    Unreachable,
    /// It took too long.
    #[error("the server took too long")]
    TimedOut,
    /// It took the connection and broke off, or what it said can't be read.
    #[error("the server gave no reply that can be read")]
    NoReply,
    /// Its certificate doesn't hold.
    #[error("the server's certificate doesn't hold")]
    Certificate,
    /// It speaks TLS, and the two found no way to.
    #[error("the TLS connection to the server failed")]
    Tls,
    /// It speaks plain HTTP only, and `[translator] require_https` refuses
    /// that.
    #[error("the server speaks no TLS, and [translator] require_https is set")]
    HttpsRequired,
    /// It wants TLS, which it didn't speak when it was asked.
    #[error("the server wants TLS and speaks none")]
    TlsRequired,
    /// It doesn't take the game's connections here.
    #[error("the server doesn't speak the game's protocol at this address")]
    NotBedrock,
    /// It points elsewhere, where a gate doesn't follow.
    #[error("the server points to another address, which is never followed")]
    Redirected,
    /// It says no.
    #[error("the server answered with status {0}")]
    Status(u16),
    /// There is no way from the agent to any address its answer names.
    #[error("the agent has no way to any address that the server's answer names")]
    NoRoute,
    /// The answer is larger than a gate reads.
    #[error("the server's answer is longer than {max} bytes")]
    TooLarge {
        /// The limit.
        max: usize,
    },
    /// It isn't the answer to an offer.
    #[error("what the server answered isn't an answer to an offer: {0}")]
    NotAnAnswer(Fault),
    /// It names more addresses than any honest server announces.
    #[error("the server's answer names more than {max} addresses")]
    TooManyAddresses {
        /// The limit.
        max: usize,
    },
    /// It names no address the bot may use.
    #[error(transparent)]
    NoAddressLeft(NoAddressLeft),
}

impl Refusal {
    /// The status that tells the translator. It makes no difference there.
    pub(super) const fn status(self) -> u16 {
        match self {
            Self::NotBedrock => 404,
            Self::TlsRequired => 426,
            Self::Status(status) => status,
            Self::TimedOut => 504,
            _ => 502,
        }
    }
}

/// What's wrong with a text that should be a session description. It names
/// the rule, never the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// Not UTF-8.
    #[error("it isn't text")]
    NotText,
    /// It doesn't begin as a session description does.
    #[error("it isn't a session description")]
    NotADescription,
    /// It describes no data channel, or more than that one.
    #[error("it doesn't describe exactly one data channel")]
    NotOneChannel,
    /// A part it must have isn't there.
    #[error("it has no {0}")]
    Missing(Part),
    /// A part is there twice, and the two differ.
    #[error("it has two different values for its {0}")]
    Repeated(Part),
    /// A part isn't of the form it must have.
    #[error("its {0} isn't valid")]
    Malformed(Part),
}

/// A part of a session description that a gate reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// `a=ice-ufrag`.
    IceUser,
    /// `a=ice-pwd`.
    IcePassword,
    /// `a=ice-options`.
    IceOptions,
    /// `a=fingerprint`.
    Fingerprint,
    /// `a=setup`.
    Setup,
    /// `a=mid`.
    Mid,
    /// `a=sctp-port`.
    SctpPort,
    /// `a=max-message-size`.
    MaxMessageSize,
}

impl Part {
    /// Its name in a session description.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::IceUser => "ice-ufrag",
            Self::IcePassword => "ice-pwd",
            Self::IceOptions => "ice-options",
            Self::Fingerprint => "fingerprint",
            Self::Setup => "setup",
            Self::Mid => "mid",
            Self::SctpPort => "sctp-port",
            Self::MaxMessageSize => "max-message-size",
        }
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What became of the addresses a server's answer named: counts, and the
/// first reason, never an address.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// Those the bot may use.
    pub kept: usize,
    /// Allowed too, but named twice, or more than a gate dials.
    pub spare: usize,
    /// Private ones that aren't listed, or that a public server named.
    pub private: usize,
    /// Those nobody may dial: link-local, metadata, reserved and the like.
    pub never: usize,
    /// Public ones while the agent may not dial public addresses.
    pub public: usize,
    /// Names, which a gate never looks up.
    pub names: usize,
    /// Addresses of the agent's own machine, or the translator's.
    pub ours: usize,
    /// Those the game can't use: another protocol than UDP, port 0, or a line
    /// that can't be read.
    pub unusable: usize,
    /// Why the first address was refused, for the log; `None` when none was,
    /// or only names and unusable ones.
    pub first_refused: Option<AddressRefusal>,
}

impl Tally {
    /// How many the answer named.
    #[must_use]
    pub const fn named(&self) -> usize {
        self.kept + self.spare + self.refused()
    }

    /// How many of them were refused.
    #[must_use]
    pub const fn refused(&self) -> usize {
        self.private + self.never + self.public + self.names + self.ours + self.unusable
    }
}

/// The answer names no address the bot may use.
///
/// The text tells the case an honest server gets into, one behind NAT or in
/// a container that doesn't know its public address, from the others: only
/// that server's owner can mend it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoAddressLeft {
    /// What it named.
    pub tally: Tally,
    /// Whether the server itself was reached on a public address.
    pub server_is_public: bool,
}

impl core::error::Error for NoAddressLeft {}

impl fmt::Display for NoAddressLeft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tally = &self.tally;
        if tally.named() == 0 {
            return f.write_str("the server's answer names no address at all");
        }
        if self.server_is_public
            && tally.private > 0
            && tally.refused() == tally.private + tally.unusable
        {
            return write!(
                f,
                "the server was reached on a public address, but its answer names only private \
                 ones ({}): it's probably behind NAT or in a container and doesn't announce its \
                 public address, which only its owner can set",
                tally.private
            );
        }
        f.write_str("the server's answer names no address the bot may use")?;
        // One that a public server names is refused though it may be listed.
        let private = if self.server_is_public {
            "private"
        } else {
            "private and not listed"
        };
        [
            (tally.private, private),
            (tally.never, "that nobody may dial"),
            (tally.public, "public"),
            (tally.names, "names"),
            (tally.ours, "of the agent's or the translator's"),
            (tally.unusable, "not usable for the game"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .enumerate()
        .try_for_each(|(index, (count, what))| {
            let before = if index == 0 { ": " } else { ", " };
            write!(f, "{before}{count} {what}")
        })
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn left(tally: Tally, server_is_public: bool) -> String {
        Refusal::NoAddressLeft(NoAddressLeft {
            tally,
            server_is_public,
        })
        .to_string()
    }

    #[test]
    fn a_public_server_that_names_only_private_addresses_is_told_apart() {
        let tally = Tally {
            private: 3,
            ..Tally::default()
        };

        assert_eq!(
            left(tally, true),
            "the server was reached on a public address, but its answer names only private ones \
             (3): it's probably behind NAT or in a container and doesn't announce its public \
             address, which only its owner can set"
        );
    }

    /// Such a server also names what no game could use, a TCP address say.
    #[test]
    fn it_is_told_apart_beside_addresses_the_game_cant_use() {
        let tally = Tally {
            private: 2,
            unusable: 1,
            ..Tally::default()
        };

        let text = left(tally, true);

        assert!(text.contains("behind NAT"), "{text}");
        assert!(text.contains("(2)"), "{text}");
    }

    #[test]
    fn an_answer_without_an_address_says_so() {
        assert_eq!(
            left(Tally::default(), true),
            "the server's answer names no address at all"
        );
    }

    #[rstest]
    #[case::a_private_server(
        Tally { private: 2, ..Tally::default() },
        false,
        "the server's answer names no address the bot may use: 2 private and not listed"
    )]
    #[case::of_every_kind(
        Tally {
            private: 1, never: 2, public: 3, names: 4, ours: 5, unusable: 6, ..Tally::default()
        },
        true,
        "the server's answer names no address the bot may use: 1 private, \
         2 that nobody may dial, 3 public, 4 names, 5 of the agent's or the translator's, \
         6 not usable for the game"
    )]
    #[case::a_planted_one_beside_a_private(
        Tally { private: 1, never: 1, ..Tally::default() },
        true,
        "the server's answer names no address the bot may use: 1 private, \
         1 that nobody may dial"
    )]
    #[case::the_same_from_a_private_server(
        Tally { private: 1, never: 1, ..Tally::default() },
        false,
        "the server's answer names no address the bot may use: 1 private and not listed, \
         1 that nobody may dial"
    )]
    fn every_other_case_says_how_many_of_what(
        #[case] tally: Tally,
        #[case] server_is_public: bool,
        #[case] expected: &str,
    ) {
        assert_eq!(left(tally, server_is_public), expected);
    }

    #[test]
    fn a_tally_counts_what_was_named_and_what_was_refused() {
        let tally = Tally {
            kept: 1,
            spare: 2,
            private: 3,
            never: 4,
            public: 5,
            names: 6,
            ours: 7,
            unusable: 8,
            first_refused: None,
        };

        assert_eq!(tally.refused(), 33);
        assert_eq!(tally.named(), 36);
    }

    #[rstest]
    #[case::ice_user(Part::IceUser, "ice-ufrag")]
    #[case::ice_password(Part::IcePassword, "ice-pwd")]
    #[case::ice_options(Part::IceOptions, "ice-options")]
    #[case::fingerprint(Part::Fingerprint, "fingerprint")]
    #[case::setup(Part::Setup, "setup")]
    #[case::mid(Part::Mid, "mid")]
    #[case::sctp_port(Part::SctpPort, "sctp-port")]
    #[case::max_message_size(Part::MaxMessageSize, "max-message-size")]
    fn a_fault_names_its_part_as_the_description_does(#[case] part: Part, #[case] name: &str) {
        assert_eq!(
            Refusal::NotAnAnswer(Fault::Missing(part)).to_string(),
            format!("what the server answered isn't an answer to an offer: it has no {name}")
        );
    }

    /// The log's own line about a refused server names the address, as a Java
    /// bot's does; the error's text is shown elsewhere too.
    #[test]
    fn a_blocked_servers_address_isnt_in_the_text() {
        let error = OpenError::Blocked {
            address: "10.1.2.3".parse().unwrap(),
            refusal: AddressRefusal::Ours,
        };

        assert_eq!(
            error.to_string(),
            "the server's address may not be dialled: it's the agent's own or the translator's"
        );
    }

    /// What a bot's log line and its page say of each end.
    #[rstest]
    #[case::a_refusal(
        GateEnd::Refused(Refusal::HttpsRequired),
        "refused",
        "the server speaks no TLS, and [translator] require_https is set"
    )]
    #[case::the_translators(
        GateEnd::Translator(TranslatorFault::Request(RequestError::OutOfTurn)),
        "translator",
        "the gate has served that already, or it's too early for it"
    )]
    #[case::never_used(GateEnd::NeverUsed, "never_used", "the translator never used the gate")]
    #[case::silent(
        GateEnd::Silent,
        "silent",
        "the translator or the server sent nothing any more"
    )]
    #[case::stopped(GateEnd::Stopped, "stopped", "the gate was stopped")]
    #[case::broken(
        GateEnd::Broken(io::ErrorKind::AddrInUse),
        "broken",
        "the gate's own sockets failed: address in use"
    )]
    fn an_end_has_one_word_and_one_sentence(
        #[case] end: GateEnd,
        #[case] word: &str,
        #[case] sentence: &str,
    ) {
        assert_eq!((end.as_str(), end.to_string().as_str()), (word, sentence));
        assert!(GateEnd::REASONS.contains(&word));
    }

    /// The translator hears a status that fits, where there's one to write.
    #[rstest]
    #[case::not_bedrock(GateEnd::Refused(Refusal::NotBedrock), Some(404))]
    #[case::wants_tls(GateEnd::Refused(Refusal::TlsRequired), Some(426))]
    #[case::the_servers_own(GateEnd::Refused(Refusal::Status(503)), Some(503))]
    #[case::too_slow(GateEnd::Refused(Refusal::TimedOut), Some(504))]
    #[case::unreachable(GateEnd::Refused(Refusal::Unreachable), Some(502))]
    #[case::a_second_offer(RequestError::OutOfTurn.into(), Some(409))]
    #[case::a_long_offer(
        GateEnd::Translator(TranslatorFault::Offer(OfferError::TooLarge { max: 1 })),
        Some(413)
    )]
    #[case::a_strange_offer(
        GateEnd::Translator(TranslatorFault::Offer(OfferError::NoPort)),
        Some(400)
    )]
    #[case::a_gone_translator(
        RequestError::Connection(io::ErrorKind::ConnectionReset).into(),
        None
    )]
    #[case::our_own_fault(GateEnd::Broken(io::ErrorKind::Other), Some(503))]
    fn an_end_has_the_status_that_says_so(#[case] end: GateEnd, #[case] expected: Option<u16>) {
        assert_eq!(end.status(), expected);
    }
}

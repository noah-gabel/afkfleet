//! [`PlacePolicy`]: which accounts' bots this host's configuration lets run
//! at all, and [`BedrockServers`], where a Bedrock account's may play
//! (ADR-0067, ADR-0074).
//!
//! It's one value for everybody who judges a bot: the reconciler, a session's
//! grant, a bot's page and the setting of its server. Whoever takes it can't
//! ask for offline accounts and forget Bedrock ones. Only the host's own files
//! say what's in it, and it's read once, at the start.

use crate::account::Edition;
use crate::value::{ServerAddress, ServerAddressError, ServerKey};

/// What this host's configuration allows. By default nothing beyond Java
/// accounts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlacePolicy {
    /// Whether offline accounts' bots may run (`[accounts] allow_offline`).
    pub allow_offline: bool,
    /// Where Bedrock accounts' bots may play (`[bedrock]`): `None` while it's
    /// switched off, and then there are no Bedrock accounts to link either.
    pub bedrock: Option<BedrockServers>,
}

impl PlacePolicy {
    /// Whether a Bedrock account's bot may play on `server`: the switch is on
    /// and the server is on the list.
    #[must_use]
    pub fn lists(&self, server: &ServerAddress) -> bool {
        self.bedrock
            .as_ref()
            .is_some_and(|servers| servers.allows(server))
    }
}

/// The servers a host's owner lets Bedrock accounts' bots play on
/// (`[bedrock] servers`): at most [`BedrockServers::MAX`], and none by
/// default.
///
/// A server is on the list when its host and its port are the same as an
/// entry's. Without a port, both mean Bedrock's own, 19132. A name's capitals
/// don't count. Nothing else is done for it: a name below an entry's isn't
/// listed, and no name is looked up, so a name and its IP address are two
/// servers here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BedrockServers(Vec<ServerKey>);

/// Why a list isn't [`BedrockServers`]. It never repeats an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BedrockServersError {
    /// It's too long.
    #[error("must list at most {max} servers, not {len}", max = BedrockServers::MAX)]
    TooMany {
        /// How many there are.
        len: usize,
    },
    /// An entry isn't a server address.
    #[error("{error}")]
    Invalid {
        /// The entry's place in the list, from 0.
        index: usize,
        /// What's wrong with it.
        error: ServerAddressError,
    },
}

impl BedrockServers {
    /// The most servers a list may have.
    pub const MAX: usize = 64;

    /// The list of `entries`, each a server's address as a bot's is written:
    /// a host name or an IP address, with or without a port. An entry that
    /// repeats an earlier one changes nothing.
    ///
    /// # Errors
    /// [`BedrockServersError::TooMany`], or the first
    /// [`BedrockServersError::Invalid`] entry.
    pub fn try_new<S: AsRef<str>>(entries: &[S]) -> Result<Self, BedrockServersError> {
        if entries.len() > Self::MAX {
            return Err(BedrockServersError::TooMany { len: entries.len() });
        }
        entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                ServerAddress::try_from(entry.as_ref())
                    .map(|address| ServerKey::on(&address, Edition::Bedrock))
                    .map_err(|error| BedrockServersError::Invalid { index, error })
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Whether `server`, a Bedrock account's bot's, is on the list.
    #[must_use]
    pub fn allows(&self, server: &ServerAddress) -> bool {
        self.0.contains(&ServerKey::on(server, Edition::Bedrock))
    }

    /// Whether no server is listed: then no Bedrock account's bot runs.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn servers(entries: &[&str]) -> BedrockServers {
        BedrockServers::try_new(entries).unwrap()
    }

    fn address(text: &str) -> ServerAddress {
        text.parse().unwrap()
    }

    #[rstest]
    #[case::as_it_stands("play.example.com", "play.example.com")]
    #[case::with_the_port_an_entry_means("play.example.com", "play.example.com:19132")]
    #[case::without_the_port_an_entry_names("play.example.com:19132", "play.example.com")]
    #[case::in_capitals("play.example.com", "PLAY.Example.com")]
    #[case::listed_in_capitals("PLAY.Example.com", "play.example.com")]
    #[case::another_port("mc.example.com:19133", "mc.example.com:19133")]
    #[case::an_ipv4_address("192.0.2.10", "192.0.2.10:19132")]
    #[case::an_ipv6_address("2001:db8::1", "[2001:db8:0::1]:19132")]
    #[case::ipv4_written_as_ipv6("192.0.2.10", "::ffff:192.0.2.10")]
    fn a_server_on_the_list_is_allowed(#[case] entry: &str, #[case] server: &str) {
        assert!(servers(&["other.example.com", entry]).allows(&address(server)));
    }

    #[rstest]
    #[case::another_name("play.example.com", "play.example.org")]
    #[case::a_name_below("example.com", "play.example.com")]
    #[case::a_name_above("play.example.com", "example.com")]
    #[case::javas_port("play.example.com", "play.example.com:25565")]
    #[case::another_port("play.example.com", "play.example.com:19133")]
    #[case::the_default_port_of_an_entry_with_its_own("mc.example.com:19133", "mc.example.com")]
    #[case::another_address("192.0.2.10", "192.0.2.11")]
    fn a_server_that_isnt_on_the_list_is_refused(#[case] entry: &str, #[case] server: &str) {
        assert!(!servers(&[entry]).allows(&address(server)));
    }

    #[test]
    fn an_empty_list_allows_nothing() {
        let none = servers(&[]);

        assert!(none.is_empty());
        assert!(!none.allows(&address("play.example.com")));
        assert!(!servers(&["play.example.com"]).is_empty());
    }

    #[test]
    fn a_policy_lists_a_server_only_while_bedrock_is_on() {
        let play = address("play.example.com");
        let on = PlacePolicy {
            bedrock: Some(servers(&["play.example.com"])),
            ..PlacePolicy::default()
        };

        assert!(on.lists(&play));
        assert!(!on.lists(&address("mc.example.com")));
        assert!(!PlacePolicy::default().lists(&play));
        assert!(!PlacePolicy::default().allow_offline);
    }

    #[test]
    fn a_list_has_64_servers_at_most() {
        let entries: Vec<String> = (0..65).map(|n| format!("s{n}.example.com")).collect();

        assert!(BedrockServers::try_new(&entries[..64]).is_ok());
        assert_eq!(
            BedrockServers::try_new(&entries),
            Err(BedrockServersError::TooMany { len: 65 })
        );
    }

    #[rstest]
    #[case::empty("", ServerAddressError::Empty)]
    #[case::a_star("*.example.com", ServerAddressError::InvalidHost)]
    #[case::a_scheme("https://play.example.com", ServerAddressError::Scheme)]
    #[case::port_zero("play.example.com:0", ServerAddressError::InvalidPort)]
    fn a_wrong_entry_is_named_by_its_place(#[case] entry: &str, #[case] error: ServerAddressError) {
        let refused = BedrockServers::try_new(&["play.example.com", entry]).unwrap_err();

        assert_eq!(refused, BedrockServersError::Invalid { index: 1, error });
        assert_eq!(refused.to_string(), error.to_string());
    }
}

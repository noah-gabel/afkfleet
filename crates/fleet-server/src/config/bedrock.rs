//! `[bedrock]`: whether this host has Bedrock accounts, and where their bots
//! may play (P18.56, ADR-0067, ADR-0074).
//!
//! Only whoever can write the host's files decides it: no route reads it or
//! changes it, and it's read once, at the start.

use fleet_core::placement::BedrockServers;

/// `[bedrock]`. Off by default, and off means as if there were no such thing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BedrockConfig {
    /// Whether the Owner and the Admins may link Bedrock accounts, and those
    /// accounts' bots may run (`enabled`).
    pub enabled: bool,
    /// The servers those bots may play on (`servers`), e.g.
    /// `["play.example.com", "mc.example.com:19133"]`: at most
    /// [`BedrockServers::MAX`], none by default. It's checked while `enabled`
    /// is off, too, so that turning it on later can't stop a start.
    pub servers: BedrockServers,
}

impl BedrockConfig {
    /// The servers, while it's on.
    #[must_use]
    pub fn allowed(&self) -> Option<BedrockServers> {
        self.enabled.then(|| self.servers.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_allows_its_servers_only_while_its_on() {
        let servers = BedrockServers::try_new(&["play.example.com"]).unwrap();
        let on = BedrockConfig {
            enabled: true,
            servers: servers.clone(),
        };
        let off = BedrockConfig {
            enabled: false,
            servers: servers.clone(),
        };

        assert_eq!(on.allowed(), Some(servers));
        assert_eq!(off.allowed(), None);
        assert_eq!(BedrockConfig::default().allowed(), None);
    }
}

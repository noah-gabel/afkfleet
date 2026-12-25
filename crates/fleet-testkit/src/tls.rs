//! Which TLS provider the process installed, for the tests that every binary
//! installs aws-lc-rs before it connects anywhere (ADR-0064).
//!
//! rustls doesn't name its providers. What tells them apart is the key
//! exchange X25519MLKEM768, which aws-lc-rs offers and `ring` doesn't have.

use rustls::NamedGroup;
use rustls::crypto::CryptoProvider;

/// The process's TLS provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installed {
    /// None was installed yet.
    Nothing,
    /// aws-lc-rs, the only one a binary of afkfleet installs.
    AwsLcRs,
    /// Any other, `ring`'s say.
    Another,
}

/// The TLS provider this process has installed by now.
#[must_use]
pub fn installed_provider() -> Installed {
    CryptoProvider::get_default().map_or(Installed::Nothing, |provider| {
        let is_aws_lc_rs = provider
            .kx_groups
            .iter()
            .any(|group| group.name() == NamedGroup::X25519MLKEM768);
        if is_aws_lc_rs {
            Installed::AwsLcRs
        } else {
            Installed::Another
        }
    })
}

// nextest runs each test in its own process, so each has a provider of its own.
#[cfg(test)]
mod tests {
    use rustls::crypto::aws_lc_rs::default_provider;

    use super::*;

    #[test]
    fn nothing_is_installed_before_something_is() {
        assert_eq!(installed_provider(), Installed::Nothing);
    }

    #[test]
    fn aws_lc_rs_is_known_once_its_installed() {
        default_provider().install_default().unwrap();

        assert_eq!(installed_provider(), Installed::AwsLcRs);
    }

    #[test]
    fn a_provider_without_aws_lc_rss_key_exchange_is_another() {
        let mut provider = default_provider();
        provider
            .kx_groups
            .retain(|group| group.name() != NamedGroup::X25519MLKEM768);
        provider.install_default().unwrap();

        assert_eq!(installed_provider(), Installed::Another);
    }
}

//! Which of Microsoft's two sign-ins a flow goes through, and who it turned
//! out to be (see the [module docs](super)).
//!
//! The device-code flow is the same for both: a code, polls and an approval.
//! What comes behind the approval isn't. Java's session names a profile
//! ([`poller`](super::poller)); Bedrock's sign-in names an Xbox account, and
//! its account keeps the device it signed in from
//! ([`bedrock`](super::bedrock)).

use core::fmt;
use std::sync::Arc;

use fleet_core::account::{AccountStatus, Edition};
use fleet_core::id::AccountId;
use fleet_core::value::{AccountName, Gamertag, McUsername, McUuid, Xuid};

use super::{BedrockLinks, LinkFlowStatus};
use crate::ports::accounts::{AccountCredential, Player};
use crate::ports::bedrock_auth::{BedrockDevice, PlayerFingerprint};
use crate::ports::bedrock_record::BedrockRecords;
use crate::ports::msauth::{
    DeviceCode, DeviceFlow, Failure, MicrosoftAuthProvider, PollOutcome, RefreshToken,
};
use crate::ports::vault::{Vault, VaultError, VaultPurpose};

/// The sign-in a flow goes through, from its code to its end.
#[derive(Debug, Clone)]
pub(super) enum SignIn {
    /// A Java account's.
    Java(Arc<dyn MicrosoftAuthProvider>),
    /// A Bedrock account's.
    Bedrock(BedrockLinks),
}

impl SignIn {
    /// Which game the account plays that goes through it.
    pub(super) const fn edition(&self) -> Edition {
        match self {
            Self::Java(_) => Edition::Java,
            Self::Bedrock(_) => Edition::Bedrock,
        }
    }

    /// Starts a device-code flow.
    pub(super) async fn start_device_flow(&self) -> Result<DeviceFlow, Failure> {
        match self {
            Self::Java(microsoft) => microsoft.start_device_flow().await,
            Self::Bedrock(links) => links.provider.start_device_flow().await,
        }
    }

    /// Polls `code` once.
    pub(super) async fn poll(&self, code: &DeviceCode) -> Result<PollOutcome, Failure> {
        match self {
            Self::Java(microsoft) => microsoft.poll(code).await,
            Self::Bedrock(links) => links.provider.poll(code).await,
        }
    }
}

/// Why a sign-in behind the approval named nobody.
pub(super) enum Stopped {
    /// The flow was cancelled.
    Cancelled,
    /// The flow ends with this status.
    Ended(LinkFlowStatus),
}

/// Who signed in: the account as its edition knows it. It has no `Debug`, so
/// no log line names anybody by accident.
pub(super) enum Profile {
    /// A Java profile.
    Java {
        /// Its UUID.
        uuid: McUuid,
        /// Its name.
        name: McUsername,
    },
    /// An Xbox account that plays Bedrock.
    Bedrock {
        /// Its Xbox ID.
        xuid: Xuid,
        /// Its name.
        gamertag: Gamertag,
    },
}

impl Profile {
    /// Who it is on Minecraft's servers.
    pub(super) const fn player(&self) -> Player {
        match self {
            Self::Java { uuid, .. } => Player::Java(*uuid),
            Self::Bedrock { xuid, .. } => Player::Bedrock(*xuid),
        }
    }

    /// The name its edition shows.
    pub(super) fn name(&self) -> AccountName {
        match self {
            Self::Java { name, .. } => name.clone().into(),
            Self::Bedrock { gamertag, .. } => gamertag.clone().into(),
        }
    }

    /// How its account signs in, with the envelope `sealed`, in `status`.
    pub(super) fn credential(&self, sealed: &[u8], status: AccountStatus) -> AccountCredential {
        match self {
            Self::Java { uuid, .. } => AccountCredential::Microsoft {
                uuid: *uuid,
                refresh_envelope: sealed.to_vec(),
                status,
            },
            Self::Bedrock { xuid, .. } => AccountCredential::Bedrock {
                xuid: *xuid,
                sign_in_envelope: sealed.to_vec(),
                status,
            },
        }
    }

    /// The envelope of `stored` that a new one of this profile's may replace:
    /// none for an account of the other edition, and none for an offline one.
    pub(super) fn envelope_of(&self, stored: AccountCredential) -> Option<Vec<u8>> {
        match (self, stored) {
            (
                Self::Java { .. },
                AccountCredential::Microsoft {
                    refresh_envelope: envelope,
                    ..
                },
            )
            | (
                Self::Bedrock { .. },
                AccountCredential::Bedrock {
                    sign_in_envelope: envelope,
                    ..
                },
            ) => Some(envelope),
            (Self::Java { .. }, AccountCredential::Bedrock { .. })
            | (Self::Bedrock { .. }, AccountCredential::Microsoft { .. })
            | (_, AccountCredential::Offline) => None,
        }
    }
}

/// What signs the account in again: the secrets a flow has until they're
/// sealed.
pub(super) enum Again {
    /// A Java account's refresh token.
    Java(RefreshToken),
    /// A Bedrock account's refresh token, with the device it's used from and
    /// the player it plays as.
    Bedrock {
        /// The token.
        refresh: RefreshToken,
        /// The device.
        device: BedrockDevice,
        /// The player.
        player: PlayerFingerprint,
        /// What seals them as one record.
        records: Arc<dyn BedrockRecords>,
    },
}

impl Again {
    /// The envelope for `account`, sealed by `vault` or by the Bedrock
    /// records, which have the vault behind them.
    pub(super) fn seal(
        &self,
        vault: &dyn Vault,
        account: AccountId,
    ) -> Result<Vec<u8>, VaultError> {
        match self {
            Self::Java(refresh) => vault.seal(
                VaultPurpose::MsRefreshToken,
                account.into(),
                refresh.expose_secret().as_bytes(),
            ),
            Self::Bedrock {
                refresh,
                device,
                player,
                records,
            } => records.seal(account, device, player, refresh),
        }
    }
}

/// Opaque: both hold what signs somebody in.
impl fmt::Debug for Again {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Java(_) => "Java(..)",
            Self::Bedrock { .. } => "Bedrock(..)",
        })
    }
}

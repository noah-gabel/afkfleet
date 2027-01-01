//! [`SignIn`]: what signs an account in at Microsoft again, as the flights
//! read it from its row and store it there anew. The editions keep different
//! things, a Java account its refresh token and a Bedrock account its device
//! beside it, each sealed for its own purpose. What a flight does with them,
//! refresh, store, keep what couldn't be stored, is the same, so it's
//! written once over this.

use fleet_core::account::{AccountStatus, Edition};
use fleet_core::id::AccountId;
use secrecy::{ExposeSecret as _, SecretString};
use tracing::error;

use super::{Inner, SessionTokenError};
use crate::ports::accounts::AccountCredential;
use crate::ports::bedrock_record::{BedrockRecordError, BedrockSignIn};
use crate::ports::envelopes::SealedRecord;
use crate::ports::msauth::{RefreshToken, TokenError};
use crate::ports::vault::{VaultError, VaultPurpose};

/// What an unusable stored sign-in logs.
const UNUSABLE: &str = "an account's stored refresh token can't be used";

/// What signs an account in again.
pub(super) enum SignIn {
    /// A Java account's refresh token.
    Java(RefreshToken),
    /// A Bedrock account's, with the device it signs in from.
    Bedrock(BedrockSignIn),
}

impl SignIn {
    /// Which game the account plays.
    pub(super) const fn edition(&self) -> Edition {
        match self {
            Self::Java(_) => Edition::Java,
            Self::Bedrock(_) => Edition::Bedrock,
        }
    }

    /// The refresh token.
    pub(super) const fn token(&self) -> &RefreshToken {
        match self {
            Self::Java(token) => token,
            Self::Bedrock(sign_in) => &sign_in.refresh,
        }
    }

    /// The same sign-in with `token`, which Microsoft gave for this one's: an
    /// account keeps its device and its player.
    pub(super) fn renewed(&self, token: RefreshToken) -> Self {
        match self {
            Self::Java(_) => Self::Java(token),
            Self::Bedrock(sign_in) => Self::Bedrock(BedrockSignIn {
                device: sign_in.device.clone(),
                player: sign_in.player.clone(),
                refresh: token,
            }),
        }
    }

    /// It, sealed for `id`'s row.
    pub(super) fn sealed(&self, inner: &Inner, id: AccountId) -> Result<Vec<u8>, VaultError> {
        match self {
            Self::Java(token) => inner.ports.vault.seal(
                VaultPurpose::MsRefreshToken,
                id.into(),
                token.expose_secret().as_bytes(),
            ),
            Self::Bedrock(sign_in) => inner.ports.bedrock_records.seal(
                id,
                &sign_in.device,
                &sign_in.player,
                &sign_in.refresh,
            ),
        }
    }

    /// The row's column it's sealed in.
    pub(super) const fn record(&self, id: AccountId) -> SealedRecord {
        match self {
            Self::Java(_) => SealedRecord::RefreshToken(id),
            Self::Bedrock(_) => SealedRecord::BedrockSignIn(id),
        }
    }
}

/// The Java refresh token `envelope` seals for `id`. One that doesn't open or
/// isn't a token logs one `error` line, without any byte of it.
pub(super) fn open_java(
    inner: &Inner,
    id: AccountId,
    envelope: &[u8],
) -> Result<RefreshToken, SessionTokenError> {
    let plaintext = inner
        .ports
        .vault
        .open(VaultPurpose::MsRefreshToken, id.into(), envelope)
        .map_err(|vault| {
            error!(account_id = %id, error = %vault, "{UNUSABLE}");
            SessionTokenError::Envelope(vault)
        })?;
    let not_a_token = |rule: TokenError| {
        error!(account_id = %id, error = %rule, "{UNUSABLE}");
        SessionTokenError::StoredToken(rule)
    };
    // Not `String::from_utf8`: its error would carry the bytes.
    let text = core::str::from_utf8(plaintext.expose_secret())
        .map_err(|_| not_a_token(TokenError::Character))?;
    RefreshToken::try_from(SecretString::from(text.to_owned())).map_err(not_a_token)
}

/// The Bedrock sign-in `envelope` seals for `id`, as [`open_java`] opens a
/// Java account's.
pub(super) fn open_bedrock(
    inner: &Inner,
    id: AccountId,
    envelope: &[u8],
) -> Result<BedrockSignIn, SessionTokenError> {
    inner
        .ports
        .bedrock_records
        .open(id, envelope)
        .map_err(|failed| {
            error!(account_id = %id, error = %failed, "{UNUSABLE}");
            match failed {
                BedrockRecordError::Vault(vault) => SessionTokenError::Envelope(vault),
                BedrockRecordError::Malformed(rule) => SessionTokenError::StoredSignIn(rule),
            }
        })
}

/// The envelope and the status in `credential`, if the account plays
/// `edition` and signs in. An ID never changes its kind or its edition, so a
/// row that says otherwise is as gone as a missing one.
pub(super) fn stored(
    credential: AccountCredential,
    edition: Edition,
) -> Option<(Vec<u8>, AccountStatus)> {
    match (credential, edition) {
        (
            AccountCredential::Microsoft {
                refresh_envelope: envelope,
                status,
                ..
            },
            Edition::Java,
        )
        | (
            AccountCredential::Bedrock {
                sign_in_envelope: envelope,
                status,
                ..
            },
            Edition::Bedrock,
        ) => Some((envelope, status)),
        (
            AccountCredential::Microsoft { .. }
            | AccountCredential::Bedrock { .. }
            | AccountCredential::Offline,
            Edition::Java | Edition::Bedrock,
        ) => None,
    }
}

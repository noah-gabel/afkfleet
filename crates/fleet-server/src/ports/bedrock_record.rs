//! The Bedrock record port (Plan.md P18.54; ADR-0072, ADR-0074):
//! [`BedrockRecords`] seals what signs a Bedrock account in again, its
//! [`BedrockSignIn`], for the account's row, and opens it.
//!
//! A Java account keeps one secret, its refresh token. A Bedrock account
//! keeps three things that are worth nothing apart: the token, and the key
//! and the ID of the device Xbox Live knows the account's sign-in by. So
//! they're stored as one record, and a new token is stored with the device it
//! came to. Beside them stands which player the account was linked with.

use core::fmt;

use fleet_core::id::AccountId;

use super::bedrock_auth::{BedrockDevice, PlayerFingerprint};
use super::msauth::{RefreshToken, TokenError};
use super::vault::VaultError;

/// What signs a Bedrock account in again. Its `Debug` shows nothing of it.
#[derive(Debug)]
pub struct BedrockSignIn {
    /// The device it signs in from: its own, made when it was linked.
    pub device: BedrockDevice,
    /// The player it was linked with at `PlayFab`: the one it plays as.
    pub player: PlayerFingerprint,
    /// The Microsoft refresh token, new after every sign-in.
    pub refresh: RefreshToken,
}

/// Why a record that opened isn't a [`BedrockSignIn`]. It never holds a byte
/// of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecordRule {
    /// It ends before the refresh token begins.
    #[error("it's too short")]
    Short,
    /// Its first byte names a form this version doesn't know.
    #[error("its form is unknown")]
    Form,
    /// Its device's number is no private key.
    #[error("its device's number isn't a private key")]
    DeviceKey,
    /// Its device's ID is the nil UUID.
    #[error("its device's ID is the nil UUID")]
    DeviceId,
    /// Its refresh token isn't a token.
    #[error("its refresh token isn't a valid token")]
    Token(#[source] TokenError),
}

/// Why an account's record couldn't be opened.
#[derive(Debug, thiserror::Error)]
pub enum BedrockRecordError {
    /// The envelope doesn't open.
    #[error(transparent)]
    Vault(#[from] VaultError),
    /// What was in it isn't a sign-in.
    #[error("the record can't be read: {0}")]
    Malformed(#[from] RecordRule),
}

/// Seals and opens the Bedrock accounts' records, each bound to its account:
/// one account's never opens as another's, nor as any other secret.
pub trait BedrockRecords: Send + Sync + fmt::Debug {
    /// Seals `device`, `player` and `refresh` for `account`, as its row stores
    /// them.
    ///
    /// # Errors
    /// A [`VaultError`] when the vault can't seal.
    fn seal(
        &self,
        account: AccountId,
        device: &BedrockDevice,
        player: &PlayerFingerprint,
        refresh: &RefreshToken,
    ) -> Result<Vec<u8>, VaultError>;

    /// Opens `envelope`, which must be `account`'s. Whatever doesn't read
    /// exactly is an error, never a guess.
    ///
    /// # Errors
    /// A [`BedrockRecordError`].
    fn open(
        &self,
        account: AccountId,
        envelope: &[u8],
    ) -> Result<BedrockSignIn, BedrockRecordError>;
}

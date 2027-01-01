//! The linked Minecraft accounts (Plan.md P9.1, ADR-0018): [`McAccount`],
//! and the read and write traits.
//!
//! An account is a Microsoft account, whose refresh token is stored only as
//! a vault envelope bound to the account's ID (security rule 6), or an
//! offline account, a name for offline-mode servers in development (P9.7).
//! A Microsoft account plays Java or Bedrock (ADR-0067, ADR-0074), and one
//! person's two are two accounts here. A Minecraft account is linked at most
//! once, whoever linked it: a Java one is unique by its profile's UUID, a
//! Bedrock one by its Xbox ID, pending ones included, and an offline account
//! by its name, whatever its case.
//!
//! Group A added what it uses: inserting an account and finding one by its
//! ID. Group C (P9.5) adds what the session-token service writes: an
//! account's status, with its reason ([`AccountWrites::set_status`]), and
//! its Minecraft name after a rename ([`AccountWrites::rename`]); it stores
//! a rotated refresh token through
//! [`EnvelopeWrites::swap`](super::envelopes::EnvelopeWrites::swap). Later
//! groups add what the link flow and the endpoints need: group E (P9.6)
//! adds [`ListedAccount`], an account as one viewer sees it, with the lists
//! of what a viewer may see ([`AccountReads::list_visible`]) and review
//! ([`AccountReads::awaiting_review`]), deleting an account and storing a
//! link again ([`AccountWrites::relink`]).

use core::fmt;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use fleet_core::account::{AccountKind, AccountStatus, Edition};
use fleet_core::authz::{Actor, GrantLevel, ResourceContext, UserRef};
use fleet_core::id::{AccountId, AgentId, BotId, UserId};
use fleet_core::value::{AccountName, McUuid, Username, Xuid};

use super::page::Page;
use super::store::StoreError;

/// A linked Minecraft account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McAccount {
    /// Its ID, which the vault binds its refresh token to.
    pub id: AccountId,
    /// Who linked it, and so owns it with implicit Manage (ADR-0010).
    pub owner: UserId,
    /// The name its edition shows, a Java name or a gamertag. It's of the
    /// edition [`Self::credential`] signs in to; a store refuses an account
    /// whose two disagree. Java names compare without case; a Microsoft
    /// account is identified by its UUID or its Xbox ID.
    pub name: AccountName,
    /// When it was linked.
    pub created_at: DateTime<Utc>,
    /// How it signs in, with what that needs.
    pub credential: AccountCredential,
}

impl McAccount {
    /// Where it stands: a Microsoft account's status, and always
    /// [`AccountStatus::Active`] for an offline one.
    #[must_use]
    pub const fn status(&self) -> AccountStatus {
        match &self.credential {
            AccountCredential::Microsoft { status, .. }
            | AccountCredential::Bedrock { status, .. } => *status,
            AccountCredential::Offline => AccountStatus::Active,
        }
    }
}

/// How an account signs in. Only one that signs in at Microsoft has an
/// identity, a sealed secret and a status other than active, so an offline
/// account that waits for approval can't be built.
///
/// A Bedrock account is a case of its own, never a mark on
/// [`Self::Microsoft`]: what takes that case apart to refresh a Java session
/// finds no refresh token in a Bedrock one (ADR-0074).
#[derive(Clone, PartialEq, Eq)]
pub enum AccountCredential {
    /// Through Microsoft, to play Java.
    Microsoft {
        /// The Minecraft profile's UUID, unique among the accounts.
        uuid: McUuid,
        /// The Microsoft refresh token, sealed by the vault: a version 1
        /// envelope bound to the account's ID and the purpose `ms_refresh`.
        refresh_envelope: Vec<u8>,
        /// Where it stands, with the reason of a refusal.
        status: AccountStatus,
    },
    /// Through Microsoft, to play Bedrock.
    Bedrock {
        /// The Xbox account's ID, unique among the accounts.
        xuid: Xuid,
        /// What signs it in again, sealed by the vault: a version 1 envelope
        /// bound to the account's ID and the purpose `ms_bedrock`.
        sign_in_envelope: Vec<u8>,
        /// Where it stands, with the reason of a refusal.
        status: AccountStatus,
    },
    /// Without any sign-in, for offline-mode servers in development.
    Offline,
}

impl AccountCredential {
    /// Its kind, as `mc_accounts.kind` stores it.
    #[must_use]
    pub const fn kind(&self) -> AccountKind {
        self.player().kind()
    }

    /// Which game it signs in to, as `mc_accounts.edition` stores it.
    #[must_use]
    pub const fn edition(&self) -> Edition {
        self.player().edition()
    }

    /// Who it is on Minecraft's servers.
    #[must_use]
    pub const fn player(&self) -> Player {
        match self {
            Self::Microsoft { uuid, .. } => Player::Java(*uuid),
            Self::Bedrock { xuid, .. } => Player::Bedrock(*xuid),
            Self::Offline => Player::Offline,
        }
    }
}

/// Who an account is on Minecraft's servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Player {
    /// A Java profile, by its UUID.
    Java(McUuid),
    /// An Xbox account, which plays Bedrock.
    Bedrock(Xuid),
    /// Nobody but its name: an offline account, which plays Java.
    Offline,
}

impl Player {
    /// The kind of account that plays as it.
    #[must_use]
    pub const fn kind(self) -> AccountKind {
        match self {
            Self::Java(_) | Self::Bedrock(_) => AccountKind::Microsoft,
            Self::Offline => AccountKind::Offline,
        }
    }

    /// Which game it plays.
    #[must_use]
    pub const fn edition(self) -> Edition {
        match self {
            Self::Java(_) | Self::Offline => Edition::Java,
            Self::Bedrock(_) => Edition::Bedrock,
        }
    }
}

/// Shows an envelope's length, not its bytes.
impl fmt::Debug for AccountCredential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Microsoft {
                uuid,
                refresh_envelope,
                status,
            } => f
                .debug_struct("Microsoft")
                .field("uuid", uuid)
                .field(
                    "refresh_envelope",
                    &format_args!("{} bytes", refresh_envelope.len()),
                )
                .field("status", status)
                .finish(),
            Self::Bedrock {
                xuid,
                sign_in_envelope,
                status,
            } => f
                .debug_struct("Bedrock")
                .field("xuid", xuid)
                .field(
                    "sign_in_envelope",
                    &format_args!("{} bytes", sign_in_envelope.len()),
                )
                .field("status", status)
                .finish(),
            Self::Offline => f.write_str("Offline"),
        }
    }
}

/// An account as one viewer sees it: its facts without its sealed secret,
/// its owner with their current role and name, and the viewer's own grant
/// on it. It's what `authorize()` needs to decide, and what the API shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedAccount {
    /// Its ID.
    pub id: AccountId,
    /// Who owns it, with their current role.
    pub owner: UserRef,
    /// The owner's username.
    pub owner_name: Username,
    /// The name its edition shows, a Java name or a gamertag.
    pub name: AccountName,
    /// Who it is on Minecraft's servers, and so how it signs in and which
    /// game it plays.
    pub player: Player,
    /// Where it stands.
    pub status: AccountStatus,
    /// When it was linked.
    pub created_at: DateTime<Utc>,
    /// The viewer's own grant on it, if any.
    pub grant: Option<GrantLevel>,
}

impl ListedAccount {
    /// The facts `authorize()` decides on for the viewer.
    #[must_use]
    pub const fn context(&self) -> ResourceContext {
        ResourceContext::Account {
            owner: self.owner,
            grant: self.grant,
        }
    }
}

/// Why an account couldn't be inserted.
#[derive(Debug, thiserror::Error)]
pub enum InsertAccountError {
    /// The Minecraft account is linked already: a Microsoft account with the
    /// same UUID or the same Xbox ID, or an offline account with the same
    /// name in any case.
    #[error("the Minecraft account is already linked")]
    Taken,
    /// The database failed.
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// What deleting an account took with it (ADR-0019, S39).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeletedAccount {
    /// Its bot, which the foreign key deletes with it; `None` for an account
    /// stored without one.
    pub bot: Option<BotId>,
    /// The agent that bot was assigned to, if any.
    pub agent: Option<AgentId>,
}

/// Reading accounts through the read connections.
#[async_trait]
pub trait AccountReads: Send + Sync + fmt::Debug {
    /// The account `id`.
    ///
    /// # Errors
    /// [`StoreError`], including [`StoreError::Corrupt`] for a row that
    /// doesn't read back.
    async fn find(&self, id: AccountId) -> Result<Option<McAccount>, StoreError>;

    /// How many accounts `owner` owns, of any kind and status: what the
    /// Member quota counts (P9.4, ADR-0018).
    ///
    /// # Errors
    /// [`StoreError`].
    async fn count_owned_by(&self, owner: UserId) -> Result<u32, StoreError>;

    /// How many offline accounts exist: serve warns about them while
    /// `[accounts] allow_offline` is off (P9.7).
    ///
    /// # Errors
    /// [`StoreError`].
    async fn count_offline(&self) -> Result<u64, StoreError>;

    /// How many Bedrock accounts exist: serve warns about them while
    /// `[bedrock] enabled` is off (P18.56).
    ///
    /// # Errors
    /// [`StoreError`].
    async fn count_bedrock(&self) -> Result<u64, StoreError>;

    /// The account `id` as `viewer` sees it, whether or not they may see it:
    /// the caller asks `authorize()`.
    ///
    /// # Errors
    /// [`StoreError`], including [`StoreError::Corrupt`].
    async fn listed(
        &self,
        id: AccountId,
        viewer: UserId,
    ) -> Result<Option<ListedAccount>, StoreError>;

    /// One page of the accounts `owner` owns that at least one grant
    /// shares, newest first, as `viewer` sees them, one row more than the
    /// page: the review at a role change (ADR-0020, S50).
    ///
    /// # Errors
    /// [`StoreError`], including [`StoreError::Corrupt`].
    async fn shared_of(
        &self,
        owner: UserId,
        viewer: UserId,
        page: Page<AccountId>,
    ) -> Result<Vec<ListedAccount>, StoreError>;

    /// One page of the accounts `viewer` may see, newest first: their own,
    /// those granted to them, every Member's for an Admin, and all of them
    /// for the Owner, by the owners' current roles (ADR-0010). The caller
    /// still asks `authorize()` for each.
    ///
    /// # Errors
    /// [`StoreError`], including [`StoreError::Corrupt`].
    async fn list_visible(
        &self,
        viewer: Actor,
        page: Page<AccountId>,
    ) -> Result<Vec<ListedAccount>, StoreError>;

    /// One page of the pending accounts `viewer` may approve or refuse,
    /// newest first: those whose owner they outrank by current role, which
    /// is the Owner over Admins and Members and an Admin over Members
    /// (ADR-0018). The caller still asks `authorize()` for each.
    ///
    /// # Errors
    /// [`StoreError`], including [`StoreError::Corrupt`].
    async fn awaiting_review(
        &self,
        viewer: Actor,
        page: Page<AccountId>,
    ) -> Result<Vec<ListedAccount>, StoreError>;
}

/// Reading and writing accounts inside a [`super::store::WriteTx`].
#[async_trait]
pub trait AccountWrites: Send {
    /// The account `id`, read in this transaction.
    ///
    /// # Errors
    /// [`StoreError`], including [`StoreError::Corrupt`].
    async fn find(&mut self, id: AccountId) -> Result<Option<McAccount>, StoreError>;

    /// How many accounts `owner` owns, of any kind and status, read in this
    /// transaction.
    ///
    /// # Errors
    /// [`StoreError`].
    async fn count_owned_by(&mut self, owner: UserId) -> Result<u32, StoreError>;

    /// Inserts `account`.
    ///
    /// # Errors
    /// [`InsertAccountError::Taken`] when the Minecraft account is linked
    /// already, or [`InsertAccountError::Store`]; an owner that doesn't exist
    /// or an ID that does is [`StoreError::Backend`]. A name of the other
    /// edition than the credential's, or a Java UUID of an Xbox ID's form
    /// (ADR-0074), is [`StoreError::Unstorable`].
    async fn insert(&mut self, account: &McAccount) -> Result<(), InsertAccountError>;

    /// Sets the Microsoft account `id`'s status to `status`, and its reason
    /// with it (none unless refused). Whether a row changed: `false` for an
    /// account that doesn't exist or is an offline one, which is always
    /// active. The caller compares the row first, in the same transaction.
    ///
    /// # Errors
    /// [`StoreError`].
    async fn set_status(
        &mut self,
        id: AccountId,
        status: AccountStatus,
    ) -> Result<bool, StoreError>;

    /// Renames the account `id` from `from` to `to`, but only while its name
    /// is exactly `from` (case included) and it plays the edition `to` is a
    /// name of. Whether a row changed.
    ///
    /// # Errors
    /// [`StoreError`].
    async fn rename(
        &mut self,
        id: AccountId,
        from: &AccountName,
        to: &AccountName,
    ) -> Result<bool, StoreError>;

    /// The account `id` as `viewer` sees it, read in this transaction.
    ///
    /// # Errors
    /// [`StoreError`], including [`StoreError::Corrupt`].
    async fn listed(
        &mut self,
        id: AccountId,
        viewer: UserId,
    ) -> Result<Option<ListedAccount>, StoreError>;

    /// Deletes the account `id`, with its grants and its bot. When its bot
    /// was assigned to an agent, that agent may still run it: a release
    /// record of it is written at `at` first, which fences its Minecraft
    /// account until the agent no longer runs it (ADR-0019, S39). What it took
    /// with it, or `None` when it didn't exist.
    ///
    /// # Errors
    /// [`StoreError`], including [`StoreError::Corrupt`] for a bot row that
    /// doesn't read back.
    async fn delete(
        &mut self,
        id: AccountId,
        at: DateTime<Utc>,
    ) -> Result<Option<DeletedAccount>, StoreError>;

    /// Stores a new link of the Microsoft account `id`: the envelope `to`
    /// in place of `from`, the status `active` without a reason, and the
    /// name `name`, but only while it holds exactly `from`, isn't pending and
    /// plays the edition `name` is a name of. Whether a row changed.
    ///
    /// # Errors
    /// [`StoreError`].
    async fn relink(
        &mut self,
        id: AccountId,
        from: &[u8],
        to: &[u8],
        name: &AccountName,
    ) -> Result<bool, StoreError>;
}

#[cfg(test)]
mod tests {
    use fleet_core::value::McUsername;

    use super::*;

    fn account(credential: AccountCredential) -> McAccount {
        let at = DateTime::from_timestamp_millis(1_800_000_000_000).unwrap();
        McAccount {
            id: AccountId::new_v7(at, [1; 10]).unwrap(),
            owner: UserId::new_v7(at, [2; 10]).unwrap(),
            name: McUsername::try_from("AfkBot1").unwrap().into(),
            created_at: at,
            credential,
        }
    }

    fn microsoft(status: AccountStatus) -> AccountCredential {
        AccountCredential::Microsoft {
            uuid: "069a79f4-44e9-4726-a5be-fca90e38aaf5".parse().unwrap(),
            refresh_envelope: vec![0xAB; 61],
            status,
        }
    }

    fn bedrock(status: AccountStatus) -> AccountCredential {
        AccountCredential::Bedrock {
            xuid: Xuid::try_from(2_535_285_000_000_001).unwrap(),
            sign_in_envelope: vec![0xAB; 61],
            status,
        }
    }

    #[test]
    fn debug_shows_the_envelopes_length_not_its_bytes() {
        for credential in [
            microsoft(AccountStatus::Active),
            bedrock(AccountStatus::Active),
        ] {
            let debug = format!("{:?}", account(credential));

            assert!(debug.contains("61 bytes"), "{debug}");
            assert!(!debug.contains("171"), "{debug}");
            assert!(!debug.to_lowercase().contains("ab, "), "{debug}");
        }
    }

    #[test]
    fn an_account_that_signs_in_has_its_status_and_an_offline_one_is_active() {
        let pending = account(microsoft(AccountStatus::Pending));
        let bedrock = account(bedrock(AccountStatus::Pending));
        let offline = account(AccountCredential::Offline);

        assert_eq!(pending.status(), AccountStatus::Pending);
        assert_eq!(pending.credential.kind(), AccountKind::Microsoft);
        assert_eq!(pending.credential.edition(), Edition::Java);
        assert_eq!(bedrock.status(), AccountStatus::Pending);
        assert_eq!(bedrock.credential.kind(), AccountKind::Microsoft);
        assert_eq!(bedrock.credential.edition(), Edition::Bedrock);
        assert_eq!(offline.status(), AccountStatus::Active);
        assert_eq!(offline.credential.kind(), AccountKind::Offline);
        assert_eq!(offline.credential.edition(), Edition::Java);
    }
}

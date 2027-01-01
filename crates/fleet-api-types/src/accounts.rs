//! The linked Minecraft accounts' DTOs (Plan.md P9.4, P9.6, P9.7, ADR-0018):
//! starting a Microsoft link flow, reading where it stands, creating an
//! offline account for development, listing and reading accounts
//! ([`AccountResponse`]), and sharing them ([`GrantResponse`]).
//!
//! A flow's code is in [`LinkStartedResponse`] only, its creator's answer:
//! the user types it at Microsoft's page, and nothing else ever shows it, so
//! [`LinkFlowResponse`] can be polled like any other read. A flow and its
//! result are readable by their creator alone, for 15 minutes after they
//! end.

use fleet_core::id::{AccountId, LinkFlowId, UserId};
use fleet_core::value::{AccountName, McUsername, UsernamePrefix};
use fleet_core::{account, authz};
use garde::Validate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::{PartialSchema as _, ToSchema};

use crate::auth::{USERNAME_MAX_CHARS, valid_username};
use crate::ids::id_schema;
use crate::open::{Open, OpenEnum};
use crate::secret::SecretText;
use crate::text::BoundedText;
use crate::time::Timestamp;
use crate::users::UserLabel;

/// The most characters of a Java player's name: 16 (`McUsername`), and so
/// of an offline account's.
pub const MC_NAME_MAX_CHARS: usize = 16;
/// The most characters of an account's name in either edition: 32
/// (`AccountName`), for a gamertag may be longer than a Java name. An app
/// from before Bedrock accounts cuts a longer one after 16 (ADR-0074).
pub const ACCOUNT_NAME_MAX_CHARS: usize = AccountName::MAX_LEN;
/// The most characters of a link flow's user code: 16 (the port's rule).
pub const USER_CODE_MAX_CHARS: usize = 16;
/// The most characters of the verification link (the port's rule).
pub const VERIFICATION_URI_MAX_CHARS: usize = 256;

/// Where a link flow stands.
/// This union lists the values this version knows; a newer server may send
/// others, so code that branches on it keeps a default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkFlowState {
    /// Waiting for the user at Microsoft's page, until `expires_at`.
    Waiting,
    /// Microsoft approved it: the server checks the game and the profile,
    /// and stores the account.
    Finishing,
    /// The user declined at Microsoft's page.
    Declined,
    /// The code expired before the user approved it.
    Expired,
    /// The Minecraft account is linked already, by someone.
    Taken,
    /// The user owns their quota of accounts already.
    OverQuota,
    /// Minecraft's side refused the account; `reason` says why.
    Refused,
    /// Microsoft or the server failed, or the user's session ended: start
    /// again.
    Failed,
    /// The account is linked: `account_id`, `account_status` and `name`.
    Linked,
}

impl OpenEnum for LinkFlowState {
    const ALL: &'static [Self] = &[
        Self::Waiting,
        Self::Finishing,
        Self::Declined,
        Self::Expired,
        Self::Taken,
        Self::OverQuota,
        Self::Refused,
        Self::Failed,
        Self::Linked,
    ];

    fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Finishing => "finishing",
            Self::Declined => "declined",
            Self::Expired => "expired",
            Self::Taken => "taken",
            Self::OverQuota => "over_quota",
            Self::Refused => "refused",
            Self::Failed => "failed",
            Self::Linked => "linked",
        }
    }
}

/// How an account signs in to Minecraft.
/// This union lists the values this version knows; a newer server may send
/// others, so code that branches on it keeps a default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    /// Through Microsoft.
    Microsoft,
    /// Without any sign-in, for offline-mode servers in development only.
    Offline,
}

impl OpenEnum for AccountKind {
    const ALL: &'static [Self] = &[Self::Microsoft, Self::Offline];

    fn as_str(self) -> &'static str {
        match self {
            Self::Microsoft => "microsoft",
            Self::Offline => "offline",
        }
    }
}

impl From<account::AccountKind> for AccountKind {
    fn from(kind: account::AccountKind) -> Self {
        match kind {
            account::AccountKind::Microsoft => Self::Microsoft,
            account::AccountKind::Offline => Self::Offline,
        }
    }
}

/// Which edition of Minecraft an account plays (ADR-0067).
/// This union lists the values this version knows; a newer server may send
/// others, so code that branches on it keeps a default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Edition {
    /// Minecraft: Java Edition.
    Java,
    /// Minecraft: Bedrock Edition.
    Bedrock,
}

impl OpenEnum for Edition {
    const ALL: &'static [Self] = &[Self::Java, Self::Bedrock];

    fn as_str(self) -> &'static str {
        match self {
            Self::Java => "java",
            Self::Bedrock => "bedrock",
        }
    }
}

impl From<account::Edition> for Edition {
    fn from(edition: account::Edition) -> Self {
        match edition {
            account::Edition::Java => Self::Java,
            account::Edition::Bedrock => Self::Bedrock,
        }
    }
}

/// What an account's edition is where an older server names none: every
/// account it has is a Java account.
fn java() -> Open<Edition> {
    Edition::Java.into()
}

/// Where a linked account stands.
/// This union lists the values this version knows; a newer server may send
/// others, so code that branches on it keeps a default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    /// Waiting for someone above the linker to approve it; no bot can use
    /// it yet.
    Pending,
    /// Usable.
    Active,
    /// Microsoft refused its refresh token: it must be linked again.
    ReauthRequired,
    /// Minecraft's side refused it: it must be linked again.
    Refused,
}

impl OpenEnum for AccountStatus {
    const ALL: &'static [Self] = &[
        Self::Pending,
        Self::Active,
        Self::ReauthRequired,
        Self::Refused,
    ];

    fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::ReauthRequired => "reauth_required",
            Self::Refused => "refused",
        }
    }
}

impl From<account::AccountStatus> for AccountStatus {
    fn from(status: account::AccountStatus) -> Self {
        match status {
            account::AccountStatus::Pending => Self::Pending,
            account::AccountStatus::Active => Self::Active,
            account::AccountStatus::ReauthRequired => Self::ReauthRequired,
            account::AccountStatus::Refused(_) => Self::Refused,
        }
    }
}

/// Why Minecraft's side refused an account.
/// This union lists the values this version knows; a newer server may send
/// others, so code that branches on it keeps a default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RefusalReason {
    /// The account doesn't own Minecraft.
    NotOwned,
    /// The account has no Minecraft Java profile.
    NoProfile,
    /// Xbox Live banned the account.
    XboxBanned,
    /// The Microsoft account has no Xbox profile.
    XboxNoXboxProfile,
    /// Xbox Live isn't available in the account's country.
    XboxCountryUnavailable,
    /// The account needs adult verification.
    XboxAdultVerification,
    /// A child's account that an adult must add to a Microsoft family.
    XboxChildAccount,
    /// Another Xbox Live refusal.
    XboxOther,
    /// The account's refresh token now leads to another Minecraft profile.
    ProfileMismatch,
    /// The account has no player in Minecraft Bedrock.
    NoBedrockPlayer,
    /// The account's player is banned from Minecraft Bedrock.
    BedrockBanned,
}

impl OpenEnum for RefusalReason {
    const ALL: &'static [Self] = &[
        Self::NotOwned,
        Self::NoProfile,
        Self::XboxBanned,
        Self::XboxNoXboxProfile,
        Self::XboxCountryUnavailable,
        Self::XboxAdultVerification,
        Self::XboxChildAccount,
        Self::XboxOther,
        Self::ProfileMismatch,
        Self::NoBedrockPlayer,
        Self::BedrockBanned,
    ];

    fn as_str(self) -> &'static str {
        match self {
            Self::NotOwned => "not_owned",
            Self::NoProfile => "no_profile",
            Self::XboxBanned => "xbox_banned",
            Self::XboxNoXboxProfile => "xbox_no_xbox_profile",
            Self::XboxCountryUnavailable => "xbox_country_unavailable",
            Self::XboxAdultVerification => "xbox_adult_verification",
            Self::XboxChildAccount => "xbox_child_account",
            Self::XboxOther => "xbox_other",
            Self::ProfileMismatch => "profile_mismatch",
            Self::NoBedrockPlayer => "no_bedrock_player",
            Self::BedrockBanned => "bedrock_banned",
        }
    }
}

impl From<account::RefusalReason> for RefusalReason {
    fn from(reason: account::RefusalReason) -> Self {
        match reason {
            account::RefusalReason::NotOwned => Self::NotOwned,
            account::RefusalReason::NoProfile => Self::NoProfile,
            account::RefusalReason::XboxBanned => Self::XboxBanned,
            account::RefusalReason::XboxNoXboxProfile => Self::XboxNoXboxProfile,
            account::RefusalReason::XboxCountryUnavailable => Self::XboxCountryUnavailable,
            account::RefusalReason::XboxAdultVerification => Self::XboxAdultVerification,
            account::RefusalReason::XboxChildAccount => Self::XboxChildAccount,
            account::RefusalReason::XboxOther => Self::XboxOther,
            account::RefusalReason::ProfileMismatch => Self::ProfileMismatch,
            account::RefusalReason::NoBedrockPlayer => Self::NoBedrockPlayer,
            account::RefusalReason::BedrockBanned => Self::BedrockBanned,
        }
    }
}

/// `POST /accounts/link`: a started flow, for its creator only.
#[derive(Debug, Serialize, Deserialize, TS, ToSchema)]
pub struct LinkStartedResponse {
    /// The flow, for `GET /accounts/link/{flow_id}`.
    #[ts(type = "string")]
    #[schema(schema_with = id_schema)]
    pub flow_id: LinkFlowId,
    /// The code the user types at Microsoft's page: shown this once. Only
    /// a code the user started themselves may be entered (ADR-0018).
    #[ts(type = "string")]
    #[schema(schema_with = SecretText::<USER_CODE_MAX_CHARS>::schema)]
    pub user_code: SecretText<USER_CODE_MAX_CHARS>,
    /// Microsoft's page, where the user types the code.
    #[ts(type = "string")]
    #[schema(schema_with = BoundedText::<VERIFICATION_URI_MAX_CHARS>::schema)]
    pub verification_uri: BoundedText<VERIFICATION_URI_MAX_CHARS>,
    /// When the code expires.
    #[ts(type = "string")]
    #[schema(schema_with = Timestamp::schema)]
    pub expires_at: Timestamp,
}

/// `GET /accounts/link/{flow_id}`: where the flow stands. Each field but
/// `status` is there only for the states its docs name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct LinkFlowResponse {
    /// Where the flow stands.
    #[ts(as = "LinkFlowState")]
    #[schema(value_type = LinkFlowState)]
    pub status: Open<LinkFlowState>,
    /// `waiting`: when the code expires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    #[schema(schema_with = Timestamp::schema, nullable = false)]
    pub expires_at: Option<Timestamp>,
    /// `refused`: why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<RefusalReason>", optional)]
    #[schema(value_type = Option<RefusalReason>, nullable = false)]
    pub reason: Option<Open<RefusalReason>>,
    /// `linked`: the new account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    #[schema(schema_with = id_schema, nullable = false)]
    pub account_id: Option<AccountId>,
    /// `linked`: `pending` until approved, or `active` for the Owner's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<AccountStatus>", optional)]
    #[schema(value_type = Option<AccountStatus>, nullable = false)]
    pub account_status: Option<Open<AccountStatus>>,
    /// `linked`: the account's name, a Java name or a gamertag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    #[schema(schema_with = BoundedText::<ACCOUNT_NAME_MAX_CHARS>::schema, nullable = false)]
    pub name: Option<BoundedText<ACCOUNT_NAME_MAX_CHARS>>,
    /// `linked`: the edition the account plays; an older server names none,
    /// and it's Java's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<Edition>", optional)]
    #[schema(value_type = Option<Edition>, nullable = false)]
    pub edition: Option<Open<Edition>>,
}

/// `POST /accounts/offline`: an offline account named `name`, while the
/// server allows them (`[accounts] allow_offline`).
#[derive(Debug, Serialize, Deserialize, Validate, TS, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateOfflineAccountRequest {
    /// The Minecraft name: 3 to 16 letters, digits or `_`, unique in any
    /// case.
    #[garde(custom(valid_mc_name))]
    #[ts(type = "string")]
    #[schema(schema_with = SecretText::<MC_NAME_MAX_CHARS>::schema)]
    pub name: SecretText<MC_NAME_MAX_CHARS>,
}

/// The garde rule of a Minecraft name: a valid `McUsername`. The message
/// names the rule, never the text.
fn valid_mc_name<C>(name: &SecretText<MC_NAME_MAX_CHARS>, _context: &C) -> garde::Result {
    name.expose()
        .parse::<McUsername>()
        .map(drop)
        .map_err(|_| garde::Error::new("must be 3 to 16 letters, digits or `_`"))
}

/// What a user may do with an account (Plan.md §7.3): `view` < `control` <
/// `manage`.
/// This union lists the values this version knows; a newer server may send
/// others, so code that branches on it keeps a default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum GrantLevel {
    /// See the bot: its status, settings and chat.
    View,
    /// Start and stop it, and send plain chat and allowlisted commands.
    Control,
    /// Everything: any command, its settings, its grants, linking it again
    /// and deleting it.
    Manage,
}

impl OpenEnum for GrantLevel {
    const ALL: &'static [Self] = &[Self::View, Self::Control, Self::Manage];

    fn as_str(self) -> &'static str {
        match self {
            Self::View => "view",
            Self::Control => "control",
            Self::Manage => "manage",
        }
    }
}

impl From<authz::GrantLevel> for GrantLevel {
    fn from(level: authz::GrantLevel) -> Self {
        match level {
            authz::GrantLevel::View => Self::View,
            authz::GrantLevel::Control => Self::Control,
            authz::GrantLevel::Manage => Self::Manage,
        }
    }
}

impl From<GrantLevel> for authz::GrantLevel {
    fn from(level: GrantLevel) -> Self {
        match level {
            GrantLevel::View => Self::View,
            GrantLevel::Control => Self::Control,
            GrantLevel::Manage => Self::Manage,
        }
    }
}

/// An account as `GET /accounts`, `GET /accounts/awaiting-approval` and
/// `GET /accounts/{id}` show it to the caller, and as approving it answers.
/// Who owns it is shown only to Admins, the Owner and whoever holds Manage
/// on it (ADR-0018, group E).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct AccountResponse {
    /// The account's ID.
    #[ts(type = "string")]
    #[schema(schema_with = id_schema)]
    pub id: AccountId,
    /// The name as its edition shows it: a Java name, or a gamertag, which
    /// may have spaces and a `#`.
    #[ts(type = "string")]
    #[schema(schema_with = BoundedText::<ACCOUNT_NAME_MAX_CHARS>::schema)]
    pub name: BoundedText<ACCOUNT_NAME_MAX_CHARS>,
    /// How it signs in.
    #[ts(as = "AccountKind")]
    #[schema(value_type = AccountKind)]
    pub kind: Open<AccountKind>,
    /// The edition it plays.
    // Always sent, so required in the schema; an answer from an older server,
    // without it, reads as Java's.
    #[serde(default = "java")]
    #[ts(as = "Edition")]
    #[schema(value_type = Edition, required = true)]
    pub edition: Open<Edition>,
    /// Where it stands.
    #[ts(as = "AccountStatus")]
    #[schema(value_type = AccountStatus)]
    pub status: Open<AccountStatus>,
    /// `refused`: why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<RefusalReason>", optional)]
    #[schema(value_type = Option<RefusalReason>, nullable = false)]
    pub reason: Option<Open<RefusalReason>>,
    /// What the caller may do with it: their own grant, or the Manage their
    /// role or ownership gives them, whichever is higher.
    #[ts(as = "GrantLevel")]
    #[schema(value_type = GrantLevel)]
    pub level: Open<GrantLevel>,
    /// Whether the caller may leave it: they hold a grant, and neither
    /// ownership nor their role gives them Manage (ADR-0020, U83).
    pub leavable: bool,
    /// Who linked it, and so owns it: for Admins, the Owner and Manage only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(nullable = false)]
    pub owner: Option<UserLabel>,
    /// When it was linked: shown with `owner`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    #[schema(schema_with = Timestamp::schema, nullable = false)]
    pub linked_at: Option<Timestamp>,
}

/// One page of accounts, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct AccountPage {
    /// The accounts.
    pub items: Vec<AccountResponse>,
    /// The `before` of the next page, when one follows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    #[schema(schema_with = id_schema, nullable = false)]
    pub next: Option<AccountId>,
}

/// The 422 message on `username` for every name that can't be given a
/// grant: one answer for an unknown name, a disabled user, and someone who
/// already has access through their role or ownership (the user's text,
/// ADR-0018, group E).
pub const UNGRANTABLE: &str =
    "can't be given a grant: unknown, disabled, or already has access; check the name";

/// `POST /accounts/{id}/grants`: share the account with the user named
/// `username`. Every name that can't be granted gets the same answer, so it
/// tells nothing about which users exist.
#[derive(Debug, Serialize, Deserialize, Validate, TS, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateGrantRequest {
    /// The grantee's username, in any case.
    #[garde(custom(valid_username))]
    #[ts(type = "string")]
    #[schema(schema_with = SecretText::<USERNAME_MAX_CHARS>::schema)]
    pub username: SecretText<USERNAME_MAX_CHARS>,
    /// What they may do with it.
    #[garde(skip)]
    pub level: GrantLevel,
}

/// `?q=`: what's typed so far of a username (ADR-0020, U110, S127). It may be
/// a password in the wrong field, so it's a [`SecretText`], which `Debug` never
/// shows. A parameter that isn't this one, or one given twice, is refused.
#[derive(Debug, Serialize, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct GrantCandidatesQuery {
    /// The start of a username, in any case.
    #[garde(custom(valid_username_prefix))]
    pub q: SecretText<USERNAME_MAX_CHARS>,
}

/// The garde rule of `?q=`: it could start a username.
fn valid_username_prefix<C>(q: &SecretText<USERNAME_MAX_CHARS>, _context: &C) -> garde::Result {
    UsernamePrefix::try_from(q.expose())
        .map(drop)
        .map_err(|_| garde::Error::new("must be the start of a username"))
}

/// `GET /accounts/{id}/grant-candidates`: the usernames that start with
/// what's typed and can be given a grant on the account, in order, at most 8
/// of them. Only names: never a role or an ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct GrantCandidates {
    /// The usernames.
    pub usernames: Vec<String>,
}

/// `PUT /accounts/{id}/grants/{user}`: change the user's grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Validate, TS, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeGrantRequest {
    /// What they may do with it from now on.
    #[garde(skip)]
    pub level: GrantLevel,
}

/// A grant as `GET /accounts/{id}/grants` lists it, and as creating or
/// changing one answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct GrantResponse {
    /// Who it's for.
    pub user: UserLabel,
    /// What it allows.
    #[ts(as = "GrantLevel")]
    #[schema(value_type = GrantLevel)]
    pub level: Open<GrantLevel>,
    /// Who set it last.
    pub granted_by: UserLabel,
    /// When it was set last.
    #[ts(type = "string")]
    #[schema(schema_with = Timestamp::schema)]
    pub granted_at: Timestamp,
    /// Whether the grantee's role gives them Manage on the account now, so
    /// the grant adds nothing for the time being: in a listing, for who may
    /// review the account's owner only (ADR-0020, S90). It would tell anyone
    /// else the grantee's role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(nullable = false)]
    pub dormant: Option<bool>,
}

/// `GET /accounts/{id}/grants`: one page of grants, newest grantee first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct GrantPage {
    /// The grants.
    pub items: Vec<GrantResponse>,
    /// The `before` of the next page, when one follows: a user's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    #[schema(schema_with = id_schema, nullable = false)]
    pub next: Option<UserId>,
}

/// An account named by its ID, its name and its edition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct AccountLabel {
    /// The account's ID.
    #[ts(type = "string")]
    #[schema(schema_with = id_schema)]
    pub id: AccountId,
    /// Its name, a Java name or a gamertag.
    #[ts(type = "string")]
    #[schema(schema_with = BoundedText::<ACCOUNT_NAME_MAX_CHARS>::schema)]
    pub name: BoundedText<ACCOUNT_NAME_MAX_CHARS>,
    /// The edition it plays.
    // Always sent, so required in the schema; an answer from an older server,
    // without it, reads as Java's.
    #[serde(default = "java")]
    #[ts(as = "Edition")]
    #[schema(value_type = Edition, required = true)]
    pub edition: Open<Edition>,
}

/// A grant a user holds, as `GET /users/{id}/grants` lists it: the review
/// at a role change (the Owner's; ADR-0020, S50).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct HeldGrantResponse {
    /// The account it shares.
    pub account: AccountLabel,
    /// Who owns the account.
    pub owner: UserLabel,
    /// What it allows.
    #[ts(as = "GrantLevel")]
    #[schema(value_type = GrantLevel)]
    pub level: Open<GrantLevel>,
    /// Who set it last.
    pub granted_by: UserLabel,
    /// When it was set last.
    #[ts(type = "string")]
    #[schema(schema_with = Timestamp::schema)]
    pub granted_at: Timestamp,
    /// Whether it's dormant: the user's role gives Manage on the account
    /// now, so the grant adds nothing, and it counts again after a demotion.
    pub dormant: bool,
}

/// `GET /users/{id}/grants`: one page of the grants a user holds, newest
/// account first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct HeldGrantPage {
    /// The grants.
    pub items: Vec<HeldGrantResponse>,
    /// The `before` of the next page, when one follows: an account's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    #[schema(schema_with = id_schema, nullable = false)]
    pub next: Option<AccountId>,
}

/// The new offline account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, ToSchema)]
pub struct CreatedOfflineAccountResponse {
    /// The account's ID.
    #[ts(type = "string")]
    #[schema(schema_with = id_schema)]
    pub id: AccountId,
    /// Its Minecraft name, as sent.
    #[ts(type = "string")]
    #[schema(schema_with = BoundedText::<MC_NAME_MAX_CHARS>::schema)]
    pub name: BoundedText<MC_NAME_MAX_CHARS>,
    /// `offline`.
    #[ts(as = "AccountKind")]
    #[schema(value_type = AccountKind)]
    pub kind: Open<AccountKind>,
    /// `java`: only Java Edition has servers without a sign-in.
    // Always sent, so required in the schema; an answer from an older server,
    // without it, reads as Java's.
    #[serde(default = "java")]
    #[ts(as = "Edition")]
    #[schema(value_type = Edition, required = true)]
    pub edition: Open<Edition>,
    /// `active`: an offline account needs no approval.
    #[ts(as = "AccountStatus")]
    #[schema(value_type = AccountStatus)]
    pub status: Open<AccountStatus>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn every_state_names_itself_as_serde_does() {
        for state in LinkFlowState::ALL {
            assert_eq!(serde_json::to_value(state).unwrap(), json!(state.as_str()));
        }
    }

    #[test]
    fn every_status_and_reason_names_itself_as_serde_does_and_as_fleet_core_does() {
        for reason in account::RefusalReason::ALL {
            let api = RefusalReason::from(reason);

            assert_eq!(serde_json::to_value(api).unwrap(), json!(reason.as_str()));
            assert_eq!(api.as_str(), reason.as_str());
        }
        for status in [
            account::AccountStatus::Pending,
            account::AccountStatus::Active,
            account::AccountStatus::ReauthRequired,
            account::AccountStatus::Refused(account::RefusalReason::NotOwned),
        ] {
            let api = AccountStatus::from(status);

            assert_eq!(serde_json::to_value(api).unwrap(), json!(status.as_str()));
            assert_eq!(api.as_str(), status.as_str());
        }
        assert_eq!(AccountStatus::ALL.len(), 4);
        assert_eq!(RefusalReason::ALL.len(), account::RefusalReason::ALL.len());
    }

    #[test]
    fn the_responses_round_trip_and_leave_out_what_isnt_there() {
        let started = json!({
            "flow_id": "018bcfe5-6800-7707-8707-070707070707",
            "user_code": "B7X4-KDLQ",
            "verification_uri": "https://www.microsoft.com/link",
            "expires_at": "2027-01-15T08:15:00.000Z"
        });
        let waiting = json!({ "status": "waiting", "expires_at": "2027-01-15T08:15:00.000Z" });
        let refused = json!({ "status": "refused", "reason": "xbox_child_account" });
        let linked = json!({
            "status": "linked",
            "account_id": "018bcfe5-6800-7101-8101-010101010101",
            "account_status": "pending",
            "name": "AfkBot1",
            "edition": "java"
        });
        let declined = json!({ "status": "declined" });

        let started_back: LinkStartedResponse = serde_json::from_value(started.clone()).unwrap();
        assert_eq!(serde_json::to_value(started_back).unwrap(), started);
        for flow in [waiting, refused, linked, declined] {
            let back: LinkFlowResponse = serde_json::from_value(flow.clone()).unwrap();
            assert_eq!(serde_json::to_value(back).unwrap(), flow);
        }
    }

    #[test]
    fn a_state_status_or_reason_a_newer_server_sends_still_reads() {
        let read: LinkFlowResponse = serde_json::from_value(json!({
            "status": "paused",
            "reason": "xbox_new_rule",
            "account_status": "frozen",
            "edition": "console"
        }))
        .unwrap();

        assert_eq!(read.status.known(), None);
        assert_eq!(read.status.as_str(), "paused");
        assert_eq!(read.reason.unwrap().as_str(), "xbox_new_rule");
        assert_eq!(read.account_status.unwrap().as_str(), "frozen");
        assert_eq!(read.edition.unwrap().as_str(), "console");
    }

    #[test]
    fn every_kind_names_itself_as_serde_does_and_as_fleet_core_does() {
        for kind in [
            account::AccountKind::Microsoft,
            account::AccountKind::Offline,
        ] {
            let api = AccountKind::from(kind);

            assert_eq!(serde_json::to_value(api).unwrap(), json!(kind.as_str()));
            assert_eq!(api.as_str(), kind.as_str());
        }
        assert_eq!(AccountKind::ALL.len(), 2);
    }

    #[test]
    fn every_edition_names_itself_as_serde_does_and_as_fleet_core_does() {
        for edition in account::Edition::ALL {
            let api = Edition::from(edition);

            assert_eq!(serde_json::to_value(api).unwrap(), json!(edition.as_str()));
            assert_eq!(api.as_str(), edition.as_str());
        }
        assert_eq!(Edition::ALL.len(), account::Edition::ALL.len());
    }

    /// The app may be newer than its server: every account of one that
    /// doesn't say is a Java account.
    #[test]
    fn an_account_an_older_server_answers_is_a_java_account() {
        let account = json!({
            "id": "018bcfe5-6800-7101-8101-010101010101",
            "name": "AfkBot1",
            "kind": "microsoft",
            "status": "active",
            "level": "view",
            "leavable": true
        });
        let label = json!({
            "id": "018bcfe5-6800-7101-8101-010101010101",
            "name": "AfkBot1"
        });
        let created = json!({
            "id": "018bcfe5-6800-7101-8101-010101010101",
            "name": "AfkBot1",
            "kind": "offline",
            "status": "active"
        });

        let account: AccountResponse = serde_json::from_value(account).unwrap();
        let label: AccountLabel = serde_json::from_value(label).unwrap();
        let created: CreatedOfflineAccountResponse = serde_json::from_value(created).unwrap();

        assert_eq!(account.edition.known(), Some(Edition::Java));
        assert_eq!(label.edition.known(), Some(Edition::Java));
        assert_eq!(created.edition.known(), Some(Edition::Java));
    }

    #[test]
    fn a_bedrock_accounts_edition_reads_as_bedrock_and_an_unknown_one_stays_text() {
        let label = |edition: &str| {
            json!({
                "id": "018bcfe5-6800-7101-8101-010101010101",
                "name": "AfkBot1",
                "edition": edition
            })
        };

        let bedrock: AccountLabel = serde_json::from_value(label("bedrock")).unwrap();
        let other: AccountLabel = serde_json::from_value(label("console")).unwrap();

        assert_eq!(bedrock.edition.known(), Some(Edition::Bedrock));
        assert_eq!(serde_json::to_value(bedrock).unwrap(), label("bedrock"));
        assert_eq!(other.edition.known(), None);
        assert_eq!(other.edition.as_str(), "console");
    }

    #[test]
    fn an_offline_request_takes_a_minecraft_name() {
        let request: CreateOfflineAccountRequest =
            serde_json::from_value(json!({ "name": "Afk_Bot1" })).unwrap();

        assert_eq!(request.name.expose(), "Afk_Bot1");
        assert!(request.validate().is_ok());
    }

    #[test]
    fn an_offline_request_refuses_what_isnt_a_minecraft_name() {
        for name in ["ab", "seventeen_chars_x", "Afk Bot", "Afk-Bot", "Äfk"] {
            let request: CreateOfflineAccountRequest =
                serde_json::from_value(json!({ "name": name })).unwrap();

            let report = request.validate().unwrap_err();

            let text = report.to_string();
            assert!(
                text.contains("must be 3 to 16 letters, digits or `_`"),
                "{text}"
            );
            assert!(!text.contains(name), "{text}");
        }
    }

    #[test]
    fn an_offline_request_refuses_unknown_missing_and_mistyped_fields() {
        let read = |body| serde_json::from_value::<CreateOfflineAccountRequest>(body);

        assert!(read(json!({ "name": "AfkBot1", "kind": "offline" })).is_err());
        assert!(read(json!({})).is_err());
        assert!(read(json!({ "name": 1 })).is_err());
    }

    #[test]
    fn the_offline_answer_round_trips_and_its_request_hides_the_name() {
        let created = json!({
            "id": "018bcfe5-6800-7101-8101-010101010101",
            "name": "AfkBot1",
            "kind": "offline",
            "edition": "java",
            "status": "active"
        });
        let request: CreateOfflineAccountRequest =
            serde_json::from_value(json!({ "name": "Secret_Name1" })).unwrap();

        let back: CreatedOfflineAccountResponse = serde_json::from_value(created.clone()).unwrap();

        assert_eq!(serde_json::to_value(back).unwrap(), created);
        assert!(!format!("{request:?}").contains("Secret_Name1"));
    }

    #[test]
    fn every_level_names_itself_as_serde_does_and_as_fleet_core_does_both_ways() {
        for level in [
            authz::GrantLevel::View,
            authz::GrantLevel::Control,
            authz::GrantLevel::Manage,
        ] {
            let api = GrantLevel::from(level);

            assert_eq!(serde_json::to_value(api).unwrap(), json!(level.as_str()));
            assert_eq!(api.as_str(), level.as_str());
            assert_eq!(authz::GrantLevel::from(api), level);
        }
        assert_eq!(GrantLevel::ALL.len(), 3);
    }

    #[test]
    fn an_account_and_its_page_round_trip_and_leave_out_what_isnt_there() {
        let shown_to_its_owner = json!({
            "id": "018bcfe5-6800-7101-8101-010101010101",
            "name": "AfkBot1",
            "kind": "microsoft",
            "edition": "java",
            "status": "refused",
            "reason": "not_owned",
            "level": "manage",
            "leavable": false,
            "owner": { "id": "018bcfe5-6800-7202-8202-020202020202", "username": "alice" },
            "linked_at": "2027-01-15T08:00:00.000Z"
        });
        let shown_to_a_grantee = json!({
            "id": "018bcfe5-6800-7101-8101-010101010101",
            "name": "AfkBot1",
            "kind": "offline",
            "edition": "java",
            "status": "active",
            "level": "view",
            "leavable": true
        });
        let page = json!({ "items": [shown_to_a_grantee.clone()] });
        let more = json!({
            "items": [],
            "next": "018bcfe5-6800-7101-8101-010101010101"
        });

        for account in [shown_to_its_owner, shown_to_a_grantee] {
            let back: AccountResponse = serde_json::from_value(account.clone()).unwrap();
            assert_eq!(serde_json::to_value(back).unwrap(), account);
        }
        for page in [page, more] {
            let back: AccountPage = serde_json::from_value(page.clone()).unwrap();
            assert_eq!(serde_json::to_value(back).unwrap(), page);
        }
    }

    #[test]
    fn a_level_a_newer_server_sends_still_reads() {
        let read: AccountResponse = serde_json::from_value(json!({
            "id": "018bcfe5-6800-7101-8101-010101010101",
            "name": "AfkBot1",
            "kind": "bedrock",
            "status": "active",
            "level": "admin",
            "leavable": false
        }))
        .unwrap();

        assert_eq!(read.level.known(), None);
        assert_eq!(read.level.as_str(), "admin");
        assert_eq!(read.kind.as_str(), "bedrock");
    }

    /// A server newer than the app refuses accounts for reasons the app has
    /// no name for: its list must still show every account.
    #[test]
    fn an_account_refused_for_a_reason_only_a_newer_server_knows_still_reads() {
        let read: AccountResponse = serde_json::from_value(json!({
            "id": "018bcfe5-6800-7101-8101-010101010101",
            "name": "AfkBot1",
            "kind": "microsoft",
            "edition": "bedrock",
            "status": "refused",
            "reason": "bedrock_new_rule",
            "level": "manage",
            "leavable": false
        }))
        .unwrap();

        let reason = read.reason.unwrap();
        assert_eq!(read.status.known(), Some(AccountStatus::Refused));
        assert_eq!(reason.known(), None);
        assert_eq!(reason.as_str(), "bedrock_new_rule");
    }

    #[test]
    fn a_grant_and_its_page_round_trip() {
        let grant = json!({
            "user": { "id": "018bcfe5-6800-7202-8202-020202020202", "username": "bob" },
            "level": "control",
            "granted_by": { "id": "018bcfe5-6800-7303-8303-030303030303", "username": "alice" },
            "granted_at": "2027-01-15T08:00:00.000Z"
        });
        let page = json!({
            "items": [grant.clone()],
            "next": "018bcfe5-6800-7202-8202-020202020202"
        });

        let back: GrantResponse = serde_json::from_value(grant.clone()).unwrap();
        let page_back: GrantPage = serde_json::from_value(page.clone()).unwrap();

        assert_eq!(serde_json::to_value(back).unwrap(), grant);
        assert_eq!(serde_json::to_value(page_back).unwrap(), page);
    }

    #[test]
    fn a_grant_request_takes_a_username_and_a_level_and_hides_the_name() {
        let request: CreateGrantRequest =
            serde_json::from_value(json!({ "username": "Secret.Friend", "level": "manage" }))
                .unwrap();

        assert_eq!(request.username.expose(), "Secret.Friend");
        assert_eq!(request.level, GrantLevel::Manage);
        assert!(request.validate().is_ok());
        assert!(!format!("{request:?}").contains("Secret.Friend"));
    }

    #[test]
    fn a_grant_request_refuses_what_isnt_a_username_without_echoing_it() {
        for name in ["ab", "-starts-with-a-dash", "has space", "ünicode"] {
            let request: CreateGrantRequest =
                serde_json::from_value(json!({ "username": name, "level": "view" })).unwrap();

            let report = request.validate().unwrap_err();

            let text = report.to_string();
            assert!(text.contains("username"), "{text}");
            assert!(text.contains("must be 3 to 32 letters"), "{text}");
            assert!(!text.contains(name), "{text}");
        }
    }

    #[test]
    fn the_grant_requests_refuse_unknown_missing_and_mistyped_fields() {
        let create = |body| serde_json::from_value::<CreateGrantRequest>(body);
        let change = |body| serde_json::from_value::<ChangeGrantRequest>(body);

        assert!(create(json!({ "username": "bob", "level": "view", "x": 1 })).is_err());
        assert!(create(json!({ "username": "bob" })).is_err());
        assert!(create(json!({ "username": "bob", "level": "owner" })).is_err());
        assert!(change(json!({ "level": "view", "x": 1 })).is_err());
        assert!(change(json!({})).is_err());
        assert!(change(json!({ "level": "Manage" })).is_err());
        assert!(
            change(json!({ "level": "manage" }))
                .unwrap()
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn the_started_flow_shows_no_code_in_debug() {
        let started: LinkStartedResponse = serde_json::from_value(json!({
            "flow_id": "018bcfe5-6800-7707-8707-070707070707",
            "user_code": "CODECODE",
            "verification_uri": "https://www.microsoft.com/link",
            "expires_at": "2027-01-15T08:15:00.000Z"
        }))
        .unwrap();

        let shown = format!("{started:?}");

        assert!(!shown.contains("CODECODE"), "{shown}");
    }
}

//! Storing a linked account (see the [module docs](super)).
//!
//! Before any transaction, the account's ID and its bot's are minted from
//! one read of the clock, which is also the account's `created_at`, and its
//! refresh token is sealed for it, a Bedrock account's with its device;
//! every audit entry the commit may need is built before each one (ADR-0015).
//! One transaction then:
//! 1. reads the creator and the session that started the flow again: a
//!    revoked session, a logout, or a disabled or deleted creator stores
//!    nothing, and the flow fails; so does a Bedrock account whose creator
//!    may not link one any more (ADR-0074);
//! 2. counts the creator's accounts against the Member quota (`over_quota`,
//!    recorded as an `account.link` Failure);
//! 3. inserts the account, `pending`, or `active` for the Owner, and its
//!    bot (no server, `afk`, stopped; ADR-0019, S35); an already linked
//!    Minecraft account is `taken` (recorded the same way, naming nobody in
//!    the answer);
//! 4. commits with `account.link`.
//!
//! Linking an account again (P9.6) seals the token for the account's own ID
//! and commits differently: it reads the creator and their session, then
//! the account, its owner's role and the creator's grant, and asks
//! `authorize()` again (a gone account, a lost grant or a pending account
//! stores nothing, and the flow fails); a profile with another UUID than
//! the account's, or another Xbox ID, ends the flow
//! `refused`/`profile_mismatch` with an
//! `account.relink` Failure; otherwise the new envelope replaces exactly
//! the one read, the account is `active` again, with the profile's current
//! name, and `account.relink` is recorded.
//!
//! A busy database is retried with the finishing phase's backoff; any other
//! failure ends the flow `failed` with one `error` line.

use chrono::{DateTime, Utc};
use fleet_core::account::{AccountStatus, RefusalReason, new_link_status, over_quota};
use fleet_core::audit::{AuditAction, AuditError, AuditMetadata, AuditOutcome, AuditTarget};
use fleet_core::id::{AccountId, BotId};
use fleet_core::mode::ModePreset;
use fleet_core::system::mint;
use tracing::{error, info, warn};

use super::poller::{Retries, Running, Target, pause};
use super::sign_in::{Again, Profile};
use super::{Inner, LinkFlowStatus, may_play, may_relink, playing};
use crate::app::accounts::naming;
use crate::app::users::recheck;
use crate::ports::accounts::{InsertAccountError, McAccount};
use crate::ports::audit::NewAuditEntry;
use crate::ports::bots::NewBot;
use crate::ports::store::StoreError;

/// What a commit that can't succeed logs.
const FAILED: &str = "a link flow couldn't store the account, and the flow ended";
/// What a busy database that's retried logs.
const BUSY: &str = "the database was busy storing a link flow's account; the flow tries again";
/// What a commit for a gone session or creator logs.
const GONE: &str = "a link flow's session or creator is gone; nothing was stored";
/// What a Bedrock link logs whose creator may not link one any more.
const NOT_ALLOWED: &str =
    "a link flow's creator may not link a Bedrock account any more; nothing was stored";
/// What linking an account again logs when it may not any more.
const NOT_RELINKABLE: &str = "a link flow's account is gone, pending, or no longer the creator's to link again; nothing was stored";

/// The entries one commit may record.
struct Entries {
    pending: NewAuditEntry,
    active: NewAuditEntry,
    taken: NewAuditEntry,
    over_quota: NewAuditEntry,
}

/// The IDs a flow's commit stores under: a new account and its bot, or the
/// account linked again, which keeps its bot.
#[derive(Debug, Clone, Copy)]
enum Ids {
    /// A new account.
    Link { account: AccountId, bot: BotId },
    /// An account linked again.
    Relink { account: AccountId },
}

impl Ids {
    /// The account's ID.
    const fn account(self) -> AccountId {
        match self {
            Self::Link { account, .. } | Self::Relink { account } => account,
        }
    }
}

/// Stores the account of `profile` with what signs it in `again`; `None`
/// when the flow was cancelled before a commit started.
pub(super) async fn store(
    inner: &Inner,
    running: &Running,
    again: Again,
    profile: &Profile,
    retries: &mut Retries,
) -> Option<LinkFlowStatus> {
    let now = inner.ports.clock.now();
    let random = inner.ports.random.as_ref();
    let minted = match running.target {
        // The bot's ID is drawn from the same time, right after the account's.
        Target::Link(_) => mint(now, random)
            .and_then(|account| mint(now, random).map(|bot| Ids::Link { account, bot })),
        Target::Relink { account } => Ok(Ids::Relink { account }),
    };
    let ids = match minted {
        Ok(ids) => ids,
        Err(failure) => {
            error!(flow_id = %running.id, error = %failure, "{FAILED}");
            return Some(LinkFlowStatus::Failed);
        }
    };
    let id = ids.account();
    let sealed = again.seal(inner.ports.vault.as_ref(), id);
    drop(again);
    let sealed = match sealed {
        Ok(sealed) => sealed,
        Err(failure) => {
            error!(flow_id = %running.id, error = %failure, "{FAILED}");
            return Some(LinkFlowStatus::Failed);
        }
    };
    loop {
        if running.cancel.is_cancelled() {
            return None;
        }
        let committed = match ids {
            Ids::Link { account, bot } => {
                commit(inner, running, account, bot, now, &sealed, profile).await
            }
            Ids::Relink { account } => relink(inner, running, account, &sealed, profile).await,
        };
        match committed {
            Ok(status) => return Some(status),
            Err(Failed::Store(StoreError::Busy)) => {
                let Some(delay) = retries.next(inner.ports.clock.now()) else {
                    error!(flow_id = %running.id, error = %StoreError::Busy, "{FAILED}");
                    return Some(LinkFlowStatus::Failed);
                };
                warn!(flow_id = %running.id, "{BUSY}");
                if !pause(inner, &running.cancel, delay).await {
                    return None;
                }
            }
            Err(failure) => {
                error!(flow_id = %running.id, error = %failure, "{FAILED}");
                return Some(LinkFlowStatus::Failed);
            }
        }
    }
}

/// Why one commit failed.
#[derive(Debug, thiserror::Error)]
enum Failed {
    /// An audit entry couldn't be built.
    #[error("the audit entry can't be built")]
    Audit(#[from] AuditError),
    /// The database failed.
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// One transaction; see the [module docs](self). `created_at` is the time
/// `id` and `bot` were minted from.
async fn commit(
    inner: &Inner,
    running: &Running,
    id: AccountId,
    bot: BotId,
    created_at: DateTime<Utc>,
    sealed: &[u8],
    profile: &Profile,
) -> Result<LinkFlowStatus, Failed> {
    let creator = running.by.actor.id;
    let entries = entries(inner, running, id, bot, profile)?;
    let mut tx = inner.ports.store.write().await?;
    let Some(acting) = recheck(tx.as_mut(), &running.by).await? else {
        info!(user_id = %creator, flow_id = %running.id, "{GONE}");
        return Ok(LinkFlowStatus::Failed);
    };
    let role = acting.actor.role;
    if may_play(&acting.actor, profile.player().edition()).is_err() {
        info!(user_id = %creator, flow_id = %running.id, "{NOT_ALLOWED}");
        return Ok(LinkFlowStatus::Failed);
    }
    let owned = tx.accounts().count_owned_by(creator).await?;
    if over_quota(role, owned, inner.settings.max_per_member.get()) {
        tx.commit(entries.over_quota).await?;
        return Ok(LinkFlowStatus::OverQuota);
    }
    let status = new_link_status(role);
    let account = McAccount {
        id,
        owner: creator,
        name: profile.name(),
        created_at,
        credential: profile.credential(sealed, status),
    };
    match tx.accounts().insert(&account).await {
        Ok(()) => {}
        Err(InsertAccountError::Taken) => {
            tx.commit(entries.taken).await?;
            return Ok(LinkFlowStatus::Taken);
        }
        Err(InsertAccountError::Store(failure)) => return Err(failure.into()),
    }
    tx.bots()
        .insert(&NewBot {
            id: bot,
            account: id,
            mode: ModePreset::Afk.id(),
        })
        .await?;
    let linked = match status {
        AccountStatus::Active => entries.active,
        AccountStatus::Pending | AccountStatus::ReauthRequired | AccountStatus::Refused(_) => {
            entries.pending
        }
    };
    tx.commit(linked).await?;
    inner.ports.live_hints.bots(&[bot]);
    Ok(LinkFlowStatus::Linked {
        account: id,
        status,
        name: account.name,
    })
}

/// One transaction of a link again; see the [module docs](self).
async fn relink(
    inner: &Inner,
    running: &Running,
    id: AccountId,
    sealed: &[u8],
    profile: &Profile,
) -> Result<LinkFlowStatus, Failed> {
    let creator = running.by.actor.id;
    let entry = |outcome| {
        inner
            .audit
            .entry(AuditAction::ACCOUNT_RELINK, outcome)
            .actor(creator)
            .ip(running.by.ip)
            .target(AuditTarget::Account(id))
    };
    let edition = profile.player().edition();
    let mismatch = entry(AuditOutcome::Failure).metadata(playing(
        AuditMetadata::new()
            .text("reason", RefusalReason::ProfileMismatch.as_str())?
            .id("flow", running.id)?,
        edition,
    )?);
    let mut tx = inner.ports.store.write().await?;
    let Some(acting) = recheck(tx.as_mut(), &running.by).await? else {
        info!(user_id = %creator, flow_id = %running.id, "{GONE}");
        return Ok(LinkFlowStatus::Failed);
    };
    // The account as the creator may link it again now, then the envelope
    // the new one replaces.
    let listed = tx
        .accounts()
        .listed(id, creator)
        .await?
        .filter(|listed| may_relink(&acting.actor, listed).is_ok());
    let stored = match listed {
        Some(_) => tx.accounts().find(id).await?,
        None => None,
    };
    let replaced = stored.and_then(|account| profile.envelope_of(account.credential));
    let (Some(listed), Some(replaced)) = (listed, replaced) else {
        info!(user_id = %creator, flow_id = %running.id, account_id = %id, "{NOT_RELINKABLE}");
        return Ok(LinkFlowStatus::Failed);
    };
    if listed.player != profile.player() {
        tx.commit(mismatch).await?;
        return Ok(LinkFlowStatus::Refused(RefusalReason::ProfileMismatch));
    }
    let name = profile.name();
    if !tx.accounts().relink(id, &replaced, sealed, &name).await? {
        info!(user_id = %creator, flow_id = %running.id, account_id = %id, "{NOT_RELINKABLE}");
        return Ok(LinkFlowStatus::Failed);
    }
    let bot = tx.bots().id_of_account(id).await?;
    let metadata = AuditMetadata::new()
        .id("flow", running.id)?
        .text("previous_status", listed.status.as_str())?
        .text("name", name.as_str())?;
    let mut metadata = playing(metadata, edition)?;
    if listed.name != name {
        metadata = metadata.text("previous_name", listed.name.as_str())?;
    }
    tx.commit(entry(AuditOutcome::Success).metadata(metadata))
        .await?;
    inner.ports.live_hints.bots(bot.as_slice());
    Ok(LinkFlowStatus::Linked {
        account: id,
        status: AccountStatus::Active,
        name,
    })
}

/// The commit's entries, built before its transaction: a Success for
/// either status the role may decide, and a Failure for each refusal.
fn entries(
    inner: &Inner,
    running: &Running,
    id: AccountId,
    bot: BotId,
    profile: &Profile,
) -> Result<Entries, AuditError> {
    let creator = running.by.actor.id;
    let who = || {
        let metadata = AuditMetadata::new()
            .text("kind", profile.player().kind().as_str())?
            .text("name", profile.name().as_str())?;
        naming(metadata, profile.player())
    };
    let entry = |outcome| {
        inner
            .audit
            .entry(AuditAction::ACCOUNT_LINK, outcome)
            .actor(creator)
            .ip(running.by.ip)
    };
    let failure = |reason: &str| -> Result<NewAuditEntry, AuditError> {
        Ok(entry(AuditOutcome::Failure)
            .target(AuditTarget::User(creator))
            .metadata(who()?.text("reason", reason)?.id("flow", running.id)?))
    };
    let linked = |status: AccountStatus| -> Result<NewAuditEntry, AuditError> {
        Ok(entry(AuditOutcome::Success)
            .target(AuditTarget::Account(id))
            .metadata(
                who()?
                    .text("status", status.as_str())?
                    .id("flow", running.id)?
                    .id("bot", bot)?,
            ))
    };
    Ok(Entries {
        pending: linked(AccountStatus::Pending)?,
        active: linked(AccountStatus::Active)?,
        taken: failure("taken")?,
        over_quota: failure("over_quota")?,
    })
}

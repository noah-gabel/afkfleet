//! The flight: what a request that needs Microsoft does, under its
//! account's flight lock, in a task of its own (see the [module
//! docs](super)). [`fly`] is a Java account's; its steps are a Bedrock
//! account's too ([`bedrock`](super::bedrock)).
//!
//! 1. Read the account and its owner again: the flight before may have
//!    rotated the token.
//! 2. Store a kept token first, if a store failed before.
//! 3. Open the stored token, refresh it, and store the rotated one with its
//!    `account.refresh` entry.
//! 4. Start the session; check its profile; store a new name.
//!
//! Every write is a short transaction that compares the row first, and its
//! audit entry is built before the transaction opens; sealing, too, happens
//! before (ADR-0015). Logs name the account's ID and an error's text, never a
//! token, a name, a UUID or a byte.

use std::sync::Arc;

use fleet_core::account::{AccountStatus, Edition, RefusalReason};
use fleet_core::audit::{AuditAction, AuditMetadata, AuditOutcome, AuditTarget};
use fleet_core::id::AccountId;
use fleet_core::value::AccountName;
use subtle::ConstantTimeEq as _;
use tokio::sync::OwnedMutexGuard;
use tracing::{error, warn};

use super::sign_in::{SignIn, open_java, stored};
use super::slot::{Flight, Slot, Unsaved};
use super::{Inner, SessionTokenError, Usable};
use crate::ports::audit::NewAuditEntry;
use crate::ports::msauth::{
    MicrosoftTokens, MinecraftSession, MsAccessToken, RefreshError, SessionError,
};

/// What a refused refresh token logs.
const REAUTH: &str = "Microsoft refused an account's refresh token; it must be linked again";
/// What a refused account logs.
const REFUSED: &str = "Minecraft refused an account; it must be linked again";
/// What a session of another profile logs.
const MISMATCH: &str =
    "an account's refresh token leads to another Minecraft profile; the account was refused";
/// What a failed store of a rotated token logs.
const KEPT: &str = "an account's rotated refresh token couldn't be stored; it's kept until a later request stores it";
/// What a kept token, stored at last, logs.
const KEPT_STORED: &str = "an account's kept refresh token was stored";
/// What a failed rename logs.
const RENAME_FAILED: &str =
    "an account's new Minecraft name couldn't be stored; its next session tries again";

/// How storing a rotated token ended.
enum Stored {
    /// It's stored; the row's status then.
    Done {
        envelope: Vec<u8>,
        status: AccountStatus,
    },
    /// The row holds another envelope: the account was linked again.
    Changed { envelope: Vec<u8> },
    /// The row is gone.
    Gone,
}

/// How a status change ended.
enum Marked {
    /// Changed, and audited.
    Done,
    /// The account isn't active any more: nothing changed.
    NotActive(AccountStatus),
    /// The row holds another envelope: nothing changed.
    Changed,
    /// The row is gone.
    Gone,
}

impl Marked {
    /// The answer to a request whose flight tried to set `status`.
    fn answer(self, status: AccountStatus) -> SessionTokenError {
        match self {
            Self::Done => SessionTokenError::NotActive { status },
            Self::NotActive(status) => SessionTokenError::NotActive { status },
            Self::Changed => SessionTokenError::ChangedMeanwhile,
            Self::Gone => SessionTokenError::NotFound,
        }
    }
}

/// Runs a flight for `id` with its slot's guard `flight`; see the module
/// docs.
pub(super) async fn fly(
    inner: Arc<Inner>,
    id: AccountId,
    slot: Arc<Slot>,
    mut flight: OwnedMutexGuard<Flight>,
) -> Result<MinecraftSession, SessionTokenError> {
    let account = begun(&slot, &mut flight, inner.usable(id).await)?;
    let envelope = store_kept(&inner, id, &slot, &mut flight, account.envelope).await?;
    inner.not_backing_off(&slot)?;
    let sign_in = SignIn::Java(open_java(&inner, id, &envelope)?);
    if inner.stop.is_cancelled() {
        return Err(SessionTokenError::ShuttingDown);
    }
    let (access, envelope) = refresh(&inner, id, &slot, &mut flight, &sign_in, envelope).await?;
    let used = (Edition::Java, envelope.as_slice());
    let mint = slot.begin_mint();
    // Bounded by the port (60 s), like the refresh.
    let session = match inner.ports.microsoft.minecraft_session(&access).await {
        Ok(session) => session,
        Err(SessionError::Failed(failure)) => {
            inner.record_failure(&slot, &failure);
            return Err(SessionTokenError::Microsoft(failure));
        }
        Err(SessionError::NotOwned) => {
            return Err(refuse(&inner, &slot, id, used, RefusalReason::NotOwned, None).await?);
        }
        Err(SessionError::NoProfile) => {
            return Err(refuse(&inner, &slot, id, used, RefusalReason::NoProfile, None).await?);
        }
        Err(SessionError::Xbox(refusal)) => {
            let (reason, xerr) = refusal.reason();
            return Err(refuse(&inner, &slot, id, used, reason, xerr).await?);
        }
    };
    drop(access);
    if session.uuid != account.player {
        return Err(mismatch(&inner, &slot, id, used).await?);
    }
    let name = AccountName::from(session.name.clone());
    if name != account.name {
        rename(&inner, id, &account.name, &name).await;
    }
    slot.cache(&session, mint, inner.ports.clock.now());
    inner.record_success(&slot);
    Ok(session)
}

/// What a flight read of its account first. A refusal leaves nothing behind
/// that only a usable account has a use for.
pub(super) fn begun<P>(
    slot: &Slot,
    flight: &mut Flight,
    read: Result<Usable<P>, SessionTokenError>,
) -> Result<Usable<P>, SessionTokenError> {
    read.inspect_err(|refusal| {
        if refusal.refuses_the_account() {
            slot.clear_cache();
        }
        if matches!(refusal, SessionTokenError::NotFound) {
            *flight = Flight::default();
        }
    })
}

/// Stores the token a failed store kept, if there is one: the envelope the
/// row holds afterwards, which was `current`. A kept token is discarded only
/// when the row's envelope changed or the row is gone.
pub(super) async fn store_kept(
    inner: &Inner,
    id: AccountId,
    slot: &Slot,
    flight: &mut Flight,
    current: Vec<u8>,
) -> Result<Vec<u8>, SessionTokenError> {
    let Some(unsaved) = flight.unsaved.take() else {
        return Ok(current);
    };
    match store_rotation(inner, id, &unsaved).await {
        Ok(Stored::Done { envelope, status }) => {
            warn!(account_id = %id, "{KEPT_STORED}");
            if status != AccountStatus::Active {
                slot.clear_cache();
                return Err(SessionTokenError::NotActive { status });
            }
            Ok(envelope)
        }
        Ok(Stored::Changed { envelope }) => Ok(envelope),
        Ok(Stored::Gone) => {
            slot.clear_cache();
            Err(SessionTokenError::NotFound)
        }
        Err(failed) => {
            error!(account_id = %id, error = %failed, "{KEPT}");
            flight.unsaved = Some(unsaved);
            Err(failed)
        }
    }
}

/// Refreshes `sign_in`'s token, which `envelope` seals, and stores the
/// rotated one: the access token for the session, and the envelope the row
/// now holds. A store that fails keeps the token in `flight`.
pub(super) async fn refresh(
    inner: &Inner,
    id: AccountId,
    slot: &Slot,
    flight: &mut Flight,
    sign_in: &SignIn,
    envelope: Vec<u8>,
) -> Result<(MsAccessToken, Vec<u8>), SessionTokenError> {
    // No timeout of its own: the port bounds the call (20 s, each request
    // 15 s), and dropping it after Microsoft rotated the token would lose
    // the new one.
    let edition = sign_in.edition();
    let token = sign_in.token();
    let answer = match edition {
        Edition::Java => inner.ports.microsoft.refresh(token).await,
        Edition::Bedrock => inner.ports.bedrock.refresh(token).await,
    };
    let MicrosoftTokens {
        access, refresh, ..
    } = match answer {
        Ok(tokens) => tokens,
        Err(RefreshError::InvalidGrant) => {
            slot.clear_cache();
            let status = AccountStatus::ReauthRequired;
            let entry = status_entry(inner, id, status, "invalid_grant", None)?;
            let marked = mark(inner, id, (edition, &envelope), status, entry).await?;
            if matches!(marked, Marked::Done) {
                warn!(account_id = %id, "{REAUTH}");
            }
            return Err(marked.answer(status));
        }
        Err(RefreshError::Failed(failure)) => {
            inner.record_failure(slot, &failure);
            return Err(SessionTokenError::Microsoft(failure));
        }
    };
    let rotated = !bool::from(
        refresh
            .expose_secret()
            .as_bytes()
            .ct_eq(token.expose_secret().as_bytes()),
    );
    let unsaved = Unsaved {
        sign_in: sign_in.renewed(refresh),
        replaces: envelope,
        rotated,
    };
    let stored = match store_rotation(inner, id, &unsaved).await {
        Ok(stored) => stored,
        Err(failed) => {
            error!(account_id = %id, error = %failed, "{KEPT}");
            flight.unsaved = Some(unsaved);
            return Err(failed);
        }
    };
    match stored {
        Stored::Done {
            envelope,
            status: AccountStatus::Active,
        } => Ok((access, envelope)),
        Stored::Done { status, .. } => {
            slot.clear_cache();
            Err(SessionTokenError::NotActive { status })
        }
        Stored::Changed { .. } => {
            slot.clear_cache();
            Err(SessionTokenError::ChangedMeanwhile)
        }
        Stored::Gone => {
            slot.clear_cache();
            Err(SessionTokenError::NotFound)
        }
    }
}

/// Stores `unsaved` for `id`, but only while the row holds the envelope it
/// replaces, with its `account.refresh` entry.
async fn store_rotation(
    inner: &Inner,
    id: AccountId,
    unsaved: &Unsaved,
) -> Result<Stored, SessionTokenError> {
    let sealed = unsaved
        .sign_in
        .sealed(inner, id)
        .map_err(SessionTokenError::Seal)?;
    let entry = inner
        .audit
        .entry(AuditAction::ACCOUNT_REFRESH, AuditOutcome::Success)
        .target(AuditTarget::Account(id))
        .metadata(AuditMetadata::new().flag("rotated", unsaved.rotated)?);
    let mut tx = inner.ports.store.write().await?;
    let row = tx.accounts().find(id).await?;
    let Some((envelope, status)) =
        row.and_then(|row| stored(row.credential, unsaved.sign_in.edition()))
    else {
        return Ok(Stored::Gone);
    };
    if envelope != unsaved.replaces
        || !tx
            .envelopes()
            .swap(unsaved.sign_in.record(id), &unsaved.replaces, &sealed)
            .await?
    {
        return Ok(Stored::Changed { envelope });
    }
    tx.commit(entry).await?;
    Ok(Stored::Done {
        envelope: sealed,
        status,
    })
}

/// Sets `id`'s status to `status` with `entry`, but only while the account
/// still plays its edition, is active and holds the envelope this flight
/// `used`.
async fn mark(
    inner: &Inner,
    id: AccountId,
    (edition, used): (Edition, &[u8]),
    status: AccountStatus,
    entry: NewAuditEntry,
) -> Result<Marked, SessionTokenError> {
    let mut tx = inner.ports.store.write().await?;
    let row = tx.accounts().find(id).await?;
    let Some((envelope, now)) = row.and_then(|row| stored(row.credential, edition)) else {
        return Ok(Marked::Gone);
    };
    if now != AccountStatus::Active {
        return Ok(Marked::NotActive(now));
    }
    if envelope != used {
        return Ok(Marked::Changed);
    }
    if !tx.accounts().set_status(id, status).await? {
        return Ok(Marked::Gone);
    }
    let bot = tx.bots().id_of_account(id).await?;
    tx.commit(entry).await?;
    inner.ports.live_hints.bots(bot.as_slice());
    Ok(Marked::Done)
}

/// The `account.set_status` entry for a change from active to `status`.
fn status_entry(
    inner: &Inner,
    id: AccountId,
    status: AccountStatus,
    reason: &str,
    xerr: Option<u32>,
) -> Result<NewAuditEntry, SessionTokenError> {
    let mut metadata = AuditMetadata::new()
        .text("status", status.as_str())?
        .text("previous_status", AccountStatus::Active.as_str())?
        .text("reason", reason)?;
    if let Some(xerr) = xerr {
        metadata = metadata.int("xerr", i64::from(xerr))?;
    }
    Ok(inner
        .audit
        .entry(AuditAction::ACCOUNT_SET_STATUS, AuditOutcome::Success)
        .target(AuditTarget::Account(id))
        .metadata(metadata))
}

/// Refuses `id` for `reason` after Minecraft's side refused it: the
/// request's answer, or why the refusal couldn't be stored (the status is
/// left alone then). `used` is what [`mark`] compares.
pub(super) async fn refuse(
    inner: &Inner,
    slot: &Slot,
    id: AccountId,
    used: (Edition, &[u8]),
    reason: RefusalReason,
    xerr: Option<u32>,
) -> Result<SessionTokenError, SessionTokenError> {
    slot.clear_cache();
    let status = AccountStatus::Refused(reason);
    let entry = status_entry(inner, id, status, reason.as_str(), xerr)?;
    let marked = mark(inner, id, used, status, entry).await?;
    if matches!(marked, Marked::Done) {
        warn!(account_id = %id, reason = reason.as_str(), "{REFUSED}");
    }
    Ok(marked.answer(status))
}

/// Refuses `id` because what it signed in to is another account's, a Java
/// profile with another UUID or another Xbox ID: the request's answer, or why
/// the refusal couldn't be stored.
pub(super) async fn mismatch(
    inner: &Inner,
    slot: &Slot,
    id: AccountId,
    used: (Edition, &[u8]),
) -> Result<SessionTokenError, SessionTokenError> {
    slot.clear_cache();
    error!(account_id = %id, "{MISMATCH}");
    let status = AccountStatus::Refused(RefusalReason::ProfileMismatch);
    let metadata = AuditMetadata::new()
        .text("status", status.as_str())?
        .text("previous_status", AccountStatus::Active.as_str())?;
    let entry = inner
        .audit
        .entry(
            AuditAction::SECURITY_ACCOUNT_PROFILE_MISMATCH,
            AuditOutcome::Failure,
        )
        .target(AuditTarget::Account(id))
        .metadata(metadata);
    let marked = mark(inner, id, used, status, entry).await?;
    Ok(marked.answer(status))
}

/// Stores `to` as `id`'s name, while it's still `from`, with its
/// `account.rename` entry. A failure only logs a `warn`: the session is
/// handed out with the new name anyway, and its next session tries again.
pub(super) async fn rename(inner: &Inner, id: AccountId, from: &AccountName, to: &AccountName) {
    if let Err(failed) = try_rename(inner, id, from, to).await {
        warn!(account_id = %id, error = %failed, "{RENAME_FAILED}");
    }
}

async fn try_rename(
    inner: &Inner,
    id: AccountId,
    from: &AccountName,
    to: &AccountName,
) -> Result<(), SessionTokenError> {
    let entry = inner
        .audit
        .entry(AuditAction::ACCOUNT_RENAME, AuditOutcome::Success)
        .target(AuditTarget::Account(id))
        .metadata(
            AuditMetadata::new()
                .text("name", to.as_str())?
                .text("previous_name", from.as_str())?,
        );
    let mut tx = inner.ports.store.write().await?;
    if tx.accounts().rename(id, from, to).await? {
        let bot = tx.bots().id_of_account(id).await?;
        tx.commit(entry).await?;
        inner.ports.live_hints.bots(bot.as_slice());
    }
    Ok(())
}

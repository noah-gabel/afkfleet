//! A Bedrock account's flight: what [`flight`](super::flight) is for a Java
//! one, under the same lock, with the same refresh, the same store of its
//! token and the same refusals (ADR-0072).
//!
//! Two things differ:
//! - **Every login asks Minecraft's service,** also one with a kept session:
//!   a login holds for one connection's key. So each goes through the
//!   account's flight, and none is ever kept.
//! - **Every login says whose it is.** The token's Xbox ID is compared with
//!   the account's here, and nowhere else can a login leave from.
//!
//! # A login's way
//! 1. Read the account and its owner, and store a kept token first, as
//!    Java's flight does. If a refusal is kept, store that, and it's the
//!    answer. Take one of the logins the account may ask for
//!    ([`Allowance`](super::slot::Allowance)).
//! 2. With a session from before that's still good, ask for a token. If the
//!    service no longer takes the session, drop it and go on.
//! 3. Refresh, store the new refresh token with the device, start a session
//!    and keep it, and ask for a token with it.
//!
//! # What becomes of each refusal
//! | What was said | The account | The next request |
//! |---|---|---|
//! | the refresh token is refused | `reauth_required` | refused here |
//! | Xbox Live names a reason | `refused`, with it | refused here |
//! | no player, or a deleted one | `refused`, `no_bedrock_player` | refused here |
//! | a banned player | `refused`, `bedrock_banned` | refused here |
//! | a player was made | `refused`, `no_bedrock_player` | refused here |
//! | another player than the linked one | `refused`, `no_bedrock_player` | refused here |
//! | another account's token | `refused`, `profile_mismatch` | refused here |
//! | a kept session isn't taken | stays active | this one starts a new one |
//! | everything else | stays active | after the backoff |
//!
//! A refusal that can't be stored is kept in the flight, and the account
//! stays active until the next request stores it. Nobody is asked before:
//! of a ban `PlayFab` says never to ask again.

use std::sync::Arc;

use fleet_core::account::{Edition, RefusalReason};
use fleet_core::id::AccountId;
use fleet_core::mc::BedrockLogin;
use fleet_core::time::elapsed;
use fleet_core::value::{AccountName, Xuid};
use tokio::sync::OwnedMutexGuard;
use tracing::{error, info};

use super::flight::{begun, mismatch, refresh, refuse, rename, store_kept};
use super::sign_in::{SignIn, open_bedrock};
use super::slot::{Flight, KeptRefusal, KeptSession, Refusal, Slot};
use super::{Arrived, Inner, LAST_STEP_BOUND, SessionTokenError, Usable, WAIT_BOUND};
use crate::ports::bedrock_auth::{
    BedrockDevice, BedrockSession, BedrockSessionError, MultiplayerError, PlayerFingerprint,
    SessionStart,
};
use crate::ports::msauth::MsAccessToken;

/// What a login that made a player logs: the one thing the fleet promises
/// never to do to an account (ADR-0072, L3).
const NEW_PLAYER: &str = "PlayFab made a new player for an account, although it was asked for none; the account was refused";
/// What a login that finds another player than the linked one logs: one that
/// was made, and nobody heard of it.
const OTHER_PLAYER: &str =
    "PlayFab has another player for an account than when it was linked; the account was refused";
/// What a session the service ended early logs.
const SESSION_OVER: &str = "Minecraft's services no longer take an account's Bedrock session";
/// What a refusal that couldn't be stored logs.
const KEPT: &str = "an account's refusal couldn't be stored; nobody is asked for the account again before a later request stores it";

/// Runs a Bedrock flight for `id`, whose request `arrived` then, with its
/// slot's guard `flight`; see the module docs.
pub(super) async fn fly(
    inner: Arc<Inner>,
    id: AccountId,
    slot: Arc<Slot>,
    mut flight: OwnedMutexGuard<Flight>,
    arrived: Arrived,
) -> Result<BedrockLogin, SessionTokenError> {
    let mut account = begun(&slot, &mut flight, inner.usable_bedrock(id).await)?;
    account.envelope = store_kept(&inner, id, &slot, &mut flight, account.envelope).await?;
    let refused = flight.refusal.take();
    let mut login = Login {
        inner: &inner,
        id,
        slot: &slot,
        flight: &mut flight,
        account,
        arrived,
    };
    // One from before a new link is dropped: it was said of the old sign-in.
    if let Some(kept) = refused
        && kept.of == login.account.envelope
    {
        return Err(login.refused(kept.refusal).await);
    }
    inner.not_backing_off(&slot)?;
    slot.take_login(inner.ports.clock.now())
        .map_err(|until| SessionTokenError::BackingOff { until })?;
    let kept = slot
        .reusable_bedrock(inner.ports.clock.now(), arrived.fresh, arrived.seen)
        // One from before a new link says nothing about the new sign-in, and
        // its refusal would be the new one's.
        .filter(|kept| kept.envelope == login.account.envelope);
    if let Some(kept) = kept {
        match login.with(&kept).await {
            // It says nothing about the account, and a new session may do.
            Err(SessionTokenError::BedrockToken(MultiplayerError::SessionRefused)) => {
                info!(account_id = %id, "{SESSION_OVER}");
            }
            answer => return answer,
        }
    }
    let kept = login.session().await?;
    let answer = login.with(&kept).await;
    if matches!(
        answer,
        Err(SessionTokenError::BedrockToken(
            MultiplayerError::SessionRefused
        ))
    ) {
        // A session that isn't taken from the start: asking on would only
        // make one after the other.
        inner.back_off(&slot);
    }
    answer
}

/// A login being made.
struct Login<'a> {
    inner: &'a Inner,
    id: AccountId,
    slot: &'a Slot,
    /// What a store that fails leaves for the next flight.
    flight: &'a mut Flight,
    /// The account, with the envelope its row holds.
    account: Usable<Xuid>,
    arrived: Arrived,
}

impl Login<'_> {
    /// Starts a session and keeps it: a refresh, whose token is stored
    /// first, then the session.
    async fn session(&mut self) -> Result<KeptSession, SessionTokenError> {
        let Self {
            inner, id, slot, ..
        } = *self;
        let stored = open_bedrock(inner, id, &self.account.envelope)?;
        let (device, player) = (stored.device.clone(), stored.player.clone());
        if inner.stop.is_cancelled() {
            return Err(SessionTokenError::ShuttingDown);
        }
        let sign_in = SignIn::Bedrock(stored);
        let used = core::mem::take(&mut self.account.envelope);
        let (access, envelope) = refresh(inner, id, slot, self.flight, &sign_in, used).await?;
        self.account.envelope = envelope;
        let mint = slot.begin_mint();
        let session = self.started(&access, &device, &player).await?;
        let kept = KeptSession {
            session,
            device: device.id,
            envelope: self.account.envelope.clone(),
        };
        slot.cache_bedrock(&kept, mint, inner.ports.clock.now());
        Ok(kept)
    }

    /// Starts a session with `access` from `device`, as the player it was
    /// `linked` with, or what its refusal makes of the account.
    async fn started(
        &mut self,
        access: &MsAccessToken,
        device: &BedrockDevice,
        linked: &PlayerFingerprint,
    ) -> Result<BedrockSession, SessionTokenError> {
        // Bounded by the port (60 s), like the refresh.
        let started = self
            .inner
            .ports
            .bedrock
            .bedrock_session(access, device)
            .await;
        let start = SessionStart::read(started, Some(linked));
        match start {
            SessionStart::Session { session, .. } => Ok(session),
            SessionStart::NewPlayer | SessionStart::OtherPlayer => {
                // The account had no player, so it stands where one without a
                // player does: its owner decides, never the next request,
                // which would find the player.
                if matches!(start, SessionStart::NewPlayer) {
                    error!(account_id = %self.id, "{NEW_PLAYER}");
                } else {
                    error!(account_id = %self.id, "{OTHER_PLAYER}");
                }
                let refusal = Refusal::Reason {
                    reason: RefusalReason::NoBedrockPlayer,
                    xerr: None,
                };
                Err(self.refused(refusal).await)
            }
            SessionStart::Refused { reason, xerr } => {
                Err(self.refused(Refusal::Reason { reason, xerr }).await)
            }
            SessionStart::Failed(failure) => {
                if let BedrockSessionError::Failed(why) = &failure.error {
                    self.inner.record_failure(self.slot, why);
                } else {
                    self.inner.back_off(self.slot);
                }
                Err(SessionTokenError::BedrockSession(failure))
            }
        }
    }

    /// Makes a login with `kept`, for a key pair of its own, and hands it out
    /// only if its token is the account's.
    async fn with(&mut self, kept: &KeptSession) -> Result<BedrockLogin, SessionTokenError> {
        let Self {
            inner, id, slot, ..
        } = *self;
        if inner.stop.is_cancelled() {
            return Err(SessionTokenError::ShuttingDown);
        }
        // A login nobody waits for is thrown away, so none is asked for where
        // its answer could come too late. The session is kept: the next
        // request needs only this step.
        let waited = elapsed(self.arrived.at, inner.ports.clock.now());
        if waited > WAIT_BOUND.saturating_sub(LAST_STEP_BOUND) {
            return Err(SessionTokenError::TimedOut);
        }
        let pair = inner.ports.bedrock_keys.login_pair().map_err(|failed| {
            inner.back_off(slot);
            SessionTokenError::LoginKey(failed)
        })?;
        // Bounded by the port (20 s).
        let token = match inner
            .ports
            .bedrock
            .multiplayer_token(&kept.session, &pair.public)
            .await
        {
            Ok(token) => token,
            Err(failed) => {
                match &failed {
                    MultiplayerError::SessionRefused => slot.clear_cache(),
                    MultiplayerError::Failed(why) => inner.record_failure(slot, why),
                }
                return Err(SessionTokenError::BedrockToken(failed));
            }
        };
        let made = token
            .into_login(pair, kept.device, inner.ports.clock.now())
            .map_err(|rule| {
                // All that a later try can do otherwise is a new session.
                slot.clear_cache();
                inner.back_off(slot);
                SessionTokenError::BedrockLogin(rule)
            })?;
        if made.xuid != self.account.player {
            return Err(self.refused(Refusal::OtherAccount).await);
        }
        // A name nobody could read is no new name.
        if let Some(gamertag) = &made.login.gamertag {
            let name = AccountName::from(gamertag.clone());
            if name != self.account.name {
                rename(inner, id, &self.account.name, &name).await;
            }
        }
        inner.record_success(slot);
        slot.handed_out();
        Ok(made.login)
    }

    /// Refuses the account: the request's answer. That's why it couldn't be
    /// stored, if it couldn't, and the next flight has it to store then.
    async fn refused(&mut self, refusal: Refusal) -> SessionTokenError {
        let Self {
            inner, id, slot, ..
        } = *self;
        let used = (Edition::Bedrock, self.account.envelope.as_slice());
        let stored = match refusal {
            Refusal::Reason { reason, xerr } => refuse(inner, slot, id, used, reason, xerr).await,
            Refusal::OtherAccount => mismatch(inner, slot, id, used).await,
        };
        stored.unwrap_or_else(|failed| {
            error!(account_id = %id, error = %failed, "{KEPT}");
            self.flight.refusal = Some(KeptRefusal {
                refusal,
                of: self.account.envelope.clone(),
            });
            failed
        })
    }
}

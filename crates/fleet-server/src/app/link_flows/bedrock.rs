//! A Bedrock link behind Microsoft's approval (P18.56; ADR-0067, ADR-0074;
//! see the [module docs](super)).
//!
//! 1. **A device,** made once for the flow: the account signs in from it for
//!    as long as it's linked, so a retry never makes a second one.
//! 2. **A session** at Minecraft's Bedrock services.
//! 3. **A multiplayer token,** for a key made for that one request. Only its
//!    claims say who signed in: the Xbox ID and the gamertag. The login it
//!    would make is dropped at once, and no server is contacted.
//!
//! What ends the flow:
//! - **The account can't play** (`refused`): it has no Bedrock player, it's
//!   banned, or Xbox Live refuses it.
//! - **A passing failure** is tried again with the finishing phase's backoff
//!   and ends with its window. A session that's no longer taken is made anew
//!   once.
//! - **Everything else** ends it `failed`, with one `error` line that names
//!   the step: an answer nobody knows, a token that doesn't fit, a key that
//!   can't be made, a name that can't be read. So does a player that
//!   `PlayFab` says it just made, which it's asked never to: whatever the
//!   session is worth, nothing is stored.

use fleet_core::account::RefusalReason;
use tracing::{error, info, warn};

use super::poller::{Retries, Running, pause};
use super::sign_in::{Profile, Stopped};
use super::{BedrockLinks, Inner, LinkFlowStatus};
use crate::ports::bedrock_auth::{
    BedrockDevice, BedrockSession, BedrockSessionError, MadeLogin, MultiplayerError,
};
use crate::ports::msauth::{Endpoint, MsAccessToken};

/// What a failed step that's tried again logs.
const RETRY: &str = "a link flow couldn't sign the Bedrock account in; it tries again";
/// What a step that can't succeed logs.
const FAILED: &str = "a link flow couldn't sign the Bedrock account in, and the flow ended";
/// What a session that's no longer taken logs.
const RENEWED: &str = "a link flow's Bedrock session isn't taken any more; it starts a new one";
/// What an account with a player made just then logs.
const NEW_PLAYER: &str = "PlayFab made a link flow's account a new player, which it's asked never to; nothing was stored, and the flow ended";
/// What an account without a readable name logs.
const UNNAMED: &str = "a link flow's Bedrock account has no readable gamertag; nothing was stored, and the flow ended";

/// Signs the account behind `access` in, and says who it is and from which
/// device it signed in.
pub(super) async fn sign_in(
    inner: &Inner,
    running: &Running,
    links: &BedrockLinks,
    access: &MsAccessToken,
    retries: &mut Retries,
) -> Result<(Profile, BedrockDevice), Stopped> {
    let device = match links.keys.device() {
        Ok(device) => device,
        Err(failure) => {
            error!(flow_id = %running.id, step = "device key", error = %failure, "{FAILED}");
            return Err(failed());
        }
    };
    let mut steps = Steps {
        inner,
        running,
        links,
        access,
        device: &device,
        retries,
    };
    let session = steps.session().await?;
    let made = if let Some(made) = steps.login(&session).await? {
        made
    } else {
        info!(flow_id = %running.id, "{RENEWED}");
        let session = steps.session().await?;
        let Some(made) = steps.login(&session).await? else {
            let failure = MultiplayerError::SessionRefused;
            error!(flow_id = %running.id, step = %Endpoint::MultiplayerToken, error = %failure, "{FAILED}");
            return Err(failed());
        };
        made
    };
    // Who it is, and nothing else: no bot logs in with it.
    let MadeLogin { login, xuid } = made;
    let Some(gamertag) = login.gamertag else {
        error!(flow_id = %running.id, "{UNNAMED}");
        return Err(failed());
    };
    Ok((Profile::Bedrock { xuid, gamertag }, device))
}

/// The flow's end where nobody could help it.
const fn failed() -> Stopped {
    Stopped::Ended(LinkFlowStatus::Failed)
}

/// The flow's end where the account can't play.
const fn refused(reason: RefusalReason) -> Stopped {
    Stopped::Ended(LinkFlowStatus::Refused(reason))
}

/// What the steps of one sign-in share.
struct Steps<'a> {
    inner: &'a Inner,
    running: &'a Running,
    links: &'a BedrockLinks,
    access: &'a MsAccessToken,
    device: &'a BedrockDevice,
    retries: &'a mut Retries,
}

impl Steps<'_> {
    /// A session, tried again while the failure may pass.
    async fn session(&mut self) -> Result<BedrockSession, Stopped> {
        let flow_id = self.running.id;
        loop {
            let started = tokio::select! {
                biased;
                // Dropping the call is safe: nothing is stored yet.
                () = self.running.cancel.cancelled() => return Err(Stopped::Cancelled),
                started = self.links.provider.bedrock_session(self.access, self.device) => started,
            };
            let new_player = match &started {
                Ok(session) => session.new_player,
                Err(failure) => failure.new_player,
            };
            if new_player == Some(true) {
                error!(%flow_id, step = %Endpoint::PlayFabLogin, "{NEW_PLAYER}");
                return Err(failed());
            }
            let failure = match started {
                Ok(session) => return Ok(session),
                Err(failure) => failure,
            };
            let delay = match &failure.error {
                // Both are mended the same way: the game makes the account a
                // player when it's opened.
                BedrockSessionError::NoPlayer | BedrockSessionError::Deleted => {
                    return Err(refused(RefusalReason::NoBedrockPlayer));
                }
                BedrockSessionError::Banned => return Err(refused(RefusalReason::BedrockBanned)),
                BedrockSessionError::Xbox(refusal) => {
                    let (reason, xerr) = refusal.reason();
                    if let Some(xerr) = xerr {
                        info!(%flow_id, xerr, "Xbox Live refused a link flow's account");
                    }
                    return Err(refused(reason));
                }
                BedrockSessionError::Key(_) => None,
                BedrockSessionError::Failed(cause) => {
                    self.retries.after(cause, self.inner.ports.clock.now())
                }
            };
            let Some(delay) = delay else {
                error!(%flow_id, step = %failure.endpoint, error = %failure.error, "{FAILED}");
                return Err(failed());
            };
            warn!(%flow_id, step = %failure.endpoint, error = %failure.error, "{RETRY}");
            if !pause(self.inner, &self.running.cancel, delay).await {
                return Err(Stopped::Cancelled);
            }
        }
    }

    /// The login `session` gives, tried again while the failure may pass;
    /// `None` when the service no longer takes the session.
    async fn login(&mut self, session: &BedrockSession) -> Result<Option<MadeLogin>, Stopped> {
        let flow_id = self.running.id;
        let step = Endpoint::MultiplayerToken;
        loop {
            // A pair is one request's, so each has its own.
            let pair = match self.links.keys.login_pair() {
                Ok(pair) => pair,
                Err(failure) => {
                    error!(%flow_id, step = "login key", error = %failure, "{FAILED}");
                    return Err(failed());
                }
            };
            let answered = tokio::select! {
                biased;
                // Dropping the call is safe: nothing is stored yet.
                () = self.running.cancel.cancelled() => return Err(Stopped::Cancelled),
                answered = self.links.provider.multiplayer_token(session, &pair.public) => answered,
            };
            let now = self.inner.ports.clock.now();
            let failure = match answered {
                Ok(token) => {
                    return match token.into_login(pair, self.device.id, now) {
                        Ok(made) => Ok(Some(made)),
                        Err(failure) => {
                            error!(%flow_id, %step, error = %failure, "{FAILED}");
                            Err(failed())
                        }
                    };
                }
                Err(MultiplayerError::SessionRefused) => return Ok(None),
                Err(MultiplayerError::Failed(failure)) => failure,
            };
            let Some(delay) = self.retries.after(&failure, now) else {
                error!(%flow_id, %step, error = %failure, "{FAILED}");
                return Err(failed());
            };
            warn!(%flow_id, %step, error = %failure, "{RETRY}");
            if !pause(self.inner, &self.running.cancel, delay).await {
                return Err(Stopped::Cancelled);
            }
        }
    }
}

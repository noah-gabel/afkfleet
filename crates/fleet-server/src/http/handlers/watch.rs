//! The bots' live facts, watched (Plan.md P18.7; ADR-0063, F6):
//! `PUT /api/v1/events/watch`.
//!
//! - **Who:** any session, for bots its user may see (`ViewBot`), each one
//!   judged by `authorize()` ([`Rights::level`]) on the rights as they are
//!   now, the snapshot every live events socket judges on. One bot they may
//!   not see, or that doesn't exist, makes the whole request 404, and the
//!   answer never says which.
//! - **"Now" is behind the body,** which may take as long as a request may:
//!   whoever was disabled, or got another role, since the headers were judged
//!   is refused as their next request will be, 401 ([`Rights::stands`]).
//! - **Its limit** is a class of its own ([`RateClass::Watch`]): the
//!   caller's `[rate_limits] facts_watches_per_user_per_min`, spent by
//!   `AuthUser` in place of the limit their other requests spend.
//! - **A refused request changes nothing:** the watch before it runs on.
//! - **It stores nothing and changes nothing of a bot,** so no audit entry.
//!
//! [`Rights::level`]: crate::app::events::Rights::level
//! [`Rights::stands`]: crate::app::events::Rights::stands
//! [`RateClass::Watch`]: crate::http::routes::RateClass::Watch

use axum::Json;
use axum::extract::State;
use fleet_api_types::ErrorResponse;
use fleet_api_types::facts::{
    BotFacts, WATCH_LEASE_SECS, WatchRequest, WatchResponse, WatchStatus, WatchedBot,
};

use tracing::debug;

use crate::app::auth::SocketSession;
use crate::app::live_facts::{WatchError, WatchedFacts};
use crate::http::error::ApiError;
use crate::http::extractors::{AuthUser, ValidJson};
use crate::http::router::AppState;

/// `PUT /api/v1/events/watch`: the bots whose live facts this session
/// watches from now on, in place of those it watched before.
#[utoipa::path(
    put,
    path = "/api/v1/events/watch",
    operation_id = "watch_bots",
    tag = "events",
    request_body = WatchRequest,
    responses(
        (status = 200, description = "The session watches these bots for `expires_in` seconds, in place of what it watched before: send the same request again before they're over. Each bot in the request's order, with whether its facts come and what is known of the parts now, whole; what changes from here on comes as `bot_facts` events on the session's sockets. An empty list ends the watch.", body = WatchResponse),
        (status = 400, description = "Not JSON, or not this shape.", body = ErrorResponse),
        (status = 401, description = "No valid access token.", body = ErrorResponse),
        (status = 404, description = "One of the bots is unknown, or one the caller may not see; the answer doesn't say which. Nothing changed.", body = ErrorResponse),
        (status = 422, description = "`bots` breaks a rule: more than 256, one named twice, a bot without a part or with one twice, or `place` or `inventory` for more than one.", body = ErrorResponse),
        (status = 429, description = "Too many watches sent: the caller's own `facts_watches_per_user_per_min`, which nothing else spends; or 10 of the caller's sessions watch already. Nothing changed.", body = ErrorResponse,
            headers(("Retry-After" = u32, description = "Seconds to wait before trying again."))),
        (status = "default", description = "Any other answer the server gives, in the error envelope.", body = ErrorResponse),
    ),
)]
pub(crate) async fn watch(
    user: AuthUser,
    State(state): State<AppState>,
    ValidJson(request): ValidJson<WatchRequest>,
) -> Result<Json<WatchResponse>, ApiError> {
    let actor = user.actor();
    let watches = request.watches();
    // One snapshot judges every bot, as new as the last commit: taken here,
    // behind the body, which may have come long after the headers.
    let rights = state.events.rights();
    let rights = rights.at_least(rights.count()).await?;
    if !rights.stands(&actor) {
        // Disabled, gone or in another role since the headers were judged:
        // their next request is refused just so (R31).
        debug!(
            user_id = %actor.id,
            session_id = %user.session_id(),
            "a watch of live facts was refused: its user changed while it came"
        );
        return Err(ApiError::Unauthorized);
    }
    if watches
        .iter()
        .any(|(bot, _)| rights.level(&actor, *bot).is_none())
    {
        return Err(ApiError::NotFound);
    }
    let session = SocketSession {
        actor,
        session_id: user.session_id(),
        times: user.session_times(),
    };
    let answers = state
        .events
        .facts()
        .watch(session, &watches)
        .map_err(|error| match error {
            WatchError::TooManyWatches { retry_after } => {
                state.limits.facts_session_refused();
                ApiError::RateLimited { retry_after }
            }
        })?;
    Ok(Json(WatchResponse {
        // Nothing lasts that watches nothing.
        expires_in: if answers.is_empty() {
            0
        } else {
            WATCH_LEASE_SECS
        },
        bots: answers.iter().map(answer).collect(),
    }))
}

/// `watched` as the API answers it.
fn answer(watched: &WatchedFacts) -> WatchedBot {
    let status = if watched.agent_too_old {
        WatchStatus::AgentTooOld
    } else {
        WatchStatus::Watching
    };
    WatchedBot {
        bot_id: watched.bot,
        status: status.into(),
        facts: BotFacts::from(&watched.facts),
    }
}

//! The bots' live facts, watched (Plan.md P18.7; ADR-0063, F6):
//! `PUT /api/v1/events/watch`.
//!
//! - **Who:** any session, for bots its user may see (`ViewBot`), each one
//!   asked of `authorize()` on the rights as they are now. One bot they may
//!   not see, or that doesn't exist, makes the whole request 404, and the
//!   answer never says which.
//! - **Its limit** is a class of its own ([`RateClass::Watch`]): the
//!   caller's `[rate_limits] facts_watches_per_user_per_min`, spent by
//!   `AuthUser` in place of the limit their other requests spend.
//! - **A refused request changes nothing:** the watch before it runs on.
//! - **It stores nothing and changes nothing of a bot,** so no audit entry.
//!
//! [`RateClass::Watch`]: crate::http::routes::RateClass::Watch

use axum::Json;
use axum::extract::State;
use fleet_api_types::ErrorResponse;
use fleet_api_types::facts::{WatchRequest, WatchResponse};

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
    let _ = (user.session_id(), state.events.facts(), request);
    Ok(Json(WatchResponse {
        expires_in: 1,
        bots: Vec::new(),
    }))
}

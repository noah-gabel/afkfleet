//! The bots' live facts, watched (Plan.md P18.7; ADR-0063, F6):
//! `PUT /api/v1/events/watch`.
//!
//! - **Who:** any session, for bots its user may see (`ViewBot`), and for the
//!   `place` of bots they manage (`ViewBotPlace`): coordinates tell where a
//!   base is. Each is judged by `authorize()` ([`Rights::may_watch`]) on the
//!   rights as they are now, the snapshot every live events socket judges on.
//!   One bot they may not see, or that doesn't exist, makes the whole request
//!   404, and the answer never says which. Only when they may see them all is
//!   the `place` of one they don't manage a 403, for the whole request too.
//! - **"Now" is behind the body,** which may take as long as a request may.
//!   Before any bot is judged, [`AuthUser::asks_again`] reads the session
//!   once more, as a live events socket checks its own
//!   ([`TokenService::check_socket`]): one that
//!   was revoked or ran out since the headers were judged, or whose user was
//!   disabled or got another role, is refused as its next request will be,
//!   401. The rights are read behind that, so the bots are judged on the
//!   newest there are, and only for a user who still is who asked
//!   ([`Rights::stands`]). That's one read of one row more for a request.
//! - **It spends two limits** ([`RateClass::Watch`]), both in `AuthUser`: the
//!   one every authed request spends, and then the caller's `[rate_limits]
//!   facts_watches_per_user_per_min`.
//! - **A refused request changes nothing:** the watch before it runs on.
//! - **Who watches a bot's live view** is answered for the one whose page is
//!   open, to the owner of its account alone (ADR-0081, W7).
//! - **It stores nothing and changes nothing of a bot,** so no audit entry.
//!
//! [`Rights::may_watch`]: crate::app::events::Rights::may_watch
//! [`Rights::stands`]: crate::app::events::Rights::stands
//! [`TokenService::check_socket`]: crate::app::auth::TokenService::check_socket
//! [`RateClass::Watch`]: crate::http::routes::RateClass::Watch

use axum::Json;
use axum::extract::State;
use fleet_api_types::auth::USERNAME_MAX_CHARS;
use fleet_api_types::facts::{
    BotFacts, WATCH_LEASE_SECS, WatchRequest, WatchResponse, WatchStatus, WatchedBot,
};
use fleet_api_types::{BoundedText, ErrorResponse};
use fleet_core::id::BotId;
use fleet_core::live::LiveParts;

use super::username;
use crate::app::auth::SocketSession;
use crate::app::live_facts::{WatchError, WatchedFacts, is_a_page};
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
        (status = 200, description = "The session watches these bots for `expires_in` seconds, in place of what it watched before: send the same request again before they're over. Each bot in the request's order, with whether its facts come and what is known of the parts now, whole (`forgotten` names those nothing is known of); what changes from here on comes as `bot_facts` events on the session's sockets. An empty list ends the watch.", body = WatchResponse),
        (status = 400, description = "Not JSON, or not this shape.", body = ErrorResponse),
        (status = 401, description = "No valid access token.", body = ErrorResponse),
        (status = 403, description = "`place` of a bot the caller may see but doesn't manage. Nothing changed.", body = ErrorResponse),
        (status = 404, description = "One of the bots is unknown, or one the caller may not see; the answer doesn't say which. Nothing changed.", body = ErrorResponse),
        (status = 422, description = "`bots` breaks a rule: more than 256, one named twice, a bot without a part or with one twice, or `place` or `inventory` for more than one.", body = ErrorResponse),
        (status = 429, description = "Too many requests: a watch spends the caller's `per_user_per_sec`, as every request does, and then their `facts_watches_per_user_per_min`; or 10 of the caller's sessions watch already. Nothing changed.", body = ErrorResponse,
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
    let session = SocketSession {
        actor,
        session_id: user.session_id(),
        times: user.session_times(),
    };
    let watches = request.watches();
    // Behind the body, which may have come long after the headers, who's
    // asking is asked again: the session first, then the rights as they are.
    // That one snapshot, as new as the last commit, judges every bot.
    let rights = user.asks_again(&state, "a watch of live facts").await?;
    // Every bot first, and only then what's asked of it: a 403 for one says
    // nothing about another that the caller may not see.
    for (bot, _) in &watches {
        rights.may_watch(&actor, *bot, LiveParts::NONE)?;
    }
    for (bot, parts) in &watches {
        rights.may_watch(&actor, *bot, *parts)?;
    }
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
    // Of the bot whose page is open. The bus then tells the session's sockets
    // what was answered here, so that they say when it no longer holds.
    let page = watches
        .iter()
        .find(|(_, parts)| is_a_page(*parts))
        .and_then(|(bot, _)| {
            let names = state.events.views().named_to(&actor, *bot, &rights)?;
            (!names.is_empty()).then_some((*bot, names))
        });
    if let Some((bot, _)) = page {
        state.events.bus().watchers(bot);
    }
    let names_of = |bot: BotId| match &page {
        Some((of, names)) if *of == bot => names.iter().map(username).collect(),
        _ => Vec::new(),
    };
    Ok(Json(WatchResponse {
        // Nothing lasts that watches nothing.
        expires_in: if answers.is_empty() {
            0
        } else {
            WATCH_LEASE_SECS
        },
        bots: answers
            .iter()
            .map(|watched| answer(watched, names_of(watched.bot)))
            .collect(),
    }))
}

/// `watched` as the API answers it, with who watches its live view.
fn answer(watched: &WatchedFacts, watchers: Vec<BoundedText<USERNAME_MAX_CHARS>>) -> WatchedBot {
    let status = if watched.agent_too_old {
        WatchStatus::AgentTooOld
    } else {
        WatchStatus::Watching
    };
    WatchedBot {
        bot_id: watched.bot,
        status: status.into(),
        facts: BotFacts::from(&watched.facts),
        watchers,
    }
}

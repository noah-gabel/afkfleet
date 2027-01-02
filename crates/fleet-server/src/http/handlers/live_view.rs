//! A bot's live view (Plan.md P18.9; ADR-0081): `POST /api/v1/bots/{id}/view`
//! for a ticket, and `GET /api/v1/bots/{id}/view`, the socket it opens.
//!
//! - **Who:** whoever may have the bot's coordinates (`ViewBotPlace`, Manage),
//!   since a picture tells where a base is ([`Rights::may_watch_view`]). Below
//!   that it's 403, and a bot they can't see is 404. Both routes judge on
//!   rights as new as the last commit, and the socket again before each frame.
//! - **The ticket** is for one socket of this session and this bot. Asking for
//!   one takes the person's one place, and stores nothing, so no audit entry.
//!   Each spends two limits ([`RateClass::LiveView`]), both in `AuthUser`.
//! - **The connect** needs the session's access token and the ticket, and
//!   checks them in this order:
//!   1. `AuthUser` (401, the per-user 429);
//!   2. the sockets' owner counts the connect from here; once the shutdown
//!      began, 503 `busy`;
//!   3. the upgrade's headers, and the query: as the live events' socket, whose
//!      refusals these are, before the ticket is spent;
//!   4. the session again, subscribed to the commit count first, so that a
//!      revocation meanwhile is never missed;
//!   5. the rights: 404 or 403;
//!   6. the ticket, compared in constant time and gone with its first use.
//!      Every one that opens nothing gets the same 404 as a session that no
//!      longer counts, with one `debug` line that says why, never the ticket;
//!   7. the upgrade, with the socket's limits. The socket's task runs on the
//!      live events sockets' owner.
//!
//!   The ticket is in the URL, so no log line ever holds the query.
//!
//! [`RateClass::LiveView`]: crate::http::routes::RateClass::LiveView
//! [`Rights::may_watch_view`]: crate::app::events::Rights::may_watch_view

use axum::Json;
use axum::extract::State;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::response::Response;
use fleet_api_types::live_view::{LiveViewQuery, LiveViewRequest, LiveViewResponse};
use fleet_api_types::{ErrorResponse, SecretText};
use fleet_core::id::BotId;
use secrecy::ExposeSecret as _;
use tracing::{Instrument as _, debug, info_span};

use super::events::socket_deadline;
use crate::app::auth::{SocketCheckError, SocketSession};
use crate::app::live_view::{Holder, ReserveError};
use crate::http::error::ApiError;
use crate::http::extractors::{AuthUser, ValidJson, ValidPath, ValidQuery};
use crate::http::router::AppState;
use crate::http::view_socket::{MAX_WRITE_BUFFER, OpenView, run};
use crate::http::ws::{MAX_CLIENT_FRAME, READ_BUFFER, refused_upgrade};

/// `POST /api/v1/bots/{id}/view`: a ticket for one socket of the bot's live
/// view, or why there's none.
#[utoipa::path(
    post,
    path = "/api/v1/bots/{id}/view",
    operation_id = "live_view_ticket",
    tag = "bots",
    params(("id" = String, Path, description = "The bot's ID.")),
    request_body = LiveViewRequest,
    responses(
        (status = 200, description = "A single-use ticket for `GET /api/v1/bots/{id}/view`, with this session's access token, within `expires_in` seconds: a secret, never log or show it. Or `refused`, and nothing changed: `agent_too_old` (the bot's agent can't send a view: it needs the next release), `machine_full` (as many views run as fit; it doesn't say where), `elsewhere` (this person has a view open in another session: ask again with `take_over` to end it), `bedrock` (a Bedrock bot has none in this version). A person has one view at a time; a new ticket takes the place of the one this session has, and ends its socket.", body = LiveViewResponse),
        (status = 400, description = "Not JSON, or not this shape.", body = ErrorResponse),
        (status = 401, description = "No valid access token.", body = ErrorResponse),
        (status = 403, description = "The caller may see the bot but doesn't manage it: a picture tells where it stands.", body = ErrorResponse),
        (status = 404, description = "No such bot, or one the caller may not see.", body = ErrorResponse),
        (status = 429, description = "Too many requests: this spends the caller's `per_user_per_sec`, as every request does, and then their `live_views_per_user_per_min`.", body = ErrorResponse,
            headers(("Retry-After" = u32, description = "Seconds to wait before trying again."))),
        (status = "default", description = "Any other answer the server gives, in the error envelope.", body = ErrorResponse),
    ),
)]
pub(crate) async fn ticket(
    user: AuthUser,
    State(state): State<AppState>,
    ValidPath(bot): ValidPath<BotId>,
    ValidJson(request): ValidJson<LiveViewRequest>,
) -> Result<Json<LiveViewResponse>, ApiError> {
    let actor = user.actor();
    // Behind the body, which may have come long after the headers.
    let rights = user
        .asks_again(&state, "a request for a bot's live view")
        .await?;
    rights.may_watch_view(&actor, bot)?;
    let Some(view) = state.bots.view(&actor, bot).await? else {
        return Err(ApiError::NotFound);
    };
    let holder = Holder {
        user: actor.id,
        session: user.session_id(),
        bot,
    };
    let edition = view.record.account.edition();
    match state
        .events
        .views()
        .reserve(holder, edition, request.take_over)
    {
        Ok(reserved) => Ok(Json(LiveViewResponse::ticket(
            SecretText::new(reserved.ticket.expose_secret().to_owned()),
            reserved.expires_in,
        ))),
        Err(ReserveError::Refused(why)) => Ok(Json(LiveViewResponse::refused(why))),
        Err(error @ ReserveError::Mint(_)) => Err(ApiError::internal(error)),
    }
}

/// `GET /api/v1/bots/{id}/view?ticket=…`: the live view's socket, its checks in
/// the order this module's docs give.
#[utoipa::path(
    get,
    path = "/api/v1/bots/{id}/view",
    operation_id = "live_view",
    tag = "bots",
    params(("id" = String, Path, description = "The bot's ID."), LiveViewQuery),
    responses(
        (status = 101, description = "The socket (`fleet_api_types::live_view`): binary frames, each a message of the view, deflated, and JSON text frames, a `LiveViewStatus` each, one of them first. The client sends a `LiveViewAsk`, pongs and a close."),
        (status = 400, description = "Not a WebSocket upgrade, or (after the upgrade's checks) a query that isn't one `ticket`.", body = ErrorResponse),
        (status = 401, description = "No valid access token.", body = ErrorResponse),
        (status = 403, description = "The caller may see the bot but doesn't manage it.", body = ErrorResponse),
        (status = 404, description = "No such bot, or one the caller may not see; and one answer for every ticket that opens nothing: malformed, unknown, used, expired, another session's or another bot's; and for a session that no longer counts. Ask for a new ticket, and back off before trying again.", body = ErrorResponse),
        (status = 405, description = "A method that isn't `GET` (a `HEAD`).", body = ErrorResponse),
        (status = 429, description = "Too many requests.", body = ErrorResponse,
            headers(("Retry-After" = u32, description = "Seconds to wait before trying again."))),
        (status = 503, description = "`busy`: the server is shutting down, or the session couldn't be checked.", body = ErrorResponse),
        (status = "default", description = "Any other answer the server gives, in the error envelope.", body = ErrorResponse),
    ),
    extensions(
        ("x-websocket-message" = json!({ "$ref": "#/components/schemas/LiveViewStatus" })),
        ("x-websocket-client-message" = json!({ "$ref": "#/components/schemas/LiveViewAsk" })),
    ),
)]
pub(crate) async fn connect(
    user: AuthUser,
    State(state): State<AppState>,
    ValidPath(bot): ValidPath<BotId>,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
    query: Result<ValidQuery<LiveViewQuery>, ApiError>,
) -> Result<Response, ApiError> {
    // Counted by the sockets' owner from the start, so a shutdown waits for
    // this connect, and one that began already turns it away.
    let owned = state.events.sockets().token();
    let stop = state.events.sockets().stop();
    if stop.is_cancelled() {
        return Err(ApiError::busy());
    }
    let upgrade = upgrade.map_err(|rejection| refused_upgrade(&rejection))?;
    // Only after the upgrade's own refusals.
    let ValidQuery(query) = query?;
    let actor = user.actor();
    let session = SocketSession {
        actor,
        session_id: user.session_id(),
        times: user.session_times(),
    };
    // Subscribed before the check: a commit after it wakes the socket.
    let commits = state.tokens.socket_commits();
    let rights = state.events.rights().clone();
    let judged = async {
        state
            .tokens
            .check_socket(&session)
            .await
            .map_err(|error| match error {
                SocketCheckError::Refused(reason) => refuse(&user, reason),
                SocketCheckError::Store(error) => ApiError::from(error),
            })?;
        let now = rights.at_least(rights.count()).await?;
        now.may_watch_view(&actor, bot)?;
        Ok::<(), ApiError>(())
    };
    tokio::select! {
        biased;
        // Both are cancel-safe: judging only reads.
        () = stop.cancelled() => return Err(ApiError::busy()),
        judged = judged => judged?,
    }
    let holder = Holder {
        user: actor.id,
        session: session.session_id,
        bot,
    };
    let seat = state
        .events
        .views()
        .open(query.ticket.expose(), holder)
        .map_err(|refusal| refuse(&user, &refusal.to_string()))?;
    let open = OpenView {
        session,
        seat,
        commits,
        // Counted here, so the upgrade's own time is part of the lifetime.
        deadline: socket_deadline(state.tokens.socket_time_left(session.times)),
        rights,
        tokens: state.tokens.clone(),
        stop,
        timings: state.events.timings(),
    };
    let sockets = state.events.sockets().clone();
    let span = info_span!(
        "live_view_socket",
        user_id = %actor.id,
        session_id = %session.session_id,
        bot_id = %bot,
    );
    Ok(upgrade
        .read_buffer_size(READ_BUFFER)
        .write_buffer_size(0)
        .max_write_buffer_size(MAX_WRITE_BUFFER)
        .max_message_size(MAX_CLIENT_FRAME)
        .max_frame_size(MAX_CLIENT_FRAME)
        .on_failed_upgrade(|error| {
            debug!(error = %error, "a live view's upgrade failed");
        })
        .on_upgrade(move |socket| async move {
            sockets.spawn(run(socket, open).instrument(span));
            // Counted by the tracker until its task is spawned.
            drop(owned);
        }))
}

/// The one answer to a ticket that opens nothing: 404, and a `debug` line that
/// says why.
fn refuse(user: &AuthUser, reason: &str) -> ApiError {
    debug!(
        reason,
        user_id = %user.actor().id,
        session_id = %user.session_id(),
        "a live view's ticket was refused"
    );
    ApiError::NotFound
}

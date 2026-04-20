//! Token-authenticated `/api/v1/*` endpoints for external bots and
//! integrations. Designed to be stable — the non-v1 routes are free to
//! change shape for the UI, but this namespace is a bot-facing contract.

use axum::extract::{FromRequest, Query, Request, State, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::api::auth::{self, check_send_rate, token_from_extensions};
use crate::api::types::{
    ApiResponse, ChannelsEnvelope, MessagesEnvelope, MessagesQuery, NodesEnvelope, SendEnvelope,
};
use crate::error::{AppError, AppResult};
use crate::models::{ChannelInfo, ConnectionState, Message, Node};
use crate::AppState;

#[derive(Debug, Deserialize, ToSchema)]
pub struct SendRequest {
    /// Text body. Trimmed and non-empty.
    pub text: String,
    /// Mesh channel index (0-7). Defaults to 0 (primary).
    pub channel: Option<u32>,
    /// Direct message target. Omit or pass `0xFFFFFFFF` for a channel broadcast.
    pub to_node: Option<u32>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SendResponse {
    pub status: String,
    /// The packet_id generated for this send — useful for matching echoes on
    /// the WebSocket stream.
    pub packet_id: u32,
}

/// Send a text message over the mesh.
///
/// Requires the `send` scope. If the token is channel-limited, the target
/// `channel` must be in its allow list. Rate-limited to 1 send/sec per token.
#[utoipa::path(
    post,
    path = "/api/v1/messages",
    tag = "bot",
    request_body = SendRequest,
    responses(
        (status = 200, description = "Message queued for transmission", body = SendEnvelope),
        (status = 401, description = "Missing or invalid bearer token"),
        (status = 403, description = "Token lacks `send` scope or cannot write to this channel"),
        (status = 409, description = "No device currently connected"),
        (status = 429, description = "Rate limit exceeded (1 msg/sec per token)"),
    ),
    security(("bearerAuth" = []))
)]
pub async fn send_message(
    State(state): State<AppState>,
    request: Request,
) -> AppResult<Json<ApiResponse<SendResponse>>> {
    let token = token_from_extensions(request.extensions()).clone();
    if !token.has_scope("send") {
        return Err(AppError::Forbidden("token lacks 'send' scope".into()));
    }

    let Json(req): Json<SendRequest> = Json::from_request(request, &state)
        .await
        .map_err(|e| AppError::BadRequest(format!("invalid body: {e}")))?;

    let channel = req.channel.unwrap_or(0);
    let to_node = req.to_node.unwrap_or(0xFFFFFFFF);

    if !token.can_write_channel(channel) {
        return Err(AppError::Forbidden(format!(
            "token not permitted to write to channel {channel}"
        )));
    }

    if req.text.trim().is_empty() {
        return Err(AppError::BadRequest("text must not be empty".into()));
    }

    let status = state.ble_status_rx.borrow().clone();
    if !matches!(status.state, ConnectionState::Connected) {
        return Err(AppError::NotConnected);
    }

    check_send_rate(token.id)?;

    let packet_id = crate::outgoing::send_text_message(
        &state.db,
        &state.ble_command_tx,
        &state.broadcast_tx,
        req.text,
        channel,
        to_node,
    )
    .await?;

    Ok(Json(ApiResponse {
        data: SendResponse {
            status: "queued".to_string(),
            packet_id,
        },
    }))
}

/// List recent text messages.
///
/// Returns newest-first. Use `before` with the oldest `server_time` seen so
/// far to paginate backwards.
#[utoipa::path(
    get,
    path = "/api/v1/messages",
    tag = "bot",
    params(MessagesQuery),
    responses(
        (status = 200, description = "List of messages", body = MessagesEnvelope),
        (status = 401, description = "Missing or invalid bearer token"),
        (status = 403, description = "Token lacks `read` scope"),
    ),
    security(("bearerAuth" = []))
)]
pub async fn get_messages(
    State(state): State<AppState>,
    Query(params): Query<MessagesQuery>,
    request: Request,
) -> AppResult<Json<ApiResponse<Vec<Message>>>> {
    let token = token_from_extensions(request.extensions());
    if !token.has_scope("read") {
        return Err(AppError::Forbidden("token lacks 'read' scope".into()));
    }
    let limit = params.limit.unwrap_or(50).min(500);
    let messages = crate::db::messages::get_messages(
        &state.db,
        params.channel,
        params.search.as_deref(),
        params.before,
        limit,
        params.from_node,
    )
    .await?;
    Ok(Json(ApiResponse { data: messages }))
}

/// List known mesh channels with message counts.
#[utoipa::path(
    get,
    path = "/api/v1/channels",
    tag = "bot",
    responses(
        (status = 200, description = "Known channels", body = ChannelsEnvelope),
        (status = 401, description = "Missing or invalid bearer token"),
        (status = 403, description = "Token lacks `read` scope"),
    ),
    security(("bearerAuth" = []))
)]
pub async fn get_channels(
    State(state): State<AppState>,
    request: Request,
) -> AppResult<Json<ApiResponse<Vec<ChannelInfo>>>> {
    let token = token_from_extensions(request.extensions());
    if !token.has_scope("read") {
        return Err(AppError::Forbidden("token lacks 'read' scope".into()));
    }
    let channels = crate::db::messages::get_channels(&state.db).await?;
    Ok(Json(ApiResponse { data: channels }))
}

/// List known mesh nodes (useful for DM targeting and bot commands).
#[utoipa::path(
    get,
    path = "/api/v1/nodes",
    tag = "bot",
    responses(
        (status = 200, description = "Known nodes", body = NodesEnvelope),
        (status = 401, description = "Missing or invalid bearer token"),
        (status = 403, description = "Token lacks `read` scope"),
    ),
    security(("bearerAuth" = []))
)]
pub async fn get_nodes(
    State(state): State<AppState>,
    request: Request,
) -> AppResult<Json<ApiResponse<Vec<Node>>>> {
    let token = token_from_extensions(request.extensions());
    if !token.has_scope("read") {
        return Err(AppError::Forbidden("token lacks 'read' scope".into()));
    }
    let nodes = crate::db::nodes::get_nodes(&state.db).await?;
    Ok(Json(ApiResponse { data: nodes }))
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    request: Request,
) -> AppResult<Response> {
    let token = token_from_extensions(request.extensions());
    if !token.has_scope("read") {
        return Err(AppError::Forbidden("token lacks 'read' scope".into()));
    }
    Ok(ws.on_upgrade(move |socket| crate::api::ws::run_socket(socket, state)))
}

pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/api/v1/messages", get(get_messages).post(send_message))
        .route("/api/v1/channels", get(get_channels))
        .route("/api/v1/nodes", get(get_nodes))
        .route("/api/v1/ws", get(ws_handler))
        .layer(axum::middleware::from_fn_with_state(state, auth::auth))
}

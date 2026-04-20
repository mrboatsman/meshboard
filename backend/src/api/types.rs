use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::db::traceroutes::Traceroute;
use crate::models::{DeviceStatus, Message, Node, Position, TelemetryPoint};

/// WebSocket event envelope -- shared contract with the Svelte frontend.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "data")]
#[serde(rename_all = "snake_case")]
pub enum WsEvent {
    NewMessage(Message),
    Telemetry(TelemetryPoint),
    NodeUpdate(Node),
    ConnectionStatus(DeviceStatus),
    NewTraceroute(Traceroute),
    PositionUpdate(Position),
    TileDownloadProgress(TileDownloadProgress),
    /// Request all IRC sessions to prune stale nicks from their channel lists.
    NicklistCleanup,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NicklistConfig {
    pub enabled: bool,
    pub ttl_days: i64,
}

// -- REST request/response types --

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct MessagesQuery {
    /// Restrict to a specific mesh channel index (0-7).
    pub channel: Option<u32>,
    /// Full-text search across message bodies.
    pub search: Option<String>,
    /// Return messages strictly older than this timestamp (for pagination).
    pub before: Option<DateTime<Utc>>,
    /// Max rows to return. Clamped to 500.
    pub limit: Option<i64>,
    /// Restrict to messages sent by this node_num.
    pub from_node: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct TelemetryQuery {
    pub node_num: Option<u32>,
    pub kind: Option<String>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ApiResponse<T: Serialize> {
    pub data: T,
}

// Concrete, documented envelope types for the OpenAPI-annotated v1 endpoints.
// We can't derive `ToSchema` on `ApiResponse<T>` directly because that would
// force a `ToSchema` bound on every other caller of `ApiResponse` (dozens of
// handlers in `rest.rs`), so we ship small purpose-built mirrors instead.
#[derive(Debug, Serialize, ToSchema)]
pub struct MessagesEnvelope {
    pub data: Vec<Message>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NodesEnvelope {
    pub data: Vec<Node>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChannelsEnvelope {
    pub data: Vec<crate::models::ChannelInfo>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SendEnvelope {
    pub data: crate::api::v1::SendResponse,
}

#[derive(Debug, Deserialize)]
pub struct ConnectRequest {
    pub device_address: String,
    /// Optional BLE pairing PIN (6-digit code set on the Meshtastic device).
    pub pin: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ForgetBondRequest {
    /// BLE peripheral id (e.g. `hci0/dev_FD_EB_3D_46_8A_4A`). If omitted, the
    /// currently connected / persisted device is used.
    pub device_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ActivityQuery {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct OnlineQuery {
    /// Trailing window in seconds. Defaults to 1800 (30 min), clamped to [60, 86400].
    pub window_secs: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IrcConfig {
    pub enabled: bool,
    pub port: u16,
    /// When true, IRC clients must send a valid `PASS <api-token>` during
    /// registration. The token must have the `send` scope.
    #[serde(default)]
    pub require_auth: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportConfig {
    /// "ble" or "tcp". Changes take effect on next restart.
    pub mode: String,
    pub tcp_host: String,
    pub tcp_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TcpProxyConfig {
    pub enabled: bool,
    pub port: u16,
}

#[derive(Debug, Deserialize)]
pub struct PacketDistributionQuery {
    /// Bucket size in minutes (default 60 = hourly)
    pub bucket: Option<i64>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct TraceroutesQuery {
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct NodePacketsQuery {
    /// Comma-separated portnum labels to include, e.g. "text,telemetry,position".
    /// Omit or leave empty for all types. Unknown labels are ignored.
    pub types: Option<String>,
    pub before: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileDownloadProgress {
    pub phase: String,
    pub done: u32,
    pub total: u32,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TileDownloadRequest {
    pub source_url: String,
    pub bbox: [f64; 4],
    pub max_zoom: u8,
}

#[derive(Debug, Deserialize)]
pub struct PositionProbe {
    pub node_num: u32,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct PositionNearRequest {
    pub probes: Vec<PositionProbe>,
}

#[derive(Debug, Serialize)]
pub struct PositionNearEntry {
    pub node_num: u32,
    pub at: DateTime<Utc>,
    pub position: Option<Position>,
    pub skew_secs: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct PositionHistoryQuery {
    pub node_num: u32,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoTracerouteConfig {
    pub enabled: bool,
}

#[derive(Debug, Deserialize)]
pub struct TracerouteRequest {
    pub node_num: u32,
}

#[derive(Debug, Deserialize)]
pub struct SendMessageRequest {
    pub text: String,
    pub channel: Option<u32>,
    pub to_node: Option<u32>,
}

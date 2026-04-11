use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::models::{DeviceStatus, Message, Node, TelemetryPoint};

/// WebSocket event envelope -- shared contract with the Svelte frontend.
///
/// Produces JSON like:
/// ```json
/// {"type": "new_message", "data": {"id": 1, "text": "hello", ...}}
/// {"type": "telemetry", "data": {"node_num": 1234, "kind": "temperature", ...}}
/// {"type": "node_update", "data": {"node_num": 1234, "long_name": "Anders Node", ...}}
/// {"type": "connection_status", "data": {"state": "connected", ...}}
/// ```
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", content = "data")]
#[serde(rename_all = "snake_case")]
pub enum WsEvent {
    NewMessage(Message),
    Telemetry(TelemetryPoint),
    NodeUpdate(Node),
    ConnectionStatus(DeviceStatus),
}

// -- REST request/response types --

#[derive(Debug, Deserialize)]
pub struct MessagesQuery {
    pub channel: Option<u32>,
    pub search: Option<String>,
    pub before: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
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

#[derive(Debug, Deserialize)]
pub struct ConnectRequest {
    pub device_address: String,
    /// Optional BLE pairing PIN (6-digit code set on the Meshtastic device).
    pub pin: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ActivityQuery {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IrcConfig {
    pub enabled: bool,
    pub port: u16,
}

#[derive(Debug, Deserialize)]
pub struct SendMessageRequest {
    pub text: String,
    pub channel: Option<u32>,
    pub to_node: Option<u32>,
}

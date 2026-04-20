use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Node {
    pub node_num: u32,
    pub long_name: Option<String>,
    pub short_name: Option<String>,
    pub hw_model: Option<String>,
    pub firmware_version: Option<String>,
    pub role: Option<String>,
    pub hop_count: Option<i32>,
    pub last_heard: Option<DateTime<Utc>>,
    pub snr: Option<f32>,
    pub rssi: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct Message {
    pub id: i64,
    pub packet_id: u32,
    pub from_node: u32,
    pub to_node: u32,
    pub from_long_name: Option<String>,
    pub from_short_name: Option<String>,
    pub channel: u32,
    pub text: String,
    pub rx_time: DateTime<Utc>,
    pub server_time: DateTime<Utc>,
    pub snr: Option<f32>,
    pub rssi: Option<i32>,
    pub hop_limit: Option<i32>,
    pub hop_start: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub id: i64,
    pub node_num: u32,
    pub timestamp: DateTime<Utc>,
    pub server_time: DateTime<Utc>,
    pub latitude: f64,
    pub longitude: f64,
    pub altitude: Option<f64>,
    pub ground_speed: Option<f64>,
    pub ground_track: Option<f64>,
    pub precision_bits: Option<i32>,
    pub via_mqtt: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryPoint {
    pub id: i64,
    pub node_num: u32,
    pub timestamp: DateTime<Utc>,
    pub server_time: DateTime<Utc>,
    pub kind: String,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Disconnected,
    Scanning,
    Connecting,
    Connected,
    Reconnecting,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceStatus {
    pub state: ConnectionState,
    pub device_id: Option<String>,
    pub device_name: Option<String>,
    pub connected_since: Option<DateTime<Utc>>,
    pub reconnect_attempts: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ChannelInfo {
    pub index: u32,
    pub name: String,
    pub message_count: i64,
    pub last_message_at: Option<DateTime<Utc>>,
}

use axum::extract::{Path, Query, State};
use axum::Json;
use prost::Message as ProstMessage;
use serde::Serialize;

use crate::api::types::{ActivityQuery, ApiResponse, ConnectRequest, IrcConfig, MessagesQuery, SendMessageRequest, TelemetryQuery};
use crate::ble::BleCommand;
use crate::error::{AppError, AppResult};
use crate::models::{ChannelInfo, ConnectionState, DeviceStatus, Message, Node, TelemetryPoint};
use crate::AppState;

// -- Existing data endpoints --

pub async fn get_messages(
    State(state): State<AppState>,
    Query(params): Query<MessagesQuery>,
) -> AppResult<Json<ApiResponse<Vec<Message>>>> {
    let limit = params.limit.unwrap_or(50).min(200);
    let messages = crate::db::messages::get_messages(
        &state.db,
        params.channel,
        params.search.as_deref(),
        params.before,
        limit,
    )
    .await?;

    Ok(Json(ApiResponse { data: messages }))
}

pub async fn get_channels(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<Vec<ChannelInfo>>>> {
    let channels = crate::db::messages::get_channels(&state.db).await?;
    Ok(Json(ApiResponse { data: channels }))
}

pub async fn get_nodes(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<Vec<Node>>>> {
    let nodes = crate::db::nodes::get_nodes(&state.db).await?;
    Ok(Json(ApiResponse { data: nodes }))
}

pub async fn get_node(
    State(state): State<AppState>,
    Path(node_num): Path<u32>,
) -> AppResult<Json<ApiResponse<Node>>> {
    let node = crate::db::nodes::get_node(&state.db, node_num)
        .await?
        .ok_or_else(|| AppError::BadRequest(format!("node {node_num} not found")))?;
    Ok(Json(ApiResponse { data: node }))
}

pub async fn get_telemetry(
    State(state): State<AppState>,
    Query(params): Query<TelemetryQuery>,
) -> AppResult<Json<ApiResponse<Vec<TelemetryPoint>>>> {
    let limit = params.limit.unwrap_or(500).min(5000);
    let telemetry = crate::db::telemetry::get_telemetry(
        &state.db,
        params.node_num,
        params.kind.as_deref(),
        params.from,
        params.to,
        limit,
    )
    .await?;

    Ok(Json(ApiResponse { data: telemetry }))
}

// -- BLE endpoints --

/// Response type for scan results.
#[derive(Debug, Serialize)]
pub struct ScannedDevice {
    pub id: String,
    pub name: Option<String>,
    pub rssi: Option<i16>,
}

/// GET /api/scan — scan for Meshtastic BLE devices.
pub async fn scan_devices(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<Vec<ScannedDevice>>>> {
    let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();

    state
        .ble_command_tx
        .send(BleCommand::Scan { reply: reply_tx })
        .await
        .map_err(|_| AppError::Ble("BLE manager not running".into()))?;

    let devices = reply_rx
        .await
        .map_err(|_| AppError::Ble("BLE manager did not respond".into()))??;

    let result: Vec<ScannedDevice> = devices
        .into_iter()
        .map(|d| ScannedDevice {
            id: d.id,
            name: d.name,
            rssi: d.rssi,
        })
        .collect();

    Ok(Json(ApiResponse { data: result }))
}

/// POST /api/connect — connect to a BLE device and persist the choice.
pub async fn connect_device(
    State(state): State<AppState>,
    Json(req): Json<ConnectRequest>,
) -> AppResult<Json<ApiResponse<DeviceStatus>>> {
    // Persist the chosen device so the backend reconnects to it on restart.
    crate::db::settings::set_setting(&state.db, "ble_device_address", &req.device_address).await?;

    // Persist PIN if provided (cleared on disconnect).
    if let Some(ref pin) = req.pin {
        crate::db::settings::set_setting(&state.db, "ble_pin", pin).await?;
    } else {
        crate::db::settings::delete_setting(&state.db, "ble_pin").await?;
    }

    state
        .ble_command_tx
        .send(BleCommand::Connect {
            device_id: req.device_address,
        })
        .await
        .map_err(|_| AppError::Ble("BLE manager not running".into()))?;

    // Return current status (connection happens asynchronously).
    let status = state.ble_status_rx.borrow().clone();
    Ok(Json(ApiResponse { data: status }))
}

/// POST /api/disconnect — disconnect from the current BLE device and clear the persisted choice.
pub async fn disconnect_device(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<DeviceStatus>>> {
    // Clear the persisted device and PIN so the backend won't auto-connect on next restart.
    crate::db::settings::delete_setting(&state.db, "ble_device_address").await?;
    crate::db::settings::delete_setting(&state.db, "ble_pin").await?;

    state
        .ble_command_tx
        .send(BleCommand::Disconnect)
        .await
        .map_err(|_| AppError::Ble("BLE manager not running".into()))?;

    // Give the manager a moment to process.
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    let status = state.ble_status_rx.borrow().clone();
    Ok(Json(ApiResponse { data: status }))
}

/// GET /api/status — get current BLE connection status.
pub async fn get_status(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<DeviceStatus>>> {
    let status = state.ble_status_rx.borrow().clone();
    Ok(Json(ApiResponse { data: status }))
}

/// POST /api/messages/send — send a text message via the connected Meshtastic device.
pub async fn send_message(
    State(state): State<AppState>,
    Json(req): Json<SendMessageRequest>,
) -> AppResult<Json<ApiResponse<&'static str>>> {
    // Check that we are connected.
    let status = state.ble_status_rx.borrow().clone();
    if !matches!(status.state, ConnectionState::Connected) {
        return Err(AppError::NotConnected);
    }

    if req.text.is_empty() {
        return Err(AppError::BadRequest("text must not be empty".into()));
    }

    let to = req.to_node.unwrap_or(0xFFFFFFFF);
    let channel = req.channel.unwrap_or(0);

    // Build the MeshPacket with a TEXT_MESSAGE_APP data payload.
    use meshtastic::protobufs::{mesh_packet, Data, MeshPacket, ToRadio, to_radio};

    let data = Data {
        portnum: meshtastic::protobufs::PortNum::TextMessageApp.into(),
        payload: req.text.into_bytes(),
        ..Default::default()
    };

    let mesh_packet = MeshPacket {
        to,
        channel,
        id: rand::random(),
        payload_variant: Some(mesh_packet::PayloadVariant::Decoded(data)),
        ..Default::default()
    };

    let to_radio = ToRadio {
        payload_variant: Some(to_radio::PayloadVariant::Packet(mesh_packet)),
    };

    let encoded = to_radio.encode_to_vec();

    state
        .ble_command_tx
        .send(BleCommand::SendPacket(encoded))
        .await
        .map_err(|_| AppError::Ble("BLE manager not running".into()))?;

    Ok(Json(ApiResponse { data: "queued" }))
}

/// GET /api/nodes/calendar — get daily unique node counts for the calendar heatmap.
pub async fn get_node_calendar(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::nodes::DailyNodeCount>>>> {
    let counts = crate::db::nodes::get_daily_node_counts(&state.db).await?;
    Ok(Json(ApiResponse { data: counts }))
}

/// GET /api/nodes/activity — get node activity timeline (when each node was seen).
pub async fn get_node_activity(
    State(state): State<AppState>,
    Query(params): Query<ActivityQuery>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::nodes::NodeActivity>>>> {
    let activity =
        crate::db::nodes::get_node_activity(&state.db, params.from, params.to).await?;
    Ok(Json(ApiResponse { data: activity }))
}

/// GET /api/irc/config — get IRC server configuration.
pub async fn get_irc_config(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<IrcConfig>>> {
    let enabled = crate::db::settings::get_setting(&state.db, "irc_enabled")
        .await?
        .map(|v| v == "true")
        .unwrap_or(true); // enabled by default
    let port = crate::db::settings::get_setting(&state.db, "irc_port")
        .await?
        .and_then(|v| v.parse().ok())
        .unwrap_or(6667);

    Ok(Json(ApiResponse {
        data: IrcConfig { enabled, port },
    }))
}

/// POST /api/irc/config — update IRC server configuration.
/// Note: changes take effect on next backend restart.
pub async fn set_irc_config(
    State(state): State<AppState>,
    Json(config): Json<IrcConfig>,
) -> AppResult<Json<ApiResponse<IrcConfig>>> {
    crate::db::settings::set_setting(
        &state.db,
        "irc_enabled",
        if config.enabled { "true" } else { "false" },
    )
    .await?;
    crate::db::settings::set_setting(&state.db, "irc_port", &config.port.to_string()).await?;

    Ok(Json(ApiResponse { data: config }))
}

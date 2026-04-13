use axum::extract::{Path, Query, State};
use axum::Json;
use prost::Message as ProstMessage;
use serde::Serialize;

use crate::api::types::{ActivityQuery, ApiResponse, AutoTracerouteConfig, ConnectRequest, IrcConfig, MessagesQuery, NicklistConfig, PacketDistributionQuery, SendMessageRequest, TcpProxyConfig, TelemetryQuery, TracerouteRequest, TraceroutesQuery, WsEvent};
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
        params.from_node,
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

/// GET /api/telemetry/distribution — metric type distribution over time.
pub async fn get_metric_distribution(
    State(state): State<AppState>,
    Query(params): Query<PacketDistributionQuery>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::telemetry::MetricBucket>>>> {
    let bucket_minutes = params.bucket.unwrap_or(60).max(1);
    let from_str = params.from.map(|dt| dt.to_rfc3339());
    let to_str = params.to.map(|dt| dt.to_rfc3339());
    let data = crate::db::telemetry::get_metric_distribution(
        &state.db,
        bucket_minutes,
        from_str.as_deref(),
        to_str.as_deref(),
    )
    .await?;
    Ok(Json(ApiResponse { data }))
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

    crate::outgoing::send_text_message(
        &state.db,
        &state.ble_command_tx,
        &state.broadcast_tx,
        req.text,
        channel,
        to,
    )
    .await?;

    Ok(Json(ApiResponse { data: "queued" }))
}

/// GET /api/links — get the link quality matrix for D3 heatmap visualization.
pub async fn get_links(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::links::LinkEntry>>>> {
    let links = crate::db::links::get_link_matrix(&state.db).await?;
    Ok(Json(ApiResponse { data: links }))
}

/// GET /api/my-node — returns the node_num of the currently connected device
/// (learned from the Meshtastic MyInfo packet and persisted in settings).
/// Null if we've never seen a MyInfo yet.
#[derive(Serialize)]
pub struct MyNode {
    pub node_num: Option<u32>,
}

pub async fn get_my_node(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<MyNode>>> {
    let node_num = crate::db::settings::get_setting(&state.db, "my_node_num")
        .await?
        .and_then(|s| s.parse::<u32>().ok());
    Ok(Json(ApiResponse { data: MyNode { node_num } }))
}

/// GET /api/nodes/{node_num}/links — raw link observations involving this node.
pub async fn get_node_links(
    State(state): State<AppState>,
    Path(node_num): Path<u32>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::links::LinkEntry>>>> {
    let links = crate::db::links::get_links_for_node(&state.db, node_num, 500).await?;
    Ok(Json(ApiResponse { data: links }))
}

/// GET /api/nodes/{node_num}/traceroutes — traceroutes where this node appears
/// as endpoint or along a forward/return route.
pub async fn get_node_traceroutes(
    State(state): State<AppState>,
    Path(node_num): Path<u32>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::traceroutes::Traceroute>>>> {
    let rows = crate::db::traceroutes::get_traceroutes_for_node(&state.db, node_num, 100).await?;
    Ok(Json(ApiResponse { data: rows }))
}

/// GET /api/traceroutes — get recent traceroutes for D3 network graph visualization.
pub async fn get_traceroutes(
    State(state): State<AppState>,
    Query(params): Query<TraceroutesQuery>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::traceroutes::Traceroute>>>> {
    let limit = params.limit.unwrap_or(100).min(500);
    let traceroutes = crate::db::traceroutes::get_traceroutes(&state.db, limit).await?;
    Ok(Json(ApiResponse { data: traceroutes }))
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

/// GET /api/tcp-proxy/config — get TCP proxy (Meshtastic stream) configuration.
pub async fn get_tcp_proxy_config(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<TcpProxyConfig>>> {
    let enabled = crate::db::settings::get_setting(&state.db, "tcp_proxy_enabled")
        .await?
        .map(|v| v == "true")
        .unwrap_or(false);
    let port = crate::db::settings::get_setting(&state.db, "tcp_proxy_port")
        .await?
        .and_then(|v| v.parse().ok())
        .unwrap_or(4403);

    Ok(Json(ApiResponse {
        data: TcpProxyConfig { enabled, port },
    }))
}

/// POST /api/tcp-proxy/config — update TCP proxy configuration.
/// Note: changes take effect on next backend restart.
pub async fn set_tcp_proxy_config(
    State(state): State<AppState>,
    Json(config): Json<TcpProxyConfig>,
) -> AppResult<Json<ApiResponse<TcpProxyConfig>>> {
    crate::db::settings::set_setting(
        &state.db,
        "tcp_proxy_enabled",
        if config.enabled { "true" } else { "false" },
    )
    .await?;
    crate::db::settings::set_setting(&state.db, "tcp_proxy_port", &config.port.to_string())
        .await?;

    Ok(Json(ApiResponse { data: config }))
}

/// GET /api/packets/distribution — packet type distribution over time (for stacked area chart).
pub async fn get_packet_distribution(
    State(state): State<AppState>,
    Query(params): Query<PacketDistributionQuery>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::packets::PacketBucket>>>> {
    let bucket_minutes = params.bucket.unwrap_or(60).max(1);
    let from_str = params.from.map(|dt| dt.to_rfc3339());
    let to_str = params.to.map(|dt| dt.to_rfc3339());
    let data = crate::db::packets::get_packet_distribution(
        &state.db,
        bucket_minutes,
        from_str.as_deref(),
        to_str.as_deref(),
    )
    .await?;
    Ok(Json(ApiResponse { data }))
}

/// GET /api/packets/totals — total packet counts by type.
pub async fn get_packet_totals(
    State(state): State<AppState>,
    Query(params): Query<PacketDistributionQuery>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::packets::PacketTotal>>>> {
    let from_str = params.from.map(|dt| dt.to_rfc3339());
    let to_str = params.to.map(|dt| dt.to_rfc3339());
    let data = crate::db::packets::get_packet_totals(
        &state.db,
        from_str.as_deref(),
        to_str.as_deref(),
    )
    .await?;
    Ok(Json(ApiResponse { data }))
}

/// GET /api/traceroutes/config — get auto-traceroute configuration.
pub async fn get_traceroute_config(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<AutoTracerouteConfig>>> {
    let enabled = crate::db::settings::get_setting(&state.db, "auto_traceroute_enabled")
        .await?
        .map(|v| v == "true")
        .unwrap_or(true);
    Ok(Json(ApiResponse {
        data: AutoTracerouteConfig { enabled },
    }))
}

/// POST /api/traceroutes/config — update auto-traceroute configuration.
pub async fn set_traceroute_config(
    State(state): State<AppState>,
    Json(config): Json<AutoTracerouteConfig>,
) -> AppResult<Json<ApiResponse<AutoTracerouteConfig>>> {
    crate::db::settings::set_setting(
        &state.db,
        "auto_traceroute_enabled",
        if config.enabled { "true" } else { "false" },
    )
    .await?;
    Ok(Json(ApiResponse { data: config }))
}

/// POST /api/traceroutes/trigger — manually send a traceroute to a specific node.
pub async fn trigger_traceroute(
    State(state): State<AppState>,
    Json(req): Json<TracerouteRequest>,
) -> AppResult<Json<ApiResponse<&'static str>>> {
    let status = state.ble_status_rx.borrow().clone();
    if !matches!(status.state, ConnectionState::Connected) {
        return Err(AppError::NotConnected);
    }

    use meshtastic::protobufs::{mesh_packet, Data, MeshPacket, PortNum, RouteDiscovery, ToRadio, to_radio};

    let route_discovery = RouteDiscovery {
        route: vec![],
        snr_towards: vec![],
        route_back: vec![],
        snr_back: vec![],
    };

    let data = Data {
        portnum: PortNum::TracerouteApp.into(),
        payload: route_discovery.encode_to_vec(),
        want_response: true,
        dest: req.node_num,
        ..Default::default()
    };

    let mesh_packet = MeshPacket {
        to: req.node_num,
        id: rand::random(),
        want_ack: true,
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

    tracing::info!("Manual traceroute triggered to !{:08x}", req.node_num);
    Ok(Json(ApiResponse { data: "traceroute sent" }))
}

/// GET /api/nicklist/config — IRC nicklist cleanup configuration.
pub async fn get_nicklist_config(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<NicklistConfig>>> {
    let enabled = crate::db::settings::get_setting(&state.db, "nicklist_cleanup_enabled")
        .await?
        .map(|v| v == "true")
        .unwrap_or(true);
    let ttl_days = crate::db::settings::get_setting(&state.db, "nicklist_ttl_days")
        .await?
        .and_then(|v| v.parse().ok())
        .unwrap_or(14);
    Ok(Json(ApiResponse {
        data: NicklistConfig { enabled, ttl_days },
    }))
}

/// POST /api/nicklist/config — update nicklist cleanup configuration.
pub async fn set_nicklist_config(
    State(state): State<AppState>,
    Json(cfg): Json<NicklistConfig>,
) -> AppResult<Json<ApiResponse<NicklistConfig>>> {
    crate::db::settings::set_setting(
        &state.db,
        "nicklist_cleanup_enabled",
        if cfg.enabled { "true" } else { "false" },
    )
    .await?;
    crate::db::settings::set_setting(
        &state.db,
        "nicklist_ttl_days",
        &cfg.ttl_days.to_string(),
    )
    .await?;
    Ok(Json(ApiResponse { data: cfg }))
}

/// POST /api/nicklist/cleanup — trigger a one-shot nicklist prune across all
/// connected IRC sessions.
pub async fn trigger_nicklist_cleanup(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<&'static str>>> {
    let _ = state.broadcast_tx.send(WsEvent::NicklistCleanup);
    tracing::info!("Manual nicklist cleanup triggered");
    Ok(Json(ApiResponse { data: "cleanup requested" }))
}

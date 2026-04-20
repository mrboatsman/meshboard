use axum::extract::{Path, Query, State};
use axum::Json;
use prost::Message as ProstMessage;
use serde::Serialize;

use crate::api::types::{ActivityQuery, ApiResponse, AutoTracerouteConfig, ConnectRequest, IrcConfig, MessagesQuery, NicklistConfig, OnlineQuery, PacketDistributionQuery, PositionHistoryQuery, PositionNearEntry, PositionNearRequest, SendMessageRequest, TcpProxyConfig, TelemetryQuery, TileDownloadRequest, TracerouteRequest, TraceroutesQuery, TransportConfig, WsEvent};
use crate::ble::BleCommand;
use crate::error::{AppError, AppResult};
use crate::models::{ChannelInfo, ConnectionState, DeviceStatus, Message, Node, Position, TelemetryPoint};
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

/// GET /api/nodes/{node_num}/transport — MQTT vs mesh packet counts + last-seen.
pub async fn get_node_transport(
    State(state): State<AppState>,
    Path(node_num): Path<u32>,
) -> AppResult<Json<ApiResponse<crate::db::nodes::NodeTransport>>> {
    let stats = crate::db::nodes::get_node_transport(&state.db, node_num).await?;
    Ok(Json(ApiResponse { data: stats }))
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

/// POST /api/connect — connect to the configured transport and persist choice.
/// For BLE, `device_address` is the BLE peripheral id. For TCP, it's a `host:port`
/// string — we route to the active transport based on the `transport_mode` setting.
pub async fn connect_device(
    State(state): State<AppState>,
    Json(req): Json<ConnectRequest>,
) -> AppResult<Json<ApiResponse<DeviceStatus>>> {
    let mode = crate::db::settings::get_setting(&state.db, "transport_mode")
        .await?
        .unwrap_or_else(|| "ble".into());

    if mode == "tcp" {
        crate::db::settings::set_setting(&state.db, "tcp_target", &req.device_address).await?;
    } else {
        crate::db::settings::set_setting(&state.db, "ble_device_address", &req.device_address)
            .await?;
        if let Some(ref pin) = req.pin {
            crate::db::settings::set_setting(&state.db, "ble_pin", pin).await?;
        } else {
            crate::db::settings::delete_setting(&state.db, "ble_pin").await?;
        }
    }

    state
        .ble_command_tx
        .send(BleCommand::Connect {
            device_id: req.device_address,
            pin: req.pin,
        })
        .await
        .map_err(|_| AppError::Ble("transport manager not running".into()))?;

    // Return current status (connection happens asynchronously).
    let status = state.ble_status_rx.borrow().clone();
    Ok(Json(ApiResponse { data: status }))
}

/// POST /api/disconnect — disconnect from the active transport and clear its
/// persisted target.
pub async fn disconnect_device(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<DeviceStatus>>> {
    let mode = crate::db::settings::get_setting(&state.db, "transport_mode")
        .await?
        .unwrap_or_else(|| "ble".into());
    if mode == "tcp" {
        crate::db::settings::delete_setting(&state.db, "tcp_target").await?;
    } else {
        crate::db::settings::delete_setting(&state.db, "ble_device_address").await?;
        crate::db::settings::delete_setting(&state.db, "ble_pin").await?;
    }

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

/// POST /api/ble/forget-bond — remove the BlueZ bond for the current (or
/// supplied) device. Use after a Meshtastic factory reset: the node drops the
/// bond on its side but BlueZ keeps stale pairing keys, causing connect() to
/// hang with "Service discovery timed out". Linux-only.
pub async fn forget_bond(
    State(state): State<AppState>,
    body: Option<Json<crate::api::types::ForgetBondRequest>>,
) -> AppResult<Json<ApiResponse<&'static str>>> {
    // Resolve the target: explicit body, then currently known device, then
    // the persisted BLE target. The last fallback covers "stuck in reconnect
    // loop" cases where the watch-channel status may already be cleared.
    let device_id = match body
        .and_then(|Json(b)| b.device_id)
        .or_else(|| state.ble_status_rx.borrow().device_id.clone())
    {
        Some(id) => id,
        None => crate::db::settings::get_setting(&state.db, "ble_device_address")
            .await?
            .ok_or_else(|| {
                AppError::BadRequest(
                    "no device to forget: supply device_id or connect once first".into(),
                )
            })?,
    };

    let (reply_tx, reply_rx) = tokio::sync::oneshot::channel();

    state
        .ble_command_tx
        .send(BleCommand::ForgetBond {
            device_id,
            reply: reply_tx,
        })
        .await
        .map_err(|_| AppError::Ble("BLE manager not running".into()))?;

    reply_rx
        .await
        .map_err(|_| AppError::Ble("BLE manager did not respond".into()))??;

    Ok(Json(ApiResponse { data: "bond removed" }))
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

/// GET /api/signal/history?bucket=&from=&to= — time-bucketed SNR/RSSI for
/// packets our BLE-connected node heard directly over RF.
pub async fn get_signal_history(
    State(state): State<AppState>,
    Query(params): Query<PacketDistributionQuery>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::links::SignalBucket>>>> {
    let my_node: Option<u32> = crate::db::settings::get_setting(&state.db, "my_node_num")
        .await?
        .and_then(|s| s.parse().ok());
    let Some(my_node) = my_node else {
        return Ok(Json(ApiResponse { data: vec![] }));
    };
    let bucket_minutes = params.bucket.unwrap_or(15).max(1);
    let from_str = params.from.map(|dt| dt.to_rfc3339());
    let to_str = params.to.map(|dt| dt.to_rfc3339());
    let data = crate::db::links::get_signal_history(
        &state.db,
        my_node,
        bucket_minutes,
        from_str.as_deref(),
        to_str.as_deref(),
    )
    .await?;
    Ok(Json(ApiResponse { data }))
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

/// GET /api/map/positions/latest — latest known position per node (for map pins).
pub async fn get_latest_positions(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<Vec<Position>>>> {
    let positions = crate::db::positions::get_latest_per_node(&state.db).await?;
    Ok(Json(ApiResponse { data: positions }))
}

/// GET /api/map/positions?node_num=&from=&to=&limit= — position history for one node.
pub async fn get_position_history(
    State(state): State<AppState>,
    Query(params): Query<PositionHistoryQuery>,
) -> AppResult<Json<ApiResponse<Vec<Position>>>> {
    let limit = params.limit.unwrap_or(1000).min(10_000);
    let positions = crate::db::positions::get_history(
        &state.db,
        params.node_num,
        params.from,
        params.to,
        limit,
    )
    .await?;
    Ok(Json(ApiResponse { data: positions }))
}

/// GET /api/map/tiles/status — basemap file presence + metadata.
pub async fn get_tile_status(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<crate::tiles::TileStatus>>> {
    let data = crate::tiles::status(&state.pmtiles_path, &state.db, &state.tile_jobs).await?;
    Ok(Json(ApiResponse { data }))
}

/// POST /api/map/tiles/download — start a bbox extraction job.
pub async fn download_tiles(
    State(state): State<AppState>,
    Json(req): Json<TileDownloadRequest>,
) -> AppResult<Json<ApiResponse<&'static str>>> {
    let dst = (*state.pmtiles_path).clone();
    let source_url = req.source_url.clone();
    let bbox = req.bbox;
    let max_zoom = req.max_zoom.min(16);

    state
        .tile_jobs
        .start(
            dst,
            source_url.clone(),
            bbox,
            max_zoom,
            state.broadcast_tx.clone(),
        )
        .await
        .map_err(AppError::BadRequest)?;

    // Persist the choice so the UI can display the last-used values.
    let _ = crate::db::settings::set_setting(&state.db, "basemap_source_url", &source_url).await;
    let _ = crate::db::settings::set_setting(
        &state.db,
        "basemap_bbox",
        &serde_json::to_string(&bbox).unwrap_or_default(),
    )
    .await;
    let _ = crate::db::settings::set_setting(
        &state.db,
        "basemap_max_zoom",
        &max_zoom.to_string(),
    )
    .await;
    let _ = crate::db::settings::set_setting(
        &state.db,
        "basemap_downloaded_at",
        &chrono::Utc::now().to_rfc3339(),
    )
    .await;

    Ok(Json(ApiResponse { data: "started" }))
}

/// POST /api/map/tiles/cancel — signal the running extraction to stop.
pub async fn cancel_tiles(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<&'static str>>> {
    state.tile_jobs.cancel().await;
    Ok(Json(ApiResponse { data: "cancel requested" }))
}

/// POST /api/map/tiles/upload — stream an already-built .pmtiles file to disk.
/// Workaround for 32-bit hosts where the `pmtiles` crate can't address >4 GB
/// remote sources: the operator extracts on a 64-bit machine, we just receive
/// the bytes and drop them into place.
pub async fn upload_tiles(
    State(state): State<AppState>,
    request: axum::extract::Request,
) -> AppResult<Json<ApiResponse<&'static str>>> {
    use futures::StreamExt;
    use tokio::io::AsyncWriteExt;

    if state.tile_jobs.is_active().await {
        return Err(AppError::BadRequest(
            "a download job is in progress; cancel it first".into(),
        ));
    }

    let dst = state.pmtiles_path.as_ref().clone();
    if let Some(parent) = dst.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| AppError::BadRequest(format!("mkdir: {e}")))?;
    }
    let dst_tmp = dst.with_extension("pmtiles.tmp");

    let mut file = tokio::fs::File::create(&dst_tmp)
        .await
        .map_err(|e| AppError::BadRequest(format!("create tmp file: {e}")))?;

    // Verify magic bytes on the first chunk so we fail fast on a misdirected
    // upload (e.g. HTML page, wrong file).
    let mut magic_checked = false;
    let mut body = request.into_body().into_data_stream();
    let mut total: u64 = 0;
    while let Some(chunk) = body.next().await {
        let bytes = chunk.map_err(|e| AppError::BadRequest(format!("read body: {e}")))?;
        if !magic_checked {
            if bytes.len() < 7 || &bytes[..7] != b"PMTiles" {
                let _ = tokio::fs::remove_file(&dst_tmp).await;
                return Err(AppError::BadRequest(
                    "uploaded file is not a PMTiles archive (missing magic bytes)".into(),
                ));
            }
            magic_checked = true;
        }
        file.write_all(&bytes)
            .await
            .map_err(|e| AppError::BadRequest(format!("write: {e}")))?;
        total += bytes.len() as u64;
    }
    file.flush()
        .await
        .map_err(|e| AppError::BadRequest(format!("flush: {e}")))?;
    drop(file);

    tokio::fs::rename(&dst_tmp, &dst)
        .await
        .map_err(|e| AppError::BadRequest(format!("rename: {e}")))?;

    // Record metadata for the settings status view.
    let _ = crate::db::settings::set_setting(&state.db, "basemap_source_url", "uploaded").await;
    let _ = crate::db::settings::set_setting(
        &state.db,
        "basemap_downloaded_at",
        &chrono::Utc::now().to_rfc3339(),
    )
    .await;

    tracing::info!("basemap uploaded: {} bytes -> {}", total, dst.display());
    Ok(Json(ApiResponse { data: "uploaded" }))
}

/// POST /api/map/positions/near — batched "position nearest in time" lookup
/// for a set of (node_num, timestamp) probes. No time limit.
pub async fn positions_near(
    State(state): State<AppState>,
    Json(req): Json<PositionNearRequest>,
) -> AppResult<Json<ApiResponse<Vec<PositionNearEntry>>>> {
    let mut out = Vec::with_capacity(req.probes.len());
    for probe in req.probes {
        let (position, skew_secs) =
            match crate::db::positions::get_nearest_in_time(&state.db, probe.node_num, probe.at)
                .await?
            {
                Some((p, s)) => (Some(p), Some(s)),
                None => (None, None),
            };
        out.push(PositionNearEntry {
            node_num: probe.node_num,
            at: probe.at,
            position,
            skew_secs,
        });
    }
    Ok(Json(ApiResponse { data: out }))
}

/// GET /api/nodes/calendar — get daily unique node counts for the calendar heatmap.
pub async fn get_node_calendar(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<Vec<crate::db::nodes::DailyNodeCount>>>> {
    let counts = crate::db::nodes::get_daily_node_counts(&state.db).await?;
    Ok(Json(ApiResponse { data: counts }))
}

/// GET /api/nodes/online — count distinct nodes heard in the trailing window, split mesh/mqtt.
pub async fn get_nodes_online(
    State(state): State<AppState>,
    Query(params): Query<OnlineQuery>,
) -> AppResult<Json<ApiResponse<crate::db::nodes::OnlineNodeCounts>>> {
    let window = params.window_secs.unwrap_or(1800).clamp(60, 86_400);
    let counts = crate::db::nodes::get_online_node_counts(&state.db, window).await?;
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

/// GET /api/transport/config — get transport-mode settings.
pub async fn get_transport_config(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<TransportConfig>>> {
    let mode = crate::db::settings::get_setting(&state.db, "transport_mode")
        .await?
        .unwrap_or_else(|| "ble".into());
    // For convenience also surface the current tcp_target split into host/port.
    let target = crate::db::settings::get_setting(&state.db, "tcp_target")
        .await?
        .unwrap_or_default();
    let (host, port) = match target.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().unwrap_or(4403)),
        None if !target.is_empty() => (target, 4403),
        _ => (String::new(), 4403),
    };
    Ok(Json(ApiResponse {
        data: TransportConfig {
            mode,
            tcp_host: host,
            tcp_port: port,
        },
    }))
}

/// POST /api/transport/config — set transport mode + TCP host/port. Takes
/// effect on next backend restart (we don't hot-swap managers).
pub async fn set_transport_config(
    State(state): State<AppState>,
    Json(cfg): Json<TransportConfig>,
) -> AppResult<Json<ApiResponse<TransportConfig>>> {
    let mode = if cfg.mode == "tcp" { "tcp" } else { "ble" };
    crate::db::settings::set_setting(&state.db, "transport_mode", mode).await?;
    if mode == "tcp" && !cfg.tcp_host.is_empty() {
        let target = format!("{}:{}", cfg.tcp_host, cfg.tcp_port);
        crate::db::settings::set_setting(&state.db, "tcp_target", &target).await?;
    }
    Ok(Json(ApiResponse { data: cfg }))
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
    let require_auth = crate::db::settings::get_setting(&state.db, "irc_require_auth")
        .await?
        .map(|v| v == "true")
        .unwrap_or(false);

    Ok(Json(ApiResponse {
        data: IrcConfig { enabled, port, require_auth },
    }))
}

/// POST /api/irc/config — update IRC server configuration.
/// Note: changes to enabled/port take effect on next backend restart;
/// require_auth takes effect for newly registering IRC clients immediately.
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
    crate::db::settings::set_setting(
        &state.db,
        "irc_require_auth",
        if config.require_auth { "true" } else { "false" },
    )
    .await?;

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

/// GET /api/packets/activity — last-seen timestamp + packets-per-hour snapshot
/// for the dashboard gauge.
pub async fn get_packet_activity(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<crate::db::packets::PacketActivity>>> {
    let data = crate::db::packets::get_packet_activity(&state.db).await?;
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
    // Stamp reset time so NAMES/LIST collapse to recent writers only.
    let _ = crate::db::settings::set_setting(
        &state.db,
        "nicklist_reset_at",
        &chrono::Utc::now().to_rfc3339(),
    )
    .await;
    let _ = state.broadcast_tx.send(WsEvent::NicklistCleanup);
    tracing::info!("Manual nicklist cleanup triggered");
    Ok(Json(ApiResponse { data: "cleanup requested" }))
}

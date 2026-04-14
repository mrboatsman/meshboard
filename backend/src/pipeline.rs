//! Pipeline module — consumes FromRadio packets from BLE, stores data in SQLite,
//! and broadcasts events to WebSocket clients.

use chrono::{DateTime, TimeZone, Utc};
use meshtastic::protobufs::{
    self, from_radio::PayloadVariant, mesh_packet, telemetry, FromRadio, HardwareModel, PortNum,
};
use prost::Message;
use sqlx::SqlitePool;
use tokio::sync::{broadcast, mpsc, watch};

use crate::api::types::WsEvent;
use crate::db;
use crate::models::{DeviceStatus, Message as AppMessage, Node, Position, TelemetryPoint};

/// Minimum valid Unix timestamp — anything before 2020-01-01 is treated as unreliable.
const MIN_VALID_TIMESTAMP: u32 = 1_577_836_800;

/// Run the pipeline: consume packets from BLE, dispatch by type, store in DB, broadcast events.
pub async fn run_pipeline(
    mut packet_rx: mpsc::Receiver<FromRadio>,
    db: SqlitePool,
    event_tx: broadcast::Sender<WsEvent>,
    mut status_rx: watch::Receiver<DeviceStatus>,
) {
    // Spawn a task that forwards connection status changes to WebSocket clients.
    let status_event_tx = event_tx.clone();
    tokio::spawn(async move {
        while status_rx.changed().await.is_ok() {
            let status = status_rx.borrow().clone();
            let _ = status_event_tx.send(WsEvent::ConnectionStatus(status));
        }
        tracing::debug!("Connection status watcher stopped");
    });

    // Load previously-persisted my_node_num so RX link observations work
    // immediately across reconnects, before a fresh MyInfo arrives.
    let mut my_node_num: Option<u32> = db::settings::get_setting(&db, "my_node_num")
        .await
        .ok()
        .flatten()
        .and_then(|s| s.parse().ok());

    while let Some(from_radio) = packet_rx.recv().await {
        if let Err(e) = handle_from_radio(&from_radio, &db, &event_tx, &mut my_node_num).await {
            tracing::error!("Pipeline error: {e:#}");
            // Continue — don't let one bad packet kill the pipeline
        }
    }

    tracing::info!("Pipeline stopped: packet channel closed");
}

/// Dispatch a single FromRadio packet by its payload variant.
async fn handle_from_radio(
    from_radio: &FromRadio,
    db: &SqlitePool,
    event_tx: &broadcast::Sender<WsEvent>,
    my_node_num: &mut Option<u32>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let Some(ref variant) = from_radio.payload_variant else {
        tracing::trace!("FromRadio with no payload (id={})", from_radio.id);
        return Ok(());
    };

    match variant {
        PayloadVariant::Packet(mesh_pkt) => {
            handle_mesh_packet(mesh_pkt, db, event_tx, *my_node_num).await?;
        }
        PayloadVariant::NodeInfo(info) => {
            handle_node_info_sync(info, db, event_tx).await?;
        }
        PayloadVariant::MyInfo(info) => {
            tracing::info!("MyNodeInfo: my_node_num=!{:08x}", info.my_node_num);
            *my_node_num = Some(info.my_node_num);
            db::settings::set_setting(db, "my_node_num", &info.my_node_num.to_string()).await?;
        }
        PayloadVariant::Channel(ch) => {
            use protobufs::channel::Role;
            let role = match Role::try_from(ch.role).unwrap_or(Role::Disabled) {
                Role::Disabled => "disabled",
                Role::Primary => "primary",
                Role::Secondary => "secondary",
            };
            let (name, psk_set, uplink, downlink) = match &ch.settings {
                Some(s) => (
                    if s.name.is_empty() { None } else { Some(s.name.clone()) },
                    !s.psk.is_empty(),
                    s.uplink_enabled,
                    s.downlink_enabled,
                ),
                None => (None, false, false, false),
            };
            tracing::info!(
                "Channel config: index={} role={} name={:?}",
                ch.index,
                role,
                name
            );
            db::channels::upsert_channel(
                db,
                ch.index as u32,
                name.as_deref(),
                role,
                psk_set,
                uplink,
                downlink,
            )
            .await?;
        }
        PayloadVariant::Config(_) => {
            tracing::info!("Config packet received");
        }
        PayloadVariant::ModuleConfig(_) => {
            tracing::info!("ModuleConfig packet received");
        }
        PayloadVariant::ConfigCompleteId(id) => {
            tracing::info!("ConfigCompleteId: {id}");
        }
        _ => {
            tracing::debug!(
                "Unhandled FromRadio variant: {:?}",
                std::mem::discriminant(variant)
            );
        }
    }

    Ok(())
}

/// Handle an incoming MeshPacket.
async fn handle_mesh_packet(
    pkt: &protobufs::MeshPacket,
    db: &SqlitePool,
    event_tx: &broadcast::Sender<WsEvent>,
    my_node_num: Option<u32>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing::debug!(
        "MeshPacket: id={}, from=!{:08x}, to=!{:08x}",
        pkt.id,
        pkt.from,
        pkt.to
    );

    // Record a link observation from pkt.from → our own node if our connected
    // device heard this packet directly. This is the "free" RX source that works
    // without NeighborInfo being enabled on remote nodes.
    if let Some(me) = my_node_num {
        if pkt.from != 0 && pkt.from != me && (pkt.rx_snr != 0.0 || pkt.rx_rssi != 0) {
            let hops = if pkt.hop_start > 0 {
                Some(pkt.hop_start.saturating_sub(pkt.hop_limit))
            } else {
                None
            };
            let snr = if pkt.rx_snr != 0.0 { Some(pkt.rx_snr) } else { None };
            let rssi = if pkt.rx_rssi != 0 { Some(pkt.rx_rssi) } else { None };
            db::links::insert_link(db, pkt.from, me, snr, rssi, hops, db::links::SOURCE_RX)
                .await?;
        }
    }

    // Extract portnum before storing (None if encrypted/missing payload)
    let portnum = match &pkt.payload_variant {
        Some(mesh_packet::PayloadVariant::Decoded(ref data)) => {
            Some(PortNum::try_from(data.portnum).unwrap_or(PortNum::UnknownApp))
        }
        _ => None,
    };

    // Single `now` shared by raw_packets + downstream handlers so server_time
    // is identical across related rows (enables exact joins by (node,time)).
    let now = Utc::now();

    // Store raw packet bytes with portnum
    store_raw_packet(pkt, portnum, now, db).await?;

    let Some(mesh_packet::PayloadVariant::Decoded(ref data)) = pkt.payload_variant else {
        tracing::debug!(
            "Encrypted or missing payload for packet id={}, skipping decode",
            pkt.id
        );
        return Ok(());
    };

    let portnum = portnum.unwrap_or(PortNum::UnknownApp);
    let rx_time = sanitize_timestamp(pkt.rx_time, now);

    match portnum {
        PortNum::TextMessageApp => {
            handle_text_message(pkt, data, rx_time, now, db, event_tx).await?;
        }
        PortNum::TelemetryApp => {
            handle_telemetry(pkt, data, rx_time, now, db, event_tx).await?;
        }
        PortNum::PositionApp => {
            handle_position(pkt, data, rx_time, now, db, event_tx).await?;
        }
        PortNum::NodeinfoApp => {
            handle_nodeinfo(pkt, data, db, event_tx).await?;
        }
        PortNum::NeighborinfoApp => {
            handle_neighbor_info(pkt, data, db).await?;
        }
        PortNum::TracerouteApp => {
            handle_traceroute(pkt, data, db, event_tx).await?;
        }
        PortNum::RoutingApp => {
            tracing::debug!("Routing packet from !{:08x}, skipping", pkt.from);
        }
        other => {
            tracing::debug!("Unhandled portnum {:?} from !{:08x}", other, pkt.from);
        }
    }

    Ok(())
}

/// Store raw protobuf bytes for a MeshPacket into the raw_packets table.
async fn store_raw_packet(
    pkt: &protobufs::MeshPacket,
    portnum: Option<PortNum>,
    server_time: DateTime<Utc>,
    db: &SqlitePool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let proto_bytes = pkt.encode_to_vec();
    let now = server_time.to_rfc3339();
    let rx_time = if pkt.rx_time >= MIN_VALID_TIMESTAMP {
        Utc.timestamp_opt(pkt.rx_time as i64, 0)
            .single()
            .map(|dt| dt.to_rfc3339())
    } else {
        None
    };
    let portnum_i32 = portnum.map(|p| p as i32);

    sqlx::query(
        "INSERT INTO raw_packets (packet_id, from_node, to_node, rx_time, proto_bytes, server_time, via_mqtt, portnum)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(pkt.id as i64)
    .bind(pkt.from as i64)
    .bind(pkt.to as i64)
    .bind(&rx_time)
    .bind(&proto_bytes)
    .bind(&now)
    .bind(pkt.via_mqtt)
    .bind(portnum_i32)
    .execute(db)
    .await?;

    Ok(())
}

/// Handle TEXT_MESSAGE_APP (portnum 1).
async fn handle_text_message(
    pkt: &protobufs::MeshPacket,
    data: &protobufs::Data,
    rx_time: DateTime<Utc>,
    server_time: DateTime<Utc>,
    db: &SqlitePool,
    event_tx: &broadcast::Sender<WsEvent>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let text = String::from_utf8_lossy(&data.payload).to_string();

    // Look up sender node for denormalized names
    let sender = db::nodes::get_node(db, pkt.from).await?;

    let msg = AppMessage {
        id: 0, // will be assigned by DB
        packet_id: pkt.id,
        from_node: pkt.from,
        to_node: pkt.to,
        from_long_name: sender.as_ref().and_then(|n| n.long_name.clone()),
        from_short_name: sender.as_ref().and_then(|n| n.short_name.clone()),
        channel: pkt.channel,
        text,
        rx_time,
        server_time,
        snr: if pkt.rx_snr != 0.0 {
            Some(pkt.rx_snr)
        } else {
            None
        },
        rssi: if pkt.rx_rssi != 0 {
            Some(pkt.rx_rssi)
        } else {
            None
        },
        hop_limit: Some(pkt.hop_limit as i32),
        hop_start: if pkt.hop_start > 0 {
            Some(pkt.hop_start as i32)
        } else {
            None
        },
    };

    match db::messages::insert_message(db, &msg).await? {
        Some(inserted) => {
            tracing::info!(
                "New message from !{:08x}: \"{}\"",
                pkt.from,
                truncate_str(&inserted.text, 80)
            );
            let _ = event_tx.send(WsEvent::NewMessage(inserted));
        }
        None => {
            tracing::debug!(
                "Duplicate message ignored: packet_id={}, from=!{:08x}",
                pkt.id,
                pkt.from
            );
        }
    }

    // Update sender node's last_heard/snr/rssi
    update_node_last_heard(db, pkt, server_time).await?;

    Ok(())
}

/// Handle TELEMETRY_APP (portnum 67).
async fn handle_telemetry(
    pkt: &protobufs::MeshPacket,
    data: &protobufs::Data,
    rx_time: DateTime<Utc>,
    server_time: DateTime<Utc>,
    db: &SqlitePool,
    event_tx: &broadcast::Sender<WsEvent>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let telemetry = protobufs::Telemetry::decode(data.payload.as_slice())?;
    let timestamp = if telemetry.time >= MIN_VALID_TIMESTAMP {
        Utc.timestamp_opt(telemetry.time as i64, 0)
            .single()
            .unwrap_or(rx_time)
    } else {
        rx_time
    };

    let mut points: Vec<TelemetryPoint> = Vec::new();

    if let Some(ref variant) = telemetry.variant {
        match variant {
            telemetry::Variant::DeviceMetrics(m) => {
                if let Some(v) = m.battery_level {
                    points.push(make_point(pkt.from, timestamp, server_time, "battery_level", v as f64));
                }
                if let Some(v) = m.voltage {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "voltage", v as f64));
                    }
                }
                if let Some(v) = m.channel_utilization {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "channel_utilization", v as f64));
                    }
                }
                if let Some(v) = m.air_util_tx {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "air_util_tx", v as f64));
                    }
                }
                if let Some(v) = m.uptime_seconds {
                    if v != 0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "uptime_seconds", v as f64));
                    }
                }
            }
            telemetry::Variant::EnvironmentMetrics(m) => {
                if let Some(v) = m.temperature {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "temperature", v as f64));
                    }
                }
                if let Some(v) = m.relative_humidity {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "relative_humidity", v as f64));
                    }
                }
                if let Some(v) = m.barometric_pressure {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "barometric_pressure", v as f64));
                    }
                }
                if let Some(v) = m.gas_resistance {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "gas_resistance", v as f64));
                    }
                }
                if let Some(v) = m.voltage {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "env_voltage", v as f64));
                    }
                }
                if let Some(v) = m.current {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "env_current", v as f64));
                    }
                }
            }
            telemetry::Variant::PowerMetrics(m) => {
                if let Some(v) = m.ch1_voltage {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "ch1_voltage", v as f64));
                    }
                }
                if let Some(v) = m.ch1_current {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "ch1_current", v as f64));
                    }
                }
                if let Some(v) = m.ch2_voltage {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "ch2_voltage", v as f64));
                    }
                }
                if let Some(v) = m.ch2_current {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "ch2_current", v as f64));
                    }
                }
                if let Some(v) = m.ch3_voltage {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "ch3_voltage", v as f64));
                    }
                }
                if let Some(v) = m.ch3_current {
                    if v != 0.0 {
                        points.push(make_point(pkt.from, timestamp, server_time, "ch3_current", v as f64));
                    }
                }
            }
            other => {
                tracing::debug!(
                    "Unhandled telemetry variant {:?} from !{:08x}",
                    std::mem::discriminant(other),
                    pkt.from
                );
            }
        }
    }

    for point in &points {
        db::telemetry::insert_telemetry(db, point).await?;
        let _ = event_tx.send(WsEvent::Telemetry(point.clone()));
    }

    if !points.is_empty() {
        tracing::debug!(
            "Stored {} telemetry points from !{:08x}",
            points.len(),
            pkt.from
        );
    }

    // Update sender node's last_heard
    update_node_last_heard(db, pkt, server_time).await?;

    Ok(())
}

/// Handle POSITION_APP (portnum 3).
async fn handle_position(
    pkt: &protobufs::MeshPacket,
    data: &protobufs::Data,
    rx_time: DateTime<Utc>,
    server_time: DateTime<Utc>,
    db: &SqlitePool,
    event_tx: &broadcast::Sender<WsEvent>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let position = protobufs::Position::decode(data.payload.as_slice())?;

    let timestamp = if position.time >= MIN_VALID_TIMESTAMP {
        Utc.timestamp_opt(position.time as i64, 0)
            .single()
            .unwrap_or(rx_time)
    } else {
        rx_time
    };

    let mut points: Vec<TelemetryPoint> = Vec::new();

    let lat_deg = position
        .latitude_i
        .filter(|v| *v != 0)
        .map(|v| v as f64 * 1e-7);
    let lon_deg = position
        .longitude_i
        .filter(|v| *v != 0)
        .map(|v| v as f64 * 1e-7);

    if let Some(lat) = lat_deg {
        points.push(make_point(pkt.from, timestamp, server_time, "latitude", lat));
    }
    if let Some(lon) = lon_deg {
        points.push(make_point(pkt.from, timestamp, server_time, "longitude", lon));
    }
    if let Some(alt) = position.altitude {
        if alt != 0 {
            points.push(make_point(
                pkt.from,
                timestamp,
                server_time,
                "altitude",
                alt as f64,
            ));
        }
    }
    if let Some(speed) = position.ground_speed {
        if speed != 0 {
            points.push(make_point(
                pkt.from,
                timestamp,
                server_time,
                "speed",
                speed as f64,
            ));
        }
    }
    if let Some(track) = position.ground_track {
        if track != 0 {
            points.push(make_point(
                pkt.from,
                timestamp,
                server_time,
                "heading",
                track as f64 * 1e-2, // stored as 1/100 degrees
            ));
        }
    }

    for point in &points {
        db::telemetry::insert_telemetry(db, point).await?;
        let _ = event_tx.send(WsEvent::Telemetry(point.clone()));
    }

    // Write a consolidated positions row when we have both lat and lon.
    if let (Some(latitude), Some(longitude)) = (lat_deg, lon_deg) {
        let mut pos = Position {
            id: 0,
            node_num: pkt.from,
            timestamp,
            server_time,
            latitude,
            longitude,
            altitude: position.altitude.filter(|v| *v != 0).map(|v| v as f64),
            ground_speed: position.ground_speed.filter(|v| *v != 0).map(|v| v as f64),
            ground_track: position
                .ground_track
                .filter(|v| *v != 0)
                .map(|v| v as f64 * 1e-2),
            precision_bits: Some(position.precision_bits as i32),
            via_mqtt: pkt.via_mqtt,
        };
        pos.id = db::positions::insert_position(db, &pos).await?;
        let _ = event_tx.send(WsEvent::PositionUpdate(pos));
    }

    if !points.is_empty() {
        tracing::debug!(
            "Stored {} position points from !{:08x}",
            points.len(),
            pkt.from
        );
    }

    // Update sender node's last_heard
    update_node_last_heard(db, pkt, server_time).await?;

    Ok(())
}

/// Handle NODEINFO_APP (portnum 4).
async fn handle_nodeinfo(
    pkt: &protobufs::MeshPacket,
    data: &protobufs::Data,
    db: &SqlitePool,
    event_tx: &broadcast::Sender<WsEvent>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let user = protobufs::User::decode(data.payload.as_slice())?;
    let now = Utc::now();

    let hw_model_str = HardwareModel::try_from(user.hw_model)
        .ok()
        .map(|m| m.as_str_name().to_string());

    let role_str = protobufs::config::device_config::Role::try_from(user.role)
        .ok()
        .map(|r| r.as_str_name().to_string());

    let node = Node {
        node_num: pkt.from,
        long_name: if user.long_name.is_empty() {
            None
        } else {
            Some(user.long_name)
        },
        short_name: if user.short_name.is_empty() {
            None
        } else {
            Some(user.short_name)
        },
        hw_model: hw_model_str,
        firmware_version: None,
        role: role_str,
        hop_count: None,
        last_heard: Some(now),
        snr: if pkt.rx_snr != 0.0 {
            Some(pkt.rx_snr)
        } else {
            None
        },
        rssi: if pkt.rx_rssi != 0 {
            Some(pkt.rx_rssi)
        } else {
            None
        },
    };

    tracing::info!(
        "NodeInfo from !{:08x}: {:?} ({:?})",
        pkt.from,
        node.long_name,
        node.short_name
    );

    db::nodes::upsert_node(db, &node).await?;
    let _ = event_tx.send(WsEvent::NodeUpdate(node));

    Ok(())
}

/// Handle a NodeInfo packet received during config sync (from_radio::PayloadVariant::NodeInfo).
async fn handle_node_info_sync(
    info: &protobufs::NodeInfo,
    db: &SqlitePool,
    event_tx: &broadcast::Sender<WsEvent>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let now = Utc::now();

    let last_heard = if info.last_heard >= MIN_VALID_TIMESTAMP {
        Utc.timestamp_opt(info.last_heard as i64, 0).single()
    } else {
        None
    };

    let (long_name, short_name, hw_model, role) = if let Some(ref user) = info.user {
        let hw = HardwareModel::try_from(user.hw_model)
            .ok()
            .map(|m| m.as_str_name().to_string());
        let r = protobufs::config::device_config::Role::try_from(user.role)
            .ok()
            .map(|r| r.as_str_name().to_string());
        (
            if user.long_name.is_empty() {
                None
            } else {
                Some(user.long_name.clone())
            },
            if user.short_name.is_empty() {
                None
            } else {
                Some(user.short_name.clone())
            },
            hw,
            r,
        )
    } else {
        (None, None, None, None)
    };

    let node = Node {
        node_num: info.num,
        long_name,
        short_name,
        hw_model,
        firmware_version: None,
        role,
        hop_count: info.hops_away.map(|h| h as i32),
        last_heard: last_heard.or(Some(now)),
        snr: if info.snr != 0.0 {
            Some(info.snr)
        } else {
            None
        },
        rssi: None,
    };

    tracing::info!(
        "NodeInfo (config sync): num=!{:08x}, name={:?}",
        info.num,
        node.long_name
    );

    db::nodes::upsert_node(db, &node).await?;
    let _ = event_tx.send(WsEvent::NodeUpdate(node));

    Ok(())
}

/// Handle NEIGHBORINFO_APP (portnum 71).
async fn handle_neighbor_info(
    pkt: &protobufs::MeshPacket,
    data: &protobufs::Data,
    db: &SqlitePool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let info = protobufs::NeighborInfo::decode(data.payload.as_slice())?;
    let from_node = if info.node_id != 0 {
        info.node_id
    } else {
        pkt.from
    };

    for neighbor in &info.neighbors {
        // NeighborInfo is authoritative: the broadcaster directly heard each neighbor
        // at hop 0. RSSI is not included in the NeighborInfo protobuf.
        db::links::insert_link(
            db,
            from_node,
            neighbor.node_id,
            Some(neighbor.snr),
            None,
            Some(0),
            db::links::SOURCE_NEIGHBORINFO,
        )
        .await?;
    }

    tracing::info!(
        "NeighborInfo from !{:08x}: {} neighbors",
        from_node,
        info.neighbors.len()
    );

    Ok(())
}

/// Handle TRACEROUTE_APP (portnum 70).
async fn handle_traceroute(
    pkt: &protobufs::MeshPacket,
    data: &protobufs::Data,
    db: &SqlitePool,
    event_tx: &broadcast::Sender<WsEvent>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let route_discovery = protobufs::RouteDiscovery::decode(data.payload.as_slice())?;

    db::traceroutes::insert_traceroute(
        db,
        pkt.from,
        pkt.to,
        &route_discovery.route,
        &route_discovery.snr_towards,
        &route_discovery.route_back,
        &route_discovery.snr_back,
    )
    .await?;

    tracing::info!(
        "Traceroute from !{:08x} to !{:08x}: route={:?}",
        pkt.from,
        pkt.to,
        route_discovery.route
    );

    // Broadcast to WebSocket clients for live graph updates
    let traceroute = db::traceroutes::Traceroute {
        id: 0,
        from_node: pkt.from,
        to_node: pkt.to,
        route: route_discovery.route,
        snr_towards: route_discovery.snr_towards,
        route_back: route_discovery.route_back,
        snr_back: route_discovery.snr_back,
        server_time: chrono::Utc::now().to_rfc3339(),
    };
    let _ = event_tx.send(WsEvent::NewTraceroute(traceroute));

    Ok(())
}

/// Update a sender node's last_heard, snr, and rssi from a received packet.
async fn update_node_last_heard(
    db: &SqlitePool,
    pkt: &protobufs::MeshPacket,
    server_time: DateTime<Utc>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let node = Node {
        node_num: pkt.from,
        long_name: None,
        short_name: None,
        hw_model: None,
        firmware_version: None,
        role: None,
        hop_count: None,
        last_heard: Some(server_time),
        snr: if pkt.rx_snr != 0.0 {
            Some(pkt.rx_snr)
        } else {
            None
        },
        rssi: if pkt.rx_rssi != 0 {
            Some(pkt.rx_rssi)
        } else {
            None
        },
    };
    db::nodes::upsert_node(db, &node).await?;
    Ok(())
}

/// Sanitize an rx_time timestamp: if it's 0 or before 2020, use server_time instead.
fn sanitize_timestamp(rx_time: u32, server_time: DateTime<Utc>) -> DateTime<Utc> {
    if rx_time >= MIN_VALID_TIMESTAMP {
        Utc.timestamp_opt(rx_time as i64, 0)
            .single()
            .unwrap_or(server_time)
    } else {
        if rx_time != 0 {
            tracing::warn!(
                "Unreliable rx_time={} (before 2020), using server_time instead",
                rx_time
            );
        }
        server_time
    }
}

/// Create a TelemetryPoint.
fn make_point(
    node_num: u32,
    timestamp: DateTime<Utc>,
    server_time: DateTime<Utc>,
    kind: &str,
    value: f64,
) -> TelemetryPoint {
    TelemetryPoint {
        id: 0, // assigned by DB
        node_num,
        timestamp,
        server_time,
        kind: kind.to_string(),
        value,
    }
}

/// Truncate a string for logging.
fn truncate_str(s: &str, max_len: usize) -> &str {
    if s.len() <= max_len {
        s
    } else {
        // Find a valid char boundary
        let mut end = max_len;
        while !s.is_char_boundary(end) && end > 0 {
            end -= 1;
        }
        &s[..end]
    }
}

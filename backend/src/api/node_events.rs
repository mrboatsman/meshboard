//! GET /api/nodes/{node_num}/events — unified packet feed for a single node.
//!
//! Reads from `raw_packets` (where the full MeshPacket protobuf is preserved)
//! and decodes each payload into a human-readable JSON envelope so the
//! frontend can render text, telemetry, position, nodeinfo, traceroute and
//! neighborinfo rows in a single timeline with type filtering.

use axum::extract::{Path, Query, State};
use axum::Json;
use meshtastic::protobufs::{self, mesh_packet, telemetry, PortNum};
use prost::Message as ProstMessage;
use serde::Serialize;
use serde_json::json;

use crate::api::types::{ApiResponse, NodePacketsQuery};
use crate::db::packets::{self, RawPacketRow};
use crate::error::AppResult;
use crate::AppState;

#[derive(Debug, Serialize)]
pub struct NodeEvent {
    pub id: i64,
    pub packet_id: i64,
    pub portnum: Option<i32>,
    pub portnum_label: String,
    pub from_node: u32,
    pub to_node: u32,
    pub server_time: String,
    pub rx_time: Option<String>,
    pub via_mqtt: bool,
    pub snr: Option<f32>,
    pub rssi: Option<i32>,
    pub hop_limit: Option<u32>,
    pub hop_start: Option<u32>,
    /// Decoded payload — shape varies by portnum. Always an object with a
    /// `type` discriminator so the frontend can switch on it.
    pub payload: serde_json::Value,
}

pub async fn get_node_events(
    State(state): State<AppState>,
    Path(node_num): Path<u32>,
    Query(params): Query<NodePacketsQuery>,
) -> AppResult<Json<ApiResponse<Vec<NodeEvent>>>> {
    let limit = params.limit.unwrap_or(100).clamp(1, 500);

    let portnums: Vec<Option<i32>> = parse_types(params.types.as_deref());

    let rows = packets::get_raw_packets_for_node(
        &state.db,
        node_num,
        &portnums,
        params.before.as_deref(),
        limit,
    )
    .await?;

    let events = rows.into_iter().map(row_to_event).collect();
    Ok(Json(ApiResponse { data: events }))
}

/// Parse the `types=` query param — a comma-separated list of labels — into
/// the portnum codes understood by the DB layer.
fn parse_types(types: Option<&str>) -> Vec<Option<i32>> {
    let Some(s) = types else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for part in s.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "text" | "text_message" => out.push(Some(1)),
            "position" => out.push(Some(3)),
            "nodeinfo" => out.push(Some(4)),
            "routing" => out.push(Some(5)),
            "admin" => out.push(Some(6)),
            "telemetry" => out.push(Some(67)),
            "traceroute" => out.push(Some(70)),
            "neighborinfo" => out.push(Some(71)),
            "encrypted" => out.push(None),
            _ => {
                if let Ok(n) = part.parse::<i32>() {
                    out.push(Some(n));
                }
            }
        }
    }
    out
}

fn row_to_event(row: RawPacketRow) -> NodeEvent {
    // Try to decode the MeshPacket for headers (snr/rssi/hop_*) and payload.
    let pkt = protobufs::MeshPacket::decode(row.proto_bytes.as_slice()).ok();

    let (snr, rssi, hop_limit, hop_start) = match &pkt {
        Some(p) => {
            let snr = if p.rx_snr != 0.0 { Some(p.rx_snr) } else { None };
            let rssi = if p.rx_rssi != 0 { Some(p.rx_rssi) } else { None };
            let hop_start = if p.hop_start != 0 { Some(p.hop_start) } else { None };
            let hop_limit = if p.hop_limit != 0 { Some(p.hop_limit) } else { None };
            (snr, rssi, hop_limit, hop_start)
        }
        None => (None, None, None, None),
    };

    let payload = pkt
        .as_ref()
        .and_then(decode_payload)
        .unwrap_or_else(|| json!({ "type": "unknown" }));

    NodeEvent {
        id: row.id,
        packet_id: row.packet_id,
        portnum: row.portnum,
        portnum_label: packets::portnum_label_for(row.portnum),
        from_node: row.from_node as u32,
        to_node: row.to_node as u32,
        server_time: row.server_time,
        rx_time: row.rx_time,
        via_mqtt: row.via_mqtt,
        snr,
        rssi,
        hop_limit,
        hop_start,
        payload,
    }
}

/// Decode the MeshPacket's inner Data payload into a type-tagged JSON object.
/// Returns None only when the packet was encrypted or had no decoded variant.
fn decode_payload(pkt: &protobufs::MeshPacket) -> Option<serde_json::Value> {
    let data = match &pkt.payload_variant {
        Some(mesh_packet::PayloadVariant::Decoded(d)) => d,
        _ => return Some(json!({ "type": "encrypted" })),
    };

    let port = PortNum::try_from(data.portnum).unwrap_or(PortNum::UnknownApp);
    Some(match port {
        PortNum::TextMessageApp => {
            let text = String::from_utf8_lossy(&data.payload).to_string();
            json!({ "type": "text", "text": text, "channel": pkt.channel })
        }
        PortNum::TelemetryApp => telemetry_json(&data.payload),
        PortNum::PositionApp => position_json(&data.payload),
        PortNum::NodeinfoApp => nodeinfo_json(&data.payload),
        PortNum::NeighborinfoApp => neighborinfo_json(&data.payload),
        PortNum::TracerouteApp => traceroute_json(&data.payload),
        PortNum::RoutingApp => json!({ "type": "routing" }),
        PortNum::AdminApp => json!({ "type": "admin" }),
        other => json!({
            "type": "raw",
            "portnum": other as i32,
            "bytes_len": data.payload.len(),
        }),
    })
}

fn telemetry_json(bytes: &[u8]) -> serde_json::Value {
    let Ok(t) = protobufs::Telemetry::decode(bytes) else {
        return json!({ "type": "telemetry", "error": "decode_failed" });
    };
    let variant = match t.variant {
        Some(telemetry::Variant::DeviceMetrics(m)) => json!({
            "variant": "device",
            "battery_level": m.battery_level,
            "voltage": m.voltage,
            "channel_utilization": m.channel_utilization,
            "air_util_tx": m.air_util_tx,
            "uptime_seconds": m.uptime_seconds,
        }),
        Some(telemetry::Variant::EnvironmentMetrics(m)) => json!({
            "variant": "environment",
            "temperature": m.temperature,
            "relative_humidity": m.relative_humidity,
            "barometric_pressure": m.barometric_pressure,
            "gas_resistance": m.gas_resistance,
            "voltage": m.voltage,
            "current": m.current,
        }),
        Some(telemetry::Variant::PowerMetrics(m)) => json!({
            "variant": "power",
            "ch1_voltage": m.ch1_voltage,
            "ch1_current": m.ch1_current,
            "ch2_voltage": m.ch2_voltage,
            "ch2_current": m.ch2_current,
            "ch3_voltage": m.ch3_voltage,
            "ch3_current": m.ch3_current,
        }),
        Some(telemetry::Variant::AirQualityMetrics(m)) => json!({
            "variant": "air_quality",
            "pm10_standard": m.pm10_standard,
            "pm25_standard": m.pm25_standard,
            "pm100_standard": m.pm100_standard,
        }),
        _ => json!({ "variant": "other" }),
    };
    json!({ "type": "telemetry", "time": t.time, "metrics": variant })
}

fn position_json(bytes: &[u8]) -> serde_json::Value {
    let Ok(p) = protobufs::Position::decode(bytes) else {
        return json!({ "type": "position", "error": "decode_failed" });
    };
    json!({
        "type": "position",
        "latitude": p.latitude_i.map(|v| v as f64 * 1e-7),
        "longitude": p.longitude_i.map(|v| v as f64 * 1e-7),
        "altitude": p.altitude,
        "ground_speed": p.ground_speed,
        "ground_track": p.ground_track,
        "precision_bits": p.precision_bits,
        "sats_in_view": p.sats_in_view,
        "time": p.time,
    })
}

fn nodeinfo_json(bytes: &[u8]) -> serde_json::Value {
    let Ok(u) = protobufs::User::decode(bytes) else {
        return json!({ "type": "nodeinfo", "error": "decode_failed" });
    };
    json!({
        "type": "nodeinfo",
        "long_name": u.long_name,
        "short_name": u.short_name,
        "hw_model": u.hw_model,
        "role": u.role,
        "is_licensed": u.is_licensed,
    })
}

fn neighborinfo_json(bytes: &[u8]) -> serde_json::Value {
    let Ok(n) = protobufs::NeighborInfo::decode(bytes) else {
        return json!({ "type": "neighborinfo", "error": "decode_failed" });
    };
    let neighbors: Vec<serde_json::Value> = n
        .neighbors
        .iter()
        .map(|nb| {
            json!({
                "node_id": nb.node_id,
                "snr": nb.snr,
            })
        })
        .collect();
    json!({
        "type": "neighborinfo",
        "node_broadcast_interval_secs": n.node_broadcast_interval_secs,
        "neighbors": neighbors,
    })
}

fn traceroute_json(bytes: &[u8]) -> serde_json::Value {
    let Ok(rd) = protobufs::RouteDiscovery::decode(bytes) else {
        return json!({ "type": "traceroute", "error": "decode_failed" });
    };
    json!({
        "type": "traceroute",
        "route": rd.route,
        "snr_towards": rd.snr_towards,
        "route_back": rd.route_back,
        "snr_back": rd.snr_back,
    })
}

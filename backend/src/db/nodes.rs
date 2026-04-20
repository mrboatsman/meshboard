use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::error::AppResult;
use crate::models::Node;

pub async fn upsert_node(pool: &SqlitePool, node: &Node) -> AppResult<()> {
    let node_num = node.node_num as i64;
    let last_heard = node.last_heard.map(|dt| dt.to_rfc3339());
    let snr = node.snr;
    let rssi = node.rssi;
    let hop_count = node.hop_count;

    sqlx::query(
        "INSERT INTO nodes (node_num, long_name, short_name, hw_model, firmware_version, role, hop_count, last_heard, snr, rssi)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(node_num) DO UPDATE SET
           long_name = COALESCE(excluded.long_name, nodes.long_name),
           short_name = COALESCE(excluded.short_name, nodes.short_name),
           hw_model = COALESCE(excluded.hw_model, nodes.hw_model),
           firmware_version = COALESCE(excluded.firmware_version, nodes.firmware_version),
           role = COALESCE(excluded.role, nodes.role),
           hop_count = COALESCE(excluded.hop_count, nodes.hop_count),
           last_heard = COALESCE(excluded.last_heard, nodes.last_heard),
           snr = COALESCE(excluded.snr, nodes.snr),
           rssi = COALESCE(excluded.rssi, nodes.rssi)"
    )
    .bind(node_num)
    .bind(&node.long_name)
    .bind(&node.short_name)
    .bind(&node.hw_model)
    .bind(&node.firmware_version)
    .bind(&node.role)
    .bind(hop_count)
    .bind(&last_heard)
    .bind(snr)
    .bind(rssi)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_nodes(pool: &SqlitePool) -> AppResult<Vec<Node>> {
    let rows = sqlx::query_as::<_, NodeRow>(
        "SELECT node_num, long_name, short_name, hw_model, firmware_version, role, hop_count, last_heard, snr, rssi
         FROM nodes
         ORDER BY last_heard DESC NULLS LAST"
    )
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(|r| r.into()).collect())
}

/// Per-node transport stats: how many packets arrived via MQTT vs mesh,
/// plus the most recent timestamp seen on each transport.
#[derive(Debug, Clone, serde::Serialize)]
pub struct NodeTransport {
    pub node_num: u32,
    pub mqtt_count: u32,
    pub mesh_count: u32,
    pub last_mqtt: Option<String>,
    pub last_mesh: Option<String>,
}

#[derive(sqlx::FromRow)]
struct NodeTransportRow {
    mqtt_count: i64,
    mesh_count: i64,
    last_mqtt: Option<String>,
    last_mesh: Option<String>,
}

pub async fn get_node_transport(pool: &SqlitePool, node_num: u32) -> AppResult<NodeTransport> {
    let row: NodeTransportRow = sqlx::query_as(
        "SELECT
            COUNT(CASE WHEN via_mqtt = 1 THEN 1 END) as mqtt_count,
            COUNT(CASE WHEN via_mqtt = 0 THEN 1 END) as mesh_count,
            MAX(CASE WHEN via_mqtt = 1 THEN server_time END) as last_mqtt,
            MAX(CASE WHEN via_mqtt = 0 THEN server_time END) as last_mesh
         FROM raw_packets
         WHERE from_node = ?",
    )
    .bind(node_num as i64)
    .fetch_one(pool)
    .await?;

    Ok(NodeTransport {
        node_num,
        mqtt_count: row.mqtt_count as u32,
        mesh_count: row.mesh_count as u32,
        last_mqtt: row.last_mqtt,
        last_mesh: row.last_mesh,
    })
}

pub async fn get_node(pool: &SqlitePool, node_num: u32) -> AppResult<Option<Node>> {
    let row = sqlx::query_as::<_, NodeRow>(
        "SELECT node_num, long_name, short_name, hw_model, firmware_version, role, hop_count, last_heard, snr, rssi
         FROM nodes
         WHERE node_num = ?"
    )
    .bind(node_num as i64)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| r.into()))
}

/// Get node activity: timestamps when each node was seen (from raw_packets).
pub async fn get_node_activity(
    pool: &SqlitePool,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
) -> AppResult<Vec<NodeActivity>> {
    let from_str = from
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_string());
    let to_str = to
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| "9999-12-31T23:59:59Z".to_string());

    let rows = sqlx::query_as::<_, ActivityRow>(
        "SELECT from_node, server_time, via_mqtt FROM raw_packets
         WHERE server_time >= ? AND server_time <= ?
         ORDER BY from_node, server_time",
    )
    .bind(&from_str)
    .bind(&to_str)
    .fetch_all(pool)
    .await?;

    // Group by node
    let mut map: std::collections::BTreeMap<u32, Vec<ActivityEvent>> =
        std::collections::BTreeMap::new();
    for row in rows {
        map.entry(row.from_node as u32)
            .or_default()
            .push(ActivityEvent {
                time: row.server_time,
                via_mqtt: row.via_mqtt,
            });
    }

    Ok(map
        .into_iter()
        .map(|(node_num, events)| NodeActivity {
            node_num,
            events,
        })
        .collect())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ActivityEvent {
    pub time: String,
    pub via_mqtt: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct NodeActivity {
    pub node_num: u32,
    pub events: Vec<ActivityEvent>,
}

/// Get daily unique node counts from raw_packets, split by transport (mesh vs mqtt).
pub async fn get_daily_node_counts(pool: &SqlitePool) -> AppResult<Vec<DailyNodeCount>> {
    let rows = sqlx::query_as::<_, DailyCountRow>(
        "SELECT date(server_time) as day,
                COUNT(DISTINCT from_node) as all_count,
                COUNT(DISTINCT CASE WHEN via_mqtt = 0 THEN from_node END) as mesh_count,
                COUNT(DISTINCT CASE WHEN via_mqtt = 1 THEN from_node END) as mqtt_count
         FROM raw_packets
         GROUP BY date(server_time)
         ORDER BY day",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .filter_map(|r| {
            r.day.map(|d| DailyNodeCount {
                date: d,
                all: r.all_count as u32,
                mesh: r.mesh_count as u32,
                mqtt: r.mqtt_count as u32,
            })
        })
        .collect())
}

/// Count distinct nodes heard in the trailing `window_secs` seconds, split by transport.
pub async fn get_online_node_counts(
    pool: &SqlitePool,
    window_secs: i64,
) -> AppResult<OnlineNodeCounts> {
    let since = format!("-{} seconds", window_secs);
    let row: OnlineRow = sqlx::query_as(
        "SELECT
            COUNT(DISTINCT from_node) as all_count,
            COUNT(DISTINCT CASE WHEN via_mqtt = 0 THEN from_node END) as mesh_count,
            COUNT(DISTINCT CASE WHEN via_mqtt = 1 THEN from_node END) as mqtt_count
         FROM raw_packets
         WHERE server_time >= datetime('now', ?)",
    )
    .bind(&since)
    .fetch_one(pool)
    .await?;

    Ok(OnlineNodeCounts {
        all: row.all_count as u32,
        mesh: row.mesh_count as u32,
        mqtt: row.mqtt_count as u32,
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DailyNodeCount {
    pub date: String,
    pub all: u32,
    pub mesh: u32,
    pub mqtt: u32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct OnlineNodeCounts {
    pub all: u32,
    pub mesh: u32,
    pub mqtt: u32,
}

#[derive(sqlx::FromRow)]
struct DailyCountRow {
    day: Option<String>,
    all_count: i64,
    mesh_count: i64,
    mqtt_count: i64,
}

#[derive(sqlx::FromRow)]
struct OnlineRow {
    all_count: i64,
    mesh_count: i64,
    mqtt_count: i64,
}

#[derive(sqlx::FromRow)]
struct ActivityRow {
    from_node: i64,
    server_time: String,
    via_mqtt: bool,
}

#[derive(sqlx::FromRow)]
struct NodeRow {
    node_num: i64,
    long_name: Option<String>,
    short_name: Option<String>,
    hw_model: Option<String>,
    firmware_version: Option<String>,
    role: Option<String>,
    hop_count: Option<i32>,
    last_heard: Option<String>,
    snr: Option<f64>,
    rssi: Option<i32>,
}

impl From<NodeRow> for Node {
    fn from(r: NodeRow) -> Self {
        Node {
            node_num: r.node_num as u32,
            long_name: r.long_name,
            short_name: r.short_name,
            hw_model: r.hw_model,
            firmware_version: r.firmware_version,
            role: r.role,
            hop_count: r.hop_count,
            last_heard: r.last_heard
                .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&Utc)),
            snr: r.snr.map(|v| v as f32),
            rssi: r.rssi,
        }
    }
}

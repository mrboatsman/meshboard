use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::error::AppResult;
use crate::models::Position;

pub async fn insert_position(pool: &SqlitePool, pos: &Position) -> AppResult<i64> {
    let row = sqlx::query_as::<_, (i64,)>(
        "INSERT INTO positions
            (node_num, timestamp, server_time, latitude, longitude, altitude, ground_speed, ground_track, precision_bits, via_mqtt)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         RETURNING id",
    )
    .bind(pos.node_num as i64)
    .bind(pos.timestamp.to_rfc3339())
    .bind(pos.server_time.to_rfc3339())
    .bind(pos.latitude)
    .bind(pos.longitude)
    .bind(pos.altitude)
    .bind(pos.ground_speed)
    .bind(pos.ground_track)
    .bind(pos.precision_bits)
    .bind(pos.via_mqtt as i64)
    .fetch_one(pool)
    .await?;
    Ok(row.0)
}

/// Latest known position per node (one row per node that has ever reported a fix).
pub async fn get_latest_per_node(pool: &SqlitePool) -> AppResult<Vec<Position>> {
    let rows = sqlx::query_as::<_, PositionRow>(
        "SELECT p.id, p.node_num, p.timestamp, p.server_time, p.latitude, p.longitude,
                p.altitude, p.ground_speed, p.ground_track, p.precision_bits, p.via_mqtt
         FROM positions p
         JOIN (
             SELECT node_num, MAX(server_time) AS ts
             FROM positions
             GROUP BY node_num
         ) latest
           ON latest.node_num = p.node_num
          AND latest.ts = p.server_time",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

/// Position nearest in time to `at` for a specific node, no time limit.
/// Returns (position, skew_secs) where skew_secs is the absolute time delta.
pub async fn get_nearest_in_time(
    pool: &SqlitePool,
    node_num: u32,
    at: DateTime<Utc>,
) -> AppResult<Option<(Position, i64)>> {
    let at_str = at.to_rfc3339();
    let row = sqlx::query_as::<_, PositionRow>(
        "SELECT id, node_num, timestamp, server_time, latitude, longitude,
                altitude, ground_speed, ground_track, precision_bits, via_mqtt
         FROM positions
         WHERE node_num = ?
         ORDER BY ABS(julianday(server_time) - julianday(?))
         LIMIT 1",
    )
    .bind(node_num as i64)
    .bind(&at_str)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| {
        let pos: Position = r.into();
        let skew = (pos.server_time.timestamp() - at.timestamp()).abs();
        (pos, skew)
    }))
}

/// Position history for a single node within an optional time window.
pub async fn get_history(
    pool: &SqlitePool,
    node_num: u32,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    limit: i64,
) -> AppResult<Vec<Position>> {
    let from_str = from
        .map(|f| f.to_rfc3339())
        .unwrap_or_else(|| "0000-01-01T00:00:00Z".to_string());
    let to_str = to
        .map(|t| t.to_rfc3339())
        .unwrap_or_else(|| "9999-12-31T23:59:59Z".to_string());

    let rows = sqlx::query_as::<_, PositionRow>(
        "SELECT id, node_num, timestamp, server_time, latitude, longitude,
                altitude, ground_speed, ground_track, precision_bits, via_mqtt
         FROM positions
         WHERE node_num = ?
           AND server_time >= ?
           AND server_time <= ?
         ORDER BY server_time DESC
         LIMIT ?",
    )
    .bind(node_num as i64)
    .bind(from_str)
    .bind(to_str)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

#[derive(sqlx::FromRow)]
struct PositionRow {
    id: i64,
    node_num: i64,
    timestamp: String,
    server_time: String,
    latitude: f64,
    longitude: f64,
    altitude: Option<f64>,
    ground_speed: Option<f64>,
    ground_track: Option<f64>,
    precision_bits: Option<i64>,
    via_mqtt: i64,
}

impl From<PositionRow> for Position {
    fn from(r: PositionRow) -> Self {
        Position {
            id: r.id,
            node_num: r.node_num as u32,
            timestamp: DateTime::parse_from_rfc3339(&r.timestamp)
                .unwrap_or_default()
                .with_timezone(&Utc),
            server_time: DateTime::parse_from_rfc3339(&r.server_time)
                .unwrap_or_default()
                .with_timezone(&Utc),
            latitude: r.latitude,
            longitude: r.longitude,
            altitude: r.altitude,
            ground_speed: r.ground_speed,
            ground_track: r.ground_track,
            precision_bits: r.precision_bits.map(|v| v as i32),
            via_mqtt: r.via_mqtt != 0,
        }
    }
}

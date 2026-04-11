use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::error::AppResult;
use crate::models::TelemetryPoint;

pub async fn insert_telemetry(pool: &SqlitePool, point: &TelemetryPoint) -> AppResult<()> {
    let node_num = point.node_num as i64;
    let timestamp = point.timestamp.to_rfc3339();
    let server_time = point.server_time.to_rfc3339();

    sqlx::query(
        "INSERT INTO telemetry (node_num, timestamp, server_time, kind, value)
         VALUES (?, ?, ?, ?, ?)"
    )
    .bind(node_num)
    .bind(&timestamp)
    .bind(&server_time)
    .bind(&point.kind)
    .bind(point.value)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_telemetry(
    pool: &SqlitePool,
    node_num: Option<u32>,
    kind: Option<&str>,
    from: Option<DateTime<Utc>>,
    to: Option<DateTime<Utc>>,
    limit: i64,
) -> AppResult<Vec<TelemetryPoint>> {
    let from_str = from
        .map(|f| f.to_rfc3339())
        .unwrap_or_else(|| "0000-01-01T00:00:00Z".to_string());
    let to_str = to
        .map(|t| t.to_rfc3339())
        .unwrap_or_else(|| "9999-12-31T23:59:59Z".to_string());

    let rows = sqlx::query_as::<_, TelemetryRow>(
        "SELECT id, node_num, timestamp, server_time, kind, value
         FROM telemetry
         WHERE (? IS NULL OR node_num = ?)
           AND (? IS NULL OR kind = ?)
           AND timestamp >= ?
           AND timestamp <= ?
         ORDER BY timestamp DESC
         LIMIT ?"
    )
    .bind(node_num.map(|n| n as i64))
    .bind(node_num.map(|n| n as i64))
    .bind(kind)
    .bind(kind)
    .bind(&from_str)
    .bind(&to_str)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(|r| r.into()).collect())
}

/// Time-bucketed count of telemetry readings by kind.
#[derive(Debug, Clone, serde::Serialize)]
pub struct MetricBucket {
    pub bucket: String,
    pub kind: String,
    pub count: i64,
}

/// Get telemetry metric distribution bucketed by time interval.
pub async fn get_metric_distribution(
    pool: &SqlitePool,
    bucket_minutes: i64,
    from: Option<&str>,
    to: Option<&str>,
) -> AppResult<Vec<MetricBucket>> {
    let from_str = from.unwrap_or("1970-01-01T00:00:00Z");
    let to_str = to.unwrap_or("9999-12-31T23:59:59Z");

    let rows = sqlx::query_as::<_, MetricBucketRow>(
        "SELECT
           strftime('%Y-%m-%dT%H:', server_time) ||
             printf('%02d', (CAST(strftime('%M', server_time) AS INTEGER) / ?1 * ?1)) ||
             ':00Z' AS bucket,
           kind,
           COUNT(*) AS count
         FROM telemetry
         WHERE server_time >= ?2 AND server_time <= ?3
         GROUP BY bucket, kind
         ORDER BY bucket, kind",
    )
    .bind(bucket_minutes)
    .bind(from_str)
    .bind(to_str)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .filter_map(|r| {
            r.bucket.map(|b| MetricBucket {
                bucket: b,
                kind: r.kind,
                count: r.count,
            })
        })
        .collect())
}

#[derive(sqlx::FromRow)]
struct MetricBucketRow {
    bucket: Option<String>,
    kind: String,
    count: i64,
}

#[derive(sqlx::FromRow)]
struct TelemetryRow {
    id: i64,
    node_num: i64,
    timestamp: String,
    server_time: String,
    kind: String,
    value: f64,
}

impl From<TelemetryRow> for TelemetryPoint {
    fn from(r: TelemetryRow) -> Self {
        TelemetryPoint {
            id: r.id,
            node_num: r.node_num as u32,
            timestamp: DateTime::parse_from_rfc3339(&r.timestamp)
                .unwrap_or_default()
                .with_timezone(&Utc),
            server_time: DateTime::parse_from_rfc3339(&r.server_time)
                .unwrap_or_default()
                .with_timezone(&Utc),
            kind: r.kind,
            value: r.value,
        }
    }
}

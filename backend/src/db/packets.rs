use sqlx::SqlitePool;

use crate::error::AppResult;

/// Snapshot of recent packet activity — used for the dashboard gauge.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PacketActivity {
    /// Server time of the most recent packet seen (RFC 3339) — None if empty.
    pub last_seen: Option<String>,
    /// Packets received in the last 60 minutes.
    pub packets_last_hour: i64,
}

pub async fn get_packet_activity(pool: &SqlitePool) -> AppResult<PacketActivity> {
    let (last_seen,): (Option<String>,) =
        sqlx::query_as("SELECT MAX(server_time) FROM raw_packets")
            .fetch_one(pool)
            .await?;
    let (packets_last_hour,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM raw_packets
         WHERE server_time >= datetime('now', '-1 hour')",
    )
    .fetch_one(pool)
    .await?;
    Ok(PacketActivity {
        last_seen,
        packets_last_hour,
    })
}

/// A time-bucketed count of packets by portnum.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PacketBucket {
    /// Start of the time bucket (ISO 8601)
    pub bucket: String,
    /// Portnum as integer (1=TEXT_MESSAGE, 3=POSITION, 4=NODEINFO, 67=TELEMETRY, etc.)
    pub portnum: Option<i32>,
    /// Human-readable portnum label
    pub portnum_label: String,
    /// Number of packets in this bucket
    pub count: i64,
}

/// Get packet type distribution bucketed by time interval.
/// `bucket_minutes` controls the bucket size (e.g., 60 = hourly, 1440 = daily).
pub async fn get_packet_distribution(
    pool: &SqlitePool,
    bucket_minutes: i64,
    from: Option<&str>,
    to: Option<&str>,
) -> AppResult<Vec<PacketBucket>> {
    let from_str = from.unwrap_or("1970-01-01T00:00:00Z");
    let to_str = to.unwrap_or("9999-12-31T23:59:59Z");
    let bucket_seconds = bucket_minutes * 60;

    // Use strftime to bucket timestamps, grouping by portnum
    let rows = sqlx::query_as::<_, BucketRow>(
        "SELECT
           strftime('%Y-%m-%dT%H:', server_time) ||
             printf('%02d', (CAST(strftime('%M', server_time) AS INTEGER) / ?1 * ?1)) ||
             ':00Z' AS bucket,
           portnum,
           COUNT(*) AS count
         FROM raw_packets
         WHERE server_time >= ?2 AND server_time <= ?3
         GROUP BY bucket, portnum
         ORDER BY bucket, portnum",
    )
    .bind(bucket_minutes)
    .bind(from_str)
    .bind(to_str)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| PacketBucket {
            bucket: r.bucket.unwrap_or_default(),
            portnum: r.portnum,
            portnum_label: portnum_label(r.portnum),
            count: r.count,
        })
        .collect())
}

/// Get total counts per portnum (all time or within a range).
pub async fn get_packet_totals(
    pool: &SqlitePool,
    from: Option<&str>,
    to: Option<&str>,
) -> AppResult<Vec<PacketTotal>> {
    let from_str = from.unwrap_or("1970-01-01T00:00:00Z");
    let to_str = to.unwrap_or("9999-12-31T23:59:59Z");

    let rows = sqlx::query_as::<_, TotalRow>(
        "SELECT portnum, COUNT(*) AS count
         FROM raw_packets
         WHERE server_time >= ? AND server_time <= ?
         GROUP BY portnum
         ORDER BY count DESC",
    )
    .bind(from_str)
    .bind(to_str)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| PacketTotal {
            portnum: r.portnum,
            portnum_label: portnum_label(r.portnum),
            count: r.count,
        })
        .collect())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PacketTotal {
    pub portnum: Option<i32>,
    pub portnum_label: String,
    pub count: i64,
}

fn portnum_label(portnum: Option<i32>) -> String {
    match portnum {
        Some(1) => "TEXT_MESSAGE".into(),
        Some(3) => "POSITION".into(),
        Some(4) => "NODEINFO".into(),
        Some(5) => "ROUTING".into(),
        Some(6) => "ADMIN".into(),
        Some(67) => "TELEMETRY".into(),
        Some(70) => "TRACEROUTE".into(),
        Some(71) => "NEIGHBORINFO".into(),
        Some(n) => format!("PORT_{n}"),
        None => "ENCRYPTED".into(),
    }
}

#[derive(sqlx::FromRow)]
struct BucketRow {
    bucket: Option<String>,
    portnum: Option<i32>,
    count: i64,
}

#[derive(sqlx::FromRow)]
struct TotalRow {
    portnum: Option<i32>,
    count: i64,
}

use sqlx::SqlitePool;

use crate::error::AppResult;

/// A link quality entry representing the latest and average SNR between two nodes.
#[derive(Debug, Clone, serde::Serialize)]
pub struct LinkEntry {
    pub from_node: u32,
    pub to_node: u32,
    pub snr: Option<f64>,
    pub rssi: Option<i64>,
    pub avg_snr: Option<f64>,
    pub hop_count: Option<i64>,
    pub source: Option<String>,
    pub count: i64,
}

#[derive(sqlx::FromRow)]
struct LinkRow {
    from_node: i64,
    to_node: i64,
    snr: Option<f64>,
    rssi: Option<i64>,
    avg_snr: Option<f64>,
    hop_count: Option<i64>,
    source: Option<String>,
    count: i64,
}

/// Source of a link observation.
pub const SOURCE_NEIGHBORINFO: &str = "neighborinfo";
pub const SOURCE_RX: &str = "rx";
pub const SOURCE_TRACEROUTE: &str = "traceroute";

/// Insert a single link quality observation.
pub async fn insert_link(
    pool: &SqlitePool,
    from_node: u32,
    to_node: u32,
    snr: Option<f32>,
    rssi: Option<i32>,
    hop_count: Option<u32>,
    source: &str,
) -> AppResult<()> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO link_quality (from_node, to_node, snr, rssi, hop_count, source, server_time)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(from_node as i64)
    .bind(to_node as i64)
    .bind(snr.map(|v| v as f64))
    .bind(rssi)
    .bind(hop_count.map(|h| h as i64))
    .bind(source)
    .bind(&now)
    .execute(pool)
    .await?;

    Ok(())
}

/// Every link observation (raw rows) involving a specific node on either end,
/// ordered most-recent first. Useful for the node detail page.
pub async fn get_links_for_node(
    pool: &SqlitePool,
    node_num: u32,
    limit: i64,
) -> AppResult<Vec<LinkEntry>> {
    let rows = sqlx::query_as::<_, LinkRow>(
        "SELECT from_node, to_node, snr, rssi, hop_count, source, NULL AS avg_snr, 1 AS count
         FROM link_quality
         WHERE from_node = ? OR to_node = ?
         ORDER BY server_time DESC
         LIMIT ?",
    )
    .bind(node_num as i64)
    .bind(node_num as i64)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| LinkEntry {
            from_node: r.from_node as u32,
            to_node: r.to_node as u32,
            snr: r.snr,
            rssi: r.rssi,
            avg_snr: r.avg_snr,
            hop_count: r.hop_count,
            source: r.source,
            count: r.count,
        })
        .collect())
}

/// Time-bucketed SNR/RSSI for packets heard directly by `my_node` over RF.
/// Source rows are `link_quality` entries recorded as `source='rx'`.
#[derive(Debug, Clone, serde::Serialize, sqlx::FromRow)]
pub struct SignalBucket {
    pub bucket: String,
    pub avg_snr: Option<f64>,
    pub avg_rssi: Option<f64>,
    pub count: i64,
}

pub async fn get_signal_history(
    pool: &SqlitePool,
    my_node: u32,
    bucket_minutes: i64,
    from: Option<&str>,
    to: Option<&str>,
) -> AppResult<Vec<SignalBucket>> {
    let from_str = from.unwrap_or("1970-01-01T00:00:00Z");
    let to_str = to.unwrap_or("9999-12-31T23:59:59Z");

    let rows = sqlx::query_as::<_, SignalBucket>(
        "SELECT
            strftime('%Y-%m-%dT%H:', server_time) ||
              printf('%02d', (CAST(strftime('%M', server_time) AS INTEGER) / ?1 * ?1)) ||
              ':00Z' AS bucket,
            AVG(snr)  AS avg_snr,
            AVG(rssi) AS avg_rssi,
            COUNT(*)  AS count
         FROM link_quality
         WHERE to_node = ?2
           AND source = 'rx'
           AND server_time >= ?3
           AND server_time <= ?4
         GROUP BY bucket
         ORDER BY bucket",
    )
    .bind(bucket_minutes)
    .bind(my_node as i64)
    .bind(from_str)
    .bind(to_str)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Get the link quality matrix: for each (from_node, to_node) pair, return the
/// latest SNR/RSSI and the average SNR over the last 24 hours.
pub async fn get_link_matrix(pool: &SqlitePool) -> AppResult<Vec<LinkEntry>> {
    let rows = sqlx::query_as::<_, LinkRow>(
        "SELECT
            lq.from_node,
            lq.to_node,
            (SELECT lq2.snr FROM link_quality lq2
             WHERE lq2.from_node = lq.from_node AND lq2.to_node = lq.to_node
             ORDER BY lq2.server_time DESC LIMIT 1) AS snr,
            (SELECT lq2.rssi FROM link_quality lq2
             WHERE lq2.from_node = lq.from_node AND lq2.to_node = lq.to_node
             ORDER BY lq2.server_time DESC LIMIT 1) AS rssi,
            (SELECT lq2.hop_count FROM link_quality lq2
             WHERE lq2.from_node = lq.from_node AND lq2.to_node = lq.to_node
             ORDER BY lq2.server_time DESC LIMIT 1) AS hop_count,
            (SELECT lq2.source FROM link_quality lq2
             WHERE lq2.from_node = lq.from_node AND lq2.to_node = lq.to_node
             ORDER BY lq2.server_time DESC LIMIT 1) AS source,
            AVG(lq.snr) AS avg_snr,
            COUNT(*) AS count
         FROM link_quality lq
         WHERE lq.server_time >= datetime('now', '-24 hours')
         GROUP BY lq.from_node, lq.to_node
         ORDER BY lq.from_node, lq.to_node",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| LinkEntry {
            from_node: r.from_node as u32,
            to_node: r.to_node as u32,
            snr: r.snr,
            rssi: r.rssi,
            avg_snr: r.avg_snr,
            hop_count: r.hop_count,
            source: r.source,
            count: r.count,
        })
        .collect())
}

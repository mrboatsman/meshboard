use sqlx::SqlitePool;

use crate::error::AppResult;

/// A stored traceroute record.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Traceroute {
    pub id: i64,
    pub from_node: u32,
    pub to_node: u32,
    pub route: Vec<u32>,
    pub snr_towards: Vec<i32>,
    pub route_back: Vec<u32>,
    pub snr_back: Vec<i32>,
    pub server_time: String,
}

#[derive(sqlx::FromRow)]
struct TracerouteRow {
    id: i64,
    from_node: i64,
    to_node: i64,
    route: String,
    snr_towards: Option<String>,
    route_back: Option<String>,
    snr_back: Option<String>,
    server_time: String,
}

/// Insert a traceroute record.
pub async fn insert_traceroute(
    pool: &SqlitePool,
    from_node: u32,
    to_node: u32,
    route: &[u32],
    snr_towards: &[i32],
    route_back: &[u32],
    snr_back: &[i32],
) -> AppResult<()> {
    let now = chrono::Utc::now().to_rfc3339();
    let route_json = serde_json::to_string(route).unwrap_or_default();
    let snr_towards_json = serde_json::to_string(snr_towards).unwrap_or_default();
    let route_back_json = serde_json::to_string(route_back).unwrap_or_default();
    let snr_back_json = serde_json::to_string(snr_back).unwrap_or_default();

    sqlx::query(
        "INSERT INTO traceroutes (from_node, to_node, route, snr_towards, route_back, snr_back, server_time)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(from_node as i64)
    .bind(to_node as i64)
    .bind(&route_json)
    .bind(&snr_towards_json)
    .bind(&route_back_json)
    .bind(&snr_back_json)
    .bind(&now)
    .execute(pool)
    .await?;

    Ok(())
}

/// Recent traceroutes that involve a specific node — either as endpoint
/// (`from`/`to`) or anywhere along the forward/return route. The route columns
/// are stored as JSON arrays; we use SQLite's json_each to filter on membership.
pub async fn get_traceroutes_for_node(
    pool: &SqlitePool,
    node_num: u32,
    limit: i64,
) -> AppResult<Vec<Traceroute>> {
    let node = node_num as i64;
    let rows = sqlx::query_as::<_, TracerouteRow>(
        "SELECT id, from_node, to_node, route, snr_towards, route_back, snr_back, server_time
         FROM traceroutes
         WHERE from_node = ?
            OR to_node = ?
            OR EXISTS (SELECT 1 FROM json_each(route)      WHERE value = ?)
            OR EXISTS (SELECT 1 FROM json_each(route_back) WHERE value = ?)
         ORDER BY server_time DESC
         LIMIT ?",
    )
    .bind(node)
    .bind(node)
    .bind(node)
    .bind(node)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(row_to_traceroute).collect())
}

/// Get recent traceroutes, ordered by most recent first.
pub async fn get_traceroutes(pool: &SqlitePool, limit: i64) -> AppResult<Vec<Traceroute>> {
    let rows = sqlx::query_as::<_, TracerouteRow>(
        "SELECT id, from_node, to_node, route, snr_towards, route_back, snr_back, server_time
         FROM traceroutes
         ORDER BY server_time DESC
         LIMIT ?",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().map(|r| row_to_traceroute(r)).collect())
}

fn row_to_traceroute(r: TracerouteRow) -> Traceroute {
    Traceroute {
        id: r.id,
        from_node: r.from_node as u32,
        to_node: r.to_node as u32,
        route: serde_json::from_str(&r.route).unwrap_or_default(),
        snr_towards: r
            .snr_towards
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default(),
        route_back: r
            .route_back
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default(),
        snr_back: r
            .snr_back
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default(),
        server_time: r.server_time,
    }
}

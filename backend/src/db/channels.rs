//! Channel configuration store.
//!
//! Populated from `Channel` payloads received during the BLE config handshake —
//! lets the web UI and IRC gateway know the real channel names (including
//! secondary channels beyond the public default) and their enabled state.

use chrono::Utc;
use sqlx::SqlitePool;

use crate::error::AppResult;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChannelConfig {
    pub idx: i64,
    pub name: Option<String>,
    pub role: String,
    pub psk_set: bool,
    pub uplink_enabled: bool,
    pub downlink_enabled: bool,
}

pub async fn upsert_channel(
    pool: &SqlitePool,
    idx: u32,
    name: Option<&str>,
    role: &str,
    psk_set: bool,
    uplink_enabled: bool,
    downlink_enabled: bool,
) -> AppResult<()> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO channels (idx, name, role, psk_set, uplink_enabled, downlink_enabled, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(idx) DO UPDATE SET
            name = excluded.name,
            role = excluded.role,
            psk_set = excluded.psk_set,
            uplink_enabled = excluded.uplink_enabled,
            downlink_enabled = excluded.downlink_enabled,
            updated_at = excluded.updated_at",
    )
    .bind(idx as i64)
    .bind(name)
    .bind(role)
    .bind(psk_set)
    .bind(uplink_enabled)
    .bind(downlink_enabled)
    .bind(&now)
    .execute(pool)
    .await?;
    Ok(())
}

/// Return all channels whose role is not 'disabled'.
pub async fn list_active(pool: &SqlitePool) -> AppResult<Vec<ChannelConfig>> {
    let rows = sqlx::query_as::<_, ChannelConfig>(
        "SELECT idx, name, role, psk_set, uplink_enabled, downlink_enabled
         FROM channels
         WHERE role != 'disabled'
         ORDER BY idx",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use crate::error::AppResult;
use crate::models::{ChannelInfo, Message};

pub async fn insert_message(pool: &SqlitePool, msg: &Message) -> AppResult<Option<Message>> {
    let packet_id = msg.packet_id as i64;
    let from_node = msg.from_node as i64;
    let to_node = msg.to_node as i64;
    let channel = msg.channel as i64;
    let rx_time = msg.rx_time.to_rfc3339();
    let server_time = msg.server_time.to_rfc3339();
    let snr = msg.snr;
    let rssi = msg.rssi;
    let hop_limit = msg.hop_limit;
    let hop_start = msg.hop_start;

    let result = sqlx::query_scalar::<_, i64>(
        "INSERT OR IGNORE INTO messages (packet_id, from_node, to_node, from_long_name, from_short_name, channel, text, rx_time, server_time, snr, rssi, hop_limit, hop_start)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         RETURNING id"
    )
    .bind(packet_id)
    .bind(from_node)
    .bind(to_node)
    .bind(&msg.from_long_name)
    .bind(&msg.from_short_name)
    .bind(channel)
    .bind(&msg.text)
    .bind(&rx_time)
    .bind(&server_time)
    .bind(snr)
    .bind(rssi)
    .bind(hop_limit)
    .bind(hop_start)
    .fetch_optional(pool)
    .await?;

    match result {
        Some(id) => Ok(Some(Message { id, ..msg.clone() })),
        None => Ok(None), // Duplicate, ignored
    }
}

pub async fn get_messages(
    pool: &SqlitePool,
    channel: Option<u32>,
    search: Option<&str>,
    before: Option<DateTime<Utc>>,
    limit: i64,
    from_node: Option<u32>,
) -> AppResult<Vec<Message>> {
    // Build query dynamically based on whether we have a search term
    let rows = if let Some(search_term) = search {
        let before_str = before
            .map(|b| b.to_rfc3339())
            .unwrap_or_else(|| "9999-12-31T23:59:59Z".to_string());

        sqlx::query_as::<_, MessageRow>(
            "SELECT m.id, m.packet_id, m.from_node, m.to_node, m.from_long_name, m.from_short_name,
                    m.channel, m.text, m.rx_time, m.server_time, m.snr, m.rssi, m.hop_limit, m.hop_start
             FROM messages m
             JOIN messages_fts fts ON fts.rowid = m.id
             WHERE messages_fts MATCH ?
               AND (? IS NULL OR m.channel = ?)
               AND (? IS NULL OR m.from_node = ?)
               AND m.rx_time < ?
             ORDER BY m.rx_time DESC
             LIMIT ?"
        )
        .bind(search_term)
        .bind(channel.map(|c| c as i64))
        .bind(channel.map(|c| c as i64))
        .bind(from_node.map(|n| n as i64))
        .bind(from_node.map(|n| n as i64))
        .bind(&before_str)
        .bind(limit)
        .fetch_all(pool)
        .await?
    } else {
        let before_str = before
            .map(|b| b.to_rfc3339())
            .unwrap_or_else(|| "9999-12-31T23:59:59Z".to_string());

        sqlx::query_as::<_, MessageRow>(
            "SELECT id, packet_id, from_node, to_node, from_long_name, from_short_name,
                    channel, text, rx_time, server_time, snr, rssi, hop_limit, hop_start
             FROM messages
             WHERE (? IS NULL OR channel = ?)
               AND (? IS NULL OR from_node = ?)
               AND rx_time < ?
             ORDER BY rx_time DESC
             LIMIT ?"
        )
        .bind(channel.map(|c| c as i64))
        .bind(channel.map(|c| c as i64))
        .bind(from_node.map(|n| n as i64))
        .bind(from_node.map(|n| n as i64))
        .bind(&before_str)
        .bind(limit)
        .fetch_all(pool)
        .await?
    };

    Ok(rows.into_iter().map(|r| r.into()).collect())
}

pub async fn get_channels(pool: &SqlitePool) -> AppResult<Vec<ChannelInfo>> {
    // Combine configured channels (from device config) with any channel that
    // has messages — a channel may exist in the device config without any
    // messages yet, and messages may have arrived on channels before we saw
    // the config.
    let configured = crate::db::channels::list_active(pool).await?;

    let stat_rows = sqlx::query_as::<_, ChannelRow>(
        "SELECT channel, COUNT(*) as message_count, MAX(rx_time) as last_message_at
         FROM messages
         GROUP BY channel
         ORDER BY channel",
    )
    .fetch_all(pool)
    .await?;

    use std::collections::BTreeMap;
    let mut stats: BTreeMap<u32, (i64, Option<DateTime<Utc>>)> = BTreeMap::new();
    for r in stat_rows {
        let last = r
            .last_message_at
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&Utc));
        stats.insert(r.channel as u32, (r.message_count, last));
    }

    let mut out: BTreeMap<u32, ChannelInfo> = BTreeMap::new();

    for c in configured {
        let idx = c.idx as u32;
        let (count, last) = stats.remove(&idx).unwrap_or((0, None));
        out.insert(
            idx,
            ChannelInfo {
                index: idx,
                name: display_channel_name(idx, c.name.as_deref()),
                message_count: count,
                last_message_at: last,
            },
        );
    }

    // Any channel that had messages but no configuration row (fallback).
    for (idx, (count, last)) in stats {
        out.entry(idx).or_insert(ChannelInfo {
            index: idx,
            name: display_channel_name(idx, None),
            message_count: count,
            last_message_at: last,
        });
    }

    Ok(out.into_values().collect())
}

/// Return the distinct node_nums that have sent a text message on a given
/// channel since the provided cutoff timestamp.
pub async fn recent_writers_for_channel(
    pool: &SqlitePool,
    channel: u32,
    since: DateTime<Utc>,
) -> AppResult<Vec<u32>> {
    let rows = sqlx::query_as::<_, (i64,)>(
        "SELECT DISTINCT from_node FROM messages
         WHERE channel = ? AND rx_time >= ?",
    )
    .bind(channel as i64)
    .bind(since.to_rfc3339())
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|r| r.0 as u32).collect())
}

/// The display name for a channel. Uses the configured name when known; falls
/// back to "LongFast" for the primary channel and "Channel N" otherwise.
pub fn display_channel_name(idx: u32, configured: Option<&str>) -> String {
    match configured {
        Some(n) if !n.is_empty() => n.to_string(),
        _ if idx == 0 => "LongFast".to_string(),
        _ => format!("Channel {}", idx),
    }
}

#[derive(sqlx::FromRow)]
struct MessageRow {
    id: i64,
    packet_id: i64,
    from_node: i64,
    to_node: i64,
    from_long_name: Option<String>,
    from_short_name: Option<String>,
    channel: i64,
    text: String,
    rx_time: String,
    server_time: String,
    snr: Option<f64>,
    rssi: Option<i32>,
    hop_limit: Option<i32>,
    hop_start: Option<i32>,
}

impl From<MessageRow> for Message {
    fn from(r: MessageRow) -> Self {
        Message {
            id: r.id,
            packet_id: r.packet_id as u32,
            from_node: r.from_node as u32,
            to_node: r.to_node as u32,
            from_long_name: r.from_long_name,
            from_short_name: r.from_short_name,
            channel: r.channel as u32,
            text: r.text,
            rx_time: DateTime::parse_from_rfc3339(&r.rx_time)
                .unwrap_or_default()
                .with_timezone(&Utc),
            server_time: DateTime::parse_from_rfc3339(&r.server_time)
                .unwrap_or_default()
                .with_timezone(&Utc),
            snr: r.snr.map(|v| v as f32),
            rssi: r.rssi,
            hop_limit: r.hop_limit,
            hop_start: r.hop_start,
        }
    }
}

#[derive(sqlx::FromRow)]
struct ChannelRow {
    channel: i64,
    message_count: i64,
    last_message_at: Option<String>,
}

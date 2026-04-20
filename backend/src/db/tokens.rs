//! API token storage.
//!
//! Plaintext tokens are hex-encoded random bytes with a `mb_` prefix and are
//! shown to the user exactly once at creation. Only the SHA-256 hash is stored
//! in the database. Per-scope authorization (`send`, `read`, `admin`) and a
//! per-channel allow list for writes are enforced by the auth middleware.

use chrono::{DateTime, Utc};
use rand::RngCore;
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

use crate::error::AppResult;

const TOKEN_PREFIX: &str = "mb_";
const TOKEN_RANDOM_BYTES: usize = 32;

#[derive(Debug, Clone, Serialize)]
pub struct ApiToken {
    pub id: i64,
    pub label: String,
    pub token_prefix: String,
    pub scopes: Vec<String>,
    /// `None` = all channels allowed. `Some(vec)` = write-scope limited to
    /// these channel indices.
    pub channels: Option<Vec<u32>>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
}

impl ApiToken {
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope) || self.scopes.iter().any(|s| s == "admin")
    }

    pub fn can_write_channel(&self, channel: u32) -> bool {
        match &self.channels {
            None => true,
            Some(list) => list.contains(&channel),
        }
    }
}

/// Generate a new plaintext token. Format: `mb_<64 hex chars>`.
fn generate_plaintext() -> String {
    let mut bytes = [0u8; TOKEN_RANDOM_BYTES];
    rand::rng().fill_bytes(&mut bytes);
    let mut s = String::with_capacity(TOKEN_PREFIX.len() + TOKEN_RANDOM_BYTES * 2);
    s.push_str(TOKEN_PREFIX);
    for b in bytes.iter() {
        use std::fmt::Write;
        let _ = write!(&mut s, "{:02x}", b);
    }
    s
}

/// SHA-256 of the plaintext token, hex-encoded.
pub fn hash_token(plaintext: &str) -> String {
    let digest = Sha256::digest(plaintext.as_bytes());
    let mut s = String::with_capacity(digest.len() * 2);
    for b in digest.iter() {
        use std::fmt::Write;
        let _ = write!(&mut s, "{:02x}", b);
    }
    s
}

fn serialize_scopes(scopes: &[String]) -> String {
    scopes.join(",")
}

fn parse_scopes(csv: &str) -> Vec<String> {
    csv.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn serialize_channels(channels: &Option<Vec<u32>>) -> Option<String> {
    channels
        .as_ref()
        .map(|v| v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(","))
}

fn parse_channels(csv: Option<&str>) -> Option<Vec<u32>> {
    csv.map(|s| {
        s.split(',')
            .filter_map(|p| p.trim().parse().ok())
            .collect::<Vec<u32>>()
    })
}

#[derive(Debug)]
pub struct CreateToken {
    pub label: String,
    pub scopes: Vec<String>,
    pub channels: Option<Vec<u32>>,
}

pub struct CreatedToken {
    pub token: ApiToken,
    /// Shown to the user exactly once — never stored or logged.
    pub plaintext: String,
}

pub async fn create(pool: &SqlitePool, req: CreateToken) -> AppResult<CreatedToken> {
    let plaintext = generate_plaintext();
    let hash = hash_token(&plaintext);
    let prefix: String = plaintext.chars().take(11).collect(); // "mb_" + 8 hex
    let scopes_csv = serialize_scopes(&req.scopes);
    let channels_csv = serialize_channels(&req.channels);
    let created_at = Utc::now();

    let id: i64 = sqlx::query_scalar(
        "INSERT INTO api_tokens (label, token_hash, token_prefix, scopes, channels, created_at)
         VALUES (?, ?, ?, ?, ?, ?)
         RETURNING id",
    )
    .bind(&req.label)
    .bind(&hash)
    .bind(&prefix)
    .bind(&scopes_csv)
    .bind(&channels_csv)
    .bind(created_at.to_rfc3339())
    .fetch_one(pool)
    .await?;

    Ok(CreatedToken {
        token: ApiToken {
            id,
            label: req.label,
            token_prefix: prefix,
            scopes: req.scopes,
            channels: req.channels,
            created_at,
            last_used_at: None,
            revoked_at: None,
        },
        plaintext,
    })
}

pub async fn list(pool: &SqlitePool) -> AppResult<Vec<ApiToken>> {
    let rows: Vec<(i64, String, String, String, Option<String>, String, Option<String>, Option<String>)> =
        sqlx::query_as(
            "SELECT id, label, token_prefix, scopes, channels, created_at, last_used_at, revoked_at
             FROM api_tokens
             ORDER BY id DESC",
        )
        .fetch_all(pool)
        .await?;

    Ok(rows
        .into_iter()
        .map(|(id, label, token_prefix, scopes, channels, created_at, last_used_at, revoked_at)| {
            ApiToken {
                id,
                label,
                token_prefix,
                scopes: parse_scopes(&scopes),
                channels: parse_channels(channels.as_deref()),
                created_at: DateTime::parse_from_rfc3339(&created_at)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                last_used_at: last_used_at
                    .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                    .map(|d| d.with_timezone(&Utc)),
                revoked_at: revoked_at
                    .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                    .map(|d| d.with_timezone(&Utc)),
            }
        })
        .collect())
}

/// Look up an active (not revoked) token by its plaintext. Returns `None` for
/// unknown or revoked tokens.
pub async fn lookup_by_plaintext(pool: &SqlitePool, plaintext: &str) -> AppResult<Option<ApiToken>> {
    let hash = hash_token(plaintext);
    let row: Option<(i64, String, String, String, Option<String>, String, Option<String>)> =
        sqlx::query_as(
            "SELECT id, label, token_prefix, scopes, channels, created_at, last_used_at
             FROM api_tokens
             WHERE token_hash = ? AND revoked_at IS NULL",
        )
        .bind(&hash)
        .fetch_optional(pool)
        .await?;

    Ok(row.map(|(id, label, token_prefix, scopes, channels, created_at, last_used_at)| {
        ApiToken {
            id,
            label,
            token_prefix,
            scopes: parse_scopes(&scopes),
            channels: parse_channels(channels.as_deref()),
            created_at: DateTime::parse_from_rfc3339(&created_at)
                .map(|d| d.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now()),
            last_used_at: last_used_at
                .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                .map(|d| d.with_timezone(&Utc)),
            revoked_at: None,
        }
    }))
}

pub async fn revoke(pool: &SqlitePool, id: i64) -> AppResult<bool> {
    let result = sqlx::query(
        "UPDATE api_tokens
         SET revoked_at = ?
         WHERE id = ? AND revoked_at IS NULL",
    )
    .bind(Utc::now().to_rfc3339())
    .bind(id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn touch_last_used(pool: &SqlitePool, id: i64) -> AppResult<()> {
    sqlx::query("UPDATE api_tokens SET last_used_at = ? WHERE id = ?")
        .bind(Utc::now().to_rfc3339())
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

//! Bearer-token authentication middleware for `/api/v1/*` bot endpoints.
//!
//! Tokens are validated against the `api_tokens` table. Scopes (`read`,
//! `send`, `admin`) are enforced per-route; per-channel write ACLs are
//! checked inside the send handler because the channel is part of the body.
//!
//! A best-effort in-memory rate limiter caps each token's send rate to one
//! message per second — mesh airtime is precious, and unlike HTTP calls the
//! backend is the only thing protecting the RF band.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{Request, State};
use axum::http::header::AUTHORIZATION;
use axum::middleware::Next;
use axum::response::Response;

use crate::db::tokens::ApiToken;
use crate::error::{AppError, AppResult};
use crate::AppState;

/// Per-token last-send timestamps. `Mutex<HashMap>` is sufficient here — the
/// critical section is two map ops, contention is negligible for a home mesh.
static SEND_RATE: LazyLock<Mutex<HashMap<i64, Instant>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
const SEND_MIN_INTERVAL: Duration = Duration::from_millis(1000);

/// Check whether `token_id` is allowed to send now. Records the attempt on
/// success. Returns `Err(RateLimited)` otherwise.
pub fn check_send_rate(token_id: i64) -> AppResult<()> {
    let mut map = SEND_RATE.lock().expect("rate limit mutex poisoned");
    let now = Instant::now();
    if let Some(last) = map.get(&token_id) {
        if now.duration_since(*last) < SEND_MIN_INTERVAL {
            return Err(AppError::RateLimited);
        }
    }
    map.insert(token_id, now);
    Ok(())
}

/// Hand-parse `?token=…` from a URI query string. Avoids pulling in another
/// URL-parsing crate for a single knob.
fn token_from_query(query: &str) -> Option<String> {
    for pair in query.split('&') {
        let mut it = pair.splitn(2, '=');
        let k = it.next().unwrap_or("");
        let v = it.next().unwrap_or("");
        if k == "token" {
            return Some(percent_decode(v));
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(n) = u8::from_str_radix(hex, 16) {
                    out.push(n);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_default()
}

/// Extract the bearer token from `Authorization: Bearer …` or, as a fallback,
/// the `?token=` query string (needed for WebSocket upgrades where browsers
/// can't set custom headers).
fn extract_token(request: &Request) -> Option<String> {
    if let Some(val) = request.headers().get(AUTHORIZATION) {
        if let Ok(s) = val.to_str() {
            if let Some(t) = s.strip_prefix("Bearer ") {
                return Some(t.trim().to_string());
            }
        }
    }
    request.uri().query().and_then(token_from_query)
}

/// Axum middleware. Validates the bearer token, updates `last_used_at`, and
/// injects the `ApiToken` into request extensions so handlers can read it.
pub async fn auth(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let plaintext = extract_token(&request)
        .ok_or_else(|| AppError::Unauthorized("missing bearer token".into()))?;

    let token = crate::db::tokens::lookup_by_plaintext(&state.db, &plaintext)
        .await?
        .ok_or_else(|| AppError::Unauthorized("invalid or revoked token".into()))?;

    if let Err(e) = crate::db::tokens::touch_last_used(&state.db, token.id).await {
        tracing::debug!("failed to update last_used_at for token {}: {}", token.id, e);
    }

    request.extensions_mut().insert(token);
    Ok(next.run(request).await)
}

/// Extract the authenticated token from request extensions (set by `auth`).
pub fn token_from_extensions(extensions: &axum::http::Extensions) -> &ApiToken {
    extensions
        .get::<ApiToken>()
        .expect("auth middleware did not populate ApiToken")
}

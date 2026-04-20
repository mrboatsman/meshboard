//! Token management endpoints — used by the settings UI.
//!
//! These live on `/api/tokens`, alongside the other admin routes, and inherit
//! the same trust model (the dashboard itself is unauthenticated; protect the
//! port at the network layer). They return plaintext tokens **only** in the
//! response to a successful `POST`, never afterward.

use axum::extract::{Path, State};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::api::types::ApiResponse;
use crate::db::tokens::{self, ApiToken, CreateToken};
use crate::error::{AppError, AppResult};
use crate::AppState;

#[derive(Debug, Deserialize)]
pub struct CreateTokenRequest {
    pub label: String,
    /// Any of `read`, `send`, `admin`. Empty is rejected.
    pub scopes: Vec<String>,
    /// Mesh channel indices this token can write to. `None` = all.
    pub channels: Option<Vec<u32>>,
}

#[derive(Debug, Serialize)]
pub struct CreatedTokenResponse {
    #[serde(flatten)]
    pub token: ApiToken,
    /// Shown exactly once. Callers must persist it themselves.
    pub plaintext: String,
}

const VALID_SCOPES: &[&str] = &["read", "send", "admin"];

pub async fn list_tokens(
    State(state): State<AppState>,
) -> AppResult<Json<ApiResponse<Vec<ApiToken>>>> {
    let data = tokens::list(&state.db).await?;
    Ok(Json(ApiResponse { data }))
}

pub async fn create_token(
    State(state): State<AppState>,
    Json(req): Json<CreateTokenRequest>,
) -> AppResult<Json<ApiResponse<CreatedTokenResponse>>> {
    if req.label.trim().is_empty() {
        return Err(AppError::BadRequest("label is required".into()));
    }
    if req.scopes.is_empty() {
        return Err(AppError::BadRequest("at least one scope is required".into()));
    }
    for s in &req.scopes {
        if !VALID_SCOPES.contains(&s.as_str()) {
            return Err(AppError::BadRequest(format!(
                "unknown scope '{s}' (valid: read, send, admin)"
            )));
        }
    }

    let created = tokens::create(
        &state.db,
        CreateToken {
            label: req.label.trim().to_string(),
            scopes: req.scopes,
            channels: req.channels,
        },
    )
    .await?;

    Ok(Json(ApiResponse {
        data: CreatedTokenResponse {
            token: created.token,
            plaintext: created.plaintext,
        },
    }))
}

pub async fn revoke_token(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> AppResult<Json<ApiResponse<&'static str>>> {
    let revoked = tokens::revoke(&state.db, id).await?;
    if !revoked {
        return Err(AppError::BadRequest(format!("token {id} not found or already revoked")));
    }
    Ok(Json(ApiResponse { data: "revoked" }))
}

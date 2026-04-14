//! Tile serving. The PMTiles file is opened on every request so the
//! operator can swap it out (via the settings download flow) without
//! restarting the server — ServeFile handles HTTP range requests natively,
//! which is what the MapLibre pmtiles:// protocol needs.

use axum::extract::State;
use axum::http::{Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::body::Body;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use crate::AppState;

pub async fn serve_basemap(
    State(state): State<AppState>,
    req: Request<Body>,
) -> Response {
    let path = state.pmtiles_path.as_ref();
    if !path.exists() {
        return (
            StatusCode::NOT_FOUND,
            "basemap.pmtiles not configured — use Settings → Map to download",
        )
            .into_response();
    }
    match ServeFile::new(path).oneshot(req).await {
        Ok(resp) => resp.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("tile read error: {e}"))
            .into_response(),
    }
}

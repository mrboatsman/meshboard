//! Serve the SvelteKit static build embedded into the binary.
//!
//! Only compiled when the `frontend` feature is enabled. The build output
//! from `frontend/build/` (adapter-static) is baked in at compile time via
//! rust-embed, then served with an SPA fallback to `index.html` for unknown
//! routes (so client-side routes like `/chat` survive a page refresh).

use axum::body::Body;
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use rust_embed::RustEmbed;

// The bundle-arm recipe copies frontend/build into backend/frontend-build
// before invoking cargo, because `cross` only mounts the backend crate into
// its container. The directory is gitignored.
#[derive(RustEmbed)]
#[folder = "frontend-build/"]
struct Assets;

/// Handler for any GET that wasn't matched by the `/api/*` routes. Tries to
/// serve a file from the embedded bundle; falls back to index.html for SPA
/// client-side routing.
pub async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let candidate = if path.is_empty() { "index.html" } else { path };

    if let Some(file) = Assets::get(candidate) {
        let mime = mime_guess::from_path(candidate).first_or_octet_stream();
        return ([(header::CONTENT_TYPE, mime.as_ref())], file.data).into_response();
    }

    // SPA fallback: unknown path → serve index.html so SvelteKit's client
    // router can resolve it. If index.html itself is missing the build is
    // broken — surface a 404.
    match Assets::get("index.html") {
        Some(file) => (
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            file.data,
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, Body::empty()).into_response(),
    }
}

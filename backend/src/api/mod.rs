pub mod rest;
pub mod types;
pub mod ws;

use axum::http::{HeaderName, Method};
use axum::routing::{get, post};
use axum::Router;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

use crate::AppState;

pub fn router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin([
            "http://localhost:5173".parse().unwrap(),
            "http://localhost:4173".parse().unwrap(),
        ])
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([HeaderName::from_static("content-type")]);

    Router::new()
        .route("/api/status", get(rest::get_status))
        .route("/api/connect", post(rest::connect_device))
        .route("/api/disconnect", post(rest::disconnect_device))
        .route("/api/scan", get(rest::scan_devices))
        .route("/api/nodes", get(rest::get_nodes))
        .route("/api/nodes/activity", get(rest::get_node_activity))
        .route("/api/nodes/calendar", get(rest::get_node_calendar))
        .route("/api/nodes/{node_num}", get(rest::get_node))
        .route("/api/messages", get(rest::get_messages))
        .route("/api/messages/send", post(rest::send_message))
        .route("/api/channels", get(rest::get_channels))
        .route("/api/telemetry", get(rest::get_telemetry))
        .route("/api/irc/config", get(rest::get_irc_config).post(rest::set_irc_config))
        .route("/api/ws", get(ws::ws_handler))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

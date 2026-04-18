pub mod node_events;
pub mod rest;
pub mod tiles;
pub mod types;
pub mod ws;

#[cfg(feature = "frontend")]
pub mod frontend;

use axum::extract::DefaultBodyLimit;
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

    let router = Router::new()
        .route("/api/status", get(rest::get_status))
        .route("/api/my-node", get(rest::get_my_node))
        .route("/api/connect", post(rest::connect_device))
        .route("/api/disconnect", post(rest::disconnect_device))
        .route("/api/scan", get(rest::scan_devices))
        .route("/api/nodes", get(rest::get_nodes))
        .route("/api/nodes/activity", get(rest::get_node_activity))
        .route("/api/nodes/calendar", get(rest::get_node_calendar))
        .route("/api/nodes/online", get(rest::get_nodes_online))
        .route("/api/nodes/{node_num}", get(rest::get_node))
        .route("/api/nodes/{node_num}/links", get(rest::get_node_links))
        .route("/api/nodes/{node_num}/traceroutes", get(rest::get_node_traceroutes))
        .route("/api/nodes/{node_num}/events", get(node_events::get_node_events))
        .route("/api/messages", get(rest::get_messages))
        .route("/api/messages/send", post(rest::send_message))
        .route("/api/channels", get(rest::get_channels))
        .route("/api/telemetry", get(rest::get_telemetry))
        .route("/api/telemetry/distribution", get(rest::get_metric_distribution))
        .route("/api/packets/distribution", get(rest::get_packet_distribution))
        .route("/api/packets/totals", get(rest::get_packet_totals))
        .route("/api/packets/activity", get(rest::get_packet_activity))
        .route("/api/links", get(rest::get_links))
        .route("/api/signal/history", get(rest::get_signal_history))
        .route("/api/map/positions/latest", get(rest::get_latest_positions))
        .route("/api/map/positions", get(rest::get_position_history))
        .route("/api/map/positions/near", post(rest::positions_near))
        .route("/api/tiles/basemap.pmtiles", get(tiles::serve_basemap))
        .route("/api/map/tiles/status", get(rest::get_tile_status))
        .route("/api/map/tiles/download", post(rest::download_tiles))
        .route("/api/map/tiles/cancel", post(rest::cancel_tiles))
        .route(
            "/api/map/tiles/upload",
            post(rest::upload_tiles).layer(DefaultBodyLimit::disable()),
        )
        .route("/api/traceroutes", get(rest::get_traceroutes))
        .route("/api/traceroutes/config", get(rest::get_traceroute_config).post(rest::set_traceroute_config))
        .route("/api/traceroutes/trigger", post(rest::trigger_traceroute))
        .route("/api/transport/config", get(rest::get_transport_config).post(rest::set_transport_config))
        .route("/api/irc/config", get(rest::get_irc_config).post(rest::set_irc_config))
        .route("/api/tcp-proxy/config", get(rest::get_tcp_proxy_config).post(rest::set_tcp_proxy_config))
        .route("/api/nicklist/config", get(rest::get_nicklist_config).post(rest::set_nicklist_config))
        .route("/api/nicklist/cleanup", post(rest::trigger_nicklist_cleanup))
        .route("/api/ws", get(ws::ws_handler));

    // With the `frontend` feature, any non-/api GET falls through to the
    // embedded SvelteKit bundle (with SPA fallback to index.html).
    #[cfg(feature = "frontend")]
    let router = router.fallback(frontend::serve);

    router
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

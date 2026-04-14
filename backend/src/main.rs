mod api;
mod ble;
mod config;
mod db;
mod error;
mod irc;
mod models;
mod outgoing;
mod pipeline;
mod tcp;
mod tcp_proxy;
mod tiles;
mod traceroute_scheduler;

use sqlx::SqlitePool;
use tokio::sync::{broadcast, mpsc, watch};

use api::types::WsEvent;
use ble::BleCommand;
use config::Config;
use models::DeviceStatus;

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub broadcast_tx: broadcast::Sender<WsEvent>,
    pub ble_command_tx: mpsc::Sender<BleCommand>,
    pub ble_status_rx: watch::Receiver<DeviceStatus>,
    pub pmtiles_path: std::sync::Arc<std::path::PathBuf>,
    pub tile_jobs: std::sync::Arc<tiles::TileJobs>,
}

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "meshboard=debug,tower_http=debug".into()),
        )
        .init();

    let config = Config::default();

    // Initialize database
    let db = db::init_db(&config.db_path)
        .await
        .expect("Failed to initialize database");

    // Create broadcast channel for real-time events
    let (broadcast_tx, _) = broadcast::channel::<WsEvent>(256);

    // Transport selection: `transport_mode` = "ble" (default) or "tcp". Only one
    // manager runs at a time — matches the "one device" rule.
    let transport_mode = db::settings::get_setting(&db, "transport_mode")
        .await
        .ok()
        .flatten()
        .unwrap_or_else(|| "ble".into());
    tracing::info!("Transport mode: {transport_mode}");

    let (ble_command_tx, ble_packet_rx, ble_raw_from_radio_tx, ble_status_rx) =
        match transport_mode.as_str() {
            "tcp" => {
                let persisted_target = db::settings::get_setting(&db, "tcp_target")
                    .await
                    .ok()
                    .flatten();
                if let Some(t) = &persisted_target {
                    tracing::info!("Persisted TCP target: {t}");
                }
                match tcp::TcpManager::create().await {
                    Ok((manager, cmd_tx, pkt_rx, raw_tx, status_rx)) => {
                        tokio::spawn(manager.run(persisted_target));
                        (cmd_tx, pkt_rx, raw_tx, status_rx)
                    }
                    Err(e) => {
                        tracing::error!("Failed to initialize TCP manager: {e}");
                        dummy_transport_channels()
                    }
                }
            }
            _ => {
                let persisted_device = db::settings::get_setting(&db, "ble_device_address")
                    .await
                    .ok()
                    .flatten();
                if let Some(addr) = &persisted_device {
                    tracing::info!("Persisted BLE device: {addr}");
                }
                match ble::BleManager::create().await {
                    Ok((manager, cmd_tx, pkt_rx, raw_tx, status_rx)) => {
                        tokio::spawn(manager.run(persisted_device));
                        (cmd_tx, pkt_rx, raw_tx, status_rx)
                    }
                    Err(e) => {
                        tracing::error!("Failed to initialize BLE manager: {e}");
                        tracing::warn!(
                            "Starting without transport — connect commands will fail"
                        );
                        dummy_transport_channels()
                    }
                }
            }
        };

    let state = AppState {
        db,
        broadcast_tx,
        ble_command_tx,
        ble_status_rx,
        pmtiles_path: std::sync::Arc::new(std::path::PathBuf::from(&config.pmtiles_path)),
        tile_jobs: std::sync::Arc::new(tiles::TileJobs::default()),
    };

    // Spawn the IRC server gateway (if enabled in settings)
    let irc_enabled = db::settings::get_setting(&state.db, "irc_enabled")
        .await
        .ok()
        .flatten()
        .map(|v| v == "true")
        .unwrap_or(true); // enabled by default

    let irc_port = db::settings::get_setting(&state.db, "irc_port")
        .await
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(config.irc_port);

    // Spawn the TCP proxy (Meshtastic stream protocol) if enabled in settings.
    // Lets the official Meshtastic app connect over TCP while the backend
    // continues ingesting data — ToRadio/FromRadio bytes are forwarded verbatim.
    let tcp_proxy_enabled = db::settings::get_setting(&state.db, "tcp_proxy_enabled")
        .await
        .ok()
        .flatten()
        .map(|v| v == "true")
        .unwrap_or(false); // disabled by default — grants full device control

    let tcp_proxy_port = db::settings::get_setting(&state.db, "tcp_proxy_port")
        .await
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(config.tcp_proxy_port);

    if tcp_proxy_enabled {
        let proxy = tcp_proxy::TcpProxyServer::new(
            tcp_proxy_port,
            ble_raw_from_radio_tx,
            state.ble_command_tx.clone(),
        );
        tokio::spawn(proxy.run());
    } else {
        tracing::info!("TCP proxy disabled in settings");
        drop(ble_raw_from_radio_tx);
    }

    if irc_enabled {
        let irc_server = irc::IrcServer::new(
            irc_port,
            state.db.clone(),
            state.broadcast_tx.clone(),
            state.ble_command_tx.clone(),
        );
        tokio::spawn(irc_server.run());
    } else {
        tracing::info!("IRC server disabled in settings");
    }

    // Spawn the periodic IRC nicklist cleanup task. It just emits a
    // WsEvent::NicklistCleanup every 30 minutes when enabled — each IRC
    // session applies the prune itself.
    let cleanup_db = state.db.clone();
    let cleanup_tx = state.broadcast_tx.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(30 * 60));
        interval.tick().await; // consume immediate tick
        loop {
            interval.tick().await;
            let enabled = db::settings::get_setting(&cleanup_db, "nicklist_cleanup_enabled")
                .await
                .ok()
                .flatten()
                .map(|v| v == "true")
                .unwrap_or(true);
            if enabled {
                let _ = cleanup_tx.send(api::types::WsEvent::NicklistCleanup);
            }
        }
    });

    // Spawn auto-traceroute scheduler
    let traceroute_scheduler = traceroute_scheduler::TracerouteScheduler::new(
        state.db.clone(),
        state.ble_command_tx.clone(),
        state.ble_status_rx.clone(),
    );
    tokio::spawn(traceroute_scheduler.run());

    // Spawn the data pipeline — processes BLE packets, stores in DB, broadcasts to WS.
    tokio::spawn(pipeline::run_pipeline(
        ble_packet_rx,
        state.db.clone(),
        state.broadcast_tx.clone(),
        state.ble_status_rx.clone(),
    ));

    // Build router
    let app = api::router(state);

    // Start server
    let addr = format!("0.0.0.0:{}", config.api_port);
    tracing::info!("Starting Meshboard server on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind address");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("Server error");
}


fn dummy_transport_channels() -> (
    mpsc::Sender<BleCommand>,
    mpsc::Receiver<meshtastic::protobufs::FromRadio>,
    broadcast::Sender<Vec<u8>>,
    watch::Receiver<DeviceStatus>,
) {
    let (cmd_tx, _cmd_rx) = mpsc::channel(1);
    let (_pkt_tx, pkt_rx) = mpsc::channel(1);
    let (raw_tx, _) = broadcast::channel::<Vec<u8>>(1);
    let (_status_tx, status_rx) = watch::channel(DeviceStatus {
        state: models::ConnectionState::Disconnected,
        device_id: None,
        device_name: None,
        connected_since: None,
        reconnect_attempts: 0,
    });
    (cmd_tx, pkt_rx, raw_tx, status_rx)
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("Failed to install CTRL+C handler");
    tracing::info!("Shutdown signal received");
}

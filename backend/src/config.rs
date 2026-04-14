use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub db_path: String,
    pub api_port: u16,
    pub irc_port: u16,
    pub tcp_proxy_port: u16,
    /// Path to the PMTiles basemap file served at /api/tiles/basemap.pmtiles.
    pub pmtiles_path: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            db_path: std::env::var("MESHBOARD_DB_PATH")
                .unwrap_or_else(|_| "meshboard.db".to_string()),
            api_port: std::env::var("MESHBOARD_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(3000),
            irc_port: std::env::var("MESHBOARD_IRC_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(6667),
            tcp_proxy_port: std::env::var("MESHBOARD_TCP_PROXY_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(4403),
            pmtiles_path: std::env::var("MESHBOARD_PMTILES_PATH")
                .unwrap_or_else(|_| "tiles/basemap.pmtiles".to_string()),
        }
    }
}

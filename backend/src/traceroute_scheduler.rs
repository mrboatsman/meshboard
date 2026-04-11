//! Auto-traceroute scheduler — periodically sends traceroute requests to known
//! nodes to build a picture of the mesh topology and link quality.
//!
//! LongFast LoRa is ~1 kbps and each traceroute is a multi-hop round-trip, so
//! the scheduler is conservative: it only runs when BLE is connected, backs
//! off when our own channel utilization is high, caps the number of nodes per
//! cycle, and spaces individual requests out over a minute-plus.

use std::time::Duration;

use meshtastic::protobufs::{mesh_packet, to_radio, Data, MeshPacket, PortNum, RouteDiscovery, ToRadio};
use prost::Message as ProstMessage;
use sqlx::SqlitePool;
use tokio::sync::{mpsc, watch};

use crate::ble::BleCommand;
use crate::db;
use crate::models::{ConnectionState, DeviceStatus};

/// Default interval between full traceroute cycles (30 minutes).
const DEFAULT_CYCLE_INTERVAL_SECS: u64 = 30 * 60;

/// Delay between individual traceroute requests. LongFast needs real airtime
/// between multi-hop round-trips — 10s was enough to flood the radio and
/// knock the BLE connection over.
const INTER_NODE_DELAY_SECS: u64 = 90;

/// Only traceroute nodes seen within this window (hours).
const ACTIVE_NODE_WINDOW_HOURS: i64 = 4;

/// Cap how many nodes we traceroute in a single cycle. Remaining nodes are
/// picked up on subsequent cycles via a rotating offset, so the full table
/// still gets covered — just spread across cycles instead of one long blast.
const MAX_NODES_PER_CYCLE: usize = 15;

/// Skip a cycle entirely if our own device reports channel utilization above
/// this percentage — the mesh is already busy and piling on won't help.
const CHANNEL_UTIL_BACKOFF_PCT: f64 = 25.0;

pub struct TracerouteScheduler {
    db: SqlitePool,
    ble_command_tx: mpsc::Sender<BleCommand>,
    status_rx: watch::Receiver<DeviceStatus>,
    cycle_interval: Duration,
}

impl TracerouteScheduler {
    pub fn new(
        db: SqlitePool,
        ble_command_tx: mpsc::Sender<BleCommand>,
        status_rx: watch::Receiver<DeviceStatus>,
    ) -> Self {
        let cycle_interval_secs = std::env::var("MESHBOARD_TRACEROUTE_INTERVAL")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_CYCLE_INTERVAL_SECS);

        Self {
            db,
            ble_command_tx,
            status_rx,
            cycle_interval: Duration::from_secs(cycle_interval_secs),
        }
    }

    /// Run the auto-traceroute loop. Spawned as a tokio task.
    pub async fn run(mut self) {
        tracing::info!(
            "Auto-traceroute scheduler started (cycle every {}s, {}s between nodes, up to {} nodes/cycle)",
            self.cycle_interval.as_secs(),
            INTER_NODE_DELAY_SECS,
            MAX_NODES_PER_CYCLE,
        );

        // Wait on startup for initial node sync to complete.
        tokio::time::sleep(Duration::from_secs(60)).await;

        let mut offset: usize = 0;
        loop {
            match self.run_cycle(offset).await {
                Ok(processed) => offset = offset.wrapping_add(processed),
                Err(e) => tracing::error!("Traceroute cycle failed: {e}"),
            }

            tracing::debug!(
                "Next traceroute cycle in {}s",
                self.cycle_interval.as_secs()
            );
            tokio::time::sleep(self.cycle_interval).await;
        }
    }

    /// Run one cycle; return how many nodes were traced so the caller can
    /// advance the rotation offset.
    async fn run_cycle(
        &self,
        offset: usize,
    ) -> Result<usize, Box<dyn std::error::Error + Send + Sync>> {
        let enabled = db::settings::get_setting(&self.db, "auto_traceroute_enabled")
            .await?
            .map(|v| v == "true")
            .unwrap_or(true);
        if !enabled {
            tracing::debug!("Auto-traceroute disabled in settings, skipping cycle");
            return Ok(0);
        }

        // Gate on BLE state — pointless (and harmful) to queue writes while
        // disconnected or mid-handshake.
        let status = self.status_rx.borrow().clone();
        if !matches!(status.state, ConnectionState::Connected) {
            tracing::debug!(
                "Skipping traceroute cycle: BLE state is {:?}",
                status.state
            );
            return Ok(0);
        }

        // Back off if our own node reports high channel utilization.
        if let Some(util) = latest_channel_util(&self.db).await? {
            if util > CHANNEL_UTIL_BACKOFF_PCT {
                tracing::info!(
                    "Skipping traceroute cycle: channel_utilization={:.1}% > {:.0}%",
                    util,
                    CHANNEL_UTIL_BACKOFF_PCT
                );
                return Ok(0);
            }
        }

        let nodes = db::nodes::get_nodes(&self.db).await?;
        let cutoff = chrono::Utc::now() - chrono::Duration::hours(ACTIVE_NODE_WINDOW_HOURS);

        let active_nodes: Vec<_> = nodes
            .iter()
            .filter(|n| n.last_heard.map(|lh| lh > cutoff).unwrap_or(false))
            .collect();

        if active_nodes.is_empty() {
            tracing::debug!("No active nodes to traceroute");
            return Ok(0);
        }

        // Rotate through the list across cycles so every node gets covered
        // without ever blasting the channel with 37+ traceroutes in one pass.
        let total = active_nodes.len();
        let take = total.min(MAX_NODES_PER_CYCLE);
        let start = if total == 0 { 0 } else { offset % total };
        let selected: Vec<_> = active_nodes
            .iter()
            .cycle()
            .skip(start)
            .take(take)
            .copied()
            .collect();

        tracing::info!(
            "Traceroute cycle: {}/{} active nodes (offset {}, {}s between)",
            selected.len(),
            total,
            start,
            INTER_NODE_DELAY_SECS
        );

        for (i, node) in selected.iter().enumerate() {
            // Re-check BLE state each iteration so a mid-cycle disconnect
            // aborts immediately rather than flooding failed writes.
            if !matches!(
                self.status_rx.borrow().state,
                ConnectionState::Connected
            ) {
                tracing::warn!("BLE disconnected mid-cycle, aborting traceroute run");
                return Ok(i);
            }

            let name = node.long_name.as_deref().unwrap_or("unknown");
            tracing::debug!(
                "Traceroute [{}/{}] to !{:08x} ({})",
                i + 1,
                selected.len(),
                node.node_num,
                name,
            );

            if let Err(e) = self.send_traceroute(node.node_num).await {
                tracing::warn!(
                    "Failed to send traceroute to !{:08x}: {e}",
                    node.node_num
                );
            }

            if i < selected.len() - 1 {
                tokio::time::sleep(Duration::from_secs(INTER_NODE_DELAY_SECS)).await;
            }
        }

        tracing::info!("Traceroute cycle complete ({} nodes)", selected.len());
        Ok(selected.len())
    }

    async fn send_traceroute(
        &self,
        target_node: u32,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let route_discovery = RouteDiscovery {
            route: vec![],
            snr_towards: vec![],
            route_back: vec![],
            snr_back: vec![],
        };

        let data = Data {
            portnum: PortNum::TracerouteApp.into(),
            payload: route_discovery.encode_to_vec(),
            want_response: true,
            dest: target_node,
            ..Default::default()
        };

        let mesh_packet = MeshPacket {
            to: target_node,
            id: rand::random(),
            want_ack: true,
            payload_variant: Some(mesh_packet::PayloadVariant::Decoded(data)),
            ..Default::default()
        };

        let to_radio = ToRadio {
            payload_variant: Some(to_radio::PayloadVariant::Packet(mesh_packet)),
        };

        self.ble_command_tx
            .send(BleCommand::SendPacket(to_radio.encode_to_vec()))
            .await
            .map_err(|_| "BLE manager not running")?;

        Ok(())
    }
}

/// Latest channel_utilization reading for our own node (the one connected to
/// BLE). Returns None if we don't know my_node_num yet or have no telemetry.
async fn latest_channel_util(
    db: &SqlitePool,
) -> Result<Option<f64>, Box<dyn std::error::Error + Send + Sync>> {
    let Some(my_num_str) = db::settings::get_setting(db, "my_node_num").await? else {
        return Ok(None);
    };
    let Ok(my_num) = my_num_str.parse::<u32>() else {
        return Ok(None);
    };

    let row: Option<(f64,)> = sqlx::query_as(
        "SELECT value FROM telemetry
         WHERE node_num = ? AND kind = 'channel_utilization'
         ORDER BY server_time DESC LIMIT 1",
    )
    .bind(my_num as i64)
    .fetch_optional(db)
    .await?;

    Ok(row.map(|(v,)| v))
}

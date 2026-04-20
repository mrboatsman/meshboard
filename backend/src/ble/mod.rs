//! BLE connection manager — runs as a long-lived tokio actor task.
//!
//! State machine:
//!   Disconnected -> Scanning -> Connecting -> ConfigSync -> Connected
//!        ^                                                      |
//!        └──────────── Reconnecting <───────────────────────────┘

pub mod codec;
pub mod pairing;
pub mod scanner;

use std::time::Duration;

use btleplug::api::{Characteristic, Peripheral as _, WriteType};
use btleplug::platform::{Adapter, Peripheral};
use chrono::Utc;
use meshtastic::protobufs::{from_radio, to_radio, FromRadio, ToRadio};
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{ConnectionState, DeviceStatus};

use scanner::scan_for_devices;

// Meshtastic BLE characteristic UUIDs
const FROMRADIO_UUID: Uuid = Uuid::from_u128(0x2c55e69e_4993_11ed_b878_0242ac120002);
const TORADIO_UUID: Uuid = Uuid::from_u128(0xf75c76d2_129e_4dad_a1dd_7866124401e7);
const FROMNUM_UUID: Uuid = Uuid::from_u128(0xed9da18c_a800_4f66_a670_aa7547e34453);

/// Default scan duration when looking for devices.
const DEFAULT_SCAN_DURATION: Duration = Duration::from_secs(10);

/// Commands sent from API handlers to the BLE manager.
#[derive(Debug)]
pub enum BleCommand {
    /// Scan for available Meshtastic devices.
    Scan {
        reply: oneshot::Sender<Result<Vec<scanner::DiscoveredDevice>, AppError>>,
    },
    /// Connect to a device by its BLE peripheral ID.
    Connect {
        device_id: String,
        /// Optional pairing PIN. Used on Linux if the device isn't already
        /// paired; ignored once a bond exists.
        pin: Option<String>,
    },
    /// Disconnect from the currently connected device.
    Disconnect,
    /// Send a raw protobuf packet to the device.
    SendPacket(Vec<u8>),
    /// Disconnect (if connected) and remove the BlueZ bond for the given
    /// device. Use this after a Meshtastic factory reset — the node wipes its
    /// bond but BlueZ keeps stale keys, causing service discovery to hang.
    /// No-op with an error on non-Linux.
    ForgetBond {
        device_id: String,
        reply: oneshot::Sender<Result<(), AppError>>,
    },
}

/// Internal state tracking for the BLE connection.
struct ConnectionContext {
    peripheral: Peripheral,
    device_id: String,
    toradio_char: Characteristic,
    fromradio_char: Characteristic,
    _fromnum_char: Characteristic,
}

/// The BLE connection manager actor.
pub struct BleManager {
    adapter: Adapter,
    command_rx: mpsc::Receiver<BleCommand>,
    packet_tx: mpsc::Sender<FromRadio>,
    raw_from_radio_tx: broadcast::Sender<Vec<u8>>,
    status_tx: watch::Sender<DeviceStatus>,
    connection: Option<ConnectionContext>,
    /// Whether auto-reconnect is suppressed (user explicitly disconnected).
    suppress_reconnect: bool,
    reconnect_attempts: u32,
}

impl BleManager {
    /// Create a new BLE manager.
    ///
    /// Returns the manager (to be spawned) plus the command sender, packet receiver, and
    /// status watch receiver for use by API handlers and the pipeline.
    pub async fn create() -> Result<
        (
            Self,
            mpsc::Sender<BleCommand>,
            mpsc::Receiver<FromRadio>,
            broadcast::Sender<Vec<u8>>,
            watch::Receiver<DeviceStatus>,
        ),
        AppError,
    > {
        let adapter = scanner::get_adapter().await?;

        let (command_tx, command_rx) = mpsc::channel(32);
        let (packet_tx, packet_rx) = mpsc::channel(256);
        let (raw_from_radio_tx, _) = broadcast::channel::<Vec<u8>>(256);
        let (status_tx, status_rx) = watch::channel(DeviceStatus {
            state: ConnectionState::Disconnected,
            device_id: None,
            device_name: None,
            connected_since: None,
            reconnect_attempts: 0,
        });

        let manager = Self {
            adapter,
            command_rx,
            packet_tx,
            raw_from_radio_tx: raw_from_radio_tx.clone(),
            status_tx,
            connection: None,
            suppress_reconnect: false,
            reconnect_attempts: 0,
        };

        Ok((manager, command_tx, packet_rx, raw_from_radio_tx, status_rx))
    }

    /// Run the BLE manager event loop. This should be spawned as a tokio task.
    ///
    /// If `auto_connect_target` is Some, reconnect to that persisted device on startup.
    /// If None, stay disconnected and wait for a Connect command from the frontend.
    pub async fn run(mut self, auto_connect_target: Option<String>) {
        tracing::info!("BLE manager started");

        // If we have a persisted device, auto-connect to it
        if let Some(ref device_id) = auto_connect_target {
            tracing::info!("Reconnecting to persisted device: {device_id}");
            self.suppress_reconnect = false;
            if let Err(e) = self.do_connect(device_id.clone(), None).await {
                tracing::warn!("Failed to reconnect to persisted device: {e}");
                // Will enter reconnect loop below
            }
        } else {
            tracing::info!("No device configured — waiting for connection from frontend");
        }

        // Track connection state for reconnection
        let mut last_device_id: Option<String> = self
            .connection
            .as_ref()
            .map(|c| c.device_id.clone())
            .or(auto_connect_target);
        let mut reconnect_backoff = Duration::from_secs(1);

        loop {
            // If connected, also listen for BLE disconnect events via polling.
            // If disconnected and we should reconnect, attempt reconnection.
            if self.connection.is_some() {
                // Connected: select over commands and BLE notifications.
                tokio::select! {
                    cmd = self.command_rx.recv() => {
                        match cmd {
                            Some(cmd) => self.handle_command(cmd).await,
                            None => {
                                tracing::info!("Command channel closed, shutting down BLE manager");
                                break;
                            }
                        }
                    }
                    // Poll for BLE disconnect / FromNum notifications every 500ms.
                    _ = tokio::time::sleep(Duration::from_millis(500)) => {
                        if let Some(ctx) = &self.connection {
                            // Check if still connected.
                            let connected = ctx.peripheral.is_connected().await.unwrap_or(false);
                            if !connected {
                                tracing::warn!("BLE device disconnected unexpectedly");
                                last_device_id = Some(ctx.device_id.clone());
                                self.connection = None;
                                if !self.suppress_reconnect {
                                    self.set_state(ConnectionState::Reconnecting);
                                    reconnect_backoff = Duration::from_secs(1);
                                } else {
                                    self.set_state(ConnectionState::Disconnected);
                                }
                            } else {
                                // Device is connected — try to drain any pending FromRadio packets.
                                self.drain_from_radio().await;
                            }
                        }
                    }
                }
            } else if !self.suppress_reconnect && last_device_id.is_some() {
                // Reconnecting state — wait backoff then try.
                tokio::select! {
                    cmd = self.command_rx.recv() => {
                        match cmd {
                            Some(cmd) => self.handle_command(cmd).await,
                            None => break,
                        }
                    }
                    _ = tokio::time::sleep(reconnect_backoff) => {
                        if let Some(ref device_id) = last_device_id {
                            self.reconnect_attempts += 1;
                            tracing::info!(
                                "Reconnection attempt {} for device {}",
                                self.reconnect_attempts,
                                device_id
                            );
                            self.update_status(|s| s.reconnect_attempts = self.reconnect_attempts);

                            match self.do_connect(device_id.clone(), None).await {
                                Ok(()) => {
                                    tracing::info!("Reconnected to {}", device_id);
                                    reconnect_backoff = Duration::from_secs(1);
                                    self.reconnect_attempts = 0;
                                }
                                Err(e) => {
                                    tracing::warn!("Reconnection failed: {e}");
                                    // Exponential backoff, cap at 60s.
                                    reconnect_backoff = (reconnect_backoff * 2).min(Duration::from_secs(60));
                                }
                            }
                        }
                    }
                }
            } else {
                // Fully disconnected, just wait for commands.
                match self.command_rx.recv().await {
                    Some(cmd) => self.handle_command(cmd).await,
                    None => {
                        tracing::info!("Command channel closed, shutting down BLE manager");
                        break;
                    }
                }
            }
        }

        // Clean up: disconnect if still connected.
        if let Some(ctx) = self.connection.take() {
            let _ = ctx.peripheral.disconnect().await;
        }
        tracing::info!("BLE manager shut down");
    }

    async fn handle_command(&mut self, cmd: BleCommand) {
        match cmd {
            BleCommand::Scan { reply } => {
                self.set_state(ConnectionState::Scanning);
                let result = scan_for_devices(&self.adapter, DEFAULT_SCAN_DURATION).await;
                // Restore previous state after scan.
                if self.connection.is_some() {
                    self.set_state(ConnectionState::Connected);
                } else {
                    self.set_state(ConnectionState::Disconnected);
                }
                let _ = reply.send(result);
            }
            BleCommand::Connect { device_id, pin } => {
                if self.connection.is_some() {
                    tracing::warn!("Already connected — disconnect first");
                    return;
                }
                self.suppress_reconnect = false;
                self.reconnect_attempts = 0;
                if let Err(e) = self.do_connect(device_id, pin).await {
                    tracing::error!("Connect failed: {e}");
                    self.set_state(ConnectionState::Disconnected);
                }
            }
            BleCommand::Disconnect => {
                self.suppress_reconnect = true;
                if let Some(ctx) = self.connection.take() {
                    tracing::info!("Disconnecting from {}", ctx.device_id);
                    // Send disconnect message to device.
                    let disconnect_msg = ToRadio {
                        payload_variant: Some(to_radio::PayloadVariant::Disconnect(true)),
                    };
                    let encoded = codec::encode_to_radio(&disconnect_msg);
                    let _ = ctx
                        .peripheral
                        .write(&ctx.toradio_char, &encoded, WriteType::WithResponse)
                        .await;
                    let _ = ctx.peripheral.disconnect().await;
                }
                self.set_state(ConnectionState::Disconnected);
                self.update_status(|s| {
                    s.device_id = None;
                    s.device_name = None;
                    s.connected_since = None;
                    s.reconnect_attempts = 0;
                });
            }
            BleCommand::SendPacket(data) => {
                if let Some(ctx) = &self.connection {
                    if let Err(e) = ctx
                        .peripheral
                        .write(&ctx.toradio_char, &data, WriteType::WithResponse)
                        .await
                    {
                        tracing::error!("Failed to write to ToRadio: {e}");
                    }
                } else {
                    tracing::warn!("Cannot send packet: not connected");
                }
            }
            BleCommand::ForgetBond { device_id, reply } => {
                // Pause the reconnect loop so it doesn't race our teardown.
                self.suppress_reconnect = true;

                // Drop any live connection first — remove_device kicks the
                // device but leaves our peripheral handle in a zombie state
                // that breaks the next connect attempt.
                if let Some(ctx) = self.connection.take() {
                    if ctx.device_id == device_id {
                        tracing::info!("Disconnecting {} before bond removal", ctx.device_id);
                        let _ = ctx.peripheral.disconnect().await;
                    } else {
                        // Different device — put it back untouched.
                        self.connection = Some(ctx);
                    }
                }

                let result = pairing::forget_bond(&device_id).await;

                // Clear visible connection state regardless of outcome: even
                // if the bluer call failed, we've already disconnected.
                self.set_state(ConnectionState::Disconnected);
                self.update_status(|s| {
                    s.device_id = None;
                    s.device_name = None;
                    s.connected_since = None;
                    s.reconnect_attempts = 0;
                });
                self.reconnect_attempts = 0;

                let _ = reply.send(result);
            }
        }
    }

    /// Perform the full connect + config handshake flow.
    async fn do_connect(
        &mut self,
        device_id: String,
        pin: Option<String>,
    ) -> Result<(), AppError> {
        self.set_state(ConnectionState::Connecting);
        self.update_status(|s| {
            s.device_id = Some(device_id.clone());
        });

        // First, try a quick scan to find the device if not already known.
        let peripheral = match scanner::find_peripheral_by_id(&self.adapter, &device_id).await? {
            Some(p) => p,
            None => {
                // Scan briefly to discover it.
                tracing::info!("Device not cached, scanning for {device_id}...");
                let _ = scan_for_devices(&self.adapter, Duration::from_secs(5)).await?;
                scanner::find_peripheral_by_id(&self.adapter, &device_id)
                    .await?
                    .ok_or_else(|| AppError::DeviceNotFound(device_id.clone()))?
            }
        };

        // Ensure the device is paired/trusted in BlueZ before btleplug opens
        // GATT. Without a bond, Meshtastic firmware rejects the CCCD write on
        // FromNum and our subscribe call hangs until timeout. No-op on macOS.
        pairing::ensure_paired(&device_id, pin).await?;

        // Connect to the peripheral.
        peripheral
            .connect()
            .await
            .map_err(|e| AppError::Ble(format!("connect: {e}")))?;

        // Discover services and characteristics.
        peripheral
            .discover_services()
            .await
            .map_err(|e| AppError::Ble(format!("discover services: {e}")))?;

        let characteristics = peripheral.characteristics();

        let toradio_char = characteristics
            .iter()
            .find(|c| c.uuid == TORADIO_UUID)
            .cloned()
            .ok_or_else(|| AppError::Ble("ToRadio characteristic not found".into()))?;

        let fromradio_char = characteristics
            .iter()
            .find(|c| c.uuid == FROMRADIO_UUID)
            .cloned()
            .ok_or_else(|| AppError::Ble("FromRadio characteristic not found".into()))?;

        let fromnum_char = characteristics
            .iter()
            .find(|c| c.uuid == FROMNUM_UUID)
            .cloned()
            .ok_or_else(|| AppError::Ble("FromNum characteristic not found".into()))?;

        // Get the device name from properties.
        let device_name = peripheral
            .properties()
            .await
            .ok()
            .flatten()
            .and_then(|p| p.local_name);

        self.update_status(|s| {
            s.device_name = device_name.clone();
        });

        // Subscribe to FromNum notifications BEFORE the handshake. Meshtastic
        // firmware only starts servicing GATT ops after a client has enabled
        // notifications on FromNum — writes to ToRadio are silently dropped
        // until then, which causes the want_config write to time out.
        self.set_state(ConnectionState::Connecting);
        if let Err(e) = peripheral.subscribe(&fromnum_char).await {
            let _ = peripheral.disconnect().await;
            return Err(AppError::Ble(format!("subscribe FromNum: {e}")));
        }

        if let Err(e) = self
            .run_config_handshake(&peripheral, &toradio_char, &fromradio_char)
            .await
        {
            let _ = peripheral.disconnect().await;
            return Err(e);
        }

        // Record the connection only after a successful handshake so a mid-flow
        // failure doesn't leave `self.connection` populated and block retries.
        self.connection = Some(ConnectionContext {
            peripheral: peripheral.clone(),
            device_id: device_id.clone(),
            toradio_char,
            fromradio_char,
            _fromnum_char: fromnum_char,
        });

        self.set_state(ConnectionState::Connected);
        self.update_status(|s| {
            s.connected_since = Some(Utc::now());
            s.reconnect_attempts = 0;
        });

        tracing::info!("Connected and configured device {device_id}");
        Ok(())
    }

    /// Run the Meshtastic config handshake:
    /// 1. Write `want_config_id` to ToRadio
    /// 2. Read FromRadio repeatedly until ConfigCompleteId matches
    /// 3. Forward all received packets to the packet channel
    async fn run_config_handshake(
        &self,
        peripheral: &Peripheral,
        toradio_char: &Characteristic,
        fromradio_char: &Characteristic,
    ) -> Result<(), AppError> {
        let config_id: u32 = rand::random();
        tracing::debug!("Starting config handshake with config_id={config_id}");

        // Write want_config_id.
        let want_config = ToRadio {
            payload_variant: Some(to_radio::PayloadVariant::WantConfigId(config_id)),
        };
        let encoded = codec::encode_to_radio(&want_config);
        peripheral
            .write(toradio_char, &encoded, WriteType::WithResponse)
            .await
            .map_err(|e| AppError::Ble(format!("write want_config: {e}")))?;

        // Read FromRadio packets until we get ConfigCompleteId matching our config_id.
        let mut attempts = 0;
        let max_attempts = 500; // Safety limit.
        loop {
            attempts += 1;
            if attempts > max_attempts {
                return Err(AppError::Ble(
                    "config handshake timed out: too many reads without ConfigCompleteId".into(),
                ));
            }

            let data = peripheral
                .read(fromradio_char)
                .await
                .map_err(|e| AppError::Ble(format!("read FromRadio: {e}")))?;

            if data.is_empty() {
                // No more data available, wait briefly and try again.
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }

            let _ = self.raw_from_radio_tx.send(data.clone());
            let from_radio = codec::decode_from_radio(&data)?;
            tracing::debug!("Config handshake received: id={}", from_radio.id);

            // Check for ConfigCompleteId.
            if let Some(from_radio::PayloadVariant::ConfigCompleteId(id)) =
                &from_radio.payload_variant
            {
                if *id == config_id {
                    tracing::info!("Config handshake complete");
                    // Forward this last packet too.
                    let _ = self.packet_tx.send(from_radio).await;
                    return Ok(());
                } else {
                    tracing::warn!(
                        "Got ConfigCompleteId with wrong id: expected {config_id}, got {id}"
                    );
                }
            }

            // Forward config packets to the pipeline.
            let _ = self.packet_tx.send(from_radio).await;
        }
    }

    /// Drain any available FromRadio packets from the device.
    async fn drain_from_radio(&self) {
        let Some(ctx) = &self.connection else {
            return;
        };

        // Read up to a reasonable number of packets per poll cycle.
        for _ in 0..50 {
            let data = match ctx.peripheral.read(&ctx.fromradio_char).await {
                Ok(d) => d,
                Err(e) => {
                    tracing::trace!("FromRadio read error (may be expected): {e}");
                    break;
                }
            };

            if data.is_empty() {
                break;
            }

            let _ = self.raw_from_radio_tx.send(data.clone());
            match codec::decode_from_radio(&data) {
                Ok(from_radio) => {
                    if self.packet_tx.send(from_radio).await.is_err() {
                        tracing::error!("Packet channel closed");
                        break;
                    }
                }
                Err(e) => {
                    tracing::warn!("Failed to decode FromRadio: {e}");
                }
            }
        }
    }

    /// Update the connection state in the watch channel.
    fn set_state(&self, state: ConnectionState) {
        self.status_tx.send_modify(|s| s.state = state);
    }

    /// Update the device status via a closure.
    fn update_status(&self, f: impl FnOnce(&mut DeviceStatus)) {
        self.status_tx.send_modify(f);
    }
}

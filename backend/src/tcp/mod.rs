//! TCP-based Meshtastic transport. Mirrors the BLE manager's interface so the
//! rest of the app doesn't care which one is active. Wire format is the
//! standard Meshtastic stream protocol: `0x94 0xc3 <len u16 BE> <FromRadio|ToRadio>`.

use std::time::Duration;

use chrono::Utc;
use meshtastic::protobufs::{from_radio, to_radio, FromRadio, ToRadio};
use prost::Message;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{broadcast, mpsc, oneshot, watch};

use crate::ble::codec;
use crate::ble::scanner::DiscoveredDevice;
use crate::ble::BleCommand;
use crate::error::AppError;
use crate::models::{ConnectionState, DeviceStatus};
use crate::tcp_proxy::framing;

const MAX_RECONNECT_DELAY: Duration = Duration::from_secs(60);

pub struct TcpManager {
    command_rx: mpsc::Receiver<BleCommand>,
    packet_tx: mpsc::Sender<FromRadio>,
    raw_from_radio_tx: broadcast::Sender<Vec<u8>>,
    status_tx: watch::Sender<DeviceStatus>,
    target: Option<(String, u16)>,
    suppress_reconnect: bool,
    reconnect_attempts: u32,
}

impl TcpManager {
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
            command_rx,
            packet_tx,
            raw_from_radio_tx: raw_from_radio_tx.clone(),
            status_tx,
            target: None,
            suppress_reconnect: false,
            reconnect_attempts: 0,
        };

        Ok((manager, command_tx, packet_rx, raw_from_radio_tx, status_rx))
    }

    /// Run the manager. `auto_connect` is the persisted "host:port" string.
    pub async fn run(mut self, auto_connect: Option<String>) {
        tracing::info!("TCP manager started");

        if let Some(s) = auto_connect {
            if let Some(target) = parse_host_port(&s) {
                self.target = Some(target);
                self.suppress_reconnect = false;
                self.set_state(ConnectionState::Connecting);
            }
        }

        loop {
            if self.target.is_some() && !self.suppress_reconnect {
                let (host, port) = self.target.clone().unwrap();
                self.update_status(|s| {
                    s.device_id = Some(format!("{host}:{port}"));
                    s.device_name = Some(format!("tcp://{host}:{port}"));
                });
                match self.connect_and_serve(&host, port).await {
                    Ok(()) => {
                        tracing::info!("TCP session ended cleanly");
                    }
                    Err(e) => {
                        tracing::warn!("TCP session error: {e}");
                    }
                }
                if self.suppress_reconnect {
                    self.set_state(ConnectionState::Disconnected);
                    self.update_status(|s| {
                        s.device_id = None;
                        s.device_name = None;
                        s.connected_since = None;
                        s.reconnect_attempts = 0;
                    });
                } else if self.target.is_some() {
                    self.reconnect_attempts += 1;
                    self.update_status(|s| s.reconnect_attempts = self.reconnect_attempts);
                    let delay = backoff(self.reconnect_attempts);
                    self.set_state(ConnectionState::Reconnecting);
                    tracing::info!(
                        "Reconnecting to TCP in {:?} (attempt {})",
                        delay, self.reconnect_attempts
                    );
                    // Allow commands to cancel the wait.
                    tokio::select! {
                        _ = tokio::time::sleep(delay) => {}
                        maybe_cmd = self.command_rx.recv() => {
                            if let Some(cmd) = maybe_cmd {
                                self.handle_command(cmd).await;
                            }
                        }
                    }
                }
            } else {
                // Idle: wait for commands.
                match self.command_rx.recv().await {
                    Some(cmd) => self.handle_command(cmd).await,
                    None => break,
                }
            }
        }
    }

    async fn handle_command(&mut self, cmd: BleCommand) {
        match cmd {
            BleCommand::Scan { reply } => {
                // No scanning on TCP — return empty so the frontend's shared
                // code path still works.
                let _ = reply.send(Ok(Vec::<DiscoveredDevice>::new()));
            }
            BleCommand::Connect { device_id, pin: _ } => {
                if let Some(target) = parse_host_port(&device_id) {
                    self.target = Some(target);
                    self.suppress_reconnect = false;
                    self.reconnect_attempts = 0;
                    self.update_status(|s| {
                        s.reconnect_attempts = 0;
                    });
                } else {
                    tracing::warn!("invalid tcp target: {device_id}");
                }
            }
            BleCommand::Disconnect => {
                self.suppress_reconnect = true;
                self.target = None;
            }
            BleCommand::SendPacket(_) => {
                // Sending is handled inside connect_and_serve. When idle we
                // drop the packet — same behaviour as BLE when disconnected.
                tracing::debug!("TCP SendPacket while idle — dropping");
            }
            BleCommand::ForgetBond { reply, .. } => {
                let _ = reply.send(Err(AppError::Ble(
                    "forget_bond only applies to BLE transport".into(),
                )));
            }
        }
    }

    async fn connect_and_serve(&mut self, host: &str, port: u16) -> Result<(), AppError> {
        self.set_state(ConnectionState::Connecting);
        let stream = TcpStream::connect((host, port))
            .await
            .map_err(|e| AppError::Ble(format!("tcp connect: {e}")))?;
        stream
            .set_nodelay(true)
            .map_err(|e| AppError::Ble(format!("set_nodelay: {e}")))?;
        tracing::info!("TCP connected to {host}:{port}");

        let (reader, writer) = stream.into_split();

        // Spawn a reader task that decodes frames and forwards them.
        let packet_tx = self.packet_tx.clone();
        let raw_tx = self.raw_from_radio_tx.clone();
        let (read_done_tx, mut read_done_rx) = oneshot::channel::<()>();
        tokio::spawn(async move {
            let _ = run_reader(reader, packet_tx, raw_tx).await;
            let _ = read_done_tx.send(());
        });

        // Handshake.
        let writer = std::sync::Arc::new(tokio::sync::Mutex::new(writer));
        let config_id: u32 = rand::random();
        let want = ToRadio {
            payload_variant: Some(to_radio::PayloadVariant::WantConfigId(config_id)),
        };
        send_frame(&writer, &want).await?;
        self.set_state(ConnectionState::Connected);
        self.update_status(|s| {
            s.connected_since = Some(Utc::now());
            s.reconnect_attempts = 0;
        });
        self.reconnect_attempts = 0;

        // Serve: handle commands + bail when the reader dies.
        loop {
            tokio::select! {
                maybe_cmd = self.command_rx.recv() => {
                    let Some(cmd) = maybe_cmd else { return Ok(()); };
                    match cmd {
                        BleCommand::Scan { reply } => {
                            let _ = reply.send(Ok(Vec::<DiscoveredDevice>::new()));
                        }
                        BleCommand::Connect { device_id, pin: _ } => {
                            if let Some(target) = parse_host_port(&device_id) {
                                if Some(target.clone()) != self.target {
                                    self.target = Some(target);
                                    // Break so the outer loop reconnects to the new target.
                                    return Ok(());
                                }
                            }
                        }
                        BleCommand::Disconnect => {
                            self.suppress_reconnect = true;
                            self.target = None;
                            return Ok(());
                        }
                        BleCommand::SendPacket(bytes) => {
                            if let Err(e) = send_raw(&writer, &bytes).await {
                                tracing::warn!("tcp send failed: {e}");
                                return Err(e);
                            }
                        }
                        BleCommand::ForgetBond { reply, .. } => {
                            let _ = reply.send(Err(AppError::Ble(
                                "forget_bond only applies to BLE transport".into(),
                            )));
                        }
                    }
                }
                _ = &mut read_done_rx => {
                    return Err(AppError::Ble("tcp reader closed".into()));
                }
            }
        }
    }

    fn set_state(&self, state: ConnectionState) {
        self.update_status(|s| s.state = state);
    }

    fn update_status(&self, f: impl FnOnce(&mut DeviceStatus)) {
        let mut s = self.status_tx.borrow().clone();
        f(&mut s);
        let _ = self.status_tx.send(s);
    }
}

fn parse_host_port(s: &str) -> Option<(String, u16)> {
    // Accept "host:port" and bare "host" (default 4403).
    if let Some((h, p)) = s.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return Some((h.to_string(), port));
        }
    }
    if !s.is_empty() {
        return Some((s.to_string(), 4403));
    }
    None
}

fn backoff(attempts: u32) -> Duration {
    let shift = attempts.min(6);
    let secs = (1u64 << shift).min(MAX_RECONNECT_DELAY.as_secs());
    Duration::from_secs(secs)
}

async fn send_frame(
    writer: &std::sync::Arc<tokio::sync::Mutex<tokio::net::tcp::OwnedWriteHalf>>,
    msg: &ToRadio,
) -> Result<(), AppError> {
    let payload = msg.encode_to_vec();
    let framed = framing::frame(&payload);
    let mut w = writer.lock().await;
    w.write_all(&framed)
        .await
        .map_err(|e| AppError::Ble(format!("tcp write: {e}")))?;
    w.flush()
        .await
        .map_err(|e| AppError::Ble(format!("tcp flush: {e}")))?;
    Ok(())
}

/// Forward already-encoded `ToRadio` bytes (used by SendPacket commands).
async fn send_raw(
    writer: &std::sync::Arc<tokio::sync::Mutex<tokio::net::tcp::OwnedWriteHalf>>,
    payload: &[u8],
) -> Result<(), AppError> {
    let framed = framing::frame(payload);
    let mut w = writer.lock().await;
    w.write_all(&framed)
        .await
        .map_err(|e| AppError::Ble(format!("tcp write: {e}")))?;
    w.flush()
        .await
        .map_err(|e| AppError::Ble(format!("tcp flush: {e}")))?;
    Ok(())
}

async fn run_reader(
    mut reader: tokio::net::tcp::OwnedReadHalf,
    packet_tx: mpsc::Sender<FromRadio>,
    raw_tx: broadcast::Sender<Vec<u8>>,
) -> Result<(), AppError> {
    use framing::{MAGIC_0, MAGIC_1};
    let mut buf: Vec<u8> = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    loop {
        let n = reader
            .read(&mut tmp)
            .await
            .map_err(|e| AppError::Ble(format!("tcp read: {e}")))?;
        if n == 0 {
            return Err(AppError::Ble("tcp peer closed".into()));
        }
        buf.extend_from_slice(&tmp[..n]);

        // Extract frames. Tolerate garbage between frames (shouldn't happen,
        // but resync on magic rather than crashing if it does).
        loop {
            // Find the magic.
            let start = buf
                .windows(2)
                .position(|w| w[0] == MAGIC_0 && w[1] == MAGIC_1);
            let Some(start) = start else {
                // Nothing yet — keep last byte in case magic spans reads.
                if buf.len() > 1 {
                    let keep = buf[buf.len() - 1];
                    buf.clear();
                    buf.push(keep);
                }
                break;
            };
            if start > 0 {
                buf.drain(..start);
            }
            if buf.len() < 4 {
                break;
            }
            let len = u16::from_be_bytes([buf[2], buf[3]]) as usize;
            if buf.len() < 4 + len {
                break;
            }
            let payload = buf[4..4 + len].to_vec();
            buf.drain(..4 + len);
            let _ = raw_tx.send(payload.clone());
            match FromRadio::decode(payload.as_slice()) {
                Ok(fr) => {
                    // Log ConfigCompleteId arrivals at info like BLE does.
                    if matches!(
                        fr.payload_variant,
                        Some(from_radio::PayloadVariant::ConfigCompleteId(_))
                    ) {
                        tracing::info!("TCP config handshake packet: complete");
                    }
                    if packet_tx.send(fr).await.is_err() {
                        return Ok(());
                    }
                }
                Err(e) => {
                    tracing::warn!("tcp frame decode error: {e}");
                }
            }
        }
    }
}

// Keep the `codec` import alive if we extend usage later.
#[allow(dead_code)]
fn _codec_guard() {
    let _ = codec::encode_to_radio;
}

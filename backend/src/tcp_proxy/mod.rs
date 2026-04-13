//! TCP ↔ BLE proxy for the Meshtastic stream protocol.
//!
//! Listens on a TCP port and speaks the Meshtastic framed protocol
//! (`0x94 0xc3 <len_hi> <len_lo> <protobuf>`). Each connected client sees the
//! same FromRadio bytes the backend reads from the BLE device, and its ToRadio
//! writes are forwarded verbatim to the device. This lets the official
//! Meshtastic app connect over TCP while the backend continues to ingest data.

pub mod framing;

use std::net::SocketAddr;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc};

use crate::ble::BleCommand;

const MAX_FRAME_LEN: usize = 512;

pub struct TcpProxyServer {
    port: u16,
    raw_from_radio_tx: broadcast::Sender<Vec<u8>>,
    ble_command_tx: mpsc::Sender<BleCommand>,
}

impl TcpProxyServer {
    pub fn new(
        port: u16,
        raw_from_radio_tx: broadcast::Sender<Vec<u8>>,
        ble_command_tx: mpsc::Sender<BleCommand>,
    ) -> Self {
        Self {
            port,
            raw_from_radio_tx,
            ble_command_tx,
        }
    }

    pub async fn run(self) {
        let addr = format!("0.0.0.0:{}", self.port);
        let listener = match TcpListener::bind(&addr).await {
            Ok(l) => l,
            Err(e) => {
                tracing::error!("TCP proxy failed to bind {addr}: {e}");
                return;
            }
        };
        tracing::info!("TCP proxy listening on {addr}");

        loop {
            let (stream, peer) = match listener.accept().await {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!("TCP proxy accept error: {e}");
                    continue;
                }
            };
            let rx = self.raw_from_radio_tx.subscribe();
            let cmd_tx = self.ble_command_tx.clone();
            tokio::spawn(handle_client(stream, peer, rx, cmd_tx));
        }
    }
}

async fn handle_client(
    stream: TcpStream,
    peer: SocketAddr,
    mut raw_rx: broadcast::Receiver<Vec<u8>>,
    ble_command_tx: mpsc::Sender<BleCommand>,
) {
    tracing::info!("TCP proxy client connected: {peer}");
    let (mut read_half, mut write_half) = stream.into_split();

    // Outbound: broadcast → TCP (framed).
    let outbound = tokio::spawn(async move {
        loop {
            match raw_rx.recv().await {
                Ok(bytes) => {
                    let framed = framing::frame(&bytes);
                    if let Err(e) = write_half.write_all(&framed).await {
                        tracing::debug!("TCP proxy outbound write failed for {peer}: {e}");
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    tracing::warn!("TCP proxy client {peer} lagged by {n} messages, dropping");
                    break;
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    // Inbound: TCP (framed) → ToRadio BleCommand.
    let mut header = [0u8; 4];
    loop {
        if let Err(e) = read_half.read_exact(&mut header).await {
            tracing::debug!("TCP proxy inbound read ended for {peer}: {e}");
            break;
        }
        if header[0] != 0x94 || header[1] != 0xc3 {
            tracing::warn!(
                "TCP proxy {peer} bad magic bytes {:#04x} {:#04x}, closing",
                header[0],
                header[1]
            );
            break;
        }
        let len = u16::from_be_bytes([header[2], header[3]]) as usize;
        if len == 0 || len > MAX_FRAME_LEN {
            tracing::warn!("TCP proxy {peer} invalid frame length {len}, closing");
            break;
        }
        let mut buf = vec![0u8; len];
        if let Err(e) = read_half.read_exact(&mut buf).await {
            tracing::debug!("TCP proxy {peer} body read failed: {e}");
            break;
        }
        if ble_command_tx
            .send(BleCommand::SendPacket(buf))
            .await
            .is_err()
        {
            tracing::error!("TCP proxy {peer} could not forward ToRadio: BLE actor closed");
            break;
        }
    }

    outbound.abort();
    tracing::info!("TCP proxy client disconnected: {peer}");
}

//! Shared helpers for locally-originated mesh traffic.
//!
//! The Meshtastic device does not echo sent text messages back via FromRadio,
//! so any code path that writes a text packet to ToRadio must also persist the
//! message to the DB and broadcast it to WebSocket clients itself. Otherwise
//! the web UI and other subscribers never see the message.

use chrono::Utc;
use meshtastic::protobufs::{mesh_packet, to_radio, Data, MeshPacket, PortNum, ToRadio};
use prost::Message as ProstMessage;
use sqlx::SqlitePool;
use tokio::sync::{broadcast, mpsc};

use crate::api::types::WsEvent;
use crate::ble::BleCommand;
use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::Message;

/// Send a text message out via BLE, then record it locally (DB + WS broadcast)
/// so the web UI and other IRC clients can see it.
/// Send a text message and return the generated packet_id, so callers can
/// recognize the echo that comes back through the WS broadcast as their own
/// and avoid double-displaying it.
pub async fn send_text_message(
    db: &SqlitePool,
    ble_tx: &mpsc::Sender<BleCommand>,
    event_tx: &broadcast::Sender<WsEvent>,
    text: String,
    channel: u32,
    to_node: u32,
) -> AppResult<u32> {
    let my_node_num: u32 = db::settings::get_setting(db, "my_node_num")
        .await?
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| AppError::NotConnected)?;

    let packet_id: u32 = rand::random();

    let data = Data {
        portnum: PortNum::TextMessageApp.into(),
        payload: text.as_bytes().to_vec(),
        ..Default::default()
    };
    let mesh_packet = MeshPacket {
        to: to_node,
        channel,
        id: packet_id,
        payload_variant: Some(mesh_packet::PayloadVariant::Decoded(data)),
        ..Default::default()
    };
    let to_radio = ToRadio {
        payload_variant: Some(to_radio::PayloadVariant::Packet(mesh_packet)),
    };
    let encoded = to_radio.encode_to_vec();

    ble_tx
        .send(BleCommand::SendPacket(encoded))
        .await
        .map_err(|_| AppError::Ble("BLE manager not running".into()))?;

    let sender = db::nodes::get_node(db, my_node_num).await?;
    let now = Utc::now();
    let msg = Message {
        id: 0,
        packet_id,
        from_node: my_node_num,
        to_node,
        from_long_name: sender.as_ref().and_then(|n| n.long_name.clone()),
        from_short_name: sender.as_ref().and_then(|n| n.short_name.clone()),
        channel,
        text,
        rx_time: now,
        server_time: now,
        snr: None,
        rssi: None,
        hop_limit: None,
        hop_start: None,
    };

    if let Some(inserted) = db::messages::insert_message(db, &msg).await? {
        let _ = event_tx.send(WsEvent::NewMessage(inserted));
    }

    Ok(packet_id)
}

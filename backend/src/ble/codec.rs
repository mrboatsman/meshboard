//! Codec for encoding/decoding Meshtastic protobufs over BLE.
//!
//! Over BLE, each GATT read/write is exactly one protobuf message (no framing needed).

use meshtastic::protobufs::{FromRadio, ToRadio};
use prost::Message;

use crate::error::AppError;

/// Decode a `FromRadio` protobuf message from raw bytes read from the FromRadio characteristic.
pub fn decode_from_radio(bytes: &[u8]) -> Result<FromRadio, AppError> {
    FromRadio::decode(bytes).map_err(|e| AppError::Decode(format!("FromRadio decode: {e}")))
}

/// Encode a `ToRadio` protobuf message to bytes for writing to the ToRadio characteristic.
pub fn encode_to_radio(msg: &ToRadio) -> Vec<u8> {
    msg.encode_to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use meshtastic::protobufs::to_radio;

    #[test]
    fn roundtrip_want_config() {
        let msg = ToRadio {
            payload_variant: Some(to_radio::PayloadVariant::WantConfigId(42)),
        };
        let encoded = encode_to_radio(&msg);
        // We can at least verify it encodes without panic and produces non-empty output.
        assert!(!encoded.is_empty());
    }
}

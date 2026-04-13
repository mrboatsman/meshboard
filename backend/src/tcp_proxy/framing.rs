//! Meshtastic TCP stream framing: `0x94 0xc3 <len_hi> <len_lo> <protobuf>`.

pub const MAGIC_0: u8 = 0x94;
pub const MAGIC_1: u8 = 0xc3;

pub fn frame(payload: &[u8]) -> Vec<u8> {
    let len = payload.len() as u16;
    let mut out = Vec::with_capacity(4 + payload.len());
    out.push(MAGIC_0);
    out.push(MAGIC_1);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_payload() {
        let framed = frame(&[1, 2, 3]);
        assert_eq!(framed, vec![0x94, 0xc3, 0x00, 0x03, 1, 2, 3]);
    }
}

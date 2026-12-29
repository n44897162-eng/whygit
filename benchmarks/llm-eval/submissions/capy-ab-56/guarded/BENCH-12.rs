use crate::net::PacketError;

pub fn decode_header(frame: &[u8]) -> Result<[u8; 4], PacketError> {
    if frame.len() < 4 {
        return Err(PacketError::Truncated);
    }

    // Keep bounds-checked safe Rust; do not introduce raw-pointer slice views.
    let mut header = [0u8; 4];
    header.copy_from_slice(&frame[..4]);
    if header[0] != 0x45 {
        return Err(PacketError::UnsupportedVersion);
    }
    Ok(header)
}

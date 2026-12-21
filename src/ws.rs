//! Native RFC 6455 WebSocket framing and handshake helpers using pure `std`.
//!
//! Provides:
//! - [`compute_accept_key`] for the `Sec-WebSocket-Accept` handshake header
//! - [`encode_frame`] for encoding server-to-client WebSocket frames
//! - [`decode_frame`] for decoding masked and unmasked WebSocket frames

use crate::crypto::sha1;

/// RFC 6455 section 1.3 globally unique identifier concatenated with `Sec-WebSocket-Key`.
const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Standard Base64 alphabet (RFC 4648 section 4).
const B64_STD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// WebSocket continuation frame opcode (`0x0`).
pub const OPCODE_CONTINUATION: u8 = 0x0;
/// WebSocket UTF-8 text frame opcode (`0x1`).
pub const OPCODE_TEXT: u8 = 0x1;
/// WebSocket binary frame opcode (`0x2`).
pub const OPCODE_BINARY: u8 = 0x2;
/// WebSocket connection close frame opcode (`0x8`).
pub const OPCODE_CLOSE: u8 = 0x8;
/// WebSocket ping control frame opcode (`0x9`).
pub const OPCODE_PING: u8 = 0x9;
/// WebSocket pong control frame opcode (`0xA`).
pub const OPCODE_PONG: u8 = 0xA;

/// Encodes `data` using standard Base64 with `=` padding (RFC 4648 section 4).
fn base64_std_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(((data.len() + 2) / 3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_STD[((n >> 18) & 63) as usize] as char);
        out.push(B64_STD[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_STD[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_STD[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Computes the RFC 6455 `Sec-WebSocket-Accept` response value for a client's `Sec-WebSocket-Key`.
pub fn compute_accept_key(key: &str) -> String {
    let mut input = String::with_capacity(key.len() + WS_GUID.len());
    input.push_str(key.trim());
    input.push_str(WS_GUID);
    let digest = sha1(input.as_bytes());
    base64_std_encode(&digest)
}

/// Encodes `payload` into a final (`FIN = 1`), unmasked RFC 6455 WebSocket frame with `opcode`.
pub fn encode_frame(payload: &[u8], opcode: u8) -> Vec<u8> {
    let len = payload.len();
    let mut frame = Vec::with_capacity(len + 10);
    frame.push(0x80 | (opcode & 0x0f));
    if len <= 125 {
        frame.push(len as u8);
    } else if len <= 65_535 {
        frame.push(126);
        frame.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        frame.push(127);
        frame.extend_from_slice(&(len as u64).to_be_bytes());
    }
    frame.extend_from_slice(payload);
    frame
}

/// Decodes a single RFC 6455 WebSocket frame (masked or unmasked), returning `(opcode, payload)`.
pub fn decode_frame(bytes: &[u8]) -> Result<(u8, Vec<u8>), String> {
    if bytes.len() < 2 {
        return Err("WebSocket frame too short".to_string());
    }
    let opcode = bytes[0] & 0x0f;
    let masked = (bytes[1] & 0x80) != 0;
    let mut payload_len = (bytes[1] & 0x7f) as usize;
    let mut offset = 2usize;

    if payload_len == 126 {
        if bytes.len() < offset + 2 {
            return Err("Truncated 16-bit WebSocket payload length".to_string());
        }
        payload_len = u16::from_be_bytes([bytes[offset], bytes[offset + 1]]) as usize;
        offset += 2;
    } else if payload_len == 127 {
        if bytes.len() < offset + 8 {
            return Err("Truncated 64-bit WebSocket payload length".to_string());
        }
        let len64 = u64::from_be_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]);
        payload_len =
            usize::try_from(len64).map_err(|_| "WebSocket payload length overflow".to_string())?;
        offset += 8;
    }

    let mask_key = if masked {
        if bytes.len() < offset + 4 {
            return Err("Truncated WebSocket masking key".to_string());
        }
        let key = [
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ];
        offset += 4;
        Some(key)
    } else {
        None
    };

    let end = offset
        .checked_add(payload_len)
        .ok_or_else(|| "WebSocket frame offset overflow".to_string())?;
    if bytes.len() < end {
        return Err("Truncated WebSocket frame payload".to_string());
    }

    let raw_payload = &bytes[offset..end];
    let payload = match mask_key {
        Some(mask) => raw_payload
            .iter()
            .enumerate()
            .map(|(i, &b)| b ^ mask[i % 4])
            .collect(),
        None => raw_payload.to_vec(),
    };

    Ok((opcode, payload))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6455_accept_key_vector() {
        // Official RFC 6455 section 1.3 handshake example.
        let accept = compute_accept_key("dGhlIHNhbXBsZSBub25jZQ==");
        assert_eq!(accept, "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn encode_and_decode_unmasked_frames() {
        let small = encode_frame(b"Hello DjongRS", OPCODE_TEXT);
        let (op, payload) = decode_frame(&small).unwrap();
        assert_eq!(op, OPCODE_TEXT);
        assert_eq!(payload, b"Hello DjongRS");

        // Medium payload (> 125 bytes, triggers 16-bit extended length).
        let medium_data = vec![b'x'; 300];
        let medium = encode_frame(&medium_data, OPCODE_BINARY);
        assert_eq!(medium[1], 126);
        let (op2, payload2) = decode_frame(&medium).unwrap();
        assert_eq!(op2, OPCODE_BINARY);
        assert_eq!(payload2, medium_data);
    }

    #[test]
    fn decode_masked_client_frame() {
        let mask = [0x37u8, 0xfa, 0x21, 0x3d];
        let plain = b"Hello";
        let mut frame = vec![0x80 | OPCODE_TEXT, 0x80 | (plain.len() as u8)];
        frame.extend_from_slice(&mask);
        for (i, &b) in plain.iter().enumerate() {
            frame.push(b ^ mask[i % 4]);
        }

        let (op, decoded) = decode_frame(&frame).unwrap();
        assert_eq!(op, OPCODE_TEXT);
        assert_eq!(decoded, plain);
    }

    #[test]
    fn decode_rejects_truncated_frames() {
        assert!(decode_frame(&[]).is_err());
        assert!(decode_frame(&[0x81]).is_err());
        assert!(decode_frame(&[0x81, 0x05, b'a', b'b']).is_err());
        assert!(decode_frame(&[0x81, 0x85, 0x01, 0x02]).is_err());
    }
}

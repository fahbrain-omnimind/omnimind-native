//! OMNI3 frame codec and validation.
//!
//! Layout: magic 4 bytes, version u8, payload length u32 big-endian, payload.
//! The payload is JSON UTF-8. This slice never interprets command semantics.

use serde_json::Value;

pub const MAGIC: &[u8; 5] = b"OMNI3";
pub const HEADER_LEN: usize = 10;
pub const MAX_PAYLOAD: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    TruncatedHeader,
    BadMagic,
    UnsupportedVersion(u8),
    LengthMismatch { declared: usize, actual: usize },
    PayloadTooLarge { declared: usize },
    InvalidUtf8,
    InvalidJson,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    V1 { payload: Value },
    V2 { payload: Value },
}

impl Frame {
    pub fn version(&self) -> u8 {
        match self {
            Frame::V1 { .. } => 1,
            Frame::V2 { .. } => 2,
        }
    }

    pub fn payload(&self) -> &Value {
        match self {
            Frame::V1 { payload } | Frame::V2 { payload } => payload,
        }
    }
}

fn valid_version(version: u8) -> bool {
    matches!(version, 1 | 2)
}

pub fn decode_frame(bytes: &[u8]) -> Result<Frame, FrameError> {
    if bytes.len() < HEADER_LEN {
        return Err(FrameError::TruncatedHeader);
    }
    if &bytes[..5] != MAGIC {
        return Err(FrameError::BadMagic);
    }
    let version = bytes[5];
    if !valid_version(version) {
        return Err(FrameError::UnsupportedVersion(version));
    }
    let declared = u32::from_be_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]) as usize;
    if declared > MAX_PAYLOAD {
        return Err(FrameError::PayloadTooLarge { declared });
    }
    let actual = bytes.len() - HEADER_LEN;
    if actual != declared {
        return Err(FrameError::LengthMismatch { declared, actual });
    }
    let payload = std::str::from_utf8(&bytes[HEADER_LEN..]).map_err(|_| FrameError::InvalidUtf8)?;
    let value: Value =
        serde_json::from_slice(payload.as_bytes()).map_err(|_| FrameError::InvalidJson)?;
    Ok(match version {
        1 => Frame::V1 { payload: value },
        2 => Frame::V2 { payload: value },
        _ => unreachable!("version validated above"),
    })
}

pub fn encode_frame(version: u8, payload: &Value) -> Result<Vec<u8>, FrameError> {
    if !valid_version(version) {
        return Err(FrameError::UnsupportedVersion(version));
    }
    let body = serde_json::to_vec(payload).map_err(|_| FrameError::InvalidJson)?;
    if body.len() > MAX_PAYLOAD {
        return Err(FrameError::PayloadTooLarge {
            declared: body.len(),
        });
    }
    let mut out = Vec::with_capacity(HEADER_LEN + body.len());
    out.extend_from_slice(MAGIC);
    out.push(version);
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn frame(version: u8, payload: &Value) -> Vec<u8> {
        encode_frame(version, payload).expect("encode")
    }

    #[test]
    fn roundtrip_v1() {
        let bytes = frame(1, &json!({"ok": true, "cycle": 7}));
        assert_eq!(
            decode_frame(&bytes).unwrap(),
            Frame::V1 {
                payload: json!({"ok": true, "cycle": 7})
            }
        );
    }

    #[test]
    fn roundtrip_v2() {
        let bytes = frame(2, &json!({"kind": "handshake"}));
        assert_eq!(
            decode_frame(&bytes).unwrap(),
            Frame::V2 {
                payload: json!({"kind": "handshake"})
            }
        );
    }

    #[test]
    fn empty_json_payload() {
        let bytes = frame(1, &json!({}));
        assert_eq!(
            decode_frame(&bytes).unwrap(),
            Frame::V1 { payload: json!({}) }
        );
    }

    #[test]
    fn large_payload_300k() {
        let payload = json!({"blob": "x".repeat(300_000)});
        let bytes = frame(1, &payload);
        assert_eq!(decode_frame(&bytes).unwrap().payload(), &payload);
    }

    #[test]
    fn truncated_header() {
        let bytes = frame(1, &json!({}));
        assert_eq!(decode_frame(&bytes[..9]), Err(FrameError::TruncatedHeader));
    }

    #[test]
    fn bad_magic() {
        let mut bytes = frame(1, &json!({}));
        bytes[0] = b'X';
        assert_eq!(decode_frame(&bytes), Err(FrameError::BadMagic));
    }

    #[test]
    fn bad_version() {
        let mut bytes = frame(1, &json!({}));
        bytes[5] = 3;
        assert_eq!(decode_frame(&bytes), Err(FrameError::UnsupportedVersion(3)));
    }

    #[test]
    fn truncated_body() {
        let bytes = frame(1, &json!({"a": 1}));
        assert!(matches!(
            decode_frame(&bytes[..bytes.len() - 1]),
            Err(FrameError::LengthMismatch { .. })
        ));
    }

    #[test]
    fn payload_over_4mb() {
        let payload = json!({"blob": "x".repeat(MAX_PAYLOAD + 1)});
        assert!(matches!(
            encode_frame(1, &payload),
            Err(FrameError::PayloadTooLarge { .. })
        ));
    }
}

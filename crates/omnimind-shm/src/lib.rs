// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-shm`: Strictly read-only `OMNIHOT1` shared-memory reader.
//!
//! Wire layout (big-endian lengths, matching `shared_workspace.py:1316`):
//! `[8B magic "OMNIHOT1"][4B header_len BE][4B payload_len BE][header_json][gzip payload]`

use flate2::read::GzDecoder;
use memmap2::MmapOptions;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const OMNIHOT1_MAGIC: &[u8; 8] = b"OMNIHOT1";
pub const DEFAULT_HOT_OFFSET: usize = 8 * 1024 * 1024;
pub const DEFAULT_HOT_MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Omnihot1Header {
    pub magic: Option<String>,
    pub version: Option<u32>,
    pub encoding: Option<String>,
    pub payload_size: Option<usize>,
    pub payload_sha256: Option<String>,
    pub snapshot_timestamp: Option<f64>,
    pub cycle: Option<u64>,
    pub module_count: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Omnihot1Snapshot {
    pub header: Omnihot1Header,
    pub payload_json: serde_json::Value,
    pub payload_sha256: String,
}

#[derive(Debug)]
pub enum ShmReadError {
    Io(std::io::Error),
    TooShort,
    InvalidMagic,
    InvalidLength,
    Sha256Mismatch { expected: String, actual: String },
    Json(serde_json::Error),
}

impl From<std::io::Error> for ShmReadError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<serde_json::Error> for ShmReadError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

impl core::fmt::Display for ShmReadError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "IO error: {e}"),
            Self::TooShort => write!(f, "Buffer too short for OMNIHOT1 frame"),
            Self::InvalidMagic => write!(f, "Invalid magic (expected OMNIHOT1)"),
            Self::InvalidLength => write!(f, "Header/payload length exceeds bounds"),
            Self::Sha256Mismatch { expected, actual } => {
                write!(f, "SHA-256 mismatch: expected {expected}, got {actual}")
            }
            Self::Json(e) => write!(f, "JSON error: {e}"),
        }
    }
}

/// Parses and verifies an `OMNIHOT1` frame from a raw byte slice (read-only).
pub fn parse_omnihot1_slice(buf: &[u8]) -> Result<Omnihot1Snapshot, ShmReadError> {
    if buf.len() < 16 {
        return Err(ShmReadError::TooShort);
    }
    if &buf[0..8] != OMNIHOT1_MAGIC {
        return Err(ShmReadError::InvalidMagic);
    }
    let header_len = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]) as usize;
    let payload_len = u32::from_be_bytes([buf[12], buf[13], buf[14], buf[15]]) as usize;

    let header_end = 16usize
        .checked_add(header_len)
        .ok_or(ShmReadError::InvalidLength)?;
    let payload_end = header_end
        .checked_add(payload_len)
        .ok_or(ShmReadError::InvalidLength)?;
    if payload_end > buf.len() {
        return Err(ShmReadError::InvalidLength);
    }

    let header: Omnihot1Header = serde_json::from_slice(&buf[16..header_end])?;
    let compressed = &buf[header_end..payload_end];

    let mut hasher = Sha256::new();
    hasher.update(compressed);
    let actual_sha = format!("{:x}", hasher.finalize());

    if let Some(ref expected) = header.payload_sha256 {
        if !expected.eq_ignore_ascii_case(&actual_sha) {
            return Err(ShmReadError::Sha256Mismatch {
                expected: expected.clone(),
                actual: actual_sha,
            });
        }
    }

    let mut decoder = GzDecoder::new(compressed);
    let mut json_bytes = Vec::new();
    decoder.read_to_end(&mut json_bytes)?;
    let payload_json: serde_json::Value = serde_json::from_slice(&json_bytes)?;

    Ok(Omnihot1Snapshot {
        header,
        payload_json,
        payload_sha256: actual_sha,
    })
}

/// Opens `path` read-only, mmaps `[offset .. offset + max_bytes]`, and parses `OMNIHOT1`.
/// Never calls `set_len` or opens with write permissions.
pub fn read_omnihot1_file(
    path: impl AsRef<Path>,
    offset: usize,
    max_bytes: usize,
) -> Result<Omnihot1Snapshot, ShmReadError> {
    let file = File::open(path)?;
    let meta = file.metadata()?;
    let file_len = meta.len() as usize;
    if file_len <= offset {
        return Err(ShmReadError::TooShort);
    }
    let map_len = (file_len - offset).min(max_bytes);
    // SAFETY: File is opened read-only; caller treats slice as immutable snapshot.
    let mmap = unsafe {
        MmapOptions::new()
            .offset(offset as u64)
            .len(map_len)
            .map(&file)?
    };
    parse_omnihot1_slice(&mmap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    fn build_test_frame(payload_str: &str, corrupt_sha: bool) -> Vec<u8> {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(payload_str.as_bytes()).unwrap();
        let compressed = enc.finish().unwrap();

        let mut hasher = Sha256::new();
        hasher.update(&compressed);
        let sha = if corrupt_sha {
            "0000".to_string()
        } else {
            format!("{:x}", hasher.finalize())
        };

        let header = serde_json::json!({
            "magic": "OMNIHOT1",
            "version": 1,
            "encoding": "gzip+json",
            "payload_size": compressed.len(),
            "payload_sha256": sha,
            "cycle": 42,
            "module_count": 1
        })
        .to_string();
        let hb = header.as_bytes();

        let mut frame = Vec::new();
        frame.extend_from_slice(OMNIHOT1_MAGIC);
        frame.extend_from_slice(&(hb.len() as u32).to_be_bytes());
        frame.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
        frame.extend_from_slice(hb);
        frame.extend_from_slice(&compressed);
        frame
    }

    #[test]
    fn test_omnihot1_roundtrip_and_sha_check() {
        let frame = build_test_frame(r#"{"cycle":42,"modules":{"septenary":[0.1,0.8]}}"#, false);
        let snap = parse_omnihot1_slice(&frame).unwrap();
        assert_eq!(snap.header.cycle, Some(42));
        assert_eq!(snap.payload_json["cycle"], 42);

        let bad_frame = build_test_frame(r#"{"cycle":42}"#, true);
        assert!(matches!(
            parse_omnihot1_slice(&bad_frame),
            Err(ShmReadError::Sha256Mismatch { .. })
        ));
    }
}

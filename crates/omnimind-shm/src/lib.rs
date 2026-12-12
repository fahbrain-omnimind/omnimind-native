// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-shm`: `OMNIHOT1` shared-memory reader, writer, and QEMU user-space
//! `ivshmem-plain` (`memory-backend-file,share=on`) bridge.
//!
//! Wire layout (big-endian lengths, matching `shared_workspace.py:1316`):
//! `[8B magic "OMNIHOT1"][4B header_len BE][4B payload_len BE][header_json][gzip payload]`

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use memmap2::MmapOptions;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub mod service;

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

impl std::error::Error for ShmReadError {}

/// Byte-level check: JSON identifier characters that would fuse with a
/// `NaN`/`Infinity` literal (so `xNaN`/`Infinityy` are never rewritten).
fn is_json_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

/// Replaces out-of-string `NaN` / `Infinity` / `-Infinity` literals with `0.0`
/// so legacy `OMNIHOT1` frames produced by Python `json.dumps`
/// (`allow_nan=True`) remain readable by `serde_json`.
///
/// String contents (including `"NaN"`) are preserved: the scanner tracks
/// `"` delimiters and `\` escapes, and only rewrites tokens surrounded by
/// non-identifier boundaries. Returns `None` when nothing was replaced.
fn sanitize_nonfinite_json_tokens(buf: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(buf.len());
    let mut in_str = false;
    let mut escaped = false;
    let mut replaced = false;
    let mut i = 0usize;
    while i < buf.len() {
        let b = buf[i];
        if in_str {
            out.push(b);
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            out.push(b);
            i += 1;
            continue;
        }
        let tok_len = if buf[i..].starts_with(b"-Infinity") {
            9usize
        } else if buf[i..].starts_with(b"Infinity") {
            8usize
        } else if buf[i..].starts_with(b"NaN") {
            3usize
        } else {
            0usize
        };
        if tok_len > 0 {
            let prev_ok = i == 0 || !is_json_ident_byte(buf[i - 1]);
            let end = i + tok_len;
            let next_ok = end >= buf.len() || !is_json_ident_byte(buf[end]);
            if prev_ok && next_ok {
                out.extend_from_slice(b"0.0");
                i = end;
                replaced = true;
                continue;
            }
        }
        out.push(b);
        i += 1;
    }
    if replaced {
        Some(out)
    } else {
        None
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
    let payload_json: serde_json::Value = match serde_json::from_slice(&json_bytes) {
        Ok(value) => value,
        Err(first_err) => match sanitize_nonfinite_json_tokens(&json_bytes) {
            Some(sanitized) => serde_json::from_slice(&sanitized)
                .map_err(|_| ShmReadError::Json(first_err))?,
            None => return Err(ShmReadError::Json(first_err)),
        },
    };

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

/// Encodes a JSON payload into a valid `OMNIHOT1` wire frame
/// (`[8B magic "OMNIHOT1"][4B header_len BE][4B payload_len BE][header_json][gzip payload]`).
pub fn encode_omnihot1_frame(
    cycle: u64,
    module_count: usize,
    payload_json: &serde_json::Value,
) -> Result<Vec<u8>, ShmReadError> {
    let raw_bytes = serde_json::to_vec(payload_json)?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&raw_bytes)?;
    let compressed = encoder.finish()?;

    let mut hasher = Sha256::new();
    hasher.update(&compressed);
    let sha = format!("{:x}", hasher.finalize());

    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);

    let header = Omnihot1Header {
        magic: Some("OMNIHOT1".to_string()),
        version: Some(1),
        encoding: Some("gzip+json".to_string()),
        payload_size: Some(compressed.len()),
        payload_sha256: Some(sha),
        snapshot_timestamp: Some(now_ts),
        cycle: Some(cycle),
        module_count: Some(module_count),
    };
    let header_bytes = serde_json::to_vec(&header)?;

    let mut frame = Vec::with_capacity(16 + header_bytes.len() + compressed.len());
    frame.extend_from_slice(OMNIHOT1_MAGIC);
    frame.extend_from_slice(&(header_bytes.len() as u32).to_be_bytes());
    frame.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
    frame.extend_from_slice(&header_bytes);
    frame.extend_from_slice(&compressed);
    Ok(frame)
}

/// Writes an `OMNIHOT1` frame into a shared-memory file (e.g. `/dev/shm/omnimind_consciousness`)
/// at `offset` within a region of `max_bytes` using `MAP_SHARED` (`MmapMut`), suitable for both
/// host user-space processes and QEMU `ivshmem-plain` (`memory-backend-file,share=on`).
pub fn write_omnihot1_file(
    path: impl AsRef<Path>,
    offset: usize,
    max_bytes: usize,
    cycle: u64,
    module_count: usize,
    payload_json: &serde_json::Value,
) -> Result<usize, ShmReadError> {
    let frame = encode_omnihot1_frame(cycle, module_count, payload_json)?;
    if frame.len() > max_bytes {
        return Err(ShmReadError::InvalidLength);
    }
    let end = offset
        .checked_add(max_bytes)
        .ok_or(ShmReadError::InvalidLength)?;
    let required_len = u64::try_from(end).map_err(|_| ShmReadError::InvalidLength)?;
    let file_offset = u64::try_from(offset).map_err(|_| ShmReadError::InvalidLength)?;
    let path_ref = path.as_ref();
    if let Some(parent) = path_ref.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path_ref)?;

    if file.metadata()?.len() < required_len {
        file.set_len(required_len)?;
    }

    // SAFETY: `file` is resized to at least `offset + max_bytes` and mapped `MAP_SHARED`.
    let mut mmap = unsafe {
        MmapOptions::new()
            .offset(file_offset)
            .len(max_bytes)
            .map_mut(&file)?
    };
    mmap[..frame.len()].copy_from_slice(&frame);
    if frame.len() < mmap.len() {
        mmap[frame.len()..].fill(0);
    }
    mmap.flush()?;
    Ok(frame.len())
}

/// Returns the canonical QEMU user-space arguments (`-object memory-backend-file,...,share=on`
/// and `-device ivshmem-plain`) to share an `OMNIHOT1` `/dev/shm` file directly between the host
/// user-space runtime and a QEMU guest without requiring host kernel module loading (`insmod`).
pub fn qemu_ivshmem_args(shm_path: impl AsRef<Path>, size_mb: usize) -> Vec<String> {
    let size_mb = size_mb.max(16);
    vec![
        "-object".to_string(),
        format!(
            "memory-backend-file,id=omnihot1_shm,mem-path={},size={}M,share=on",
            shm_path.as_ref().display(),
            size_mb
        ),
        "-device".to_string(),
        "ivshmem-plain,memdev=omnihot1_shm".to_string(),
    ]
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

    #[test]
    fn test_omnihot1_shared_mmap_write_read_and_qemu_ivshmem() {
        let shm_path = std::env::temp_dir().join(format!(
            "omnihot1_test_{}.shm",
            std::process::id()
        ));
        let payload = serde_json::json!({
            "cycle": 108,
            "writer": "omnimind_shm_userspace_qemu_bridge",
            "modules": {
                "sensory_input": [0.25, 0.5, 0.75],
                "sovereign_logic": [0.9, 0.1, 0.0]
            }
        });
        let written = write_omnihot1_file(&shm_path, 4096, 65536, 108, 2, &payload).unwrap();
        assert!(written > 16);

        let snap = read_omnihot1_file(&shm_path, 4096, 65536).unwrap();
        assert_eq!(snap.header.cycle, Some(108));
        assert_eq!(snap.header.module_count, Some(2));
        assert_eq!(snap.payload_json["writer"], "omnimind_shm_userspace_qemu_bridge");

        let args = qemu_ivshmem_args(&shm_path, 16);
        assert_eq!(args.len(), 4);
        assert!(args[1].contains("share=on"));
        assert!(args[3].contains("ivshmem-plain"));

        let _ = std::fs::remove_file(&shm_path);
    }

    #[test]
    fn test_shared_mmap_write_rejects_offset_overflow() {
        let shm_path = std::env::temp_dir().join(format!(
            "omnihot1_overflow_test_{}.shm",
            std::process::id()
        ));
        let err = write_omnihot1_file(
            &shm_path,
            usize::MAX - 1,
            2,
            1,
            0,
            &serde_json::json!({}),
        )
        .unwrap_err();
        assert!(matches!(err, ShmReadError::InvalidLength));
        assert!(!shm_path.exists());
    }

    #[test]
    fn test_omnihot1_nonfinite_tokens_sanitized_strings_preserved() {
        let frame = build_test_frame(
            concat!(
                r#"{"cycle":7,"modules":{"global_free_energy":[NaN,Infinity,-Infinity,0.5]},"#,
                r#""note":"literal NaN string","label":"Infinity keeps","esc":"a\\\"NaN\\\"b"}"#,
            ),
            false,
        );
        let snap = parse_omnihot1_slice(&frame).expect("non-finite frame must parse");
        let mods = snap.payload_json["modules"]["global_free_energy"]
            .as_array()
            .unwrap();
        assert_eq!(mods[0], serde_json::json!(0.0));
        assert_eq!(mods[1], serde_json::json!(0.0));
        assert_eq!(mods[2], serde_json::json!(0.0));
        assert_eq!(mods[3], serde_json::json!(0.5));
        // Strings containing the same tokens stay byte-identical.
        assert_eq!(snap.payload_json["note"], "literal NaN string");
        assert_eq!(snap.payload_json["label"], "Infinity keeps");
        assert_eq!(snap.payload_json["esc"], r#"a\"NaN\"b"#);
    }

    #[test]
    fn test_omnihot1_invalid_json_still_fails() {
        let frame = build_test_frame(r#"{"cycle": broken"#, false);
        assert!(matches!(
            parse_omnihot1_slice(&frame),
            Err(ShmReadError::Json(_))
        ));
    }

    #[test]
    fn test_write_read_roundtrip_overwrite_returns_newest_cycle() {
        let shm_path = std::env::temp_dir().join(format!(
            "omnihot1_overwrite_test_{}.shm",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&shm_path);
        let offset = 8192usize;
        let max = 1 << 20;

        for cycle in 1u64..=3 {
            let payload = serde_json::json!({
                "cycle": cycle,
                "producer": "overwrite_test",
                "modules": {"m": [cycle as f64 / 10.0]},
            });
            let written = write_omnihot1_file(&shm_path, offset, max, cycle, 1, &payload).unwrap();
            assert!(written > 16);
            let snap = read_omnihot1_file(&shm_path, offset, max).unwrap();
            assert_eq!(snap.header.cycle, Some(cycle));
            assert_eq!(snap.header.module_count, Some(1));
            assert_eq!(snap.payload_json["cycle"], cycle);
            assert_eq!(snap.payload_json["producer"], "overwrite_test");
            // The header carries the SHA-256 that the reader recomputed.
            assert_eq!(snap.header.payload_sha256.as_deref(), Some(snap.payload_sha256.as_str()));
            assert_eq!(snap.header.encoding.as_deref(), Some("gzip+json"));
        }

        // Region grows to offset + max, zeros before the frame.
        let len = std::fs::metadata(&shm_path).unwrap().len() as usize;
        assert_eq!(len, offset + max);
        assert!(read_omnihot1_file(&shm_path, 0, max).is_err());

        let _ = std::fs::remove_file(&shm_path);
    }

    #[test]
    fn test_read_omnihot1_file_rejects_missing_and_short_regions() {
        let missing = std::env::temp_dir().join(format!(
            "omnihot1_missing_test_{}.shm",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&missing);
        assert!(read_omnihot1_file(&missing, 0, 4096).is_err());

        let short = std::env::temp_dir().join(format!(
            "omnihot1_short_test_{}.shm",
            std::process::id()
        ));
        std::fs::write(&short, b"OMNIHOT1").unwrap();
        assert!(matches!(
            read_omnihot1_file(&short, 0, 4096),
            Err(ShmReadError::TooShort)
        ));
        // Valid magic but a bogus header length must be rejected, not parsed.
        std::fs::write(&short, b"OMNIHOT1-too-short").unwrap();
        assert!(matches!(
            read_omnihot1_file(&short, 0, 4096),
            Err(ShmReadError::InvalidLength)
        ));
        let _ = std::fs::remove_file(&short);
    }
}

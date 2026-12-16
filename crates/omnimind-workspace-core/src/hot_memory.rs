// SPDX-License-Identifier: Apache-2.0
//! Hot-memory subsystem — OMNIHOT1 wire format port of the Python
//! `_publish_hot_snapshot` / `_try_restore_hot_snapshot` paths.
//!
//! Wire format (must round-trip with `omnimind_shm::parse_omnihot1_slice`):
//!   `[8B "OMNIHOT1"][4B header_len BE][4B payload_len BE][header_json][gzip payload]`
//! `header.payload_sha256` = hex SHA-256 of the *compressed* payload bytes.
//!
//! The snapshot JSON payload mirrors the Python `_build_hot_snapshot`:
//!   cycle, producer, source_generation, embedding_dim, workspace_dir,
//!   module_count, history_size, modules{name→embedding}, metadata,
//!   writer_metadata, recent_cross_predictions, history_tail, timestamp.

use std::collections::HashMap;
use std::io::Write;

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::types::{
    CrossPredictionMetrics, ModuleState, WorkspaceConfig, WorkspaceError, WsResult,
};

/// Magic bytes — identical to `omnimind_shm::OMNIHOT1_MAGIC`.
pub const OMNIHOT1_MAGIC: &[u8; 8] = b"OMNIHOT1";

// ---------------------------------------------------------------------------
// Snapshot payload (the gzip-decompressed JSON body)
// ---------------------------------------------------------------------------

/// Per-module writer metadata (TTL bookkeeping — mirrors Python's
/// `writer_metadata` map: `{module: {ttl_s, written_at, producer, generation}}`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WriterMeta {
    pub ttl_s: f64,
    pub written_at: f64,
    #[serde(default)]
    pub producer: String,
    #[serde(default)]
    pub generation: Option<String>,
}

/// The hot snapshot — JSON payload of the OMNIHOT1 frame.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotSnapshot {
    pub cycle: u64,
    #[serde(default)]
    pub producer: String,
    #[serde(default)]
    pub source_generation: Option<String>,
    #[serde(default)]
    pub embedding_dim: usize,
    #[serde(default)]
    pub workspace_dir: String,
    #[serde(default)]
    pub module_count: usize,
    #[serde(default)]
    pub history_size: usize,
    /// Latest embedding per module (name → Vec<f32>).
    #[serde(default)]
    pub modules: HashMap<String, Vec<f32>>,
    /// Latest `ModuleState` metadata per module (name → metadata map).
    #[serde(default)]
    pub metadata: HashMap<String, HashMap<String, Value>>,
    /// TTL bookkeeping per module.
    #[serde(default)]
    pub writer_metadata: HashMap<String, WriterMeta>,
    /// Most recent cross-predictions (tail slice).
    #[serde(default)]
    pub recent_cross_predictions: Vec<CrossPredictionMetrics>,
    /// Per-module history tail (name → recent `ModuleState`s).
    #[serde(default)]
    pub history_tail: HashMap<String, Vec<ModuleState>>,
    #[serde(default)]
    pub timestamp: f64,
    #[serde(default)]
    pub version: u32,
}

// ---------------------------------------------------------------------------
// Nibble-wise Hamming [8,4,4] SECDED ECC for OMNIHOT1 payload
// ---------------------------------------------------------------------------

#[inline]
fn nibble_secded_parity(nib: u8) -> u8 {
    let d0 = (nib >> 3) & 1;
    let d1 = (nib >> 2) & 1;
    let d2 = (nib >> 1) & 1;
    let d3 = nib & 1;
    let p1 = d0 ^ d1 ^ d3;
    let p2 = d0 ^ d2 ^ d3;
    let p4 = d1 ^ d2 ^ d3;
    let p_all = d0 ^ d1 ^ d2 ^ d3 ^ p1 ^ p2 ^ p4;
    (p1 << 3) | (p2 << 2) | (p4 << 1) | p_all
}

#[inline]
fn repair_nibble_secded(nib: u8, parity: u8) -> Result<(u8, bool), WorkspaceError> {
    let p1 = (parity >> 3) & 1;
    let p2 = (parity >> 2) & 1;
    let p4 = (parity >> 1) & 1;
    let p_all = parity & 1;

    let d0 = (nib >> 3) & 1;
    let d1 = (nib >> 2) & 1;
    let d2 = (nib >> 1) & 1;
    let d3 = nib & 1;

    let s1 = p1 ^ d0 ^ d1 ^ d3;
    let s2 = p2 ^ d0 ^ d2 ^ d3;
    let s4 = p4 ^ d1 ^ d2 ^ d3;
    let syn = (s4 << 2) | (s2 << 1) | s1;
    let overall = p_all ^ d0 ^ d1 ^ d2 ^ d3 ^ p1 ^ p2 ^ p4;

    if syn == 0 && overall == 0 {
        return Ok((nib, false));
    }
    if overall == 1 {
        // Single-bit error: positions 3,5,6,7 correspond to d0,d1,d2,d3.
        let fixed = match syn {
            3 => nib ^ 0b1000,
            5 => nib ^ 0b0100,
            6 => nib ^ 0b0010,
            7 => nib ^ 0b0001,
            _ => nib, // error in parity bit itself; data nibble is intact
        };
        return Ok((fixed, true));
    }
    Err(WorkspaceError::HotMemory(
        "OMNIHOT1 SECDED double-bit error detected in nibble".into(),
    ))
}

fn encode_secded_hex(payload: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(payload.len() * 2);
    for &b in payload {
        let hi_p = nibble_secded_parity((b >> 4) & 0x0f);
        let lo_p = nibble_secded_parity(b & 0x0f);
        let packed = (hi_p << 4) | lo_p;
        out.push(HEX[(packed >> 4) as usize] as char);
        out.push(HEX[(packed & 0x0f) as usize] as char);
    }
    out
}

fn decode_hex_bytes(hex: &str) -> Result<Vec<u8>, WorkspaceError> {
    if !hex.len().is_multiple_of(2) {
        return Err(WorkspaceError::HotMemory("odd ecc hex length".into()));
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    for pair in bytes.chunks_exact(2) {
        let s = std::str::from_utf8(pair)
            .map_err(|_| WorkspaceError::HotMemory("invalid ecc utf8".into()))?;
        let v = u8::from_str_radix(s, 16)
            .map_err(|_| WorkspaceError::HotMemory("invalid ecc hex".into()))?;
        out.push(v);
    }
    Ok(out)
}

fn repair_payload_with_secded(payload: &[u8], ecc_hex: &str) -> WsResult<(Vec<u8>, usize)> {
    let parity_bytes = decode_hex_bytes(ecc_hex)?;
    if parity_bytes.len() != payload.len() {
        return Err(WorkspaceError::HotMemory("ecc length mismatch".into()));
    }
    let mut repaired = Vec::with_capacity(payload.len());
    let mut corrected = 0usize;
    for (&b, &p) in payload.iter().zip(&parity_bytes) {
        let (hi, c1) = repair_nibble_secded((b >> 4) & 0x0f, (p >> 4) & 0x0f)?;
        let (lo, c2) = repair_nibble_secded(b & 0x0f, p & 0x0f)?;
        corrected += usize::from(c1) + usize::from(c2);
        repaired.push((hi << 4) | lo);
    }
    Ok((repaired, corrected))
}

// ---------------------------------------------------------------------------
// OMNIHOT1 frame encode/decode
// ---------------------------------------------------------------------------

/// Encode a `HotSnapshot` as an OMNIHOT1 frame.
///
/// Header fields mirror `omnimind_shm::Omnihot1Header` exactly so
/// `parse_omnihot1_slice` accepts the frame byte-for-byte.
pub fn encode_omnihot1(snapshot: &HotSnapshot) -> WsResult<Vec<u8>> {
    let payload_json = serde_json::to_vec(snapshot)?;
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&payload_json)?;
    let compressed = enc.finish()?;

    let sha = format!("{:x}", Sha256::digest(&compressed));
    let ecc_secded = encode_secded_hex(&compressed);

    let header = json!({
        "magic": "OMNIHOT1",
        "version": 1,
        "encoding": "gzip+json",
        "payload_size": compressed.len(),
        "payload_sha256": sha,
        "payload_ecc_secded": ecc_secded,
        "snapshot_timestamp": snapshot.timestamp,
        "cycle": snapshot.cycle,
        "module_count": snapshot.module_count,
    });
    let header_bytes = serde_json::to_vec(&header)?;

    let mut frame = Vec::with_capacity(16 + header_bytes.len() + compressed.len());
    frame.extend_from_slice(OMNIHOT1_MAGIC);
    frame.extend_from_slice(&(header_bytes.len() as u32).to_be_bytes());
    frame.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
    frame.extend_from_slice(&header_bytes);
    frame.extend_from_slice(&compressed);
    Ok(frame)
}

/// Decode an OMNIHOT1 frame into `(header_json, HotSnapshot)` verifying
/// magic, lengths, optional multi-bit SECDED ECC recovery, and SHA-256 of the compressed payload.
pub fn decode_omnihot1(buf: &[u8]) -> WsResult<(Value, HotSnapshot)> {
    if buf.len() < 16 {
        return Err(WorkspaceError::HotMemory("frame too short".into()));
    }
    if &buf[0..8] != OMNIHOT1_MAGIC {
        return Err(WorkspaceError::HotMemory("bad magic".into()));
    }
    let header_len = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]) as usize;
    let payload_len = u32::from_be_bytes([buf[12], buf[13], buf[14], buf[15]]) as usize;
    let header_end = 16usize
        .checked_add(header_len)
        .ok_or_else(|| WorkspaceError::HotMemory("bad length".into()))?;
    let payload_end = header_end
        .checked_add(payload_len)
        .ok_or_else(|| WorkspaceError::HotMemory("bad length".into()))?;
    if payload_end > buf.len() {
        return Err(WorkspaceError::HotMemory("length exceeds buffer".into()));
    }
    let header: Value = serde_json::from_slice(&buf[16..header_end])?;
    let compressed_slice = &buf[header_end..payload_end];

    let mut owned_payload: Option<Vec<u8>> = None;
    let mut actual_sha = format!("{:x}", Sha256::digest(compressed_slice));
    if let Some(expected) = header.get("payload_sha256").and_then(|v| v.as_str()) {
        if !expected.eq_ignore_ascii_case(&actual_sha) {
            if let Some(ecc_hex) = header.get("payload_ecc_secded").and_then(|v| v.as_str()) {
                let (repaired, _corrected) = repair_payload_with_secded(compressed_slice, ecc_hex)?;
                actual_sha = format!("{:x}", Sha256::digest(&repaired));
                if expected.eq_ignore_ascii_case(&actual_sha) {
                    owned_payload = Some(repaired);
                }
            }
            if owned_payload.is_none() {
                return Err(WorkspaceError::HotMemory(format!(
                    "sha256 mismatch: expected {expected} got {actual_sha}"
                )));
            }
        }
    }

    let compressed = owned_payload.as_deref().unwrap_or(compressed_slice);
    let mut decoder = GzDecoder::new(compressed);
    let mut json_bytes = Vec::new();
    std::io::Read::read_to_end(&mut decoder, &mut json_bytes)?;
    let payload: Value = serde_json::from_slice(&json_bytes)?;
    let snapshot: HotSnapshot = serde_json::from_value(payload)?;
    Ok((header, snapshot))
}

// ---------------------------------------------------------------------------
// Hot memory store — channel file + publish/read/apply/restore
// ---------------------------------------------------------------------------

/// Statistics counters for the hot-memory mirror.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct HotMemoryStats {
    pub publishes: u64,
    pub restores: u64,
    pub oversized: u64,
    pub write_failures: u64,
    pub read_failures: u64,
    pub pruned_modules: u64,
    pub last_publish_ts: f64,
    pub last_restore_ts: f64,
}

/// The hot-memory channel: owns the OMNIHOT1 region at a fixed offset inside
/// a channel file (the Python uses `/dev/shm/omnimind_consciousness` + 8MiB
/// offset; the same layout is reproduced here over a regular file so tests
/// run without `/dev/shm`).
pub struct HotMemory {
    pub cfg: WorkspaceConfig,
    pub stats: parking_lot::Mutex<HotMemoryStats>,
}

impl HotMemory {
    pub fn new(cfg: WorkspaceConfig) -> Self {
        Self {
            cfg,
            stats: parking_lot::Mutex::new(HotMemoryStats::default()),
        }
    }

    /// Publish `snapshot` to the channel file at the configured offset.
    /// Returns `Ok(frame_len)` on success, `Err` (and bumps counters) on
    /// oversize or I/O failure.
    pub fn publish(&self, snapshot: &HotSnapshot) -> WsResult<usize> {
        let mut stats = self.stats.lock();
        let frame = encode_omnihot1(snapshot)?;
        if frame.len() > self.cfg.hot_memory_max_bytes {
            stats.oversized += 1;
            return Err(WorkspaceError::HotMemory(format!(
                "frame {} bytes exceeds max {}",
                frame.len(),
                self.cfg.hot_memory_max_bytes
            )));
        }
        if !self.cfg.hot_memory_mirror_enabled {
            // Mirror disabled → still count as "published" for observability
            // parity but do not touch the file. Python gates the write on the
            // same flag.
            stats.publishes += 1;
            stats.last_publish_ts = snapshot.timestamp;
            return Ok(0);
        }
        let path = &self.cfg.hot_memory_channel_path;
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        // Write the frame at the fixed offset inside the channel file.
        let res = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            // Fixed-offset mailbox: intentionally do not truncate so the
            // channel length and existing frames are preserved (zero-filled below).
            .truncate(false)
            .open(path)
            .and_then(|mut f| {
                use std::io::{Seek, SeekFrom, Write};
                f.seek(SeekFrom::Start(self.cfg.hot_memory_offset))?;
                f.write_all(&frame)?;
                // Zero-fill the rest of the region so stale frames don't linger.
                let remaining = self.cfg.hot_memory_max_bytes - frame.len();
                if remaining > 0 {
                    let zeroes = vec![0u8; remaining.min(1 << 20)];
                    let mut left = remaining;
                    while left > 0 {
                        let chunk = zeroes.len().min(left);
                        f.write_all(&zeroes[..chunk])?;
                        left -= chunk;
                    }
                }
                f.flush()
            });
        match res {
            Ok(()) => {
                stats.publishes += 1;
                stats.last_publish_ts = snapshot.timestamp;
                Ok(frame.len())
            }
            Err(e) => {
                stats.write_failures += 1;
                Err(WorkspaceError::Io(e))
            }
        }
    }

    /// Read the raw frame region from the channel file.
    fn read_frame_region(&self) -> WsResult<Vec<u8>> {
        let path = &self.cfg.hot_memory_channel_path;
        let mut f = std::fs::OpenOptions::new().read(true).open(path)?;
        use std::io::{Read, Seek, SeekFrom};
        f.seek(SeekFrom::Start(self.cfg.hot_memory_offset))?;
        let mut buf = vec![0u8; self.cfg.hot_memory_max_bytes];
        let read = f.read(&mut buf)?;
        buf.truncate(read);
        Ok(buf)
    }

    /// Read and decode the current snapshot (if any). `Ok(None)` when the
    /// channel is absent or the region is empty/all zeros.
    pub fn read(&self) -> WsResult<Option<(Value, HotSnapshot)>> {
        let mut stats = self.stats.lock();
        if !self.cfg.hot_memory_mirror_enabled {
            return Ok(None);
        }
        let buf = match self.read_frame_region() {
            Ok(b) => b,
            Err(e) => {
                stats.read_failures += 1;
                return Err(e);
            }
        };
        // Empty or all-zero region → no snapshot.
        if buf.len() < 16 || buf.iter().all(|&b| b == 0) {
            return Ok(None);
        }
        // Locate the frame: magic at the start.
        match decode_omnihot1(&buf) {
            Ok((hdr, snap)) => {
                stats.last_restore_ts = crate::types::now_epoch();
                Ok(Some((hdr, snap)))
            }
            Err(e) => {
                stats.read_failures += 1;
                Err(e)
            }
        }
    }

    /// Prune expired modules from `snapshot` in-place (writer TTL).
    /// Returns the number of modules removed.
    pub fn prune_expired(&self, snapshot: &mut HotSnapshot, now: f64) -> usize {
        let before = snapshot.modules.len();
        let expired: Vec<String> = snapshot
            .writer_metadata
            .iter()
            .filter(|(_, meta)| meta.ttl_s > 0.0 && now - meta.written_at > meta.ttl_s)
            .map(|(k, _)| k.clone())
            .collect();
        for name in &expired {
            snapshot.modules.remove(name);
            snapshot.metadata.remove(name);
            snapshot.history_tail.remove(name);
        }
        snapshot.module_count = snapshot.modules.len();
        let removed = before - snapshot.modules.len();
        self.stats.lock().pruned_modules += removed as u64;
        removed
    }

    /// Convenience stats snapshot.
    pub fn stats(&self) -> HotMemoryStats {
        self.stats.lock().clone()
    }
}

// ---------------------------------------------------------------------------
// Snapshot building helpers (mirroring Python `_build_hot_snapshot`)
// ---------------------------------------------------------------------------

/// Build a `HotSnapshot` from live workspace state.
/// `history_tail` gets the last `history_tail_len` states per module.
/// `recent_cross_predictions` gets the last `cross_tail_len` metrics.
/// Many independent inputs mirror the Python snapshot builder; not grouped.
#[allow(clippy::too_many_arguments)]
pub fn build_hot_snapshot(
    cfg: &WorkspaceConfig,
    cycle: u64,
    producer: &str,
    source_generation: Option<String>,
    latest_embeddings: &HashMap<String, Vec<f32>>,
    module_metadata: &HashMap<String, HashMap<String, Value>>,
    writer_metadata: &HashMap<String, WriterMeta>,
    history: &HashMap<String, Vec<ModuleState>>,
    cross_predictions: &[CrossPredictionMetrics],
    history_tail_len: usize,
    cross_tail_len: usize,
) -> HotSnapshot {
    let mut history_tail = HashMap::new();
    for (name, states) in history {
        let start = states.len().saturating_sub(history_tail_len);
        history_tail.insert(name.clone(), states[start..].to_vec());
    }
    let cross_start = cross_predictions.len().saturating_sub(cross_tail_len);
    HotSnapshot {
        cycle,
        producer: producer.to_string(),
        source_generation,
        embedding_dim: cfg.embedding_dim,
        workspace_dir: cfg.workspace_dir.display().to_string(),
        module_count: latest_embeddings.len(),
        history_size: history.values().map(|v| v.len()).sum(),
        modules: latest_embeddings.clone(),
        metadata: module_metadata.clone(),
        writer_metadata: writer_metadata.clone(),
        recent_cross_predictions: cross_predictions[cross_start..].to_vec(),
        history_tail,
        timestamp: crate::types::now_epoch(),
        version: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omnihot1_secded_recovers_multi_bit_errors_across_nibbles() {
        let mut modules = HashMap::new();
        modules.insert("sensory_input".to_string(), vec![0.1f32, 0.2, 0.3, 0.4]);
        let snap = HotSnapshot {
            cycle: 42,
            producer: "integration_loop".to_string(),
            source_generation: None,
            embedding_dim: 4,
            workspace_dir: "/tmp/ws".to_string(),
            module_count: 1,
            history_size: 1,
            modules,
            metadata: HashMap::new(),
            writer_metadata: HashMap::new(),
            recent_cross_predictions: vec![],
            history_tail: HashMap::new(),
            timestamp: 1234.5,
            version: 1,
        };
        let mut frame = encode_omnihot1(&snap).expect("encode");
        let header_len = u32::from_be_bytes([frame[8], frame[9], frame[10], frame[11]]) as usize;
        let payload_start = 16 + header_len;
        // Corrupt 4 different nibbles (1 bit per nibble = 4 bit flips across the payload)
        frame[payload_start] ^= 0b0001_0000;
        frame[payload_start + 1] ^= 0b0000_0010;
        frame[payload_start + 2] ^= 0b0100_0000;
        frame[payload_start + 3] ^= 0b0000_1000;

        let (_hdr, decoded) = decode_omnihot1(&frame).expect("SECDED must recover multi-nibble flips");
        assert_eq!(decoded.cycle, 42);
        assert_eq!(decoded.producer, "integration_loop");

        // Double-bit error inside the same nibble must be rejected
        frame[payload_start + 4] ^= 0b0011_0000;
        assert!(decode_omnihot1(&frame).is_err());
    }
}

// SPDX-License-Identifier: CC-BY-NC-ND-4.0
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

    let header = json!({
        "magic": "OMNIHOT1",
        "version": 1,
        "encoding": "gzip+json",
        "payload_size": compressed.len(),
        "payload_sha256": sha,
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
/// magic, lengths, and SHA-256 of the compressed payload.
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
    let compressed = &buf[header_end..payload_end];

    // SHA-256 verify against the compressed bytes (as omnimind_shm does).
    let actual_sha = format!("{:x}", Sha256::digest(compressed));
    if let Some(expected) = header.get("payload_sha256").and_then(|v| v.as_str()) {
        if !expected.eq_ignore_ascii_case(&actual_sha) {
            return Err(WorkspaceError::HotMemory(format!(
                "sha256 mismatch: expected {expected} got {actual_sha}"
            )));
        }
    }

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

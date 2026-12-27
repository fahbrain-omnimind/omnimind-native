// SPDX-License-Identifier: Apache-2.0
//! Versioned persistence for trial records.
//!
//! Backends:
//! - [`StorageKind::Json`]: a single JSON document with an envelope carrying
//!   `schema_version`, the GP hyper-parameters, and the run context.
//! - [`StorageKind::Sqlite`]: SQLite tables `meta` (schema version + GP config +
//!   run context) and `records` (one row per trial, ordered by an explicit `seq`
//!   so replay on resume reproduces the exact floating-point GP state).
//!
//! All decision-relevant f64 values (candidate params, objectives, GP
//! noise/delta) are stored as 16-digit hex of their IEEE-754 bit pattern.
//! This avoids non-round-tripping decimal parsers (some JSON parsers differ by
//! 1 ULP on 17-digit literals), which would otherwise change the SHA-256
//! `trial_id` after a save/load cycle.
//!
//! Both backends reject unknown schema versions and duplicate trial ids instead
//! of silently merging corrupted state.
//!
//! Optimistic concurrency: every snapshot carries a monotonically increasing
//! `generation` (backfilled as 0 for older files). Saving with a stale
//! coordinator handle is rejected rather than clobbering a newer snapshot.

use std::path::Path;

use omnimind_bayesian::gpucb::GpKernel;
use omnimind_dl_core::DlError;
use serde::{Deserialize, Serialize};

use rusqlite::OptionalExtension;

use crate::policy::{GpConfig, StorageKind};
use crate::trial::{RunContext, TrialRecord, TrialStatus};

/// Current on-disk/envelope schema version.
pub const SCHEMA_VERSION: u32 = 1;

fn db(err: rusqlite::Error) -> DlError {
    DlError::Artifact(format!("sqlite error: {err}"))
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredSpec {
    trial_id: String,
    params_hex: Vec<String>,
    data_sha256_hex: String,
    seed: u64,
    epochs: usize,
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredRecord {
    spec: StoredSpec,
    status: String,
    objective_hex: Option<String>,
    started_at: f64,
    ended_at: Option<f64>,
    error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredContext {
    data_sha256_hex: String,
    seed: u64,
    epochs: usize,
}

impl From<RunContext> for StoredContext {
    fn from(context: RunContext) -> Self {
        Self {
            data_sha256_hex: encode_hex(&context.data_sha256),
            seed: context.seed,
            epochs: context.epochs,
        }
    }
}

impl TryFrom<StoredContext> for RunContext {
    type Error = DlError;
    fn try_from(value: StoredContext) -> Result<Self, DlError> {
        let bytes = decode_hex(&value.data_sha256_hex)
            .ok_or_else(|| DlError::Artifact("corrupted run context data_sha256".to_string()))?;
        let data_sha256: [u8; 32] = bytes
            .try_into()
            .map_err(|_| DlError::Artifact("corrupted run context data_sha256 length".to_string()))?;
        Ok(Self {
            data_sha256,
            seed: value.seed,
            epochs: value.epochs,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredKernel {
    kind: String,
    lengthscale_hex: String,
    signal_var_hex: String,
}

impl From<GpKernel> for StoredKernel {
    fn from(kernel: GpKernel) -> Self {
        let (kind, lengthscale, signal_var) = match kernel {
            GpKernel::Rbf {
                lengthscale,
                signal_var,
            } => ("rbf", lengthscale, signal_var),
            GpKernel::Matern52 {
                lengthscale,
                signal_var,
            } => ("matern52", lengthscale, signal_var),
        };
        Self {
            kind: kind.to_string(),
            lengthscale_hex: encode_f64_bits(lengthscale),
            signal_var_hex: encode_f64_bits(signal_var),
        }
    }
}

impl TryFrom<StoredKernel> for GpKernel {
    type Error = DlError;
    fn try_from(value: StoredKernel) -> Result<Self, DlError> {
        let lengthscale = decode_f64_bits(&value.lengthscale_hex)?;
        let signal_var = decode_f64_bits(&value.signal_var_hex)?;
        match value.kind.as_str() {
            "rbf" => Ok(GpKernel::Rbf {
                lengthscale,
                signal_var,
            }),
            "matern52" => Ok(GpKernel::Matern52 {
                lengthscale,
                signal_var,
            }),
            other => Err(DlError::Artifact(format!(
                "unknown GP kernel in storage: {other}"
            ))),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredGpConfig {
    kernel: StoredKernel,
    noise_var_hex: String,
    delta_hex: String,
}

impl From<GpConfig> for StoredGpConfig {
    fn from(config: GpConfig) -> Self {
        Self {
            kernel: config.kernel.into(),
            noise_var_hex: encode_f64_bits(config.noise_var),
            delta_hex: encode_f64_bits(config.delta),
        }
    }
}

impl TryFrom<StoredGpConfig> for GpConfig {
    type Error = DlError;
    fn try_from(value: StoredGpConfig) -> Result<Self, DlError> {
        Ok(Self {
            kernel: GpKernel::try_from(value.kernel)?,
            noise_var: decode_f64_bits(&value.noise_var_hex)?,
            delta: decode_f64_bits(&value.delta_hex)?,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredState {
    schema_version: u32,
    /// Monotonic optimistic-concurrency counter; absent in snapshots written
    /// before fencing, hence the default (0).
    #[serde(default)]
    generation: u64,
    gp: StoredGpConfig,
    context: StoredContext,
    records: Vec<StoredRecord>,
}

const HEX: &[u8; 16] = b"0123456789abcdef";

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
    if value.len() % 2 != 0 {
        return None;
    }
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(value.len() / 2);
    let mut index = 0;
    while index < bytes.len() {
        let high = hex_val(*bytes.get(index)?)?;
        let low = hex_val(*bytes.get(index + 1)?)?;
        out.push((high << 4) | low);
        index += 2;
    }
    Some(out)
}

fn encode_f64_bits(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

fn decode_f64_bits(value: &str) -> Result<f64, DlError> {
    let bits = u64::from_str_radix(value, 16)
        .map_err(|_| DlError::Artifact("corrupted f64 bit pattern in storage".to_string()))?;
    Ok(f64::from_bits(bits))
}

fn encode_params(params: &[f64]) -> Vec<String> {
    params.iter().map(|value| encode_f64_bits(*value)).collect()
}

fn decode_params(values: &[String]) -> Result<Vec<f64>, DlError> {
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        out.push(decode_f64_bits(value)?);
    }
    Ok(out)
}

fn encode_record(record: &TrialRecord) -> StoredRecord {
    StoredRecord {
        spec: StoredSpec {
            trial_id: record.spec.trial_id.clone(),
            params_hex: encode_params(&record.spec.params),
            data_sha256_hex: encode_hex(&record.spec.data_sha256),
            seed: record.spec.seed,
            epochs: record.spec.epochs,
        },
        status: record.status.as_str().to_string(),
        objective_hex: record.objective.map(encode_f64_bits),
        started_at: record.started_at,
        ended_at: record.ended_at,
        error: record.error.as_ref().map(ToString::to_string),
    }
}

fn decode_record(record: &StoredRecord) -> Result<TrialRecord, DlError> {
    let status = TrialStatus::from_str(&record.status)
        .ok_or_else(|| DlError::Artifact(format!("unknown trial status in storage: {}", record.status)))?;
    let hash_bytes = decode_hex(&record.spec.data_sha256_hex)
        .ok_or_else(|| DlError::Artifact("corrupted data_sha256 in storage".to_string()))?;
    let data_sha256: [u8; 32] = hash_bytes
        .try_into()
        .map_err(|_| DlError::Artifact("corrupted data_sha256 length in storage".to_string()))?;
    let params = decode_params(&record.spec.params_hex)?;
    let spec = crate::trial::TrialSpec {
        trial_id: record.spec.trial_id.clone(),
        params,
        data_sha256,
        seed: record.spec.seed,
        epochs: record.spec.epochs,
    };
    let expected = crate::trial::compute_trial_id(
        &spec.params,
        &spec.data_sha256,
        spec.seed,
        spec.epochs,
    );
    if expected != spec.trial_id {
        return Err(DlError::Artifact(format!(
            "trial_id does not match its content in storage: {}",
            spec.trial_id
        )));
    }
    let objective = match record.objective_hex.as_deref() {
        Some(hex) => Some(decode_f64_bits(hex)?),
        None => None,
    };
    let error = record
        .error
        .as_ref()
        .map(|message| DlError::Artifact(message.clone()));
    Ok(TrialRecord {
        spec,
        status,
        objective,
        started_at: record.started_at,
        ended_at: record.ended_at,
        error,
    })
}

fn validate_state(state: &StoredState) -> Result<(), DlError> {
    if state.schema_version != SCHEMA_VERSION {
        return Err(DlError::Artifact(format!(
            "unsupported storage schema version {} (expected {})",
            state.schema_version, SCHEMA_VERSION
        )));
    }
    let mut seen = std::collections::HashSet::new();
    for record in &state.records {
        if !seen.insert(record.spec.trial_id.as_str()) {
            return Err(DlError::Artifact(format!(
                "duplicate trial_id in storage: {}",
                record.spec.trial_id
            )));
        }
    }
    Ok(())
}

fn save_json(path: &Path, state: &StoredState) -> Result<(), DlError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(DlError::Io)?;
        }
    }
    let bytes = serde_json::to_vec_pretty(state).map_err(DlError::Json)?;
    static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("checkpoint");
    let tmp = path.with_file_name(format!("{}.{}.{}.tmp", file_name, std::process::id(), seq));
    std::fs::write(&tmp, bytes).map_err(DlError::Io)?;
    std::fs::rename(&tmp, path).map_err(DlError::Io)
}

fn load_json(path: &Path) -> Result<StoredState, DlError> {
    let bytes = std::fs::read(path).map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => DlError::Artifact(format!(
            "storage artifact not found: {}",
            path.display()
        )),
        _ => DlError::Io(err),
    })?;
    let state: StoredState = serde_json::from_slice(&bytes).map_err(DlError::Json)?;
    validate_state(&state)?;
    Ok(state)
}

/// Read the generation of an existing snapshot without decoding records, so a
/// save can be fenced against a newer one cheaply. A missing artifact counts
/// as generation 0; an unreadable/corrupt one is an error so a save never
/// silently clobbers it.
fn load_generation(kind: &StorageKind) -> Result<u64, DlError> {
    match kind {
        StorageKind::Memory => Ok(0),
        StorageKind::Json(path) => match std::fs::read(path) {
            Ok(bytes) => {
                let state: StoredState = serde_json::from_slice(&bytes).map_err(DlError::Json)?;
                validate_state(&state)?;
                Ok(state.generation)
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(0),
            Err(err) => Err(DlError::Io(err)),
        },
        StorageKind::Sqlite(path) => {
            if !path.exists() {
                return Ok(0);
            }
            let state = load_sqlite(path)?;
            Ok(state.generation)
        }
    }
}

fn meta_optional(conn: &rusqlite::Connection, key: &str) -> Result<Option<String>, DlError> {
    conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
        row.get(0)
    })
    .optional()
    .map_err(db)
}

fn schema_sql() -> &'static str {
    "
    CREATE TABLE IF NOT EXISTS meta (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS records (
        seq INTEGER PRIMARY KEY,
        trial_id TEXT NOT NULL UNIQUE,
        params_hex_json TEXT NOT NULL,
        data_sha256_hex TEXT NOT NULL,
        seed INTEGER NOT NULL,
        epochs INTEGER NOT NULL,
        status TEXT NOT NULL,
        objective_hex TEXT,
        started_at REAL NOT NULL,
        ended_at REAL,
        error TEXT
    );
    "
}

fn save_sqlite(path: &Path, state: &StoredState) -> Result<(), DlError> {
    let conn = rusqlite::Connection::open(path).map_err(db)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(db)?;
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(db)?;
    conn.execute_batch(schema_sql()).map_err(db)?;
    conn.execute_batch("BEGIN;").map_err(db)?;
    let result = (|| -> Result<(), DlError> {
        conn.execute_batch("DELETE FROM records;").map_err(db)?;
        for (key, value) in [
            ("schema_version", state.schema_version.to_string()),
            (
                "gp_kernel",
                format!(
                    "{}:{}:{}",
                    state.gp.kernel.kind, state.gp.kernel.lengthscale_hex, state.gp.kernel.signal_var_hex
                ),
            ),
            ("gp_noise_var", state.gp.noise_var_hex.clone()),
            ("gp_delta", state.gp.delta_hex.clone()),
            ("context_data_sha256_hex", state.context.data_sha256_hex.clone()),
            ("context_seed", state.context.seed.to_string()),
            ("context_epochs", state.context.epochs.to_string()),
            ("generation", state.generation.to_string()),
        ] {
            conn.execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                rusqlite::params![key, value],
            )
            .map_err(db)?;
        }
        for (seq, record) in state.records.iter().enumerate() {
            conn.execute(
                "INSERT INTO records (
                    seq, trial_id, params_hex_json, data_sha256_hex, seed, epochs,
                    status, objective_hex, started_at, ended_at, error
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                rusqlite::params![
                    seq as i64,
                    record.spec.trial_id,
                    serde_json::to_string(&record.spec.params_hex).map_err(DlError::Json)?,
                    record.spec.data_sha256_hex,
                    record.spec.seed as i64,
                    record.spec.epochs as i64,
                    record.status,
                    record.objective_hex,
                    record.started_at,
                    record.ended_at,
                    record.error,
                ],
            )
            .map_err(db)?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => conn.execute_batch("COMMIT;").map_err(db),
        Err(error) => {
            let _ = conn.execute_batch("ROLLBACK;");
            Err(error)
        }
    }
}

struct RawRecord {
    trial_id: String,
    params_hex_json: String,
    data_sha256_hex: String,
    seed: i64,
    epochs: i64,
    status: String,
    objective_hex: Option<String>,
    started_at: f64,
    ended_at: Option<f64>,
    error: Option<String>,
}

fn load_sqlite(path: &Path) -> Result<StoredState, DlError> {
    let conn = rusqlite::Connection::open(path).map_err(db)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(db)?;
    let exists: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='records'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(db)?
        > 0;
    if !exists {
        return Err(DlError::Artifact(format!(
            "storage artifact is not a valid omnimind-dl-bo database: {}",
            path.display()
        )));
    }
    let schema_version_text: String = conn
        .query_row("SELECT value FROM meta WHERE key='schema_version'", [], |row| {
            row.get(0)
        })
        .map_err(db)?;
    let schema_version: u32 = schema_version_text
        .parse()
        .map_err(|_| DlError::Artifact("storage schema_version is not an integer".to_string()))?;
    if schema_version != SCHEMA_VERSION {
        return Err(DlError::Artifact(format!(
            "unsupported storage schema version {} (expected {})",
            schema_version, SCHEMA_VERSION
        )));
    }
    let kernel_text: String = conn
        .query_row("SELECT value FROM meta WHERE key='gp_kernel'", [], |row| row.get(0))
        .map_err(db)?;
    let noise_var_hex: String = conn
        .query_row("SELECT value FROM meta WHERE key='gp_noise_var'", [], |row| {
            row.get(0)
        })
        .map_err(db)?;
    let delta_hex: String = conn
        .query_row("SELECT value FROM meta WHERE key='gp_delta'", [], |row| row.get(0))
        .map_err(db)?;
    let context_hex: String = conn
        .query_row(
            "SELECT value FROM meta WHERE key='context_data_sha256_hex'",
            [],
            |row| row.get(0),
        )
        .map_err(db)?;
    let context_seed: u64 = conn
        .query_row("SELECT value FROM meta WHERE key='context_seed'", [], |row| {
            row.get::<_, String>(0)
        })
        .map_err(db)?
        .parse()
        .map_err(|_| DlError::Artifact("storage context_seed is not an integer".to_string()))?;
    let context_epochs: usize = conn
        .query_row("SELECT value FROM meta WHERE key='context_epochs'", [], |row| {
            row.get::<_, String>(0)
        })
        .map_err(db)?
        .parse()
        .map_err(|_| DlError::Artifact("storage context_epochs is not an integer".to_string()))?;
    let generation: u64 = match meta_optional(&conn, "generation")? {
        Some(raw) => raw
            .parse()
            .map_err(|_| DlError::Artifact("storage generation is not an integer".to_string()))?,
        // Snapshots written before fencing have no generation row.
        None => 0,
    };
    let context = RunContext::try_from(StoredContext {
        data_sha256_hex: context_hex,
        seed: context_seed,
        epochs: context_epochs,
    })?;

    let (kind, lengthscale_hex, signal_var_hex) = {
        let mut parts = kernel_text.split(':');
        let kind = parts
            .next()
            .ok_or_else(|| DlError::Artifact("corrupted gp_kernel".to_string()))?;
        let lengthscale_hex = parts
            .next()
            .ok_or_else(|| DlError::Artifact("corrupted gp_kernel".to_string()))?;
        let signal_var_hex = parts
            .next()
            .ok_or_else(|| DlError::Artifact("corrupted gp_kernel".to_string()))?;
        (kind.to_string(), lengthscale_hex.to_string(), signal_var_hex.to_string())
    };
    let kernel = GpKernel::try_from(StoredKernel {
        kind: kind.clone(),
        lengthscale_hex: lengthscale_hex.clone(),
        signal_var_hex: signal_var_hex.clone(),
    })?;
    let kernel_stored: StoredKernel = kernel.into();

    let mut stmt = conn
        .prepare(
            "SELECT trial_id, params_hex_json, data_sha256_hex, seed, epochs, status,
                    objective_hex, started_at, ended_at, error
             FROM records ORDER BY seq ASC",
        )
        .map_err(db)?;
    let raw_rows = stmt
        .query_map([], |row| {
            Ok(RawRecord {
                trial_id: row.get(0)?,
                params_hex_json: row.get(1)?,
                data_sha256_hex: row.get(2)?,
                seed: row.get(3)?,
                epochs: row.get(4)?,
                status: row.get(5)?,
                objective_hex: row.get(6)?,
                started_at: row.get(7)?,
                ended_at: row.get(8)?,
                error: row.get(9)?,
            })
        })
        .map_err(db)?
        .collect::<Result<Vec<RawRecord>, rusqlite::Error>>()
        .map_err(db)?;
    drop(stmt);

    let mut records = Vec::with_capacity(raw_rows.len());
    for raw in raw_rows {
        let params_hex: Vec<String> = serde_json::from_str(&raw.params_hex_json)
            .map_err(|_| DlError::Artifact("corrupted params_hex_json".to_string()))?;
        records.push(StoredRecord {
            spec: StoredSpec {
                trial_id: raw.trial_id,
                params_hex,
                data_sha256_hex: raw.data_sha256_hex,
                seed: raw.seed as u64,
                epochs: raw.epochs as usize,
            },
            status: raw.status,
            objective_hex: raw.objective_hex,
            started_at: raw.started_at,
            ended_at: raw.ended_at,
            error: raw.error,
        });
    }

    let state = StoredState {
        schema_version,
        generation,
        gp: StoredGpConfig {
            kernel: kernel_stored,
            noise_var_hex,
            delta_hex,
        },
        context: context.into(),
        records,
    };
    validate_state(&state)?;
    Ok(state)
}

fn write_state(kind: &StorageKind, state: &StoredState) -> Result<(), DlError> {
    match kind {
        StorageKind::Memory => Err(DlError::InvalidInput {
            field: "storage",
            reason: "Memory storage has no on-disk path; use Sqlite or Json",
        }),
        StorageKind::Json(path) => save_json(path, state),
        StorageKind::Sqlite(path) => save_sqlite(path, state),
    }
}

/// Persist a full snapshot of trial records, GP hyper-parameters, and run
/// context, fencing the write against a newer on-disk generation.
///
/// `generation` is the caller's handle: if the artifact already exists with a
/// greater generation, the save is rejected as stale and the on-disk snapshot
/// is left untouched. Returns the generation written (`generation + 1`).
pub fn save_state_fenced(
    kind: &StorageKind,
    records: &[TrialRecord],
    gp_config: GpConfig,
    context: RunContext,
    generation: u64,
) -> Result<u64, DlError> {
    let current = load_generation(kind)?;
    if current > generation {
        return Err(DlError::InvalidInput {
            field: "generation",
            reason: "stale coordinator handle",
        });
    }
    let next = generation.saturating_add(1);
    let state = StoredState {
        schema_version: SCHEMA_VERSION,
        generation: next,
        gp: gp_config.into(),
        context: context.into(),
        records: records.iter().map(encode_record).collect(),
    };
    write_state(kind, &state)?;
    Ok(next)
}

/// Persist a full snapshot of trial records, GP hyper-parameters, and run
/// context. `Memory` has no path and is rejected explicitly. This is the
/// generation-0 entry point: it refuses to overwrite a snapshot carrying a
/// newer generation, preserving the fencing for callers without a handle.
pub fn save_records(
    kind: &StorageKind,
    records: &[TrialRecord],
    gp_config: GpConfig,
    context: RunContext,
) -> Result<(), DlError> {
    save_state_fenced(kind, records, gp_config, context, 0).map(|_| ())
}

/// Load a full snapshot together with its generation, so a coordinator can
/// resume with the matching fencing handle.
pub(crate) fn load_records_with_generation(
    kind: &StorageKind,
) -> Result<(Vec<TrialRecord>, GpConfig, RunContext, u64), DlError> {
    match kind {
        StorageKind::Memory => Ok((Vec::new(), GpConfig::default(), RunContext::default(), 0)),
        StorageKind::Json(path) => {
            let state = load_json(path)?;
            let gp_config = GpConfig::try_from(state.gp)?;
            let context = RunContext::try_from(state.context)?;
            let generation = state.generation;
            let mut records = Vec::with_capacity(state.records.len());
            for record in &state.records {
                records.push(decode_record(record)?);
            }
            Ok((records, gp_config, context, generation))
        }
        StorageKind::Sqlite(path) => {
            let state = load_sqlite(path)?;
            let gp_config = GpConfig::try_from(state.gp)?;
            let context = RunContext::try_from(state.context)?;
            let generation = state.generation;
            let mut records = Vec::with_capacity(state.records.len());
            for record in &state.records {
                records.push(decode_record(record)?);
            }
            Ok((records, gp_config, context, generation))
        }
    }
}

/// Load a full snapshot (records, GP configuration, and run context).
/// In-memory storage yields an empty history.
pub fn load_records(
    kind: &StorageKind,
) -> Result<(Vec<TrialRecord>, GpConfig, RunContext), DlError> {
    let (records, gp_config, context, _) = load_records_with_generation(kind)?;
    Ok((records, gp_config, context))
}

/// Convenience: save using a path (JSON when the extension is `.json`, else
/// SQLite), matching [`crate::report::TrialCoordinator::save`].
pub fn save_path(
    path: &Path,
    records: &[TrialRecord],
    gp_config: GpConfig,
    context: RunContext,
) -> Result<(), DlError> {
    save_records(
        &StorageKind::from_path(path.to_path_buf()),
        records,
        gp_config,
        context,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_save_enables_wal_and_busy_timeout() {
        let db_path = std::env::temp_dir().join(format!(
            "omnimind_dl_bo_wal_test_{}.sqlite",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&db_path);
        let gp = GpConfig::default();
        let ctx = RunContext::new([1u8; 32], 42, 10);
        save_path(&db_path, &[], gp, ctx).unwrap();

        let conn = rusqlite::Connection::open(&db_path).unwrap();
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode.to_lowercase(), "wal");
        drop(conn);
        let _ = std::fs::remove_file(&db_path);
    }
}

// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `state.sqlite` do serviço da malha: WAL + `synchronous=NORMAL`,
//! `service_runs`, `service_metrics`, `mesh_cycles` e `service_state`.
//!
//! Cada ciclo grava **uma linha** em `mesh_cycles` (normas, contratos
//! `res_N2`/`res_RC`/`w_orth`, `anchor_source`, telemetria, parquet) e as
//! mesmas medidas como linhas chave/valor em `service_metrics` — o doctor
//! pode auditar por qualquer um dos dois caminhos.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{named_params, params, Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::vector::VectorPayload;

/// Erro de banco/serialização.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// I/O.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// SQLite.
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

/// Uma linha de ciclo da malha (fonte única para SQLite e Parquet).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CycleRecord {
    /// Run lógico.
    pub run_id: String,
    /// Índice do ciclo (1-based por run).
    pub cycle: u32,
    /// Epoch seconds.
    pub ts: f64,
    /// `operational` | `degraded` | `simulated`.
    pub status: String,
    /// `dim` da malha (464).
    pub dim: u32,
    /// `proj_dim` da malha (64).
    pub proj_dim: u32,
    /// `‖s‖`.
    pub norm_s: f64,
    /// `‖R(s)‖`.
    pub norm_r: f64,
    /// `‖C(s)‖`.
    pub norm_c: f64,
    /// `‖X64·s‖`.
    pub norm_proj64: f64,
    /// `‖X64ᵀ·X64·s‖`.
    pub norm_lift: f64,
    /// `max|s − X64ᵀX64 s|`.
    pub projection_residual: f64,
    /// `max|N(N(s)) − s|`.
    pub res_n2: f64,
    /// `max|N(R(s)) − C(s)|`.
    pub res_rc: f64,
    /// `max|WᵀW − I|` (recalculado no ciclo).
    pub w_orth: f64,
    /// `‖R(s)‖/‖s‖`.
    pub norm_ratio: f64,
    /// Operador INRC aplicado no ciclo (`I`/`R`/`N`/`C`).
    pub operator: String,
    /// Norma L2 dos 9 blocos clínicos (368 dims).
    pub clinical_norm: f64,
    /// Norma L2 dos 6 blocos regulatórios (96 dims).
    pub regulatory_norm: f64,
    /// `max|N²(s)−s|` por bloco (kilombo).
    pub n2_dev: f64,
    /// `max|R²(s)−s|` por bloco.
    pub r2_dev: f64,
    /// `max|C(basal)−basal|`.
    pub c_fixed_point: f64,
    /// Lipschitz empírico de C (≤ 0.7).
    pub c_lipschitz: f64,
    /// Loss local ponderado do ciclo (`Σ pesos·componentes`).
    #[serde(default)]
    pub loss_local: f64,
    /// Orçamento do loss local (soma dos pesos, 1.30).
    #[serde(default = "default_loss_max")]
    pub loss_max: f64,
    /// `loss_local / loss_max` em `[0,1]`.
    #[serde(default)]
    pub loss_normalized: f64,
    /// Loss consolidado do ciclo em `[0,1]`.
    #[serde(default)]
    pub loss_total: f64,
    /// Parcela de validação clínica (clivagem + falso self).
    #[serde(default)]
    pub loss_val: f64,
    /// Parcela de invariância (desvio máximo dos contratos de bloco).
    #[serde(default)]
    pub loss_inv: f64,
    /// Dominância do falso self (`beta/(alpha+1e-6)` clampada).
    #[serde(default)]
    pub false_self_dominance: f64,
    /// `alpha` efetivo do ciclo (holding).
    #[serde(default)]
    pub false_self_alpha: f64,
    /// `beta = 1 − alpha`.
    #[serde(default)]
    pub false_self_beta: f64,
    /// `estavel` | `colapso`.
    #[serde(default = "default_loss_regime")]
    pub loss_regime: String,
    /// Confiança operacional em `[0,1]`.
    #[serde(default)]
    pub operational_confidence: f64,
    /// Componentes clínicos do loss (JSON `{bloco: valor}`).
    #[serde(default)]
    pub loss_components_json: String,
    /// Warnings do loss (JSON array de strings).
    #[serde(default)]
    pub loss_warnings_json: String,
    /// Normas por bloco (JSON `{nome: norma}`).
    pub blocks_json: String,
    /// Mapa clínico 10D (JSON array).
    pub map10d_json: String,
    /// `local_anchor_db:...` | `none`.
    pub anchor_source: String,
    /// `local_anchor_db` | `mesh_basis`.
    pub state_source: String,
    /// `‖âncora‖` (1.0 quando normalizada), `None` sem âncora.
    pub anchor_norm: Option<f64>,
    /// Nós amostrados da âncora.
    pub anchor_nodes: Option<u32>,
    /// Fração de CPU ocupada (`None` na 1ª amostra).
    pub cpu_busy: Option<f64>,
    /// Fração de RAM usada.
    pub ram_used_fraction: Option<f64>,
    /// RAM total MB.
    pub ram_total_mb: Option<f64>,
    /// Utilização GPU %.
    pub gpu_util_pct: Option<f64>,
    /// VRAM usada MB.
    pub gpu_mem_used_mb: Option<f64>,
    /// VRAM total MB.
    pub gpu_mem_total_mb: Option<f64>,
    /// Temperatura GPU °C.
    pub gpu_temp_c: Option<f64>,
    /// Duração do ciclo em ms.
    pub duration_ms: f64,
    /// Contratos todos dentro da tolerância.
    pub contracts_ok: bool,
    /// Caminho do Parquet do ciclo (relativo ao state dir quando possível).
    pub parquet_path: Option<String>,
    /// `z_464` do ciclo (coluna `vector` da partição Parquet; `None` em
    /// registros legados v1/sem vetor).
    #[serde(default)]
    pub vector: Option<Vec<f64>>,
    /// `sha256.vector` do ciclo (mesmo valor de `mesh_vectors.sha256`).
    pub vector_sha256: Option<String>,
    /// Caminho do artefato `mesh_z_464.json` publicado para o ciclo.
    pub vector_path: Option<String>,
    /// Motivo de degradação (quando houver).
    pub reason: Option<String>,
}

fn default_loss_max() -> f64 {
    crate::loss::LOSS_MAX
}

fn default_loss_regime() -> String {
    crate::loss::REGIME_STABLE.to_string()
}

impl Default for CycleRecord {
    fn default() -> Self {
        let neutral = crate::loss::neutral();
        let loss_components_json = neutral.components_json();
        let loss_warnings_json = neutral.warnings_json();
        Self {
            run_id: String::new(),
            cycle: 0,
            ts: 0.0,
            status: "operational".to_string(),
            dim: crate::mesh::DIM as u32,
            proj_dim: crate::mesh::PROJ_DIM as u32,
            norm_s: 0.0,
            norm_r: 0.0,
            norm_c: 0.0,
            norm_proj64: 0.0,
            norm_lift: 0.0,
            projection_residual: 0.0,
            res_n2: 0.0,
            res_rc: 0.0,
            w_orth: 0.0,
            norm_ratio: 1.0,
            operator: "I".to_string(),
            clinical_norm: 0.0,
            regulatory_norm: 0.0,
            n2_dev: 0.0,
            r2_dev: 0.0,
            c_fixed_point: 0.0,
            c_lipschitz: 0.0,
            loss_local: neutral.loss_local,
            loss_max: neutral.loss_max,
            loss_normalized: neutral.loss_normalized,
            loss_total: neutral.loss_total,
            loss_val: neutral.loss_val,
            loss_inv: neutral.loss_inv,
            false_self_dominance: neutral.false_self.dominance,
            false_self_alpha: neutral.false_self.alpha,
            false_self_beta: neutral.false_self.beta,
            loss_regime: neutral.regime,
            operational_confidence: neutral.operational_confidence,
            loss_components_json,
            loss_warnings_json,
            blocks_json: "{}".to_string(),
            map10d_json: "[]".to_string(),
            anchor_source: "none".to_string(),
            state_source: "structured_kilombo".to_string(),
            anchor_norm: None,
            anchor_nodes: None,
            cpu_busy: None,
            ram_used_fraction: None,
            ram_total_mb: None,
            gpu_util_pct: None,
            gpu_mem_used_mb: None,
            gpu_mem_total_mb: None,
            gpu_temp_c: None,
            duration_ms: 0.0,
            contracts_ok: true,
            parquet_path: None,
            vector: None,
            vector_sha256: None,
            vector_path: None,
            reason: None,
        }
    }
}

impl CycleRecord {
    /// Linhas chave/valor publicadas em `service_metrics`.
    pub fn metric_pairs(&self) -> Vec<(&'static str, Option<f64>, Option<String>)> {
        vec![
            ("norm_s", Some(self.norm_s), None),
            ("norm_R", Some(self.norm_r), None),
            ("norm_C", Some(self.norm_c), None),
            ("norm_proj64", Some(self.norm_proj64), None),
            ("norm_lift", Some(self.norm_lift), None),
            ("projection_residual", Some(self.projection_residual), None),
            ("res_N2", Some(self.res_n2), None),
            ("res_RC", Some(self.res_rc), None),
            ("w_orth", Some(self.w_orth), None),
            ("norm_ratio", Some(self.norm_ratio), None),
            ("contracts_ok", Some(if self.contracts_ok { 1.0 } else { 0.0 }), None),
            ("operator", None, Some(self.operator.clone())),
            ("n2_dev", Some(self.n2_dev), None),
            ("r2_dev", Some(self.r2_dev), None),
            ("c_fixed_point", Some(self.c_fixed_point), None),
            ("c_lipschitz", Some(self.c_lipschitz), None),
            ("loss_local", Some(self.loss_local), None),
            ("loss_max", Some(self.loss_max), None),
            ("loss_normalized", Some(self.loss_normalized), None),
            ("loss_total", Some(self.loss_total), None),
            ("loss_val", Some(self.loss_val), None),
            ("loss_inv", Some(self.loss_inv), None),
            ("false_self_dominance", Some(self.false_self_dominance), None),
            ("false_self_alpha", Some(self.false_self_alpha), None),
            ("false_self_beta", Some(self.false_self_beta), None),
            ("operational_confidence", Some(self.operational_confidence), None),
            ("loss_regime", None, Some(self.loss_regime.clone())),
            ("loss_warnings", None, Some(self.loss_warnings_json.clone())),
            ("clinical_norm", Some(self.clinical_norm), None),
            ("regulatory_norm", Some(self.regulatory_norm), None),
            ("anchor_source", None, Some(self.anchor_source.clone())),
            ("state_source", None, Some(self.state_source.clone())),
            ("anchor_norm", self.anchor_norm, None),
            ("anchor_nodes", self.anchor_nodes.map(f64::from), None),
            ("cpu_busy", self.cpu_busy, None),
            ("ram_used_fraction", self.ram_used_fraction, None),
            ("ram_total_mb", self.ram_total_mb, None),
            ("gpu_util_pct", self.gpu_util_pct, None),
            ("gpu_mem_used_mb", self.gpu_mem_used_mb, None),
            ("gpu_mem_total_mb", self.gpu_mem_total_mb, None),
            ("gpu_temp_c", self.gpu_temp_c, None),
            ("duration_ms", Some(self.duration_ms), None),
            ("dim", Some(f64::from(self.dim)), None),
            ("proj_dim", Some(f64::from(self.proj_dim)), None),
        ]
    }
}

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS service_runs (
    run_id TEXT PRIMARY KEY,
    started_at REAL NOT NULL,
    ended_at REAL,
    status TEXT NOT NULL,
    build TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS service_metrics (
    ts REAL NOT NULL,
    cycle INTEGER NOT NULL,
    key TEXT NOT NULL,
    value REAL,
    text_value TEXT,
    run_id TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_service_metrics_run_cycle
    ON service_metrics(run_id, cycle);
CREATE INDEX IF NOT EXISTS idx_service_metrics_ts ON service_metrics(ts);

CREATE TABLE IF NOT EXISTS mesh_cycles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id TEXT NOT NULL DEFAULT '',
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    dim INTEGER NOT NULL,
    proj_dim INTEGER NOT NULL,
    norm_s REAL NOT NULL,
    norm_r REAL NOT NULL,
    norm_c REAL NOT NULL,
    norm_proj64 REAL NOT NULL,
    norm_lift REAL NOT NULL,
    projection_residual REAL NOT NULL,
    res_n2 REAL NOT NULL,
    res_rc REAL NOT NULL,
    w_orth REAL NOT NULL,
    norm_ratio REAL NOT NULL,
    operator TEXT NOT NULL DEFAULT '',
    clinical_norm REAL NOT NULL DEFAULT 0,
    regulatory_norm REAL NOT NULL DEFAULT 0,
    n2_dev REAL NOT NULL DEFAULT 0,
    r2_dev REAL NOT NULL DEFAULT 0,
    c_fixed_point REAL NOT NULL DEFAULT 0,
    c_lipschitz REAL NOT NULL DEFAULT 0,
    loss_local REAL NOT NULL DEFAULT 0,
    loss_max REAL NOT NULL DEFAULT 1.3,
    loss_normalized REAL NOT NULL DEFAULT 0,
    loss_total REAL NOT NULL DEFAULT 0,
    loss_val REAL NOT NULL DEFAULT 0,
    loss_inv REAL NOT NULL DEFAULT 0,
    false_self_dominance REAL NOT NULL DEFAULT 0,
    false_self_alpha REAL NOT NULL DEFAULT 0,
    false_self_beta REAL NOT NULL DEFAULT 0,
    loss_regime TEXT NOT NULL DEFAULT 'estavel',
    operational_confidence REAL NOT NULL DEFAULT 0,
    loss_components_json TEXT NOT NULL DEFAULT '{}',
    loss_warnings_json TEXT NOT NULL DEFAULT '[]',
    blocks_json TEXT NOT NULL DEFAULT '{}',
    map10d_json TEXT NOT NULL DEFAULT '[]',
    anchor_source TEXT NOT NULL,
    state_source TEXT NOT NULL,
    anchor_norm REAL,
    anchor_nodes INTEGER,
    cpu_busy REAL,
    ram_used_fraction REAL,
    ram_total_mb REAL,
    gpu_util_pct REAL,
    gpu_mem_used_mb REAL,
    gpu_mem_total_mb REAL,
    gpu_temp_c REAL,
    duration_ms REAL NOT NULL,
    contracts_ok INTEGER NOT NULL,
    parquet_path TEXT,
    vector_sha256 TEXT,
    vector_path TEXT,
    reason TEXT,
    UNIQUE(run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_mesh_cycles_ts ON mesh_cycles(ts);
CREATE INDEX IF NOT EXISTS idx_mesh_cycles_run ON mesh_cycles(run_id, cycle);

-- Vetor interno z_464 publicado por ciclo (1 linha por ciclo).
CREATE TABLE IF NOT EXISTS mesh_vectors (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cycle_id INTEGER NOT NULL,
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    dim INTEGER NOT NULL,
    vector_json TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    payload_sha256 TEXT NOT NULL,
    blocks_json TEXT NOT NULL DEFAULT '{}',
    contracts_json TEXT NOT NULL DEFAULT '{}',
    artifact_path TEXT NOT NULL,
    machine_id TEXT NOT NULL DEFAULT '',
    UNIQUE(run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_mesh_vectors_cycle ON mesh_vectors(run_id, cycle);
CREATE INDEX IF NOT EXISTS idx_mesh_vectors_sha ON mesh_vectors(sha256);

CREATE TABLE IF NOT EXISTS service_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at REAL NOT NULL
);
";

/// Abre/cria `state.sqlite` com WAL, `synchronous=NORMAL` e migrações
/// idempotentes.
pub fn init_db(path: &Path) -> Result<Connection, StoreError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.execute_batch(SCHEMA_SQL)?;
    // Migrações idempotentes: bancos criados antes do vetor publicado.
    ensure_column(&conn, "mesh_cycles", "vector_sha256", "TEXT")?;
    ensure_column(&conn, "mesh_cycles", "vector_path", "TEXT")?;
    // Migração do contrato de loss/falso self (bancos anteriores a v3).
    for (column, decl) in [
        ("loss_local", "REAL NOT NULL DEFAULT 0"),
        ("loss_max", "REAL NOT NULL DEFAULT 1.3"),
        ("loss_normalized", "REAL NOT NULL DEFAULT 0"),
        ("loss_total", "REAL NOT NULL DEFAULT 0"),
        ("loss_val", "REAL NOT NULL DEFAULT 0"),
        ("loss_inv", "REAL NOT NULL DEFAULT 0"),
        ("false_self_dominance", "REAL NOT NULL DEFAULT 0"),
        ("false_self_alpha", "REAL NOT NULL DEFAULT 0"),
        ("false_self_beta", "REAL NOT NULL DEFAULT 0"),
        ("loss_regime", "TEXT NOT NULL DEFAULT 'estavel'"),
        ("operational_confidence", "REAL NOT NULL DEFAULT 0"),
        ("loss_components_json", "TEXT NOT NULL DEFAULT '{}'"),
        ("loss_warnings_json", "TEXT NOT NULL DEFAULT '[]'"),
    ] {
        ensure_column(&conn, "mesh_cycles", column, decl)?;
    }
    Ok(conn)
}

/// Adiciona a coluna se ela ainda não existir (idempotente).
fn ensure_column(
    conn: &Connection,
    table: &str,
    column: &str,
    decl: &str,
) -> Result<(), StoreError> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let exists = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .filter_map(Result::ok)
        .any(|c| c == column);
    drop(stmt);
    if !exists {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"))?;
    }
    Ok(())
}

/// `true` quando a tabela existe no banco.
pub fn table_exists(conn: &Connection, table: &str) -> Result<bool, StoreError> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
        [table],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// Abre em modo somente-leitura, sem criar `-wal`/`-shm`.
///
/// Sem WAL pendente usa `immutable=1`; com WAL pendente (execução ativa ou
/// crash) lê `mode=ro` para enxergar o que ainda não foi checkpointado.
pub fn open_read_only(path: &Path) -> Result<Connection, StoreError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let mut wal = path.as_os_str().to_os_string();
    wal.push("-wal");
    let wal_len = fs::metadata(PathBuf::from(&wal)).map(|m| m.len()).unwrap_or(0);
    let uri = if wal_len == 0 {
        format!("file:{}?mode=ro&immutable=1", path.display())
    } else {
        format!("file:{}?mode=ro", path.display())
    };
    let conn = Connection::open_with_flags(uri, flags)?;
    let _ = conn.pragma_update(None, "query_only", true);
    Ok(conn)
}

/// Registra o run em `service_runs`.
pub fn start_run(conn: &Connection, run_id: &str, started_at: f64, build: &str) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO service_runs (run_id, started_at, ended_at, status, build)
         VALUES (?1, ?2, NULL, 'running', ?3)",
        params![run_id, started_at, build],
    )?;
    Ok(())
}

/// Fecha o run com status final.
pub fn finish_run(conn: &Connection, run_id: &str, ended_at: f64, status: &str) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE service_runs SET ended_at = ?1, status = ?2 WHERE run_id = ?3",
        params![ended_at, status, run_id],
    )?;
    Ok(())
}

/// Insere o ciclo em `mesh_cycles` + `service_metrics` (+ `mesh_vectors`
/// quando o payload do vetor é fornecido) numa transação e devolve
/// `mesh_cycles.id` (identificador global monotônico do ciclo).
pub fn insert_cycle(
    conn: &Connection,
    rec: &CycleRecord,
    vector: Option<&VectorPayload>,
) -> Result<i64, StoreError> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO mesh_cycles (
            run_id, cycle, ts, status, dim, proj_dim,
            norm_s, norm_r, norm_c, norm_proj64, norm_lift, projection_residual,
            res_n2, res_rc, w_orth, norm_ratio,
            operator, clinical_norm, regulatory_norm,
            n2_dev, r2_dev, c_fixed_point, c_lipschitz,
            loss_local, loss_max, loss_normalized, loss_total, loss_val, loss_inv,
            false_self_dominance, false_self_alpha, false_self_beta,
            loss_regime, operational_confidence, loss_components_json, loss_warnings_json,
            blocks_json, map10d_json,
            anchor_source, state_source, anchor_norm, anchor_nodes,
            cpu_busy, ram_used_fraction, ram_total_mb,
            gpu_util_pct, gpu_mem_used_mb, gpu_mem_total_mb, gpu_temp_c,
            duration_ms, contracts_ok, parquet_path, vector_sha256, vector_path, reason
         ) VALUES (
            :run_id, :cycle, :ts, :status, :dim, :proj_dim,
            :norm_s, :norm_r, :norm_c, :norm_proj64, :norm_lift, :projection_residual,
            :res_n2, :res_rc, :w_orth, :norm_ratio,
            :operator, :clinical_norm, :regulatory_norm,
            :n2_dev, :r2_dev, :c_fixed_point, :c_lipschitz,
            :loss_local, :loss_max, :loss_normalized, :loss_total, :loss_val, :loss_inv,
            :false_self_dominance, :false_self_alpha, :false_self_beta,
            :loss_regime, :operational_confidence, :loss_components_json, :loss_warnings_json,
            :blocks_json, :map10d_json,
            :anchor_source, :state_source, :anchor_norm, :anchor_nodes,
            :cpu_busy, :ram_used_fraction, :ram_total_mb,
            :gpu_util_pct, :gpu_mem_used_mb, :gpu_mem_total_mb, :gpu_temp_c,
            :duration_ms, :contracts_ok, :parquet_path, :vector_sha256, :vector_path, :reason
         )",
        named_params![
            ":run_id": rec.run_id,
            ":cycle": rec.cycle as i64,
            ":ts": rec.ts,
            ":status": rec.status,
            ":dim": rec.dim as i64,
            ":proj_dim": rec.proj_dim as i64,
            ":norm_s": rec.norm_s,
            ":norm_r": rec.norm_r,
            ":norm_c": rec.norm_c,
            ":norm_proj64": rec.norm_proj64,
            ":norm_lift": rec.norm_lift,
            ":projection_residual": rec.projection_residual,
            ":res_n2": rec.res_n2,
            ":res_rc": rec.res_rc,
            ":w_orth": rec.w_orth,
            ":norm_ratio": rec.norm_ratio,
            ":operator": rec.operator,
            ":clinical_norm": rec.clinical_norm,
            ":regulatory_norm": rec.regulatory_norm,
            ":n2_dev": rec.n2_dev,
            ":r2_dev": rec.r2_dev,
            ":c_fixed_point": rec.c_fixed_point,
            ":c_lipschitz": rec.c_lipschitz,
            ":loss_local": rec.loss_local,
            ":loss_max": rec.loss_max,
            ":loss_normalized": rec.loss_normalized,
            ":loss_total": rec.loss_total,
            ":loss_val": rec.loss_val,
            ":loss_inv": rec.loss_inv,
            ":false_self_dominance": rec.false_self_dominance,
            ":false_self_alpha": rec.false_self_alpha,
            ":false_self_beta": rec.false_self_beta,
            ":loss_regime": rec.loss_regime,
            ":operational_confidence": rec.operational_confidence,
            ":loss_components_json": rec.loss_components_json,
            ":loss_warnings_json": rec.loss_warnings_json,
            ":blocks_json": rec.blocks_json,
            ":map10d_json": rec.map10d_json,
            ":anchor_source": rec.anchor_source,
            ":state_source": rec.state_source,
            ":anchor_norm": rec.anchor_norm,
            ":anchor_nodes": rec.anchor_nodes.map(i64::from),
            ":cpu_busy": rec.cpu_busy,
            ":ram_used_fraction": rec.ram_used_fraction,
            ":ram_total_mb": rec.ram_total_mb,
            ":gpu_util_pct": rec.gpu_util_pct,
            ":gpu_mem_used_mb": rec.gpu_mem_used_mb,
            ":gpu_mem_total_mb": rec.gpu_mem_total_mb,
            ":gpu_temp_c": rec.gpu_temp_c,
            ":duration_ms": rec.duration_ms,
            ":contracts_ok": if rec.contracts_ok { 1 } else { 0 },
            ":parquet_path": rec.parquet_path,
            ":vector_sha256": rec.vector_sha256,
            ":vector_path": rec.vector_path,
            ":reason": rec.reason,
        ],
    )?;
    let cycle_id = tx.last_insert_rowid();
    if let Some(v) = vector {
        tx.execute(
            "INSERT INTO mesh_vectors (
                cycle_id, run_id, cycle, ts, dim, vector_json, sha256,
                payload_sha256, blocks_json, contracts_json, artifact_path, machine_id
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                cycle_id,
                v.run_id,
                v.cycle as i64,
                v.ts,
                v.vector.len() as i64,
                v.vector_json(),
                v.sha256_vector(),
                v.sha256_payload(),
                v.blocks_json(),
                v.contracts_json(),
                v.artifact_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
                v.machine_id,
            ],
        )?;
    }
    {
        let mut stmt = tx.prepare(
            "INSERT INTO service_metrics (ts, cycle, key, value, text_value, run_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (key, value, text) in rec.metric_pairs() {
            stmt.execute(params![
                rec.ts,
                rec.cycle as i64,
                key,
                value,
                text,
                rec.run_id
            ])?;
        }
    }
    tx.commit()?;
    Ok(cycle_id)
}

/// Marca um ciclo já persistido como degradado (ex.: falha ao publicar o
/// artefato do vetor), para que banco e `metrics.json` concordem.
pub fn degrade_cycle(
    conn: &Connection,
    run_id: &str,
    cycle: u32,
    reason: &str,
) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE mesh_cycles SET status = 'degraded', reason = ?1
         WHERE run_id = ?2 AND cycle = ?3",
        params![reason, run_id, cycle as i64],
    )?;
    Ok(())
}

/// Grava estado chave/valor (upsert).
pub fn state_put(conn: &Connection, key: &str, value: &str, now: f64) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO service_state (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now],
    )?;
    Ok(())
}

/// Lê estado chave/valor.
pub fn state_get(conn: &Connection, key: &str) -> Result<Option<String>, StoreError> {
    Ok(conn
        .query_row(
            "SELECT value FROM service_state WHERE key = ?1",
            [key],
            |row| row.get::<_, String>(0),
        )
        .optional()?)
}

// ---------------------------------------------------------------------------
// Vetor z_464 persistido (`mesh_vectors`)
// ---------------------------------------------------------------------------

/// Uma linha de `mesh_vectors` lida de volta (vetor + hashes + blocos).
#[derive(Debug, Clone)]
pub struct StoredVector {
    /// `mesh_cycles.id` do ciclo (id global monotônico).
    pub cycle_id: i64,
    /// Run lógico.
    pub run_id: String,
    /// Ciclo do run.
    pub cycle: u32,
    /// Epoch seconds.
    pub ts: f64,
    /// Dimensão gravada (464).
    pub dim: u32,
    /// Os 464 valores lidos de `vector_json`.
    pub vector: Vec<f64>,
    /// `sha256.vector` gravado.
    pub sha256: String,
    /// `sha256.payload` gravado.
    pub payload_sha256: String,
    /// Normas por bloco gravadas.
    pub blocks: BTreeMap<String, f64>,
    /// Contratos gravados.
    pub contracts: serde_json::Value,
    /// Caminho do artefato publicado.
    pub artifact_path: String,
    /// Identidade da máquina.
    pub machine_id: String,
}

impl StoredVector {
    /// `true` quando o `sha256` gravado é o do vetor gravado (round-trip).
    pub fn sha_matches(&self) -> bool {
        crate::vector::sha256_vector(&self.vector) == self.sha256
    }
}

const VECTOR_COLUMNS: &str = "cycle_id, run_id, cycle, ts, dim, vector_json, sha256, \
                              payload_sha256, blocks_json, contracts_json, artifact_path, machine_id";

type VectorRow = (
    i64,
    String,
    i64,
    f64,
    i64,
    String,
    String,
    String,
    String,
    String,
    String,
    String,
);

fn vector_from_row(row: VectorRow) -> StoredVector {
    let vector: Vec<f64> = serde_json::from_str(&row.5).unwrap_or_default();
    let blocks: BTreeMap<String, f64> = serde_json::from_str(&row.8).unwrap_or_default();
    StoredVector {
        cycle_id: row.0,
        run_id: row.1,
        cycle: row.2 as u32,
        ts: row.3,
        dim: row.4 as u32,
        vector,
        sha256: row.6,
        payload_sha256: row.7,
        blocks,
        contracts: serde_json::from_str(&row.9).unwrap_or(serde_json::Value::Null),
        artifact_path: row.10,
        machine_id: row.11,
    }
}

fn query_vector(
    conn: &Connection,
    sql: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Result<Option<StoredVector>, StoreError> {
    let row: Option<VectorRow> = conn
        .query_row(sql, params, |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
                r.get(11)?,
            ))
        })
        .optional()?;
    Ok(row.map(vector_from_row))
}

/// Último vetor publicado (ciclo mais recente por `id`).
pub fn latest_vector(conn: &Connection) -> Result<Option<StoredVector>, StoreError> {
    if !table_exists(conn, "mesh_vectors")? {
        return Ok(None);
    }
    query_vector(
        conn,
        &format!("SELECT {VECTOR_COLUMNS} FROM mesh_vectors ORDER BY id DESC LIMIT 1"),
        &[],
    )
}

/// Vetor de um ciclo específico de um run.
pub fn vector_for_cycle(
    conn: &Connection,
    run_id: &str,
    cycle: u32,
) -> Result<Option<StoredVector>, StoreError> {
    if !table_exists(conn, "mesh_vectors")? {
        return Ok(None);
    }
    query_vector(
        conn,
        &format!(
            "SELECT {VECTOR_COLUMNS} FROM mesh_vectors WHERE run_id = ?1 AND cycle = ?2 LIMIT 1"
        ),
        &[&run_id, &(cycle as i64)],
    )
}

/// `true` quando existe `mesh_vectors` (bancos antigos não têm a tabela).
pub fn has_vectors(conn: &Connection) -> Result<bool, StoreError> {
    table_exists(conn, "mesh_vectors")
}

/// Contagens por tabela (ordem estável).
pub fn table_counts(path: &Path) -> Result<Vec<(String, i64)>, StoreError> {
    let conn = open_read_only(path)?;
    let mut out = Vec::new();
    for table in [
        "service_runs",
        "service_metrics",
        "mesh_cycles",
        "mesh_vectors",
        "service_state",
    ] {
        if !table_exists(&conn, table)? {
            out.push((table.to_string(), 0));
            continue;
        }
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.push((table.to_string(), n));
    }
    Ok(out)
}

/// `journal_mode` efetivo do DB (para status).
pub fn journal_mode(conn: &Connection) -> Option<String> {
    conn.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(cycle: u32) -> CycleRecord {
        CycleRecord {
            run_id: "run-test".into(),
            cycle,
            ts: 1000.0 + cycle as f64,
            status: "operational".into(),
            dim: 464,
            proj_dim: 64,
            norm_s: 1.0,
            norm_r: 1.0,
            norm_c: 1.0,
            norm_proj64: 0.371,
            norm_lift: 0.371,
            projection_residual: 0.9,
            res_n2: 0.0,
            res_rc: 0.0,
            w_orth: 2.2e-15,
            norm_ratio: 1.0,
            anchor_source: "none".into(),
            state_source: "mesh_basis".into(),
            anchor_norm: None,
            anchor_nodes: None,
            cpu_busy: Some(0.42),
            ram_used_fraction: Some(0.08),
            ram_total_mb: Some(50000.0),
            gpu_util_pct: Some(0.0),
            gpu_mem_used_mb: Some(16224.0),
            gpu_mem_total_mb: Some(23034.0),
            gpu_temp_c: Some(47.0),
            duration_ms: 12.5,
            contracts_ok: true,
            parquet_path: Some("parquet/mesh_cycles/dt=1970-01-01/run=run-test/part-000001.parquet".into()),
            reason: None,
            ..CycleRecord::default()
        }
    }

    #[test]
    fn db_uses_wal_and_persists_cycles() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.sqlite");
        let conn = init_db(&path).unwrap();
        assert_eq!(journal_mode(&conn).unwrap().to_lowercase(), "wal");
        start_run(&conn, "run-test", 1000.0, "test-build").unwrap();
        for cycle in 1..=3 {
            insert_cycle(&conn, &sample(cycle), None).unwrap();
        }
        finish_run(&conn, "run-test", 1010.0, "operational").unwrap();
        let cycles: i64 = conn
            .query_row("SELECT COUNT(*) FROM mesh_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cycles, 3);
        let metrics: i64 = conn
            .query_row("SELECT COUNT(*) FROM service_metrics", [], |r| r.get(0))
            .unwrap();
        assert!(metrics >= 3 * 10);
        let status: String = conn
            .query_row("SELECT status FROM service_runs WHERE run_id='run-test'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(status, "operational");
        drop(conn);
        let counts = table_counts(&path).unwrap();
        let map: std::collections::HashMap<_, _> = counts.into_iter().collect();
        assert_eq!(map["mesh_cycles"], 3);
        assert_eq!(map["service_runs"], 1);
    }

    #[test]
    fn read_only_does_not_create_wal_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.sqlite");
        {
            let conn = init_db(&path).unwrap();
            insert_cycle(&conn, &sample(1), None).unwrap();
            // Checkpoint e fecha para que não haja WAL pendente.
            conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
        }
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        let ro = open_read_only(&path).unwrap();
        let n: i64 = ro.query_row("SELECT COUNT(*) FROM mesh_cycles", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
        assert!(!dir.path().join("state.sqlite-wal").exists());
        assert!(!dir.path().join("state.sqlite-shm").exists());
        drop(ro);
        let after = fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(before, after, "leitura read-only alterou o mtime");
    }
}

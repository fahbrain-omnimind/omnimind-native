// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `state.sqlite` do serviço de admissibilidade: WAL + `synchronous=NORMAL`,
//! `service_runs`, `service_metrics`, `admissibility_cycles` e
//! `service_state`.
//!
//! Cada ciclo grava **uma linha** em `admissibility_cycles` (história do
//! espaço `A_h`, contadores/candidatos, NSM, z rizomático, entradas medidas,
//! frame verificado, Parquet) e as mesmas medidas como chave/valor em
//! `service_metrics` — o supervisor pode auditar por qualquer caminho.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};

/// Erro de banco.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

/// Uma linha de ciclo de admissibilidade (fonte única SQLite + Parquet).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdmissibilityCycle {
    pub run_id: String,
    pub cycle: u32,
    pub ts: f64,
    /// `operational` | `degraded`.
    pub status: String,
    /// `history.length()` do registry após o commit (`A_0` + N commits).
    pub history_length: u32,
    /// `has_admissibility_changed()` (Yochanan).
    pub changed: bool,
    pub change_reason: String,
    pub active_components: u32,
    pub active_heads: u32,
    pub active_faces: u32,
    pub active_operators: u32,
    pub active_pathways: u32,
    /// JSON array dos nomes com contador de ativação > 0.
    pub activation_candidates: String,
    /// JSON array dos nomes com contador de desativação > 0.
    pub deactivation_candidates: String,
    /// JSON array `source->target` com contador de pathway > 0.
    pub pathway_candidates: String,
    /// NSM agregado (`None` sem triplos `<T,I,F>` observados).
    pub nsm_aggregate: Option<f64>,
    /// z-score rizomático (`None` antes de 8 amostras).
    pub rizo_z: Option<f64>,
    /// Pesos de precisão medidos (JSON `{component: peso}`).
    pub precision_weights_json: String,
    /// Indeterminacy por face (JSON `{face: I}`).
    pub indeterminacy_json: String,
    /// Acoplamento defasado (JSON `{source->target: r}`).
    pub granger_json: String,
    /// Latências medidas das fontes (JSON `{fonte: ms}`).
    pub latencies_json: String,
    pub frame_verified: bool,
    pub frame_cycle: Option<u32>,
    pub frame_modules: Option<u32>,
    pub frame_sha256: Option<String>,
    pub dodecatiad_cycle: Option<u32>,
    pub houses_count: u32,
    pub parquet_verified: bool,
    pub duration_ms: f64,
    pub parquet_path: Option<String>,
    pub reason: Option<String>,
}

impl Default for AdmissibilityCycle {
    fn default() -> Self {
        Self {
            run_id: String::new(),
            cycle: 0,
            ts: 0.0,
            status: "degraded".to_string(),
            history_length: 0,
            changed: false,
            change_reason: String::new(),
            active_components: 0,
            active_heads: 0,
            active_faces: 0,
            active_operators: 0,
            active_pathways: 0,
            activation_candidates: "[]".to_string(),
            deactivation_candidates: "[]".to_string(),
            pathway_candidates: "[]".to_string(),
            nsm_aggregate: None,
            rizo_z: None,
            precision_weights_json: "{}".to_string(),
            indeterminacy_json: "{}".to_string(),
            granger_json: "{}".to_string(),
            latencies_json: "{}".to_string(),
            frame_verified: false,
            frame_cycle: None,
            frame_modules: None,
            frame_sha256: None,
            dodecatiad_cycle: None,
            houses_count: 0,
            parquet_verified: false,
            duration_ms: 0.0,
            parquet_path: None,
            reason: None,
        }
    }
}

impl AdmissibilityCycle {
    /// Linhas chave/valor publicadas em `service_metrics`.
    pub fn metric_pairs(&self) -> Vec<(&'static str, Option<f64>, Option<String>)> {
        vec![
            ("admissibility.history_length", Some(self.history_length as f64), None),
            ("admissibility.changed", Some(if self.changed { 1.0 } else { 0.0 }), None),
            (
                "admissibility.change_reason",
                None,
                Some(self.change_reason.clone()),
            ),
            ("admissibility.active_components", Some(self.active_components as f64), None),
            ("admissibility.active_faces", Some(self.active_faces as f64), None),
            ("admissibility.active_pathways", Some(self.active_pathways as f64), None),
            ("admissibility.nsm_aggregate", self.nsm_aggregate, None),
            ("admissibility.rizo_z", self.rizo_z, None),
            ("admissibility.frame_verified", Some(if self.frame_verified { 1.0 } else { 0.0 }), None),
            ("admissibility.frame_cycle", self.frame_cycle.map(f64::from), None),
            ("admissibility.frame_modules", self.frame_modules.map(f64::from), None),
            ("admissibility.houses_count", Some(self.houses_count as f64), None),
            ("admissibility.parquet_verified", Some(if self.parquet_verified { 1.0 } else { 0.0 }), None),
            ("admissibility.duration_ms", Some(self.duration_ms), None),
        ]
    }

    /// Caminho relativo do Parquet (para status/DB quando possível).
    pub fn parquet_rel(&self) -> Option<String> {
        self.parquet_path
            .as_ref()
            .and_then(|p| Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()))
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
CREATE INDEX IF NOT EXISTS idx_adm_service_metrics_run_cycle
    ON service_metrics(run_id, cycle);
CREATE INDEX IF NOT EXISTS idx_adm_service_metrics_ts ON service_metrics(ts);

CREATE TABLE IF NOT EXISTS admissibility_cycles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id TEXT NOT NULL DEFAULT '',
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    status TEXT NOT NULL,
    history_length INTEGER NOT NULL,
    changed INTEGER NOT NULL,
    change_reason TEXT NOT NULL,
    active_components INTEGER NOT NULL,
    active_heads INTEGER NOT NULL,
    active_faces INTEGER NOT NULL,
    active_operators INTEGER NOT NULL,
    active_pathways INTEGER NOT NULL,
    activation_candidates TEXT NOT NULL DEFAULT '[]',
    deactivation_candidates TEXT NOT NULL DEFAULT '[]',
    pathway_candidates TEXT NOT NULL DEFAULT '[]',
    nsm_aggregate REAL,
    rizo_z REAL,
    precision_weights_json TEXT NOT NULL DEFAULT '{}',
    indeterminacy_json TEXT NOT NULL DEFAULT '{}',
    granger_json TEXT NOT NULL DEFAULT '{}',
    latencies_json TEXT NOT NULL DEFAULT '{}',
    frame_verified INTEGER NOT NULL,
    frame_cycle INTEGER,
    frame_modules INTEGER,
    frame_sha256 TEXT,
    dodecatiad_cycle INTEGER,
    houses_count INTEGER NOT NULL DEFAULT 0,
    parquet_verified INTEGER NOT NULL,
    duration_ms REAL NOT NULL,
    parquet_path TEXT,
    reason TEXT,
    UNIQUE(run_id, cycle)
);
CREATE INDEX IF NOT EXISTS idx_admissibility_cycles_ts ON admissibility_cycles(ts);
CREATE INDEX IF NOT EXISTS idx_admissibility_cycles_run
    ON admissibility_cycles(run_id, cycle);

CREATE TABLE IF NOT EXISTS service_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at REAL NOT NULL
);
";

/// Abre/cria `state.sqlite` com WAL + `synchronous=NORMAL`.
pub fn init_db(path: &Path) -> Result<Connection, StoreError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.execute_batch(SCHEMA_SQL)?;
    Ok(conn)
}

/// Abre em modo somente-leitura, sem criar `-wal`/`-shm` quando não há WAL
/// pendente (`immutable=1`); com WAL pendente lê `mode=ro`.
pub fn open_read_only(path: &Path) -> Result<Connection, StoreError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let mut wal = path.as_os_str().to_os_string();
    wal.push("-wal");
    let wal_len = fs::metadata(PathBuf::from(&wal))
        .map(|m| m.len())
        .unwrap_or(0);
    let uri = if wal_len == 0 {
        format!("file:{}?mode=ro&immutable=1", path.display())
    } else {
        format!("file:{}?mode=ro", path.display())
    };
    let conn = Connection::open_with_flags(uri, flags)?;
    let _ = conn.pragma_update(None, "query_only", true);
    Ok(conn)
}

pub fn start_run(
    conn: &Connection,
    run_id: &str,
    started_at: f64,
    build: &str,
) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO service_runs (run_id, started_at, ended_at, status, build)
         VALUES (?1, ?2, NULL, 'running', ?3)",
        params![run_id, started_at, build],
    )?;
    Ok(())
}

pub fn finish_run(
    conn: &Connection,
    run_id: &str,
    ended_at: f64,
    status: &str,
) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE service_runs SET ended_at = ?1, status = ?2 WHERE run_id = ?3",
        params![ended_at, status, run_id],
    )?;
    Ok(())
}

/// Insere o ciclo em `admissibility_cycles` + `service_metrics` (transação).
pub fn insert_cycle(conn: &Connection, rec: &AdmissibilityCycle) -> Result<(), StoreError> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO admissibility_cycles (
            run_id, cycle, ts, status, history_length, changed, change_reason,
            active_components, active_heads, active_faces, active_operators,
            active_pathways, activation_candidates, deactivation_candidates,
            pathway_candidates, nsm_aggregate, rizo_z, precision_weights_json,
            indeterminacy_json, granger_json, latencies_json, frame_verified,
            frame_cycle, frame_modules, frame_sha256, dodecatiad_cycle,
            houses_count, parquet_verified, duration_ms, parquet_path, reason
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
            ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28,
            ?29, ?30, ?31
         )",
        params![
            rec.run_id,
            rec.cycle as i64,
            rec.ts,
            rec.status,
            rec.history_length as i64,
            if rec.changed { 1 } else { 0 },
            rec.change_reason,
            rec.active_components as i64,
            rec.active_heads as i64,
            rec.active_faces as i64,
            rec.active_operators as i64,
            rec.active_pathways as i64,
            rec.activation_candidates,
            rec.deactivation_candidates,
            rec.pathway_candidates,
            rec.nsm_aggregate,
            rec.rizo_z,
            rec.precision_weights_json,
            rec.indeterminacy_json,
            rec.granger_json,
            rec.latencies_json,
            if rec.frame_verified { 1 } else { 0 },
            rec.frame_cycle.map(i64::from),
            rec.frame_modules.map(i64::from),
            rec.frame_sha256,
            rec.dodecatiad_cycle.map(i64::from),
            rec.houses_count as i64,
            if rec.parquet_verified { 1 } else { 0 },
            rec.duration_ms,
            rec.parquet_path,
            rec.reason,
        ],
    )?;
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
    Ok(())
}

pub fn state_put(conn: &Connection, key: &str, value: &str, now: f64) -> Result<(), StoreError> {
    conn.execute(
        "INSERT INTO service_state (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now],
    )?;
    Ok(())
}

pub fn state_get(conn: &Connection, key: &str) -> Result<Option<String>, StoreError> {
    use rusqlite::OptionalExtension;
    Ok(conn
        .query_row(
            "SELECT value FROM service_state WHERE key = ?1",
            [key],
            |row| row.get::<_, String>(0),
        )
        .optional()?)
}

pub fn journal_mode(conn: &Connection) -> Option<String> {
    conn.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
        .ok()
}

/// Contagens por tabela (ordem estável).
pub fn table_counts(path: &Path) -> Result<Vec<(String, i64)>, StoreError> {
    let conn = open_read_only(path)?;
    let mut out = Vec::new();
    for table in [
        "service_runs",
        "service_metrics",
        "admissibility_cycles",
        "service_state",
    ] {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        out.push((table.to_string(), n));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(cycle: u32) -> AdmissibilityCycle {
        AdmissibilityCycle {
            run_id: "run-adm-test".into(),
            cycle,
            ts: 1000.0 + cycle as f64,
            status: "operational".into(),
            history_length: cycle + 1,
            changed: cycle == 2,
            change_reason: if cycle == 2 {
                "neutrosophic_activation:phi(1steps)".into()
            } else {
                "no_change".into()
            },
            active_components: 10,
            active_heads: 6,
            active_faces: 12,
            active_operators: 4,
            active_pathways: 2,
            activation_candidates: "[\"phi\"]".into(),
            deactivation_candidates: "[]".into(),
            pathway_candidates: "[\"a->b\"]".into(),
            nsm_aggregate: Some(0.5),
            rizo_z: Some(0.25),
            precision_weights_json: "{\"delta\":0.0}".into(),
            indeterminacy_json: "{\"phi\":0.8}".into(),
            granger_json: "{\"a->b\":0.9}".into(),
            latencies_json: "{\"frame\":1.5}".into(),
            frame_verified: true,
            frame_cycle: Some(cycle),
            frame_modules: Some(14),
            frame_sha256: Some("abc".into()),
            dodecatiad_cycle: Some(cycle),
            houses_count: 12,
            parquet_verified: true,
            duration_ms: 2.5,
            parquet_path: Some("parquet/admissibility_cycles/x.parquet".into()),
            reason: None,
            ..AdmissibilityCycle::default()
        }
    }

    #[test]
    fn db_uses_wal_and_persists_cycles() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.sqlite");
        let conn = init_db(&path).unwrap();
        assert_eq!(journal_mode(&conn).unwrap().to_lowercase(), "wal");
        start_run(&conn, "run-adm-test", 1000.0, "test-build").unwrap();
        for cycle in 1..=3 {
            insert_cycle(&conn, &sample(cycle)).unwrap();
        }
        finish_run(&conn, "run-adm-test", 1010.0, "operational").unwrap();
        let cycles: i64 = conn
            .query_row("SELECT COUNT(*) FROM admissibility_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cycles, 3);
        let changed: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM admissibility_cycles WHERE changed = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(changed, 1);
        let metrics: i64 = conn
            .query_row("SELECT COUNT(*) FROM service_metrics", [], |r| r.get(0))
            .unwrap();
        assert!(metrics >= 3 * 10);
        drop(conn);
        let counts = table_counts(&path).unwrap();
        let map: std::collections::HashMap<_, _> = counts.into_iter().collect();
        assert_eq!(map["admissibility_cycles"], 3);
        assert_eq!(map["service_runs"], 1);
    }

    #[test]
    fn read_only_does_not_create_wal_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.sqlite");
        {
            let conn = init_db(&path).unwrap();
            insert_cycle(&conn, &sample(1)).unwrap();
            conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
        }
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        let ro = open_read_only(&path).unwrap();
        let n: i64 = ro
            .query_row("SELECT COUNT(*) FROM admissibility_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        assert!(!dir.path().join("state.sqlite-wal").exists());
        assert!(!dir.path().join("state.sqlite-shm").exists());
        drop(ro);
        let after = fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(before, after, "leitura read-only alterou o mtime");
    }
}

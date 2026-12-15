// SPDX-License-Identifier: Apache-2.0
//! `omnimind-qbf-live` — writer canonico do `qbf_live_cache` (SQLite + Parquet + JSON).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow::array::{Float64Array, Int64Array, StringArray};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use chrono::Utc;
use parquet::arrow::ArrowWriter;
use parquet::file::properties::WriterProperties;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const SCHEMA_VERSION: &str = "qbf_live_v1";

#[derive(Debug, Error)]
pub enum QbfLiveError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("parquet/arrow error: {0}")]
    Parquet(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QbfLiveRecord {
    pub ts_utc: String,
    pub qbf_bias_approx: f64,
    pub wave_theta_approx: f64,
    pub cn_phi: f64,
    pub cn_concurrence: f64,
    pub phi_iit: f64,
    pub cn_status: String,
    pub cycle: i64,
    pub run_id: String,
    pub machine_id: String,
    pub writer_id: String,
    pub schema_version: String,
}

fn finite_or_zero(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

impl QbfLiveRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cycle: i64,
        qbf_bias_approx: f64,
        wave_theta_approx: f64,
        cn_phi: f64,
        cn_concurrence: f64,
        phi_iit: f64,
        cn_status: impl Into<String>,
        run_id: impl Into<String>,
        machine_id: impl Into<String>,
        writer_id: impl Into<String>,
    ) -> Self {
        Self {
            ts_utc: Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            qbf_bias_approx: finite_or_zero(qbf_bias_approx),
            wave_theta_approx: finite_or_zero(wave_theta_approx),
            cn_phi: finite_or_zero(cn_phi),
            cn_concurrence: finite_or_zero(cn_concurrence),
            phi_iit: finite_or_zero(phi_iit),
            cn_status: cn_status.into(),
            cycle,
            run_id: run_id.into(),
            machine_id: machine_id.into(),
            writer_id: writer_id.into(),
            schema_version: SCHEMA_VERSION.to_string(),
        }
    }
}

pub struct QbfLiveStore {
    sqlite_path: PathBuf,
    parquet_dir: PathBuf,
    json_path: PathBuf,
}

impl QbfLiveStore {
    pub fn new(root_dir: impl AsRef<Path>) -> Self {
        let root = root_dir.as_ref();
        Self {
            sqlite_path: root.join("qbf_live_cache.sqlite"),
            parquet_dir: root.join("parquet").join("qbf_live_cache"),
            json_path: root.join("qbf_live_cache_latest.json"),
        }
    }

    pub fn sqlite_path(&self) -> &Path {
        &self.sqlite_path
    }

    pub fn parquet_dir(&self) -> &Path {
        &self.parquet_dir
    }

    pub fn ensure_table(&self) -> Result<(), QbfLiveError> {
        if let Some(parent) = self.sqlite_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&self.sqlite_path)?;
        conn.execute_batch(
            "
            PRAGMA journal_mode=WAL;
            PRAGMA busy_timeout=5000;
            CREATE TABLE IF NOT EXISTS qbf_live_cache (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ts_utc TEXT NOT NULL,
                qbf_bias_approx REAL,
                wave_theta_approx REAL,
                cn_phi REAL,
                cn_concurrence REAL,
                phi_iit REAL,
                cn_status TEXT,
                cycle INTEGER,
                run_id TEXT,
                machine_id TEXT,
                writer_id TEXT,
                schema_version TEXT
            );
            CREATE UNIQUE INDEX IF NOT EXISTS idx_qbf_live_idem
                ON qbf_live_cache(cycle, writer_id, run_id);
            ",
        )?;
        Ok(())
    }

    /// Persiste um registro de forma idempotente no SQLite, Parquet (particao dt=) e JSON atomico.
    pub fn write_record(&self, rec: &QbfLiveRecord) -> Result<bool, QbfLiveError> {
        self.ensure_table()?;
        let conn = Connection::open(&self.sqlite_path)?;
        let inserted = conn.execute(
            "
            INSERT OR IGNORE INTO qbf_live_cache (
                ts_utc, qbf_bias_approx, wave_theta_approx, cn_phi, cn_concurrence,
                phi_iit, cn_status, cycle, run_id, machine_id, writer_id, schema_version
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ",
            params![
                rec.ts_utc,
                rec.qbf_bias_approx,
                rec.wave_theta_approx,
                rec.cn_phi,
                rec.cn_concurrence,
                rec.phi_iit,
                rec.cn_status,
                rec.cycle,
                rec.run_id,
                rec.machine_id,
                rec.writer_id,
                rec.schema_version,
            ],
        )? > 0;

        if inserted {
            self.write_parquet(rec)?;
            self.write_atomic_json(rec)?;
        } else {
            // Repara particao Parquet se ausente, sem sobrescrever o JSON latest
            let day = rec.ts_utc.get(0..10).unwrap_or("1970-01-01");
            let expected_pq = self
                .parquet_dir
                .join(format!("dt={day}"))
                .join(format!("part-cycle-{:010}.parquet", rec.cycle.max(0)));
            if !expected_pq.exists() {
                self.write_parquet(rec)?;
            }
        }
        Ok(inserted)
    }

    pub fn count_rows(&self) -> Result<i64, QbfLiveError> {
        self.ensure_table()?;
        let conn = Connection::open(&self.sqlite_path)?;
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM qbf_live_cache", [], |r| r.get(0))?;
        Ok(n)
    }

    fn write_atomic_json(&self, rec: &QbfLiveRecord) -> Result<(), QbfLiveError> {
        if let Some(parent) = self.json_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = self.json_path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(rec)?)?;
        fs::rename(tmp, &self.json_path)?;
        Ok(())
    }

    fn write_parquet(&self, rec: &QbfLiveRecord) -> Result<(), QbfLiveError> {
        let day = rec.ts_utc.get(0..10).unwrap_or("1970-01-01");
        let part_dir = self.parquet_dir.join(format!("dt={day}"));
        fs::create_dir_all(&part_dir)?;
        let file_path = part_dir.join(format!("part-cycle-{:010}.parquet", rec.cycle.max(0)));

        let schema = Arc::new(Schema::new(vec![
            Field::new("ts_utc", DataType::Utf8, false),
            Field::new("qbf_bias_approx", DataType::Float64, false),
            Field::new("wave_theta_approx", DataType::Float64, false),
            Field::new("cn_phi", DataType::Float64, false),
            Field::new("cn_concurrence", DataType::Float64, false),
            Field::new("phi_iit", DataType::Float64, false),
            Field::new("cn_status", DataType::Utf8, false),
            Field::new("cycle", DataType::Int64, false),
            Field::new("run_id", DataType::Utf8, false),
            Field::new("machine_id", DataType::Utf8, false),
            Field::new("writer_id", DataType::Utf8, false),
            Field::new("schema_version", DataType::Utf8, false),
        ]));

        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(StringArray::from(vec![rec.ts_utc.as_str()])),
                Arc::new(Float64Array::from(vec![rec.qbf_bias_approx])),
                Arc::new(Float64Array::from(vec![rec.wave_theta_approx])),
                Arc::new(Float64Array::from(vec![rec.cn_phi])),
                Arc::new(Float64Array::from(vec![rec.cn_concurrence])),
                Arc::new(Float64Array::from(vec![rec.phi_iit])),
                Arc::new(StringArray::from(vec![rec.cn_status.as_str()])),
                Arc::new(Int64Array::from(vec![rec.cycle])),
                Arc::new(StringArray::from(vec![rec.run_id.as_str()])),
                Arc::new(StringArray::from(vec![rec.machine_id.as_str()])),
                Arc::new(StringArray::from(vec![rec.writer_id.as_str()])),
                Arc::new(StringArray::from(vec![rec.schema_version.as_str()])),
            ],
        )
        .map_err(|e| QbfLiveError::Parquet(e.to_string()))?;

        let file = fs::File::create(file_path)?;
        let props = WriterProperties::builder().build();
        let mut writer =
            ArrowWriter::try_new(file, schema, Some(props)).map_err(|e| QbfLiveError::Parquet(e.to_string()))?;
        writer.write(&batch).map_err(|e| QbfLiveError::Parquet(e.to_string()))?;
        writer.close().map_err(|e| QbfLiveError::Parquet(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idempotent_write_and_drop_table_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let store = QbfLiveStore::new(dir.path());
        let r1 = QbfLiveRecord::new(1, 0.7, 0.8, 8.8, 0.9, 0.5, "cn_coherent", "run-1", "m-1", "w-1");
        assert!(store.write_record(&r1).unwrap());
        assert!(!store.write_record(&r1).unwrap()); // idempotente
        assert_eq!(store.count_rows().unwrap(), 1);

        // Simula rotacao / DROP TABLE e testa recriacao com continuidade de ts_utc
        let conn = Connection::open(store.sqlite_path()).unwrap();
        conn.execute("DROP TABLE qbf_live_cache", []).unwrap();
        drop(conn);

        let r2 = QbfLiveRecord::new(2, 0.72, 0.81, 8.9, 0.91, 0.52, "cn_coherent", "run-1", "m-1", "w-1");
        assert!(store.write_record(&r2).unwrap());
        assert_eq!(store.count_rows().unwrap(), 1);
        assert!(r2.ts_utc >= r1.ts_utc);
        // Parquet preserva ambos os ciclos mesmo apos DROP TABLE no SQLite
        let day = r1.ts_utc.get(0..10).unwrap();
        let pq_count = fs::read_dir(store.parquet_dir().join(format!("dt={day}"))).unwrap().count();
        assert_eq!(pq_count, 2);
    }
}

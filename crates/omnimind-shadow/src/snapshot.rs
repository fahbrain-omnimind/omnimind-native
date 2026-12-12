// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Partição Parquet por tick do serviço de contrato do gêmeo
//! (`shadow_ticks`).
//!
//! Layout `parquet/shadow_ticks/dt=YYYY-MM-DD/run=<run>/part-<cycle>.parquet`.
//! Uma linha por tick do **daemon de verdade** ([`crate::daemon`]), com o
//! veredito ternário, o contrato de persistência e a leitura da máquina.
//! Escrita atômica e relida no mesmo ciclo para verificar o round-trip.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arrow::array::{Array, Float64Array, StringArray, UInt32Array};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use chrono::{DateTime, Utc};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

/// Versão do schema.
pub const SCHEMA_VERSION: &str = "omnimind-shadow-tick/v1";

/// Uma linha por tick.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowSnapshot {
    /// Run lógico.
    pub run_id: String,
    /// Tick (1-based).
    pub cycle: u32,
    /// Epoch seconds.
    pub ts: f64,
    /// `operational|degraded`.
    pub status: String,
    /// Modo configurado (`observer_only|native_full_twin|auto_failover`).
    pub mode: String,
    /// Tipo do tick executado (`observer|native_full_twin`).
    pub kind: String,
    /// Failover engajado.
    pub failover_engaged: bool,
    /// Porta de Kleene (`-1|0|+1`).
    pub kleene: i8,
    /// Síndrome Hamming `[7,4,3]`.
    pub syndrome_7: u32,
    /// Canal faltoso (`null` = nenhum).
    pub faulty_channel: Option<u32>,
    /// Hold consultivo (nunca executa kill).
    pub advisory_hold: bool,
    /// Tryte empacotado.
    pub tryte: i32,
    /// Frame NSH publicado.
    pub nsh_published: bool,
    /// Bytes do frame NSH.
    pub nsh_frame_bytes: u32,
    /// `contract.fresh_enough` (`null` sem relatório).
    pub contract_fresh_enough: Option<u32>,
    /// `contract.decoupled_but_linked`.
    pub contract_decoupled_but_linked: Option<u32>,
    /// `contract.writer_visible_in_live`.
    pub contract_writer_visible_in_live: Option<u32>,
    /// Idade do estado primário (s) — `null` quando o primário está ausente.
    pub primary_age_s: Option<f64>,
    /// σ lido do payload do gêmeo.
    pub sigma: Option<f64>,
    /// maat lido do payload do gêmeo.
    pub maat: Option<f64>,
    /// Φ do payload (full-twin/loop) — `null` no observer.
    pub phi: Option<f64>,
    /// ψ do payload.
    pub psi: Option<f64>,
    /// ε do payload.
    pub epsilon: Option<f64>,
    /// Nível de pressão calibrado (`nominal|moderate|critical`).
    pub pressure_level: String,
    /// RAM usada (%).
    pub mem_used_pct: f64,
    /// Carga 1 min.
    pub load1: f64,
    /// Temperatura máxima de CPU (°C; 0.0 = ilegível).
    pub max_cpu_temp_c: f64,
    /// Duração do tick (ms).
    pub duration_ms: f64,
    /// Motivo de degradação.
    pub reason: Option<String>,
}

fn schema() -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new("run_id", DataType::Utf8, false),
        Field::new("cycle", DataType::UInt32, false),
        Field::new("ts", DataType::Float64, false),
        Field::new("status", DataType::Utf8, false),
        Field::new("mode", DataType::Utf8, false),
        Field::new("kind", DataType::Utf8, false),
        Field::new("failover_engaged", DataType::UInt32, false),
        Field::new("kleene", DataType::Int8, false),
        Field::new("syndrome_7", DataType::UInt32, false),
        Field::new("faulty_channel", DataType::UInt32, true),
        Field::new("advisory_hold", DataType::UInt32, false),
        Field::new("tryte", DataType::Int32, false),
        Field::new("nsh_published", DataType::UInt32, false),
        Field::new("nsh_frame_bytes", DataType::UInt32, false),
        Field::new("contract_fresh_enough", DataType::UInt32, true),
        Field::new("contract_decoupled_but_linked", DataType::UInt32, true),
        Field::new("contract_writer_visible_in_live", DataType::UInt32, true),
        Field::new("primary_age_s", DataType::Float64, true),
        Field::new("sigma", DataType::Float64, true),
        Field::new("maat", DataType::Float64, true),
        Field::new("phi", DataType::Float64, true),
        Field::new("psi", DataType::Float64, true),
        Field::new("epsilon", DataType::Float64, true),
        Field::new("pressure_level", DataType::Utf8, false),
        Field::new("mem_used_pct", DataType::Float64, false),
        Field::new("load1", DataType::Float64, false),
        Field::new("max_cpu_temp_c", DataType::Float64, false),
        Field::new("duration_ms", DataType::Float64, false),
        Field::new("reason", DataType::Utf8, true),
        Field::new("schema_version", DataType::Utf8, false),
    ]))
}

fn opt_u32(v: Option<u32>) -> UInt32Array {
    UInt32Array::from(vec![v])
}

fn batch(s: &ShadowSnapshot) -> Result<RecordBatch, parquet::errors::ParquetError> {
    let schema = schema();
    let cols: Vec<Arc<dyn Array>> = vec![
        Arc::new(StringArray::from(vec![s.run_id.as_str()])),
        Arc::new(UInt32Array::from(vec![s.cycle])),
        Arc::new(Float64Array::from(vec![s.ts])),
        Arc::new(StringArray::from(vec![s.status.as_str()])),
        Arc::new(StringArray::from(vec![s.mode.as_str()])),
        Arc::new(StringArray::from(vec![s.kind.as_str()])),
        Arc::new(UInt32Array::from(vec![u32::from(s.failover_engaged)])),
        Arc::new(arrow::array::Int8Array::from(vec![s.kleene])),
        Arc::new(UInt32Array::from(vec![s.syndrome_7])),
        Arc::new(opt_u32(s.faulty_channel)),
        Arc::new(UInt32Array::from(vec![u32::from(s.advisory_hold)])),
        Arc::new(arrow::array::Int32Array::from(vec![s.tryte])),
        Arc::new(UInt32Array::from(vec![u32::from(s.nsh_published)])),
        Arc::new(UInt32Array::from(vec![s.nsh_frame_bytes])),
        Arc::new(opt_u32(s.contract_fresh_enough)),
        Arc::new(opt_u32(s.contract_decoupled_but_linked)),
        Arc::new(opt_u32(s.contract_writer_visible_in_live)),
        Arc::new(Float64Array::from(vec![s.primary_age_s])),
        Arc::new(Float64Array::from(vec![s.sigma])),
        Arc::new(Float64Array::from(vec![s.maat])),
        Arc::new(Float64Array::from(vec![s.phi])),
        Arc::new(Float64Array::from(vec![s.psi])),
        Arc::new(Float64Array::from(vec![s.epsilon])),
        Arc::new(StringArray::from(vec![s.pressure_level.as_str()])),
        Arc::new(Float64Array::from(vec![s.mem_used_pct])),
        Arc::new(Float64Array::from(vec![s.load1])),
        Arc::new(Float64Array::from(vec![s.max_cpu_temp_c])),
        Arc::new(Float64Array::from(vec![s.duration_ms])),
        Arc::new(StringArray::from(vec![s.reason.as_deref()])),
        Arc::new(StringArray::from(vec![SCHEMA_VERSION])),
    ];
    RecordBatch::try_new(schema, cols).map_err(parquet::errors::ParquetError::from)
}

/// Caminho determinístico da partição.
pub fn partition_path(root: &Path, s: &ShadowSnapshot) -> PathBuf {
    let dt = DateTime::<Utc>::from_timestamp(s.ts as i64, 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "1970-01-01".to_string());
    root.join("parquet")
        .join("shadow_ticks")
        .join(format!("dt={dt}"))
        .join(format!("run={}", sanitize(&s.run_id)))
        .join(format!("part-{:06}.parquet", s.cycle))
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Escreve a partição de forma atômica.
pub fn write_cycle_partition(root: &Path, s: &ShadowSnapshot) -> Result<PathBuf, String> {
    let path = partition_path(root, s);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("parquet mkdir: {e}"))?;
    }
    let record = batch(s).map_err(|e| format!("parquet batch: {e}"))?;
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    {
        let file = File::create(&tmp).map_err(|e| format!("parquet create: {e}"))?;
        let props = WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            .set_created_by("omnimind-shadow/1.0".to_string())
            .build();
        let mut writer =
            ArrowWriter::try_new(file, record.schema(), Some(props)).map_err(|e| e.to_string())?;
        writer.write(&record).map_err(|e| e.to_string())?;
        writer.close().map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp, &path).map_err(|e| format!("parquet rename: {e}"))?;
    if let Some(parent) = path.parent() {
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(path)
}

fn col_f64(b: &RecordBatch, name: &str) -> Result<Vec<Option<f64>>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<Float64Array>()
        .ok_or_else(|| format!("{name} não é Float64"))?;
    Ok((0..arr.len())
        .map(|i| if arr.is_null(i) { None } else { Some(arr.value(i)) })
        .collect())
}

fn col_u32(b: &RecordBatch, name: &str) -> Result<Vec<Option<u32>>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<UInt32Array>()
        .ok_or_else(|| format!("{name} não é UInt32"))?;
    Ok((0..arr.len())
        .map(|i| if arr.is_null(i) { None } else { Some(arr.value(i)) })
        .collect())
}

fn col_i8(b: &RecordBatch, name: &str) -> Result<Vec<i8>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<arrow::array::Int8Array>()
        .ok_or_else(|| format!("{name} não é Int8"))?;
    Ok((0..arr.len()).map(|i| arr.value(i)).collect())
}

fn col_i32(b: &RecordBatch, name: &str) -> Result<Vec<i32>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<arrow::array::Int32Array>()
        .ok_or_else(|| format!("{name} não é Int32"))?;
    Ok((0..arr.len()).map(|i| arr.value(i)).collect())
}

fn col_str(b: &RecordBatch, name: &str) -> Result<Vec<String>, String> {
    let idx = b
        .schema()
        .index_of(name)
        .map_err(|_| format!("coluna {name}"))?;
    let arr = b
        .column(idx)
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or_else(|| format!("{name} não é Utf8"))?;
    Ok((0..arr.len()).map(|i| arr.value(i).to_string()).collect())
}

/// Lê as linhas de uma partição (round-trip).
pub fn read_rows(path: &Path) -> Result<Vec<ShadowSnapshot>, String> {
    let file = File::open(path).map_err(|e| format!("parquet open: {e}"))?;
    let builder =
        ParquetRecordBatchReaderBuilder::try_new(file).map_err(|e| format!("parquet: {e}"))?;
    let reader = builder.build().map_err(|e| format!("parquet reader: {e}"))?;
    let mut out = Vec::new();
    for b in reader {
        let b = b.map_err(|e| format!("parquet batch: {e}"))?;
        let run_id = col_str(&b, "run_id")?;
        let cycle = col_u32(&b, "cycle")?;
        let ts = col_f64(&b, "ts")?;
        let status = col_str(&b, "status")?;
        let mode = col_str(&b, "mode")?;
        let kind = col_str(&b, "kind")?;
        let failover = col_u32(&b, "failover_engaged")?;
        let kleene = col_i8(&b, "kleene")?;
        let syndrome = col_u32(&b, "syndrome_7")?;
        let faulty = col_u32(&b, "faulty_channel")?;
        let hold = col_u32(&b, "advisory_hold")?;
        let tryte = col_i32(&b, "tryte")?;
        let nsh_published = col_u32(&b, "nsh_published")?;
        let nsh_bytes = col_u32(&b, "nsh_frame_bytes")?;
        let fresh = col_u32(&b, "contract_fresh_enough")?;
        let decoupled = col_u32(&b, "contract_decoupled_but_linked")?;
        let visible = col_u32(&b, "contract_writer_visible_in_live")?;
        let primary_age = col_f64(&b, "primary_age_s")?;
        let sigma = col_f64(&b, "sigma")?;
        let maat = col_f64(&b, "maat")?;
        let phi = col_f64(&b, "phi")?;
        let psi = col_f64(&b, "psi")?;
        let epsilon = col_f64(&b, "epsilon")?;
        let pressure = col_str(&b, "pressure_level")?;
        let mem = col_f64(&b, "mem_used_pct")?;
        let load1 = col_f64(&b, "load1")?;
        let temp = col_f64(&b, "max_cpu_temp_c")?;
        let duration = col_f64(&b, "duration_ms")?;
        let reason = {
            let idx = b.schema().index_of("reason").map_err(|_| "coluna reason")?;
            let arr = b
                .column(idx)
                .as_any()
                .downcast_ref::<StringArray>()
                .ok_or_else(|| "reason não é Utf8".to_string())?;
            (0..arr.len())
                .map(|i| {
                    if arr.is_null(i) {
                        None
                    } else {
                        Some(arr.value(i).to_string())
                    }
                })
                .collect::<Vec<_>>()
        };
        for i in 0..b.num_rows() {
            out.push(ShadowSnapshot {
                run_id: run_id[i].clone(),
                cycle: cycle[i].unwrap_or(0),
                ts: ts[i].unwrap_or(0.0),
                status: status[i].clone(),
                mode: mode[i].clone(),
                kind: kind[i].clone(),
                failover_engaged: failover[i].unwrap_or(0) != 0,
                kleene: kleene[i],
                syndrome_7: syndrome[i].unwrap_or(0),
                faulty_channel: faulty[i],
                advisory_hold: hold[i].unwrap_or(0) != 0,
                tryte: tryte[i],
                nsh_published: nsh_published[i].unwrap_or(0) != 0,
                nsh_frame_bytes: nsh_bytes[i].unwrap_or(0),
                contract_fresh_enough: fresh[i],
                contract_decoupled_but_linked: decoupled[i],
                contract_writer_visible_in_live: visible[i],
                primary_age_s: primary_age[i],
                sigma: sigma[i],
                maat: maat[i],
                phi: phi[i],
                psi: psi[i],
                epsilon: epsilon[i],
                pressure_level: pressure[i].clone(),
                mem_used_pct: mem[i].unwrap_or(0.0),
                load1: load1[i].unwrap_or(0.0),
                max_cpu_temp_c: temp[i].unwrap_or(0.0),
                duration_ms: duration[i].unwrap_or(0.0),
                reason: reason[i].clone(),
            });
        }
    }
    Ok(out)
}

/// Resumo do lake de ticks.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LakeSummary {
    /// Raiz.
    pub root: PathBuf,
    /// Partições.
    pub partitions: u64,
    /// Linhas.
    pub rows: u64,
    /// Último arquivo.
    pub last_file: Option<PathBuf>,
}

/// Varre as partições somando linhas pelos footers.
pub fn scan(root: &Path) -> LakeSummary {
    let dir = root.join("parquet").join("shadow_ticks");
    let mut files = Vec::new();
    collect(&dir, &mut files);
    files.sort();
    let mut rows = 0u64;
    for f in &files {
        if let Ok(file) = File::open(f) {
            if let Ok(builder) = ParquetRecordBatchReaderBuilder::try_new(file) {
                rows += builder.metadata().file_metadata().num_rows().max(0) as u64;
            }
        }
    }
    LakeSummary {
        root: root.to_path_buf(),
        partitions: files.len() as u64,
        rows,
        last_file: files.last().cloned(),
    }
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("parquet") {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(cycle: u32) -> ShadowSnapshot {
        ShadowSnapshot {
            run_id: "run/shadow".into(),
            cycle,
            ts: 1_767_000_000.0 + f64::from(cycle),
            status: "operational".into(),
            mode: "observer_only".into(),
            kind: "observer".into(),
            failover_engaged: false,
            kleene: 1,
            syndrome_7: 0,
            faulty_channel: None,
            advisory_hold: false,
            tryte: 1234,
            nsh_published: true,
            nsh_frame_bytes: 2048,
            contract_fresh_enough: Some(1),
            contract_decoupled_but_linked: Some(1),
            contract_writer_visible_in_live: None,
            primary_age_s: None,
            sigma: Some(0.5),
            maat: Some(0.5),
            phi: None,
            psi: Some(0.4),
            epsilon: Some(0.1),
            pressure_level: "nominal".into(),
            mem_used_pct: 42.0,
            load1: 0.7,
            max_cpu_temp_c: 0.0,
            duration_ms: 1.5,
            reason: None,
        }
    }

    #[test]
    fn roundtrip_is_exact() {
        let dir = tempfile::tempdir().unwrap();
        let snap = sample(1);
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        assert_eq!(read_rows(&path).unwrap(), vec![snap]);
    }

    #[test]
    fn roundtrip_preserves_nulls_and_reason() {
        let dir = tempfile::tempdir().unwrap();
        let mut snap = sample(2);
        snap.phi = None;
        snap.contract_fresh_enough = None;
        snap.reason = Some("primário ausente".into());
        let path = write_cycle_partition(dir.path(), &snap).unwrap();
        let rows = read_rows(&path).unwrap();
        assert_eq!(rows[0].phi, None);
        assert_eq!(rows[0].contract_fresh_enough, None);
        assert_eq!(rows[0].reason.as_deref(), Some("primário ausente"));
    }

    #[test]
    fn scan_counts_partitions() {
        let dir = tempfile::tempdir().unwrap();
        for c in 1..=2 {
            write_cycle_partition(dir.path(), &sample(c)).unwrap();
        }
        let s = scan(dir.path());
        assert_eq!(s.partitions, 2);
        assert_eq!(s.rows, 2);
    }
}

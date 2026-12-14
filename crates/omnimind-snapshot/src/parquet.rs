// SPDX-License-Identifier: Apache-2.0
//! Escrita atômica Parquet / JSON e o esqueleto comum de uma partição por ciclo.
//!
//! - [`ParquetSink`] — escrita atômica Parquet (`<dest>.tmp` + rename), com
//!   `write_batch` / `write` / `finish`; o schema vem do primeiro batch (igual
//!   aos 7 `snapshot.rs` atuais, que passam o schema do seu domínio).
//! - [`CycleSink`] — combina Parquet (partição por ciclo) e JSON cru no mesmo
//!   diretório (`part-<cycle>.json`), opcional.
//! - [`write_cycle_parquet`] / [`write_cycle_json`] — utilidades diretas.
//!
//! Escrita atômica: `<dest>.tmp` + rename + fsync do diretório pai.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use arrow::record_batch::RecordBatch;
use parquet::arrow::ArrowWriter;
use parquet::basic::Compression;
use parquet::file::properties::WriterProperties;

/// Escreve bytes de forma atômica: `<dest>.tmp.<pid>.<seq>` + rename +
/// fsync do diretório pai. O nome temporário inclui PID e um contador
/// monotônico para que escritores concorrentes no mesmo destino não se
/// tranchem/truncem o mesmo `.tmp`.
static WRITE_SEQ: AtomicU64 = AtomicU64::new(0);

fn atomic_tmp_path(dest: &Path) -> PathBuf {
    let seq = WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "out".into());
    dest.with_file_name(format!("{name}.tmp.{}.{seq}", std::process::id()))
}

/// Escreve bytes de forma atômica: `<dest>.tmp.<pid>.<seq>` + rename +
/// fsync do diretório pai. Retorna o caminho final.
pub fn atomic_write(dest: &Path, bytes: &[u8]) -> Result<PathBuf, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let tmp = atomic_tmp_path(dest);
    let result = (|| -> Result<PathBuf, String> {
        {
            let mut file = File::create(&tmp)
                .map_err(|e| format!("create {}: {e}", tmp.display()))?;
            file.write_all(bytes)
                .map_err(|e| format!("write {}: {e}", tmp.display()))?;
            file.sync_all()
                .map_err(|e| format!("sync {}: {e}", tmp.display()))?;
        }
        fs::rename(&tmp, dest)
            .map_err(|e| format!("rename {} -> {}: {e}", tmp.display(), dest.display()))?;
        if let Some(parent) = dest.parent() {
            if let Ok(dir) = File::open(parent) {
                let _ = dir.sync_all();
            }
        }
        Ok(dest.to_path_buf())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Writer Parquet comum (SNAPPY + `created_by`).
pub struct ParquetWriter {
    created_by: String,
}

impl ParquetWriter {
    /// Cria o writer configurado com `created_by` e compressão SNAPPY.
    pub fn new(created_by: impl Into<String>) -> Self {
        Self {
            created_by: created_by.into(),
        }
    }

    fn properties(&self) -> WriterProperties {
        WriterProperties::builder()
            .set_compression(Compression::SNAPPY)
            .set_created_by(self.created_by.clone())
            .build()
    }
}

/// Sink de escrita Parquet atômica para um destino final.
///
/// O schema vem do primeiro batch (igual aos 7 `snapshot.rs` atuais). Escreve em
/// `<dest>.tmp`, renomeia no `finish`.
pub struct ParquetSink {
    path: PathBuf,
    tmp: PathBuf,
    writer: Option<ArrowWriter<File>>,
    props: WriterProperties,
}

impl ParquetSink {
    /// Abre o arquivo temporário `<dest>.tmp`.
    pub fn new(path: PathBuf, created_by: impl Into<String>) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
        let tmp = atomic_tmp_path(&path);
        let _ = File::create(&tmp).map_err(|e| format!("create {}: {e}", tmp.display()))?;
        Ok(Self {
            path,
            tmp,
            writer: None,
            props: ParquetWriter::new(created_by).properties(),
        })
    }

    /// Escreve um batch (abre o writer no primeiro).
    pub fn write_batch(&mut self, batch: &RecordBatch) -> Result<(), String> {
        if self.writer.is_none() {
            let file = File::create(&self.tmp)
                .map_err(|e| format!("create {}: {e}", self.tmp.display()))?;
            let mut writer =
                ArrowWriter::try_new(file, batch.schema().clone(), Some(self.props.clone()))
                    .map_err(|e| format!("parquet writer: {e}"))?;
            writer
                .write(batch)
                .map_err(|e| format!("parquet write: {e}"))?;
            self.writer = Some(writer);
        } else {
            let writer = self.writer.as_mut().unwrap();
            writer
                .write(batch)
                .map_err(|e| format!("parquet write: {e}"))?;
        }
        Ok(())
    }

    /// Escreve um único batch e fecha (atômico).
    pub fn write(&mut self, batch: &RecordBatch) -> Result<PathBuf, String> {
        self.write_batch(batch)?;
        self.finish()
    }

    /// Fecha o writer, renomeia `.tmp` para o destino e sincroniza o diretório.
    pub fn finish(&mut self) -> Result<PathBuf, String> {
        if let Some(writer) = self.writer.take() {
            writer.close().map_err(|e| format!("parquet close: {e}"))?;
        }
        let bytes = fs::read(&self.tmp).map_err(|e| format!("read {}: {e}", self.tmp.display()))?;
        atomic_write(&self.path, &bytes)
    }
}

/// Escreve um `RecordBatch` num arquivo Parquet atômico.
pub fn write_cycle_parquet(
    path: &Path,
    batch: &RecordBatch,
    created_by: &str,
) -> Result<PathBuf, String> {
    let mut sink = ParquetSink::new(path.to_path_buf(), created_by)?;
    sink.write(batch)?;
    Ok(path.to_path_buf())
}

/// Escreve bytes JSON de forma atômica (`<dest>.tmp` + rename).
pub fn write_cycle_json(path: &Path, json: &str) -> Result<PathBuf, String> {
    atomic_write(path, json.as_bytes())
}

/// Combina Parquet + JSON de um ciclo no mesmo diretório.
pub struct CycleSink {
    parquet: ParquetSink,
    json_path: Option<PathBuf>,
    json: Option<String>,
}

impl CycleSink {
    /// Cria o sink Parquet e, se `json_path` for informado, prepara o JSON cru.
    pub fn new(
        parquet_path: PathBuf,
        created_by: impl Into<String>,
        json_path: Option<PathBuf>,
        json: Option<String>,
    ) -> Result<Self, String> {
        Ok(Self {
            parquet: ParquetSink::new(parquet_path, created_by)?,
            json_path,
            json,
        })
    }

    /// Escreve o batch Parquet.
    pub fn write_batch(&mut self, batch: &RecordBatch) -> Result<(), String> {
        self.parquet.write_batch(batch)
    }

    /// Escreve o payload JSON cru (se configurado), de forma atômica.
    pub fn write_json(&mut self) -> Result<(), String> {
        if let (Some(path), Some(body)) = (&self.json_path, &self.json) {
            write_cycle_json(path, body)?;
        }
        Ok(())
    }

    /// Fecha Parquet (renomeia `.tmp`) e, se configurado, escreve o JSON.
    pub fn finish(mut self) -> Result<PathBuf, String> {
        self.write_json()?;
        self.parquet.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_creates_parents_and_replaces_without_tmp() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("nested").join("out.json");

        assert_eq!(atomic_write(&dest, b"one").unwrap(), dest);
        assert_eq!(fs::read(&dest).unwrap(), b"one");

        atomic_write(&dest, b"two").unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"two");

        let leftovers: Vec<_> = fs::read_dir(dest.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty(), "tmp órfãos: {leftovers:?}");
    }

    #[test]
    fn atomic_write_concurrent_writers_publish_complete_files() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("metrics.json");
        let mut handles = Vec::new();

        for writer in 0..8u32 {
            let dest = dest.to_path_buf();
            handles.push(std::thread::spawn(move || {
                for i in 0..40u32 {
                    atomic_write(&dest, format!("w{writer}-{i}").as_bytes()).unwrap();
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }

        let content = fs::read_to_string(&dest).unwrap();
        let (writer, cycle) = content
            .split_once('-')
            .unwrap_or_else(|| panic!("conteúdo corrompido: {content:?}"));
        let writer: u32 = writer
            .strip_prefix('w')
            .unwrap_or_else(|| panic!("prefixo inesperado: {content:?}"))
            .parse()
            .unwrap();
        let cycle: u32 = cycle.parse().unwrap();
        assert!(writer < 8 && cycle < 40, "payload truncado: {content:?}");

        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty(), "tmp órfãos: {leftovers:?}");
    }
}

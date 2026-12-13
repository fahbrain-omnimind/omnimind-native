// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Assinatura genérica de um snapshot por ciclo.
//!
//! Um `SnapshotRow` descreve uma linha de domínio (o `CycleSnapshot`/`IitSnapshot`/
//! `ShadowSnapshot` de cada crate). As implementações dos 7 `snapshot.rs`
//! fornecem `schema` (tipos Parquet), `columns` (arrays Arrow por linha) e
//! `from_batches` (leitura de volta), permitindo que o escritor/leitor comum
//! (`omnimind_snapshot::lake`) seja reutilizado sem duplicar lógica.

use std::sync::Arc;

use arrow::array::Array;
use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;

/// Schema Parquet de uma partição de snapshot (inclui `schema_version`).
pub type SnapshotSchema = Schema;

/// Linha de snapshot com acesso uniforme às colunas Arrow.
pub trait SnapshotRow {
    /// Nomes dos campos no ordem do schema (para validação).
    fn column_names() -> Vec<String>;

    /// Arrays Arrow de uma linha, na ordem do schema.
    fn columns(&self) -> Vec<Arc<dyn Array>>;

    /// Schema Parquet (tipos + nulos) desta linha.
    fn schema() -> Arc<Schema>;

    /// Converte `batches` (um ou vários) em `Vec<Self>`.
    fn from_batches(batches: &[RecordBatch]) -> Result<Vec<Self>, String>
    where
        Self: Sized;
}

/// Valida que um `RecordBatch` tem exatamente as colunas esperadas por `row`.
pub fn validate_batch<T: SnapshotRow>(batch: &RecordBatch) -> Result<(), String> {
    let expected = T::column_names();
    let actual: Vec<String> = batch
        .schema()
        .fields()
        .iter()
        .map(|f| f.name().clone())
        .collect();
    if expected != actual {
        return Err(format!(
            "schema incompatível: esperado {expected:?}, obtido {actual:?}"
        ));
    }
    Ok(())
}

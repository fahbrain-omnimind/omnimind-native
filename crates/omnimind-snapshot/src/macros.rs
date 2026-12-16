// SPDX-License-Identifier: Apache-2.0
//! Helpers comuns para implementar os 7 `snapshot.rs`.
//!
//! Cada crate define:
//! - `SnapshotRow` para seu tipo de domínio (`CycleSnapshot`, `IitSnapshot`,
//!   `ShadowSnapshot`), com `schema`, `columns` e `from_batches`;
//! - `SnapshotLocation` com `run_id`/`ts`/`cycle` (campos de caminho);
//! - `SCHEMA_VERSION`, `partition_path`, `write_cycle_partition`, `read_rows`,
//!   `scan`, `LakeSummary` e os testes, que delegam para `omnimind_snapshot`.
//!
//! O schema Parquet (tipos/nulos) é definido no crate de domínio; o comum é
//! escrita atômica, leitura de round-trip e varredura do lake.

use std::path::{Path, PathBuf};

use arrow::array::{
    Array, Float64Array, Int32Array, Int64Array, Int8Array, StringArray, UInt32Array,
};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;

/// Cria um campo obrigatório (`nullable=false`).
pub fn field(name: &str, data_type: DataType) -> Field {
    Field::new(name, data_type, false)
}

/// Cria um campo opcional (`nullable=true`).
pub fn opt_field(name: &str, data_type: DataType) -> Field {
    Field::new(name, data_type, true)
}

/// Cria um campo de string obrigatório.
pub fn string_field(name: &str) -> Field {
    field(name, DataType::Utf8)
}

/// Cria um campo de string opcional.
pub fn opt_string_field(name: &str) -> Field {
    opt_field(name, DataType::Utf8)
}

/// Cria um campo `u32` obrigatório.
pub fn u32_field(name: &str) -> Field {
    field(name, DataType::UInt32)
}

/// Cria um campo `u32` opcional.
pub fn opt_u32_field(name: &str) -> Field {
    opt_field(name, DataType::UInt32)
}

/// Cria um campo `i64` obrigatório.
pub fn i64_field(name: &str) -> Field {
    field(name, DataType::Int64)
}

/// Cria um campo `i64` opcional.
pub fn opt_i64_field(name: &str) -> Field {
    opt_field(name, DataType::Int64)
}

/// Cria um campo `f64` obrigatório.
pub fn f64_field(name: &str) -> Field {
    field(name, DataType::Float64)
}

/// Cria um campo `f64` opcional.
pub fn opt_f64_field(name: &str) -> Field {
    opt_field(name, DataType::Float64)
}

/// Cria um campo `i8` obrigatório.
pub fn i8_field(name: &str) -> Field {
    field(name, DataType::Int8)
}

/// Cria um campo `i32` obrigatório.
pub fn i32_field(name: &str) -> Field {
    field(name, DataType::Int32)
}

/// Linha de snapshot com acesso uniforme às colunas Arrow.
/// Reexport do trait de domínio (ver `types`).
pub trait SnapshotRow {
    /// Nome dos campos na ordem do schema.
    fn column_names() -> Vec<String>;
    /// Arrays Arrow de uma linha, na ordem do schema.
    fn columns(&self) -> Vec<std::sync::Arc<dyn Array>>;
    /// Schema Parquet (tipos + nulos) desta linha.
    fn schema() -> std::sync::Arc<Schema>;
    /// Converte batches em linhas (round-trip).
    fn from_batches(batches: &[RecordBatch]) -> Result<Vec<Self>, String>
    where
        Self: Sized;
}

/// Campos de localização de uma linha (caminho da partição).
pub trait SnapshotLocation {
    fn run_id(&self) -> &str;
    fn ts(&self) -> f64;
    fn cycle(&self) -> u32;
}

/// Caminho determinístico da partição:
/// `<root>/parquet/<lake>/dt=YYYY-MM-DD/run=<run>/part-<cycle:06>.parquet`.
pub fn partition_path(root: &Path, lake: &str, run_id: &str, ts: f64, cycle: u32) -> PathBuf {
    crate::cycle::partition_path(root, lake, run_id, ts, cycle)
}

/// Sanitiza um identificador para componente de caminho.
pub fn sanitize(s: &str) -> String {
    crate::cycle::sanitize(s)
}

/// Escreve uma partição Parquet atômica (`.tmp` + rename) e devolve o caminho.
pub fn write_cycle_partition<T: SnapshotRow + SnapshotLocation>(
    root: &Path,
    lake: &str,
    created_by: &str,
    row: &T,
) -> Result<PathBuf, String> {
    let path = partition_path(root, lake, row.run_id(), row.ts(), row.cycle());
    let batch = RecordBatch::try_new(T::schema(), row.columns())
        .map_err(|e| format!("parquet batch: {e}"))?;
    let mut sink = crate::parquet::ParquetSink::new(path.clone(), created_by)?;
    sink.write(&batch)?;
    Ok(path)
}

/// Lê as linhas de uma partição Parquet (round-trip).
pub fn read_rows<T: SnapshotRow>(path: &Path) -> Result<Vec<T>, String> {
    crate::lake::read_rows::<T>(path)
}

/// Resumo do lake de um serviço.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LakeSummary {
    /// Raiz do lake (`<root>/parquet/<lake>`).
    pub root: PathBuf,
    /// Número de partições.
    pub partitions: u64,
    /// Total de linhas.
    pub rows: u64,
    /// Último arquivo.
    pub last_file: Option<PathBuf>,
}

/// Varre as partições de um lake somando linhas pelos footers.
pub fn scan<T: SnapshotRow>(root: &Path, lake: &str) -> LakeSummary {
    let summary = crate::lake::scan::<T>(root, lake);
    LakeSummary {
        root: summary.root,
        partitions: summary.partitions,
        rows: summary.rows,
        last_file: summary.last_file,
    }
}

// --- helpers de coluna Arrow (escrita) ---

/// Monta `UInt32Array` de um valor opcional.
pub fn opt_u32(v: Option<u32>) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(UInt32Array::from(vec![v]))
}

/// Monta `Float64Array` de um valor opcional.
pub fn opt_f64(v: Option<f64>) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(Float64Array::from(vec![v]))
}

/// Monta `Int64Array` de um valor opcional.
pub fn opt_i64(v: Option<i64>) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(Int64Array::from(vec![v]))
}

/// Monta `Int8Array` de um valor opcional.
pub fn opt_i8(v: Option<i8>) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(Int8Array::from(vec![v]))
}

/// Monta `StringArray` de um valor opcional.
pub fn opt_str(v: Option<&str>) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(StringArray::from(vec![v]))
}

/// Monta `UInt32Array` de um valor (obrigatório).
pub fn u32_arr(v: u32) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(UInt32Array::from(vec![v]))
}

/// Monta `Float64Array` de um valor (obrigatório).
pub fn f64_arr(v: f64) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(Float64Array::from(vec![v]))
}

/// Monta `Int64Array` de um valor (obrigatório).
pub fn i64_arr(v: i64) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(Int64Array::from(vec![v]))
}

/// Monta `Int32Array` de um valor (obrigatório).
pub fn i32_arr(v: i32) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(Int32Array::from(vec![v]))
}

/// Monta `StringArray` de um valor (obrigatório).
pub fn str_arr(v: &str) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(StringArray::from(vec![v]))
}

/// Monta `Int8Array` de um valor (obrigatório).
pub fn i8_arr(v: i8) -> std::sync::Arc<dyn Array> {
    std::sync::Arc::new(Int8Array::from(vec![v]))
}

// --- helpers de leitura de coluna (Arrow) ---

/// Coluna `f64` opcional.
pub fn col_f64(b: &RecordBatch, name: &str) -> Result<Vec<Option<f64>>, String> {
    crate::lake_files::col_f64(b, name)
}

/// Coluna `u32` opcional.
pub fn col_u32(b: &RecordBatch, name: &str) -> Result<Vec<Option<u32>>, String> {
    crate::lake_files::col_u32(b, name)
}

/// Coluna `i64` opcional.
pub fn col_i64(b: &RecordBatch, name: &str) -> Result<Vec<Option<i64>>, String> {
    crate::lake_files::col_i64(b, name)
}

/// Coluna `i8`.
pub fn col_i8(b: &RecordBatch, name: &str) -> Result<Vec<i8>, String> {
    crate::lake_files::col_i8(b, name)
}

/// Coluna `String` opcional.
pub fn col_str(b: &RecordBatch, name: &str) -> Result<Vec<Option<String>>, String> {
    crate::lake_files::col_str(b, name)
}

/// Gera a API pública padrão de partição/lake (`partition_path`, `write_cycle_partition`,
/// `read_rows`, `LakeSummary`, `scan`) para o `CycleSnapshot` do crate chamador.
#[macro_export]
macro_rules! define_snapshot_lake_api {
    ($lake:expr, $schema_tag:expr) => {
        /// Caminho determinístico da partição do ciclo.
        pub fn partition_path(root: &std::path::Path, snap: &CycleSnapshot) -> std::path::PathBuf {
            $crate::cycle::partition_path(root, $lake, &snap.run_id, snap.ts, snap.cycle)
        }

        /// Escreve a partição do ciclo de forma atômica.
        pub fn write_cycle_partition(
            root: &std::path::Path,
            snap: &CycleSnapshot,
        ) -> Result<std::path::PathBuf, String> {
            $crate::write_cycle_parquet(root, $lake, $schema_tag, snap)
        }

        /// Lê as linhas de uma partição (usado para verificar round-trip).
        pub fn read_rows(path: &std::path::Path) -> Result<Vec<CycleSnapshot>, String> {
            $crate::read_rows(path)
        }

        /// Resumo do lake.
        #[derive(Debug, Clone, Default, PartialEq)]
        pub struct LakeSummary {
            /// Raiz.
            pub root: std::path::PathBuf,
            /// Número de partições.
            pub partitions: u64,
            /// Total de linhas.
            pub rows: u64,
            /// Último arquivo.
            pub last_file: Option<std::path::PathBuf>,
        }

        /// Varre as partições somando linhas pelos footers.
        pub fn scan(root: &std::path::Path) -> LakeSummary {
            let summary = $crate::scan::<CycleSnapshot>(root, $lake);
            LakeSummary {
                root: summary.root,
                partitions: summary.partitions,
                rows: summary.rows,
                last_file: summary.last_file,
            }
        }
    };
}

/// Helpers internos para `define_cycle_snapshot!` (conversão de tipos Arrow por campo).
#[macro_export]
macro_rules! __snap_col {
    ($self:ident, $field:ident, String) => { $crate::macros::str_arr(&$self.$field) };
    ($self:ident, $field:ident, opt_str) => { $crate::macros::opt_str($self.$field.as_deref()) };
    ($self:ident, $field:ident, u32) => { $crate::macros::u32_arr($self.$field) };
    ($self:ident, $field:ident, opt_u32) => { $crate::macros::opt_u32($self.$field) };
    ($self:ident, $field:ident, i8) => { $crate::macros::i8_arr($self.$field) };
    ($self:ident, $field:ident, i32) => { $crate::macros::i32_arr($self.$field) };
    ($self:ident, $field:ident, i64) => { $crate::macros::i64_arr($self.$field) };
    ($self:ident, $field:ident, f64) => { $crate::macros::f64_arr($self.$field) };
    ($self:ident, $field:ident, opt_f64) => { $crate::macros::opt_f64($self.$field) };
    ($self:ident, $field:ident, bool) => { $crate::macros::u32_arr(u32::from($self.$field)) };
    ($self:ident, $field:ident, opt_bool) => { $crate::macros::opt_u32($self.$field.map(u32::from)) };
}

#[macro_export]
macro_rules! __snap_field {
    ($name:expr, String) => { $crate::macros::string_field($name) };
    ($name:expr, opt_str) => { $crate::macros::opt_field($name, ::arrow::datatypes::DataType::Utf8) };
    ($name:expr, u32) => { $crate::macros::u32_field($name) };
    ($name:expr, opt_u32) => { $crate::macros::opt_field($name, ::arrow::datatypes::DataType::UInt32) };
    ($name:expr, i8) => { $crate::macros::i8_field($name) };
    ($name:expr, i32) => { $crate::macros::i32_field($name) };
    ($name:expr, i64) => { $crate::macros::i64_field($name) };
    ($name:expr, f64) => { $crate::macros::f64_field($name) };
    ($name:expr, opt_f64) => { $crate::macros::opt_field($name, ::arrow::datatypes::DataType::Float64) };
    ($name:expr, bool) => { $crate::macros::u32_field($name) };
    ($name:expr, opt_bool) => { $crate::macros::opt_field($name, ::arrow::datatypes::DataType::UInt32) };
}

#[macro_export]
macro_rules! __snap_rd {
    ($b:ident, $name:expr, String) => { $crate::lake_files::col_str($b, $name)? };
    ($b:ident, $name:expr, opt_str) => { $crate::lake_files::col_str($b, $name)? };
    ($b:ident, $name:expr, u32) => { $crate::lake_files::col_u32($b, $name)? };
    ($b:ident, $name:expr, opt_u32) => { $crate::lake_files::col_u32($b, $name)? };
    ($b:ident, $name:expr, i8) => { $crate::lake_files::col_i8($b, $name)? };
    ($b:ident, $name:expr, i32) => { $crate::lake_files::col_i32($b, $name)? };
    ($b:ident, $name:expr, i64) => { $crate::lake_files::col_i64($b, $name)? };
    ($b:ident, $name:expr, f64) => { $crate::lake_files::col_f64($b, $name)? };
    ($b:ident, $name:expr, opt_f64) => { $crate::lake_files::col_f64($b, $name)? };
    ($b:ident, $name:expr, bool) => { $crate::lake_files::col_u32($b, $name)? };
    ($b:ident, $name:expr, opt_bool) => { $crate::lake_files::col_u32($b, $name)? };
}

#[macro_export]
macro_rules! __snap_val {
    ($col:ident, $i:ident, String) => { $col[$i].clone().unwrap_or_default() };
    ($col:ident, $i:ident, opt_str) => { $col[$i].clone() };
    ($col:ident, $i:ident, u32) => { $col[$i].unwrap_or(0) };
    ($col:ident, $i:ident, opt_u32) => { $col[$i] };
    ($col:ident, $i:ident, i8) => { $col[$i] };
    ($col:ident, $i:ident, i32) => { $col[$i] };
    ($col:ident, $i:ident, i64) => { $col[$i].unwrap_or(0) };
    ($col:ident, $i:ident, f64) => { $col[$i].unwrap_or(0.0) };
    ($col:ident, $i:ident, opt_f64) => { $col[$i] };
    ($col:ident, $i:ident, bool) => { $col[$i].unwrap_or(0) != 0 };
    ($col:ident, $i:ident, opt_bool) => { $col[$i].map(|v| v != 0) };
}

#[macro_export]
macro_rules! __snap_rust_ty {
    (String) => { String };
    (opt_str) => { Option<String> };
    (u32) => { u32 };
    (opt_u32) => { Option<u32> };
    (i8) => { i8 };
    (i32) => { i32 };
    (i64) => { i64 };
    (f64) => { f64 };
    (opt_f64) => { Option<f64> };
    (bool) => { bool };
    (opt_bool) => { Option<bool> };
}

/// Gera `CycleSnapshot`, `SnapshotLocation`, `SnapshotRow` e a API do lake Parquet.
#[macro_export]
macro_rules! define_cycle_snapshot {
    (
        schema_version: $schema_version:expr,
        lake: $lake:expr,
        tag: $tag:expr,
        fields: [ $( $field:ident : $kind:tt ),* $(,)? ]
    ) => {
        pub const SCHEMA_VERSION: &str = $schema_version;
        pub const LAKE: &str = $lake;

        #[derive(Debug, Clone, PartialEq)]
        pub struct CycleSnapshot {
            $( pub $field: $crate::__snap_rust_ty!($kind), )*
        }

        impl $crate::macros::SnapshotLocation for CycleSnapshot {
            fn run_id(&self) -> &str { &self.run_id }
            fn ts(&self) -> f64 { self.ts }
            fn cycle(&self) -> u32 { self.cycle }
        }

        impl $crate::macros::SnapshotRow for CycleSnapshot {
            fn column_names() -> Vec<String> {
                vec![ $( stringify!($field).into(), )* "schema_version".into() ]
            }

            fn columns(&self) -> Vec<::std::sync::Arc<dyn ::arrow::array::Array>> {
                vec![
                    $( $crate::__snap_col!(self, $field, $kind), )*
                    $crate::macros::str_arr(SCHEMA_VERSION),
                ]
            }

            fn schema() -> ::std::sync::Arc<::arrow::datatypes::Schema> {
                ::std::sync::Arc::new(::arrow::datatypes::Schema::new(vec![
                    $( $crate::__snap_field!(stringify!($field), $kind), )*
                    $crate::macros::string_field("schema_version"),
                ]))
            }

            fn from_batches(
                batches: &[::arrow::record_batch::RecordBatch],
            ) -> Result<Vec<CycleSnapshot>, String> {
                let mut out = Vec::new();
                for b in batches {
                    $( let $field = $crate::__snap_rd!(b, stringify!($field), $kind); )*
                    for i in 0..b.num_rows() {
                        out.push(CycleSnapshot {
                            $( $field: $crate::__snap_val!($field, i, $kind), )*
                        });
                    }
                }
                Ok(out)
            }
        }

        $crate::define_snapshot_lake_api!(LAKE, $tag);
    };
}

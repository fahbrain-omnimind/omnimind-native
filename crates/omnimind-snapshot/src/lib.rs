// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-snapshot`: biblioteca pura com a lógica comum das partições
//! Parquet/JSON/SQLite por ciclo compartilhada pelos 7 `snapshot.rs`.
//!
//! Crate sem binário, sem SQLite próprio, sem serviço (`kind: library`,
//! `status: not_applicable` no `runtime/manifest.yaml`): é dependência dos
//! crates `omnimind-affect`, `-bayesian`, `-consciousness`, `-iit`,
//! `-septenary`, `-shadow` e `-ternary`.

pub mod cycle;
pub mod lake;
pub mod lake_files;
pub mod macros;
pub mod parquet;
pub mod sqlite;
pub mod types;

pub use cycle::partition_path;
pub use cycle::{cycle_dir, dt_utc, lake_dir, sanitize};
pub use lake::{batch, read_rows, scan, write_cycle_parquet, LakeSummary};
pub use lake_files::{
    col_f64, col_i32, col_i64, col_i8, col_str, col_u32, collect_files_sorted,
    collect_parquet_files, rows_from_files,
};
pub use macros::{
    f64_arr, f64_field, i32_arr, i32_field, i64_arr, i64_field, i8_arr, i8_field, opt_f64,
    opt_f64_field, opt_field, opt_i64, opt_i64_field, opt_i8, opt_str, opt_string_field, opt_u32,
    opt_u32_field, str_arr, string_field, u32_arr, u32_field, SnapshotLocation, SnapshotRow,
};
pub use parquet::{atomic_write, write_cycle_json, CycleSink, ParquetSink, ParquetWriter};
pub use sqlite::{
    collect_sqlite_tables, insert_cycle, open_state_db, read_sqlite_rows, snapshot_table,
    state_db_path, table_exists,
};
pub use types::{validate_batch, SnapshotSchema};

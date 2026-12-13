// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Escrita/leitura atômica em SQLite (WAL, `synchronous=NORMAL`) para as tabelas
//! de snapshot dos 7 serviços.
//!
//! As tabelas de snapshot já existem no banco do serviço (`<service>_cycles`).
//! Aqui fornecemos:
//! - [`CycleSqlite`] — conexão configurada (WAL + NORMAL) e helpers de caminho;
//! - [`insert_cycle`] / [`read_sqlite_rows`] / [`read_sqlite_table`] —
//!   insert/leitura de uma linha/tabela sem duplicar SQL entre os 7 crates;
//! - [`collect_sqlite_tables`] — varredura de tabelas (diagnóstico/scan).

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};

/// Caminho do SQLite de estado: `<state_dir>/state.sqlite`.
pub fn state_db_path(state_dir: &Path) -> PathBuf {
    state_dir.join("state.sqlite")
}

/// Abre o SQLite de estado com `journal_mode=WAL` e `synchronous=NORMAL`.
pub fn open_state_db(state_dir: &Path) -> Result<Connection, String> {
    let path = state_db_path(state_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("sqlite mkdir {}: {e}", parent.display()))?;
    }
    let conn =
        Connection::open(&path).map_err(|e| format!("sqlite open {}: {e}", path.display()))?;
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(|e| format!("sqlite pragma journal_mode: {e}"))?;
    conn.pragma_update(None, "synchronous", "NORMAL")
        .map_err(|e| format!("sqlite pragma synchronous: {e}"))?;
    Ok(conn)
}

/// Nome da tabela de snapshot por serviço (`<service>_cycles`).
pub fn snapshot_table(service: &str) -> String {
    format!("{service}_cycles")
}

/// `INSERT INTO <table> VALUES (?,...)` com os parâmetros fornecidos.
pub fn insert_cycle(
    conn: &Connection,
    table: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Result<usize, String> {
    let placeholders = std::iter::repeat("?")
        .take(params.len())
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!("INSERT INTO {table} VALUES ({placeholders})");
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("sqlite prepare insert {table}: {e}"))?;
    stmt.execute(params)
        .map_err(|e| format!("sqlite insert {table}: {e}"))
}

/// Lê uma tabela inteira como `Vec<Vec<String>>` (colunas em ordem do schema).
pub fn read_sqlite_rows(conn: &Connection, table: &str) -> Result<Vec<Vec<String>>, String> {
    let mut stmt = conn
        .prepare(&format!("SELECT * FROM {table}"))
        .map_err(|e| format!("sqlite prepare select {table}: {e}"))?;
    let cols = stmt.column_count();
    let rows = stmt
        .query_map([], |row| {
            let mut out = Vec::with_capacity(cols);
            for i in 0..cols {
                let value: rusqlite::types::Value = row.get(i)?;
                out.push(match value {
                    rusqlite::types::Value::Null => String::new(),
                    rusqlite::types::Value::Integer(i) => i.to_string(),
                    rusqlite::types::Value::Real(f) => f.to_string(),
                    rusqlite::types::Value::Text(t) => t,
                    rusqlite::types::Value::Blob(b) => format!("{b:?}"),
                });
            }
            Ok(out)
        })
        .map_err(|e| format!("sqlite query {table}: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("sqlite rows {table}: {e}"))
}

/// Lista os nomes das tabelas do banco (ordem alfabética).
pub fn collect_sqlite_tables(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
        .map_err(|e| format!("sqlite prepare tables: {e}"))?;
    let names = stmt
        .query_map([], |row| row.get(0))
        .map_err(|e| format!("sqlite query tables: {e}"))?;
    names
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("sqlite tables: {e}"))
}

/// Verifica se uma tabela existe.
pub fn table_exists(conn: &Connection, table: &str) -> Result<bool, String> {
    let exists: Option<String> = conn
        .query_row(
            "SELECT name FROM sqlite_master WHERE type='table' AND name=?1 LIMIT 1",
            [table],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("sqlite exists {table}: {e}"))?;
    Ok(exists.is_some())
}

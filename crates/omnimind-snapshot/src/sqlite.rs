// SPDX-License-Identifier: Apache-2.0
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
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};

/// Caminho do SQLite de estado: `<state_dir>/state.sqlite`.
pub fn state_db_path(state_dir: &Path) -> PathBuf {
    state_dir.join("state.sqlite")
}

/// Abre o SQLite de estado com `journal_mode=WAL`, `synchronous=NORMAL` e
/// `busy_timeout=5s`: sem isso, um leitor/write concorrente (snapshot por um
/// serviço, backup/restauração por outro) falhava com SQLITE_BUSY em vez de
/// esperar a trava.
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
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|e| format!("sqlite busy_timeout: {e}"))?;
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

/// Restaura o último ciclo persistido na tabela `<table>` (ordenado por `rowid DESC`).
pub fn restore_latest_cycle(conn: &Connection, table: &str) -> Result<Option<Vec<String>>, String> {
    let mut stmt = conn
        .prepare(&format!("SELECT * FROM {table} ORDER BY rowid DESC LIMIT 1"))
        .map_err(|e| format!("sqlite prepare restore {table}: {e}"))?;
    let cols = stmt.column_count();
    let mut rows = stmt
        .query_map([], |row| {
            let mut out = Vec::with_capacity(cols);
            for i in 0..cols {
                let value: rusqlite::types::Value = row.get(i)?;
                out.push(match value {
                    rusqlite::types::Value::Null => String::new(),
                    rusqlite::types::Value::Integer(v) => v.to_string(),
                    rusqlite::types::Value::Real(f) => f.to_string(),
                    rusqlite::types::Value::Text(t) => t,
                    rusqlite::types::Value::Blob(b) => format!("{b:?}"),
                });
            }
            Ok(out)
        })
        .map_err(|e| format!("sqlite query restore {table}: {e}"))?;
    match rows.next() {
        Some(Ok(r)) => Ok(Some(r)),
        Some(Err(e)) => Err(format!("sqlite restore row {table}: {e}")),
        None => Ok(None),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMA: &str = "
    CREATE TABLE shadow_cycles (
        cycle INTEGER PRIMARY KEY,
        seq INTEGER NOT NULL,
        value INTEGER NOT NULL
    );";

    #[test]
    fn open_state_db_enables_wal_and_5s_busy_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open_state_db(dir.path()).expect("abrir state.sqlite");

        let journal: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(journal.to_ascii_lowercase(), "wal");

        let busy: i64 = conn
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
            .unwrap();
        assert_eq!(busy, 5000, "busy_timeout deve ser 5000ms");

        // O arquivo foi criado em <state_dir>/state.sqlite.
        assert!(state_db_path(dir.path()).is_file());
    }

    #[test]
    fn insert_cycle_roundtrip_and_persists() {
        let dir = tempfile::tempdir().unwrap();
        {
            let conn = open_state_db(dir.path()).unwrap();
            conn.execute_batch(SCHEMA).unwrap();

            let params: &[&dyn rusqlite::ToSql] = &[&1i64, &2i64, &3i64];
            assert_eq!(insert_cycle(&conn, "shadow_cycles", &params).unwrap(), 1);
            let params2: &[&dyn rusqlite::ToSql] = &[&4i64, &5i64, &6i64];
            assert_eq!(insert_cycle(&conn, "shadow_cycles", &params2).unwrap(), 1);
        }

        // Reinabre a conexão: os dados devem estar no SQLite (WAL checkpointado).
        let conn = open_state_db(dir.path()).unwrap();
        let rows = read_sqlite_rows(&conn, "shadow_cycles").unwrap();
        assert_eq!(
            rows,
            vec![
                vec!["1".to_string(), "2".to_string(), "3".to_string()],
                vec!["4".to_string(), "5".to_string(), "6".to_string()],
            ]
        );
        assert!(table_exists(&conn, "shadow_cycles").unwrap());
        assert_eq!(collect_sqlite_tables(&conn).unwrap(), vec!["shadow_cycles".to_string()]);
        assert_eq!(snapshot_table("shadow"), "shadow_cycles");
        assert_eq!(state_db_path(dir.path()), dir.path().join("state.sqlite"));
    }

    #[test]
    fn insert_cycle_reports_missing_table() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open_state_db(dir.path()).unwrap();
        let params: &[&dyn rusqlite::ToSql] = &[&1i64];
        let err = insert_cycle(&conn, "no_such_table", &params).unwrap_err();
        assert!(
            err.contains("no_such_table"),
            "erro deve mencionar a tabela: {err}"
        );
    }

    #[test]
    fn open_state_db_creates_missing_state_dir() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("a").join("b").join("state");
        let conn = open_state_db(&nested).expect("criar diretório aninhado");
        assert!(nested.join("state.sqlite").is_file());
        conn.execute_batch("CREATE TABLE t(x INTEGER);").unwrap();
        conn.execute("INSERT INTO t VALUES (1)", []).unwrap();

        // Com a conexão aberta, o commit fica em <db>-wal (não checkpointado).
        let wal = nested.join("state.sqlite-wal");
        assert!(
            wal.metadata().map(|m| m.len() > 0).unwrap_or(false),
            "commit deveria usar -wal"
        );
        drop(conn);

        let conn = open_state_db(&nested).unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM t", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "dados sobrevivem ao reopen");
    }

    #[test]
    fn restore_latest_cycle_returns_last_inserted_row() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open_state_db(dir.path()).unwrap();
        let table = snapshot_table("mesh");
        conn.execute_batch(&format!(
            "CREATE TABLE {table} (cycle INTEGER PRIMARY KEY, status TEXT NOT NULL, phi REAL NOT NULL);"
        ))
        .unwrap();
        assert_eq!(restore_latest_cycle(&conn, &table).unwrap(), None);

        insert_cycle(&conn, &table, &[&1i64, &"operational", &0.41f64]).unwrap();
        insert_cycle(&conn, &table, &[&2i64, &"operational", &0.79f64]).unwrap();

        let latest = restore_latest_cycle(&conn, &table).unwrap().unwrap();
        assert_eq!(latest, vec!["2", "operational", "0.79"]);
    }
}

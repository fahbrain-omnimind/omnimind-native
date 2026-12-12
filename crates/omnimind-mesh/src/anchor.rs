// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Âncora 464D **local** (fail-open), sem depender de dado do i5.
//!
//! A referência Python lê `acervo_hypergraph.sqlite` do i5 por caminho
//! default. Este porte proíbe esse caminho: só existe âncora se o operador
//! apontar um SQLite desta máquina (`--anchor-db` ou `OMNI_MESH_ANCHOR_DB`).
//!
//! Esquemas aceitos (o primeiro que existir):
//!
//! 1. `nodes(nid INTEGER, ntype TEXT)` + `edges(src INTEGER, dst INTEGER)` —
//!    mesmo esquema do acervo; peso = `log1p(grau)`.
//! 2. `anchor_nodes(nid INTEGER, weight REAL)` — esquema mínimo de âncora
//!    nativa; peso já pronto.
//!
//! Ausência, esquema inválido, banco travado ou erro ⇒ `None` (nunca inventa
//! vetor, nunca cai para caminho do i5).

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

/// Leitura de âncora (vetor + proveniência).
#[derive(Debug, Clone, PartialEq)]
pub struct AnchorReading {
    /// Vetor 464D normalizado (`‖v‖ = 1` quando a norma era > 1e-12).
    pub vector: Vec<f64>,
    /// Rótulo da fonte (ex.: `local_anchor_db:nodes`).
    pub source: String,
    /// Número de nós amostrados.
    pub n_nodes_sampled: usize,
    /// Caminho do SQLite lido.
    pub db_path: String,
}

/// Resolve o caminho da âncora: explícito > `OMNI_MESH_ANCHOR_DB` > nenhum.
///
/// Diferente da referência Python, **não** existe default embutido: sem
/// caminho explícito a malha opera sem âncora (`anchor_source = "none"`).
pub fn resolve_anchor_db(explicit: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return if p.exists() { Some(p.to_path_buf()) } else { None };
    }
    let env = std::env::var_os("OMNI_MESH_ANCHOR_DB")?;
    let path = PathBuf::from(env);
    if path.as_os_str().is_empty() || !path.exists() {
        return None;
    }
    Some(path)
}

/// Abre SQLite de âncora em modo somente-leitura (`mode=ro`), com timeout.
fn open_ro(path: &Path) -> Option<Connection> {
    let uri = format!("file:{}?mode=ro", path.display());
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let conn = Connection::open_with_flags(uri, flags).ok()?;
    conn.busy_timeout(Duration::from_millis(2000)).ok()?;
    Some(conn)
}

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        [name],
        |row| row.get::<_, i64>(0),
    )
    .map(|n| n > 0)
    .unwrap_or(false)
}

/// Lê uma âncora 464D de um SQLite local. `None` em qualquer falha.
pub fn read_anchor(dim: usize, db_path: Option<&Path>) -> Option<AnchorReading> {
    let path = resolve_anchor_db(db_path)?;
    let conn = open_ro(&path)?;

    let (raw, source, n) = if table_exists(&conn, "nodes") && table_exists(&conn, "edges") {
        read_hypergraph_anchor(&conn, dim)?
    } else if table_exists(&conn, "anchor_nodes") {
        read_anchor_nodes(&conn, dim)?
    } else {
        return None;
    };

    let mut vec = raw;
    let norm: f64 = vec.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm > 1e-12 {
        for v in &mut vec {
            *v /= norm;
        }
    }
    Some(AnchorReading {
        vector: vec,
        source,
        n_nodes_sampled: n,
        db_path: path.display().to_string(),
    })
}

/// Esquema do acervo: `nodes` + `edges`, peso `log1p(grau)`.
fn read_hypergraph_anchor(conn: &Connection, dim: usize) -> Option<(Vec<f64>, String, usize)> {
    let mut ids: Vec<i64> = Vec::with_capacity(dim);
    let area_sql = "SELECT nid FROM nodes WHERE ntype = 'area' ORDER BY nid LIMIT ?1";
    if let Ok(mut stmt) = conn.prepare(area_sql) {
        if let Ok(rows) = stmt.query_map([dim as i64], |r| r.get::<_, i64>(0)) {
            ids.extend(rows.flatten());
        }
    }
    if ids.is_empty() {
        if let Ok(mut stmt) = conn.prepare("SELECT nid FROM nodes ORDER BY nid LIMIT ?1") {
            if let Ok(rows) = stmt.query_map([dim as i64], |r| r.get::<_, i64>(0)) {
                ids.extend(rows.flatten());
            }
        }
    }
    if ids.is_empty() {
        return None;
    }
    let mut vec = vec![0.0f64; dim];
    let mut degree_stmt = conn
        .prepare("SELECT COUNT(*) FROM edges WHERE src = ?1 OR dst = ?1")
        .ok()?;
    for (idx, nid) in ids.iter().take(dim).enumerate() {
        let deg: i64 = degree_stmt.query_row([nid], |r| r.get(0)).unwrap_or(0);
        vec[idx] = (deg as f64).ln_1p();
    }
    Some((vec, "local_anchor_db:nodes+edges".to_string(), ids.len().min(dim)))
}

/// Esquema mínimo nativo: `anchor_nodes(nid, weight)`.
fn read_anchor_nodes(conn: &Connection, dim: usize) -> Option<(Vec<f64>, String, usize)> {
    let mut stmt = conn
        .prepare("SELECT nid, weight FROM anchor_nodes ORDER BY nid LIMIT ?1")
        .ok()?;
    let rows: Vec<(i64, f64)> = stmt
        .query_map([dim as i64], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))
        .ok()?
        .flatten()
        .collect();
    if rows.is_empty() {
        return None;
    }
    let mut vec = vec![0.0f64; dim];
    for (idx, (_nid, w)) in rows.iter().take(dim).enumerate() {
        vec[idx] = if w.is_finite() { *w } else { 0.0 };
    }
    let n = rows.len().min(dim);
    Some((vec, "local_anchor_db:anchor_nodes".to_string(), n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_db(dir: &Path, with_edges: bool) -> PathBuf {
        let path = dir.join("anchor.sqlite");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE nodes (nid INTEGER PRIMARY KEY, ntype TEXT NOT NULL);
             CREATE TABLE edges (src INTEGER, dst INTEGER);",
        )
        .unwrap();
        for nid in 0..8 {
            conn.execute(
                "INSERT INTO nodes (nid, ntype) VALUES (?1, 'area')",
                [nid],
            )
            .unwrap();
        }
        if with_edges {
            for (src, dst) in [(0, 1), (0, 2), (1, 2), (3, 4)] {
                conn.execute("INSERT INTO edges (src, dst) VALUES (?1, ?2)", [src, dst])
                    .unwrap();
            }
        }
        drop(conn);
        path
    }

    #[test]
    fn reads_and_normalizes_local_anchor() {
        let dir = tempfile::tempdir().unwrap();
        let db = make_db(dir.path(), true);
        let a = read_anchor(16, Some(&db)).expect("âncora local");
        assert_eq!(a.vector.len(), 16);
        assert_eq!(a.n_nodes_sampled, 8);
        assert!(a.source.starts_with("local_anchor_db"));
        let norm: f64 = a.vector.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!((norm - 1.0).abs() < 1e-12);
        // nó 0 tem grau 2 -> log1p(2); nó 5 não tem aresta -> 0; o vetor é
        // normalizado, então comparamos a razão, não o valor absoluto.
        assert!(a.vector[0] > 0.0);
        assert_eq!(a.vector[5], 0.0);
        let ratio = a.vector[0] / a.vector[3];
        let expected = (2.0f64).ln_1p() / (1.0f64).ln_1p();
        assert!((ratio - expected).abs() < 1e-9, "razão inesperada: {ratio}");
    }

    #[test]
    fn missing_db_is_fail_open_none() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope.sqlite");
        assert!(read_anchor(464, Some(&missing)).is_none());
        assert!(resolve_anchor_db(Some(&missing)).is_none());
    }

    #[test]
    fn schema_without_tables_is_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("empty.sqlite");
        Connection::open(&path).unwrap().execute_batch("CREATE TABLE x (a INTEGER);").unwrap();
        assert!(read_anchor(464, Some(&path)).is_none());
    }

    #[test]
    fn anchor_nodes_schema_supported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("anchor_nodes.sqlite");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch("CREATE TABLE anchor_nodes (nid INTEGER PRIMARY KEY, weight REAL);")
                .unwrap();
            for nid in 0..4 {
                conn.execute(
                    "INSERT INTO anchor_nodes (nid, weight) VALUES (?1, ?2)",
                    rusqlite::params![nid, 0.25 * (nid + 1) as f64],
                )
                .unwrap();
            }
        }
        let a = read_anchor(8, Some(&path)).expect("anchor_nodes");
        assert_eq!(a.n_nodes_sampled, 4);
        assert!(a.source.ends_with("anchor_nodes"));
        let norm: f64 = a.vector.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!((norm - 1.0).abs() < 1e-12);
    }

    #[test]
    fn no_default_i5_path() {
        // Sem --anchor-db e sem env, nenhum caminho default (em particular,
        // nada de /content/acervo_vetorizado/acervo_hypergraph.sqlite).
        std::env::remove_var("OMNI_MESH_ANCHOR_DB");
        assert!(resolve_anchor_db(None).is_none());
    }
}

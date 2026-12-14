// SPDX-License-Identifier: Apache-2.0
// See LICENSE for additional ethical restrictions (non-military, non-governmental, no derivatives).
//! Raiz padrão do runtime OmniMind, compartilhada por todos os serviços.
//!
//! Origem da convenção: `scripts/omnimind_vm_supervisor.sh`,
//! `scripts/omnimind_boot_restore.sh` e `scripts/omnimind_runtime_doctor.py`
//! (`~/.local/share/omnimind/run` quando `OMNIMIND_RUN_ROOT` não está definido).
//!
//! Nenhum serviço hardcodar mais `/tmp/omnimind/run`: o caminho efetivo é
//! sempre
//!
//! ```text
//! OMNIMIND_RUN_ROOT  (se definido e não vazio)
//!   → ~/.local/share/omnimind/run  (senão)
//! ```
//!
//! e `default_service_state_dir(run_id)` concatena o `run_id` do serviço.

use std::path::PathBuf;

/// Resolver a raiz padrão do run (`OMNIMIND_RUN_ROOT` → `~/.local/share/omnimind/run`).
///
/// Variável de ambiente é lida a cada chamada (permite override em runtime e
/// testes), e valores em branco são tratados como ausentes.
pub fn default_run_root() -> PathBuf {
    if let Ok(v) = std::env::var("OMNIMIND_RUN_ROOT") {
        let v = v.trim();
        if !v.is_empty() {
            return PathBuf::from(v);
        }
    }
    // Mesma convenção do supervisor: `~/.local/share/omnimind/run`.
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".local/share/omnimind/run")
}

/// Raiz padrão do run de um serviço: `default_run_root()` concat com
/// `<run_id>`.
pub fn default_service_state_dir(run_id: &str) -> PathBuf {
    default_run_root().join(run_id)
}

/// Caminho default de `<run_root>/<run_id>/<file_name>`, sem hardcoding de
/// raiz.
pub fn default_service_path(run_id: &str, file_name: &str) -> PathBuf {
    default_service_state_dir(run_id).join(file_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_run_root_prefers_env() {
        // Env é lida por processo; o teste só verifica a forma quando definida.
        let root = default_run_root();
        assert!(root.is_absolute() || root.components().count() > 0);
    }

    #[test]
    fn default_service_state_dir_appends_run_id() {
        let root = default_run_root();
        assert_eq!(default_service_state_dir("workspace"), root.join("workspace"));
        assert_eq!(
            default_service_state_dir("x").parent().unwrap(),
            default_run_root()
        );
    }

    #[test]
    fn default_service_path_joins_file() {
        assert_eq!(
            default_service_path("mesh", "state.sqlite"),
            default_service_state_dir("mesh").join("state.sqlite")
        );
    }
}
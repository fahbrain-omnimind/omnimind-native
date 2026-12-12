// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-kernel-engines-service` — serviço de engines do `omnimind-kernel-core`.
//!
//! Executa o loop físico do kernel, o Dodecatiad (12+1), o aparato freudiano
//! 10D, o engine de desejo, o quantum bridge e o multi-lattice por ciclo, com
//! persistência em `state.sqlite` (WAL) e `metrics.json` atômico.
//!
//! Toda a lógica vive em [`omnimind_kernel_core::engines_service`]; este
//! binário só traduz a CLI em exit code.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(omnimind_kernel_core::engines_service::main_with_args(&args));
}

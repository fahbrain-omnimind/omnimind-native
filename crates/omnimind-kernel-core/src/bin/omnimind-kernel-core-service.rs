// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-kernel-core-service` — alias do serviço de engines do
//! `omnimind-kernel-core`.
//!
//! Nome canônico registrado em `runtime/manifest.yaml` (`service`/`binary`).
//! Compartilha 100% da implementação com `omnimind-kernel-engines-service`
//! (mesmo `state_dir` padrão `/tmp/omnimind/run/kernel-core`, mesmo schema de
//! `metrics.json`), então supervisor e manifesto continuam válidos.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(omnimind_kernel_core::engines_service::main_with_args(&args));
}

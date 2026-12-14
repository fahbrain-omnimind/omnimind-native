// SPDX-License-Identifier: Apache-2.0
// Código comum aos `build.rs` dos crates de onda 2: injeta o SHA curto do git
// em `OMNIMIND_BUILD_SHA` para que `metrics.json` publique `build` conforme
// `docs/RUNTIME_CONTRACT.md`. Fora de um checkout git (tarball/deploy), cai
// para `unknown`.

use std::process::Command;

pub fn emit_build_sha() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    println!("cargo:rerun-if-changed=../../build_support.rs");

    let sha = Command::new("git")
        .args(["rev-parse", "--short=12", "HEAD"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());

    println!("cargo:rustc-env=OMNIMIND_BUILD_SHA={sha}");
}

#[allow(dead_code)]
fn main() {
    emit_build_sha();
}
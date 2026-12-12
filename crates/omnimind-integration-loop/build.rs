// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Injeta o SHA curto do git em `OMNIMIND_BUILD_SHA` para que
//! `metrics.json` publique `build` conforme `docs/RUNTIME_CONTRACT.md`.
//! Fora de um checkout git (tarball/deploy), cai para `unknown`.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../.git/HEAD");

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

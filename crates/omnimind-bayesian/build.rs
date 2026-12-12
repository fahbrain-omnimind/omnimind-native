// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Optional native OpenBLAS/LAPACK link configuration gated behind the `system-blas` Cargo feature.

fn main() {
    inject_build_sha();
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_SYSTEM_BLAS");
    if std::env::var_os("CARGO_FEATURE_SYSTEM_BLAS").is_none() {
        return;
    }

    let mut linked_via_pkg_config = false;
    if let Ok(output) = std::process::Command::new("pkg-config")
        .args(["--libs", "openblas", "lapack"])
        .output()
    {
        if output.status.success() {
            if let Ok(stdout) = String::from_utf8(output.stdout) {
                let mut saw_lib = false;
                for token in stdout.split_whitespace() {
                    if let Some(path) = token.strip_prefix("-L") {
                        if !path.is_empty() {
                            println!("cargo:rustc-link-search=native={path}");
                        }
                    } else if let Some(lib) = token.strip_prefix("-l") {
                        if !lib.is_empty() {
                            println!("cargo:rustc-link-lib={lib}");
                            saw_lib = true;
                        }
                    }
                }
                linked_via_pkg_config = saw_lib;
            }
        }
    }

    if !linked_via_pkg_config {
        println!("cargo:rustc-link-lib=openblas");
        println!("cargo:rustc-link-lib=lapack");
    }
}

// Injeta o SHA curto do git em `OMNIMIND_BUILD_SHA` (contrato de runtime).
fn inject_build_sha() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    let sha = std::process::Command::new("git")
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

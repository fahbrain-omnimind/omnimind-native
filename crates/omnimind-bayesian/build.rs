// SPDX-License-Identifier: Apache-2.0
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

#[allow(dead_code)]
mod build_support {
    include!("../../build_support.rs");
}

fn inject_build_sha() {
    build_support::emit_build_sha();
}

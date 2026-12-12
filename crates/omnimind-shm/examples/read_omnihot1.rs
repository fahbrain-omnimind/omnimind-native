// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Read an `OMNIHOT1` region with the same reader the runtime uses.
//!
//! ```bash
//! cargo run -p omnimind-shm --example read_omnihot1 -- \
//!     /dev/shm/omnimind_workspace.bin 0 8388608
//! ```
//!
//! Prints the verified header (cycle, module_count, SHA-256) and the payload
//! keys; exits non-zero if the frame is absent, truncated or fails SHA-256.

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = PathBuf::from(args.first().cloned().unwrap_or_else(|| {
        "/dev/shm/omnimind_workspace.bin".to_string()
    }));
    let offset: usize = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
    let max_bytes: usize = args
        .get(2)
        .and_then(|v| v.parse().ok())
        .unwrap_or(8 * 1024 * 1024);

    match omnimind_shm::read_omnihot1_file(&path, offset, max_bytes) {
        Ok(snap) => {
            let mut keys: Vec<String> = snap
                .payload_json
                .as_object()
                .map(|m| m.keys().cloned().collect())
                .unwrap_or_default();
            keys.sort();
            let modules = snap
                .payload_json
                .get("modules")
                .and_then(|m| m.as_object())
                .map(|m| {
                    let mut names: Vec<String> = m.keys().cloned().collect();
                    names.sort();
                    names
                })
                .unwrap_or_default();
            println!(
                "{}",
                serde_json::json!({
                    "path": path.display().to_string(),
                    "offset": offset,
                    "max_bytes": max_bytes,
                    "verified": true,
                    "magic": snap.header.magic,
                    "version": snap.header.version,
                    "encoding": snap.header.encoding,
                    "cycle": snap.header.cycle,
                    "module_count": snap.header.module_count,
                    "payload_size": snap.header.payload_size,
                    "payload_sha256": snap.payload_sha256,
                    "snapshot_timestamp": snap.header.snapshot_timestamp,
                    "producer": snap.payload_json.get("producer").cloned(),
                    "payload_keys": keys,
                    "modules": modules,
                })
            );
        }
        Err(e) => {
            eprintln!("read_omnihot1_file({path:?}, {offset}, {max_bytes}) falhou: {e}");
            std::process::exit(1);
        }
    }
}

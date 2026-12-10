# Zip dependency security: upgrade, gate and extraction guidance

## Advisories

`crates/omnimind-shadow` depended on `zip 2.6.1`. OSV/RustSec/GitHub advisories
affect that line, including the three reported:

- **GHSA-m665-v7pm-7grj** — Critical parser differential / dual-header
  inconsistency ("zip cloaking") leading to arbitrary file overwrite & RCE.
  Fixed in **9.0.5**.
- **GHSA-q7v9-x93c-xqv3** — High unbounded symlink-target handling can abort
  or exhaust memory during extraction. Fixed in **9.0.0**.
- **GHSA-8hxf-qr8p-62x4** — Moderate AES entry HMAC authentication bypass on
  premature EOF. Fixed in **9.0.0**.
- Related RUSTSEC-2026-0367/0368/0369/0429/0545/0548 (SUID/SGID preservation,
  symlink targets outside destination, permissions through symlinks, abort on
  large symlink size, AES HMAC on early/empty data, local-vs-central header
  name mismatch) are fixed in **9.0.0** / **9.0.5**.

## Action taken

- `crates/omnimind-shadow/Cargo.toml`: `zip = "9.9.0"` with
  `default-features = false` and `features = ["deflate"]` (the exporter only
  writes deflated/compatible NPZ entries; disabling default codecs avoids
  unnecessary zstd/bzip2/lzma/xz/aes dependencies and a resolution conflict
  with parquet's zstd pin).
- `Cargo.lock` is intentionally gitignored in this repo; `Cargo.toml` pins the
  9.x line and `scripts/check_zip_version.sh` fails CI below **9.0.5**. If you
  want a fully locked artifact, remove `Cargo.lock` from `.gitignore`, commit
  the lock, and keep the gate.
- `scripts/check_zip_version.sh` is run in both `ci.yml` and `parity.yml`.
- `omnimind-mps-export` has a roundtrip test (write `vectors.npy`/`model.npy`
  with the Rust writer, read them back with the patched `zip` reader, verify
  NPY magic and f16 bytes).
- `scripts/validate_mps_export.sh` was rerun with zip 9.9.0: Rust/Python
  metrics max diff 0.0043 (< 0.01), NPZ `(64, 5120)` f16 with keys
  `vectors/model/ts/task`.

## Reachability in this repo

The only use is **writing** a ZIP/NPZ in `omnimind-mps-export.rs`
(`zip::ZipWriter`, `start_file`, `write_all`, `finish`). There is no
`ZipArchive`/extraction path in the repository. The extraction advisories are
therefore not currently reachable through this crate; the dependency is still
upgraded and gated because it is compiled and because future archive features
must not reintroduce the risk.

## If extraction is added later

Use `zip >= 9.0.5` and explicit per-entry handling, not unchecked `extract()`:

1. Canonicalize the destination and every destination path; reject absolute
   paths, `..` escapes, and symlinks/ hardlinks that resolve outside it.
2. Reject or safely handle symlink entries; never apply permissions through a
   symlink. Do not preserve SUID/SGID bits.
3. Use the central directory names consistently; reject/localize dual-header
   mismatches instead of trusting the local header.
4. Cap entry count, uncompressed size, compression ratio, and declared symlink
   size; stream with bounds and handle premature EOF/empty AES entries by
   rejecting them (verify HMAC/authentication before trusting plaintext).
5. Extract as an unprivileged user into a fresh directory; never into a
   shared/existing tree with unpredictable ownership.
6. Add regression tests with cloaked dual-header archives, symlink escapes,
   large declared symlink sizes, and AES early-EOF payloads.

## Validation

```bash
cargo test -p omnimind-shadow
bash scripts/check_zip_version.sh
bash scripts/validate_mps_export.sh /tmp/omnimind/extract1/mps.bin \
  /tmp/omnimind/mps_export_validation.npz
```

Expected: 28 library + 2 integration tests pass, gate OK, NPZ parity diff
below 0.01.
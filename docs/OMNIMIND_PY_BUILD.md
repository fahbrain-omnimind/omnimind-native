# Building `omnimind-py` with PyO3

Status: fixed build path. `omnimind-py` now builds and links with `maturin develop`; the
previous `cargo build` link failures are a build-method issue, not a source/API failure.

## Previous failure

Building the cdylib with `cargo build` (or a build that does not provide libPython /
`extension-module`) produced undefined symbols such as:

```
undefined symbol: PyEval_SaveThread
undefined symbol: PyUnicode_AsUTF8AndSize
undefined symbol: PyImport_Import
undefined symbol: Py_InitializeEx
undefined symbol: _Py_NoneStruct
```

That is the expected `cargo build` link error for a PyO3 extension, not a compile failure
of the bindings. `cargo test --workspace --exclude omnimind-py` still passes 449 tests/0
failures; the Python extension needs a maturin build/install step.

## Canonical build

```bash
cd /content/omnimind-native
VENV=/content/omnimind-native/.venv-tools \
  scripts/build_omnimind_py.sh
```

The script runs:

```bash
cd /content/omnimind-native/crates/omnimind-py
VIRTUAL_ENV="$VENV" PATH="$VENV/bin:$PATH" "$VENV/bin/maturin" develop --release
```

Requirements:

- `.venv-tools` is a Python 3.14 venv created from `requirements-tools.txt`
  (`maturin==1.16.0`, `numpy`, `psutil`, `pytest`, `black`, `ruff`).
- The crate declares Python 3.13 in its description; maturin built a `cp314` wheel here.
  For a 3.13 build, use a 3.13 venv with maturin; the PyO3 0.30 bindings are compatible.
- Do not use `cargo build` for this cdylib; use maturin.

## Evidence from this machine

- `maturin develop --release` finished in 14.44s; wheel:
  `omnimind_native-0.1.0-cp314-cp314-linux_x86_64.whl`; editable install succeeded.
- `import omnimind_native` succeeds; the module exposes the Python/Rust APIs
  (`kleene_and`, `tryte_*`, `exact_elbo`, `SeptenaryNavigator`, `RunningStats`, etc.).
- `tests/test_omnimind_native.py`: **12 passed** with `.venv-tools` after installing
  `numpy==2.4.6`.
- Core Rust suite: `cargo test --workspace --exclude omnimind-py` — **449 passed, 0 failed**
  (no Rust source changes in this pass).
- `cargo clippy --workspace --all-targets -- -D warnings` passes; `cargo fmt --check` has a
  pre-existing formatting diff in `crates/omnimind-admissibility/src/federation.rs` (not
  touched by this fix).
- Dependabot PRs 3 (`ureq` 3), 5 (`parquet` 60) and 7 (`rand_chacha` 0.10) had stale
  failed `Security Gate` jobs; they were re-run. If the CI job still builds `omnimind-py`
  with `cargo build`, it should use the maturin path above; otherwise the failure is
  unrelated to the dependency bump.

## Notes

- The `omnimind-py` crate is part of the workspace; `cargo test` excludes it because the
  extension is built/installed separately by maturin. Keep that exclusion in CI and run
  `scripts/build_omnimind_py.sh` plus `tests/test_omnimind_native.py` as the extension gate.
- The installed editable package lives in `.venv-tools` (not committed). The source of truth
  is `crates/omnimind-py` and the build script.
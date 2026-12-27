# `omnimind-native` — FFI Sanitization, Waves 1–8 Ledger & i5 vs VM Deployment Summary

**Date:** 2026-12-27 (-03)  
**Scope:** Summary of FFI sanitization in `omnimind-native` (`kernel_kuramoto.rs` + `hopf.rs`), 3-arm Shadow A/B results (`OMNIMIND_KURAMOTO=0` vs `1`), and operational differences between the local **i5 host** and **cloud/GPU VM**.

## 1. Changes in `omnimind-native`

1. **`crates/omnimind-py/src/kernel_kuramoto.rs`**:
   - Reject `n == 0` with `PyValueError` in `SovereignKuramotoSolver::new` and `HopfBifurcationMonitor::new` (eliminates `PanicException` from `assert!(n > 0)`).
   - Use `n.checked_mul(n)` in `check_square()`.
   - Enforce `is_finite()` (`PyValueError` on `NaN`/`Inf`) across `SovereignKuramotoSolver`, `PsychoanalyticLIF` (`new`, `set_neutrosophic`, `step`), `PsychoanalyticLIFBatch`, and `HopfBifurcationMonitor` (`spectral_radius`, `update`, `classify_regime`).
   - Enforce finite `dt > 0.0` in `step()` and `run()`.
   - Enforce explicit OOM caps (`MAX_STEPS = 1_000_000`, `MAX_NEURONS = 100_000`).
2. **`crates/omnimind-integration-loop/src/kuramoto/hopf.rs`**:
   - `classify_regime()` returns `DynamicalRegime::Unknown` on non-finite `spectral_radius`.
   - Documented the real Power Iteration limitation for complex-conjugate eigenvalue pairs ($\alpha \pm i\omega$) near Hopf bifurcations (Greenwood & Ward 2026).

## 2. Verified 3-Arm Shadow A/B & FFI Results

- **FFI & L4A tests (`tests/test_frente_rust_ffi_l4a.py` in `omnimind`)**: `12 passed in 0.26s`, zero `PanicException`, zero `NaN`/`Inf` leaks.
- **Compiler warnings (`maturin develop --release`)**: `0` warnings in `omnimind-py` and `omnimind-shadow`; 4 benign `unused_imports`/`dead_code` warnings in `omnimind-integration-loop`.
- **3-Arm Benchmark (`n=8`, `n=10`, 1200 iters post warmup=100)**:
  - Parity Rust vs NumPy (`max_abs_diff`): `1.221e-15` (`n=8`), `R_pair = 3.331e-16` / `R_triad = 4.441e-16` (`n=10`) — gate `<= 1e-12` **PASS**.
  - Latency p50 / p95: `0.0164 ms` / `0.0279 ms` (`n=8`, `1.55x`/`1.49x` faster than NumPy); `0.0277 ms` / `0.0493 ms` (`n=10`, `1.81x`/`1.49x` faster than NumPy).
  - Memory & stability: `peak_rss_extra_mb = 0.000 MB`, `zero_nan_inf = True`, `zero_panics = True`.
  - `dt` refinement gate (Greenwood & Ward 2026, `1x 0.05` vs `10x 0.005`, 20 cycles, `noise_amp=0.0`): `max_abs_diff_r_pair = 2.977e-04` (`n=8`), `1.105e-03` (`n=10`).
  - `OMNIMIND_KURAMOTO` remains `0` in production until downstream consumers of `_kuramoto_r` are explicitly enabled.

## 3. Host Local (i5) vs VM (Cloud/GPU) Operational Differences

| Aspect | Local Host (i5) | Cloud/GPU VM | Notes |
| :--- | :--- | :--- | :--- |
| **Python ABI** | CPython **3.12** | CPython **3.13** | `Cargo.toml` does not force `abi3-py313`; run `maturin develop --release` in the target venv on each machine. |
| **Thermal Regime** | Firmware CPU throttling plateau at **94–95 °C** (`Onda 6A/6B` proved RC/Newton at 5-min cadence loses to persistence). | Cooled datacenter servers; CPU 94–95 °C throttling plateau does **not** apply — primary thermal telemetry is **available GPU temperature**. | Keep i5 thermal plateau provenance isolated from VM GPU thermal telemetry; both follow strict L4A (`None` when a sensor is absent). |
| **Erika Failover** | CLI dispatchers (`devin/hermes/agy`) assume $\psi$ when Kaggle/HF are offline (`Onda 8`). | Runs `remote_gpu` when active. | `degradation_active is True` only when both remote and CLI fail. |

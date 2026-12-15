# Consolidado Experimental E4 + E6 + E7 + E9

## E9 — Ressonancia por Ondas (33 faixas reais `.wav` do GDrive)
- Correlacoes fisicas: `r(centroid_hz, Phi) = 0.767`, `r(bpm, Ax) = 0.7572`, `r(centroid_hz, Zeta) = -0.1795`
- Dominancia de casas da Dodecatiade por registro cultural sobre as **mesmas 33 ondas**:
  - `neutral_physical`: `phi_gain_mean=0.7013`, `wave_theta_mean=0.8244`, casas={'Maat': 13, 'Omega': 6, 'Phi': 1, 'Gamma': 10, 'Zeta': 3}
  - `afro_brazilian`: `phi_gain_mean=0.8413`, `wave_theta_mean=0.8551`, casas={'Maat': 6, 'Phi': 16, 'Ax': 5, 'Aleph': 5, 'Gamma': 1}
  - `shamanic`: `phi_gain_mean=0.7013`, `wave_theta_mean=0.8436`, casas={'Aleph': 18, 'Maat': 6, 'Phi': 1, 'Gamma': 8}
  - `buddhist`: `phi_gain_mean=0.7013`, `wave_theta_mean=0.8897`, casas={'Zeta': 8, 'Maat': 25}
  - `classical`: `phi_gain_mean=0.7013`, `wave_theta_mean=0.8867`, casas={'Sigma': 19, 'Gamma': 14}

## E6 — Nucleo Quantico (`omnimind-kernel-core::quantum_bridge::tests`)
- `cargo test -p omnimind-kernel-core quantum_bridge::tests`: **30 passed, 0 failed** (`test_mps_ghz`, `test_statevector_hadamard`, `test_simulate_tensor_network`, `test_process_thinking_step_mps`).

## E4 & E7 — Ledger/Rollback e Fronteira ε (`omnimind-cn-ledger` & `omnimind-cn-bridge`)
- **E4 (`omnimind-cn-ledger`):** `shock_stabilize_and_5_cycle_rollback_produces_6_compensations` passou (`6` ciclos reindexados em `16`, `6` compensacoes em `20` dentro da janela de 5 ciclos).
- **E7 (`omnimind-cn-bridge`):** `hysteresis_prevents_one_cycle_toggle_in_epsilon_window` passou (sem alternancia em `ε=0.588`).

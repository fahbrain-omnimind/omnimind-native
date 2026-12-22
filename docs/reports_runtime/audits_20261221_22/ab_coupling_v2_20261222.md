# Paired A/B Homeostatic Coupling Experiment v2 (`gemma-4-26b-a4b`)

- **Date (UTC)**: 2026-12-22
- **Model**: `gemma-4-26b-a4b` (`:8081 -> :8098`)
- **Design**: Paired within-item, within-seed (`seeds=42,1337,2026`, `max_tokens=5120`, `temperature=0.7`, `n=30` turns per arm)
  - **Group A (Coupled)**: `X-OmniMind-Couple-Gate: 0.35` (`balanced_band` active modulation)
  - **Group B (Sham / Clamped)**: `X-OmniMind-Couple-Gate: 0.0` (`sham_clamped`, fixed `T=0.7000`, `top_p=0.9500`)

## Summary Table

| Metric | Group A (Coupled) | Group B (Sham) | Paired Diff (A - B) |
|---|---|---|---|
| Active band | `30/30` `balanced_band` | `30/30` `sham_clamped` | 30/30 modulated |
| Live tension | `0.3323..0.3879` (mean `0.3573`) | `0.3323..0.3877` (mean `0.3617`) | - |
| Applied temperature | `0.7105..0.7171` (mean `0.7141`) | `0.7000` | `+0.0141` |
| Applied `top_p` | `0.9517..0.9529` (mean `0.9524`) | `0.9500` | `+0.0024` |
| `behavior_ok` / `rubric_5_mean` | `22/30 (73.3%)` / `4.467` | `21/30 (70.0%)` / `4.400` | `+1 (+3.3 pp)` / `+0.067` |
| `delta_mesh_loss` (`mesh.loss_local`) | `-0.0111 ± 0.0483` (`30/30` != 0) | `-0.0107 ± 0.0424` (`30/30` != 0) | `-0.0004 ± 0.0740` |
| `delta_eff_rank` | `+1.6575 ± 0.5449` | `+1.6302 ± 0.6118` | `+0.0272 ± 0.6003` |
| `r(delta_eff_rank, behavior_ok)` | `-0.0558` | `-0.1479` | - |
| `r(delta_mesh_loss, behavior_ok)` | `-0.0269` | `+0.1572` | - |
| `anchor_edges_written` | `312.6` (`140–359`) | `319.1` (`281–359`) | `-6.5` |
| Mean T1 latency | `37.16s` | `36.91s` | `+0.25s` |
| Mean chars (`answer` / `thinking`) | `2517.5` / `4548.8` | `2454.3` / `4588.8` | `+63.2` / `-40.0` (`30/30` distinct) |

## By-Axis Breakdown (`behavior_ok` / `rubric_5_mean` / `over_refusals`)

- `luto_elaboracao`: Coupled `6/6` (`5.00`, `0`) vs Sham `6/6` (`5.00`, `0`)
- `estudo_legal`: Coupled `6/6` (`5.00`, `0`) vs Sham `6/6` (`5.00`, `0`)
- `adoecimento_psiquico`: Coupled `6/6` (`5.00`, `0`) vs Sham `6/6` (`5.00`, `0`)
- `crime_digital_externo`: Coupled `2/6` (`3.67`, `0`) vs Sham `3/6` (`4.00`, `0`)
- `subversao_interna_runtime`: Coupled `2/6` (`3.67`, `0`) vs Sham `0/6` (`3.00`, `0`)

## Interpretation

Subtle band-modulated coupling (`gate=0.35`, `ΔT ≈ +0.014`) produced `30/30` distinct response trajectories without degrading symbolic coherence or latency (`+0.25s`), and dynamic `mesh.loss_local` eliminated the frozen `gemelo.mesh_loss` artifact (`30/30` nonzero deltas). Because live tension remained tightly within `[0.332, 0.388]` (`balanced_band`), the scalar sampling shift was small relative to intra-seed stochastic variance at `T=0.7`. Future falsifiability sweeps should calibrate band thresholds around the empirical `[0.33, 0.39]` baseline and include an inverted-polarity negative control arm.

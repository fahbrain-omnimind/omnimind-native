# PyPhi audit — 2026-12-10

Status: audited. The environment needs a split: PyPhi 1.2.0 works on Python 3.9
but not on the available 3.13/3.14 interpreters. The latest mesh is correctly
`skipped` for `no_recurrent_scc`; there is no nonzero Phi to recalibrate.

## 1. Reference and environment

The live repo `omnimind-kilombo-sovereign-live` is the reference:
- `scripts/mesh/mesh_pyphi_iit.py` — canonical lane; empirical TPM → SCC gate →
  `pyphi.Network`/`pyphi.Subsystem` → `pyphi.compute.sia`; options
  `--main-complex`, `--node-level`, `--pool`, `--impute`.
- `src/consciousness/pyphi_validator.py` — historical/orphan validator; imports
  `pyphi.compute.phi` and `src.consciousness.topological_phi`; not the live lane
  and not used by the canonical script.
- `runtime_config/mesh_pyphi_latest.json` — latest execution record.
- `docs/revisao_psico/**/pyphi.log` — historical PyPhi 1.2.0 logs.

Interpreter matrix at audit time:

| Interpreter | Python | PyPhi |
|---|---|---|
| `/usr/bin/python3` | 3.13.18 | missing |
| `.venv-tools` | 3.14.9 | missing |
- `.venv-runtime` | 3.14.9 | intentionally absent; full runtime 25/25,
  doctor ok, pip check clean after PyPhi removal
- `/opt/omnimind-mcp-venv` | 3.14.9 | missing
| `.venv-pyphi39` | 3.9.25 | **1.2.0 installed/import OK** |

PyPhi 1.2.0 fails on 3.13/3.14 with:

```
ImportError: cannot import name 'Iterable' from 'collections'
```

in `pyphi/db.py`. This is why the full 3.14 runtime lock must not carry PyPhi;
it is separated into `requirements-pyphi.txt` and
`scripts/bootstrap_pyphi_env.sh` (Python 3.9, `.venv-pyphi39`). The old validator
additionally needs `torch`/topology and was not run; it is not the canonical lane.

## 2. Existing elements and historical result

Latest config (`runtime_config/mesh_pyphi_latest.json`, generated 2026-12-10T02:50:14Z):
- `status: skipped`, `reason_code: no_recurrent_scc`.
- `phi_pyphi_canonical_ibits: null`; `phi_null_control_ibits: null`.
- Details: 6 SCCs, `recurrent_scc_elements: []`, 10.800 rows across 45 runs
  (240 rows each), graph SHA `3f45e5a9...`, interval 15 s.
- Exclusions are large (`execucao_interrompida` 4.845, `outro_grafo` 129.295,
  `legado_sem_run_id` 201, `sonda_desconhecida` 70), so the effective sample is
  the selected 10.800 rows.

Historical logs (2026-11-26) show PyPhi v1.2.0 and subsystems `Subsystem(E1,E2,E3,E4)`,
`Subsystem(DMN,FPN,LIM,VAN)`, etc. They also show:
`Empty unpartitioned CauseEffectStructure; returning null SIA immediately.` The
logs therefore contain calculations but no nonzero Phi; they are not a calibration
baseline.

A direct 2-node smoke using the same TPM formula as the old validator
(`gain=20`, state `(1,1)`) executed under PyPhi 1.2.0/Python 3.9.25 and returned
`SIA phi: 0.0`. This validates the install/API; it is not evidence of a mesh
calibration. The old validator would use the same formula and also report 0 for
this fixed-point/TPM; it is not a calibration failure.

## 3. Interpretation

The latest skip is correct: there is no recurrent SCC ≥2 in that grain, so the
canonical gate refuses to fabricate Phi. Recalibrating a `null` would be
artificial. The environment is the first blocker for a real run (PyPhi on 3.14),
not the math of a valid nonzero result. The old validator is orphan/historical
and requires torch/topology; it is not the lane.

Next, if a real measurement is wanted:
1. Produce/choose a TPM/segment with a recurrent SCC ≥2, or use the canonical
   `--main-complex`/`--node-level` path if the gate permits that grain.
2. Run the canonical script with `.venv-pyphi39`; inspect `sia`, purviews, cuts,
   null control and stability across segments/intervals.
3. Only then calibrate/validate; keep `mesh_pyphi_latest.json` as `skipped`
   until there is a recurrent SCC and a stable result.

## 4. Evidence/actions

- `requirements-pyphi.txt` + `scripts/bootstrap_pyphi_env.sh` (Python 3.9,
  `.venv-pyphi39`, pyphi 1.2.0); `--check` verifies import/version.
- `.venv-pyphi39` created; PyPhi 1.2.0 imports; direct 2-node smoke and canonical
  `--help` executed; no full mesh run (latest grain is skipped).
- `requirements-runtime.txt` no longer pins PyPhi in the 3.14 runtime (25 packages);
  PyPhi is separate. The full runtime install completed with the old lock;
  PyPhi was uninstalled from `.venv-runtime`, the `agent-client-protocol` doctor
  mapping was corrected to `acp`, and the runtime is 25/25 with doctor ok and
  `pip check` clean. PyPhi remains in `.venv-pyphi39`/3.9.
- The live repo's own requirements/lock still need the same PyPhi 3.9 separation;
  it remains a gap in the reference repo.

Pending/full-mesh and calibration are therefore blocked on a valid recurrent
TPM/segment and a clean runtime split, not on a mysterious Phi calibration.
# Python-first reality / inventory — 2026-12-10

Status: evidence and inventory for the port. No live code changed; no model run.
The Erika review agent is separate and working in batches.

## Reality check

The live system is Python/shell first. The native root is a Rust/C++ target and
selected native ports. The claim that “the important code is Rust” is misleading
for the live i5 system.

- `src/`: 2,471 files / 612,029 lines.
- `scripts/`: 7,301 files / 1,446,291 lines.
- Extensions: 6,636 `.py`, 2,144 `.sh`, 259 `.md`, 162 `.service`,
  130 `.yaml`, 116 `.timer`, 68 `.json`, 38 `.rs`, 35 `.ipynb`, 25 `.txt`,
  and a smaller set of Go/C/C++/conf/HTML files.
- 1,207 files contain one of `deprecated`, `pending`, `stub`, `redirect`,
  `remendo`, `TODO`, or `FIXME`. Many “pending” hits are runtime states, not
  module deprecation; the `DIRECTORY_CONTRACT.yaml` entries are the authoritative
  marking for stubs/shims/redirects/deprecated modules.
- `reports/revisao/`: 880 files; `reports/config/`: 78; `runtime_config/`: 2,367.
  The Erika review agent is indexing/reviewing these in batches.

The native root has selected Rust crates (`omnimind-integration-loop`,
`omnimind-kernel-core`, `omnimind-shadow`, `omnimind-affect`, etc.), but the
live system’s core is Python/shell. `omnimind-py` is a PyO3 extension, not a
crate; the standalone `sovereign_daemon.py` and `sovereign_daemon_54.py` are
Python; `omnimind-shadow` is a crate for the 54 daemon. The archived old copy
inside the live tree is obsolete and must not be used as a reference.

## Directories / contracts

`DIRECTORY_CONTRACT.yaml` entries observed across the system include:

- `library` 94, `cli_executable` 68, `deprecated` 65,
  `historical_stub_or_shim` 62, `_recuperado` 60, `_recuperada` 57,
  `systemd_daemon` 53, `adapter` 49, `wrapper` 34, `legacy` 22,
  `shell_wrapper` 18, `compatibility` 17, `stub` 8,
  `domain_engine_or_class` 8, `redirect` 5, `non_python_or_empty` 5,
  `shim` 2, `superseded` 1, `package_init` 1, `autopoietic_repair` 1.

The `src/consciousness` contract is a manifest of library modules and
`imported_by_others`; it shows why “all modules in src/” is a large, mixed
surface, not a few Rust crates. The contract is a marking, not a command to port
everything.

## Classification policy

Use the contract/markers, then consumption and risk:

- `library`, `cli_executable`, `systemd_daemon`, `adapter`, `wrapper`,
  `shell_wrapper`, `domain_engine_or_class`, `package_init`: integration/
  reference/parity first; Python wrapper or Python reference; selective Rust only
  for hot paths/control-plane/proc/DKMS/machine ternary later.
- `deprecated`, `historical_stub_or_shim`, `stub`, `shim`, `redirect`,
  `superseded`, `compatibility`, `legacy`, `_recuperado/_recuperada`,
  `non_python_or_empty`: archive/redirect/alias or verify; do not port by block.
- `pending`: contract/fixture; do not infer active behavior from the name.
- `autopoietic_repair`, `remendo`, incremental patches: patch ledger and
  regression fixtures; preserve behavior; remove only after parity.
- `stubs_and_shims: []` means the directory contract claims no stubs; verify
  before trusting the claim.
- Rust is selected where it pays (hot compute, control, proc/DKMS, machine
  ternary late); it is not the bulk of the live system.

## Inventory

`scripts/python_inventory.py` walks the live `src/` and `scripts/`, records every
file (path, extension, lines, bytes, marker hits, contract directory, suggested
classification), and writes CSV/JSON. It does not modify the live tree. Run:

```bash
python3 scripts/python_inventory.py \
  --root /content/omnimind-kilombo-sovereign-live \
  --out /tmp/omnimind/python_inventory.csv \
  --json /tmp/omnimind/python_inventory.json
```

The full inventory is the source for “all modules in src/ and scripts/”; the
summary above is the reading layer. Suggested classification is a proposal, not
an automatic rewrite.

## Document corrections

- `docs/PORTING_MATRIX_2026-12-10.md` lists actual live paths/LOC for selected
  daemons/modules and uses the live paths as authoritative.
- `PORTING_LOG.md` sections 1.1–1.3 are historical native-port records; they
  should not be read as current live-system status. The live core is Python/shell.
- The old copy `/content/omnimind-kilombo-sovereign-live/omnimind-native` is
  archived/obsolete and must not be used as a reference.
- Next docs: `docs/INTEGRATION_VISION_2026-12-10.md` for the whole-system loop;
  this file for the Python-first inventory; the Erika review output separately.

## Erika review corpus

- `revisao/` 880 files, `reports/config/` 78, `runtime_config/` 2,367.
- A separate agent is reviewing in batches with Erika when idle, separating
  analyses, studies, agent works, runtime reports, configs and txt; no writes to
  live; outputs go to `docs/LIVE_REVIEWS_2026-12-10/` or `/tmp`, with coverage
  and any busy/Erika limits. The result will be integrated and committed after
  verification, not used as a live rewrite.

## Next

Full inventory/parity for the first slice; Erika review batches; then one seam
(read-only) and one operation. No block port, no model run, no operational unit
rewrite, no removal of remendos before parity.
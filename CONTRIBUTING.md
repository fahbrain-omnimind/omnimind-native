# Contributing to OmniMind Native

Thanks for your interest. This project is the native runtime of OmniMind: Rust
daemons, the `omnimind-mesh` 464D mesh, the non-binary kernel, and the `dlport`
scientific ports. Contributions are welcome via pull requests that follow the
rules below.

## Scope

- Runtime, services, contracts, DB schemas and Parquet layouts: `omnimind-native`.
- Engines/kernel reference code lives in the separate
  `Doxihewu-OmniMind-Kernel` repository; `omni_worker` / `omnimind-kilombo` are
  code and operation **references**, not runtime dependencies.
- Do not copy data, baselines or credentials from another machine. The i5 is only
  a study/code reference, never a validation target or data source.

## Ground rules

- Never declare `operational` without a real source; `degraded` with a reason is
  correct. Absence must become an implementation or an explicit
  `not_localized` / `absent` / `degraded`.
- Do not mix systems: use reference code to understand behavior and conversions,
  not to pull Qdrant/DBs from another machine.
- Never commit or push without the operator's decision. All work stays in the
  working tree for review until it is explicitly approved.
- Handle secrets and data per `SECURITY.md`: no tokens, credentials, personal
  paths or local runtime databases in version control.

## Development setup

- Rust toolchain (edition 2021, Apache-2.0 workspace). Rust services do not need
  Python.
- Python environments must not be mixed: the OmniMind system venv
  (`scripts/omnimind_python_env.sh`) is separate from the Hermes CLI venv and the
  Quantum/PyPhi venv.
- `dlport` lives under `dlport/crates/*` and is part of the workspace.

## Testing

Run the full workspace suite (excluding the PyO3 Python bindings):

```sh
cargo test --workspace --exclude omnimind-py
```

Validate the runtime manifest strictly:

```sh
python3 scripts/omnimind_runtime_manifest.py validate --strict
```

Run the Python test suite when you touch Python code:

```sh
pytest
```

Kernel-module work must be validated in a QEMU TCG guest or on a real machine;
containerized VMs cannot load modules or eBPF. See `docs/QEMU_KERNEL_MODULE.md`
and `docs/RUNTIME_VM.md`.

## Documentation

- Update the relevant guide and, if behavior changes, `docs/README.md`.
- Public documentation is bilingual where applicable (`README.md`,
  `README.en.md`, `docs/README.md`). Keep language-neutral engineering content
  accurate in both languages.
- Historical audit notes under `docs/studies/` and `AUDIT_*` are archival;
  do not repurpose them as current guides.

## Commit and review

- Keep changes focused and documented; explain *why*, not only *what*.
- Call out any behavior change, new dependency, or machine-specific constant.
- Machine constants (TDP/Tjmax, thresholds) must come from the machine, never be
  hardcoded to another machine's values.
- Reference the issue/context for the change; maintainers will review and, if
  approved, perform the commit/push.

## License

By contributing, you agree that your contributions are licensed under the
[Apache-2.0](LICENSE) license, matching the project.
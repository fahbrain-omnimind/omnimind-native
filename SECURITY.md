# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability, credential exposure, or unsafe IPC/file-handling issue in `omnimind-native`, please report it privately via GitHub Security Advisories for `fahbrain-omnimind/omnimind-native` instead of opening a public issue.

## Secret & Data Hygiene

- Runtime credentials (`GH_TOKEN`, `HF_TOKEN`, `GLAB_DEV_TOKEN`, API keys) must never be committed to this repository.
- Local SQLite runtime databases (`state.sqlite`, `bus.sqlite`, `mesh_anchor.sqlite`) and `/dev/shm` channels remain local to the host/VM and are excluded from version control.
- All public telemetry and evaluation exports must be sanitized before publishing.

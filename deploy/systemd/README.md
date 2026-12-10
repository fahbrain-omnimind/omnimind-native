# systemd parameterization

Native root: `deploy/systemd` has 5 units. The live repo has 33 in
`scripts/systemd`, 277 in `scripts/services`, 20 in `systemd/units` and 20 in
`config/systemd`; the 35 hardcoded-path units use `/home/fahbrain`,
`User/Group=fahbrain`, `.venv`, `PYTHONPATH`, `/mnt/offload`, `/content/hf_data`.

Rule: no literal home/venv/project paths in unit files. Use `EnvironmentFile`,
systemd specifiers (`%h`, `%u`), and explicit environment variables
(`OMNIMIND_ROOT`, `OMNIMIND_VENV`, `OMNIMIND_LOGS`) supplied by the deployment
template or drop-in. Operational units were not rewritten blindly; applying the
35 is the next increment after this template/generator example.

Example base template (adapt service name/executable per unit):

```ini
[Unit]
Description=OmniMind service (parameterized)
After=network-online.target

[Service]
Type=simple
EnvironmentFile=-%h/.config/omnimind/omnimind.env
Environment=OMNIMIND_ROOT=%h/omnimind
Environment=OMNIMIND_VENV=%h/omnimind/.venv
Environment=OMNIMIND_LOGS=%h/omnimind/logs
WorkingDirectory=${OMNIMIND_ROOT}
ExecStart=${OMNIMIND_VENV}/bin/python ${OMNIMIND_ROOT}/scripts/<entry>.py
User=%u
Group=%u
Restart=on-failure
RestartSec=2

[Install]
WantedBy=default.target
```

The actual 35 need a per-unit mapping of entry point, user/group, environment,
logs and dependencies; the template is not a drop-in for every unit.
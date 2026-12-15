# Runtime dual-mode: VM (supervisord) e máquina real (systemd)

O mesmo binário, manifesto, DB e lake Parquet rodam nos dois modos. O que muda
é **quem supervisiona**. Nunca rode dois gerentes ao mesmo tempo para os mesmos
serviços (duplicaria ciclos e writers).

## 1. Detecção

```bash
scripts/omnimind_dual_mode.sh detect
```

- `systemd` — `/run/systemd/system` existe e `systemctl` responde (máquina real).
- `supervisor` — `supervisord`/`supervisorctl` ativos (VM/container).
- `script` — fallback sem gerente (`scripts/omnimind_vm_supervisor.sh`).

Forçar modo: `OMNIMIND_SUPERVISOR_MODE=supervisor scripts/omnimind_dual_mode.sh status`.

## 2. VM — supervisord

Instalação (sem systemd):

```bash
apt-get install -y supervisor
install -m 644 /tmp/omnimind-supervisor.conf /etc/supervisor/conf.d/omnimind.conf
supervisord -c /etc/supervisor/supervisord.conf
supervisorctl status
```

Programas: integration-loop, workspace, kernel-core, mesh. Logs em
`$OMNIMIND_RUN_ROOT/<run_id>/supervisor.log`. Parada graciosa:
`supervisorctl stop omnimind:*` (SIGTERM, `stopwaitsecs=15`).

## 3. Máquina real — systemd

Units em `deploy/systemd/` (omnimind-erika-server, omnimind-gemelo-daemon,
backup-*). Para os serviços novos, a mesma Unit pode usar:

```ini
[Service]
ExecStart=/caminho/omnimind-integration-loop-service --ticks 0 --interval-ms 1000 --state-dir /var/lib/omnimind/run/integration-loop
Restart=always
RestartSec=5
User=omnimind
```

Instale com `systemctl daemon-reload` e `systemctl enable --now <unit>`.
Em máquina real, o state dir deve ser persistente (`/var/lib/omnimind`), não
`/tmp`.

## 4. Script (fallback)

`scripts/omnimind_vm_supervisor.sh start|stop|status|restart|logs|aggregate`
usa PID files em `$OMNIMIND_RUN_ROOT/<run_id>`; serve para debug e para
ambientes sem `supervisord` nem systemd.

## 5. Regras dual-live

1. Mesmos binários e mesmos contratos (`docs/design/RUNTIME_CONTRACT.md`).
2. Mesmo `state.sqlite`/Parquet por serviço; não apontar dois gerentes para o
   mesmo state dir.
3. Ao trocar de gerente: `stop` no antigo, confirme `pgrep` vazio, `start` no
   novo.
4. Doctor (`scripts/omnimind_runtime_doctor.py`) é o gate comum aos dois modos.
5. Em máquina real, backup/restore usa `/var/lib/omnimind`; na VM, `/tmp` é
   volátil, então o restore do GDrive no boot é obrigatório para continuidade.
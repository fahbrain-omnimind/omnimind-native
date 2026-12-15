# Supervisor dual-mode (i5 bare metal vs VM/Colab)

Objeto: continuidade da base **kernel/sistema** — daemon Rust Gêmeo + servidor
Erika de controle — sem depender de systemd onde ele não existe, e sem assumir
que "VM = sem kernel" ou "bare metal = com kernel".

## 1. Garantias dual-mode

- **i5 bare metal (Linux, sem VM):** systemd gerencia os serviços
  (`Restart=always`), com unidades e `EnvironmentFile` gerados. O supervisor
  pode instalar/status/once/restart via systemd (`--mode systemd`).
- **VM/QEMU/Colab (container ou VM, sem systemd confiável):** o supervisor
  roda em `loop`, gerenciando processos filhos, healthchecks, restart com
  backoff e circuit breaker.
- **Kernel ternário também dual:**
  - `proc` = `/proc/omnimind/ternary` + `ternary_state` (i5 com módulo ou
    guest QEMU com o módulo): readback **independente** (audit real).
  - `simulated` = arquivos em `runtime_config/kernel_ternary` (Colab/VM sem
    módulo): **echo** do valor escrito como readback (não há registrador
    independente). Fica explícito no DB (`environment=simulated`).
  - `auto` = usa `proc` se existir; senão `simulated` com WARN (correção).
  - `proc` explícito sem módulo = erro (exit 2), a menos que
    `--allow-missing-kernel` (fallback simulado).
  - Nunca é assumido que bare metal tenha módulo ou que VM não tenha: a
    detecção é por `/proc/omnimind/*` e pode ser sobrescrita.

## 2. Detecção

`detect_env()` considera `OMNI_ENV_MODE` (força), `/.dockerenv`/cgroup
(container), `/sys/hypervisor/type` (VM), `/run/systemd/system` (systemd) e a
existência dos proc files. Resultado em `--print-plan`/`detect`:

| Ambiente | Modo detectado | Runner sugerido | Kernel típico |
|---|---|---|---|
| i5 bare metal + systemd | baremetal | systemd | proc (se módulo) / simulated echo |
| QEMU guest com systemd | vm | loop (ou `--mode systemd`) | proc se módulo carregado |
| Colab/container | container | loop | simulated echo |
| explicito | `--mode systemd/loop` | conforme | `--kernel-mode` |

## 3. Arquivos

- `scripts/supervisor_erika.py` — supervisor (run/once/status/detect/
  print-plan/write-env/install-systemd).
- `deploy/systemd/omnimind-gemelo-daemon.service`,
  `omnimind-erika-server.service` — i5 bare metal.
- `deploy/env/baremetal.env.example`, `vm.env.example`.
- `scripts/audit_kernel_system.py` — auditoria usada a cada ciclo.
- `server/erika_server.py`, `crates/omnimind-shadow` — daemon/servidor
  (com `echo` simulado no bridge).

## 4. Uso: i5 bare metal (systemd)

```bash
cd /content/omnimind-native
# gera /etc/omnimind/erika-baremetal.env e instala/habilita as unidades (root)
sudo python3 scripts/supervisor_erika.py install-systemd \
  --root /opt/omnimind --kernel-mode auto \
  --env-out /etc/omnimind/erika-baremetal.env

sudo systemctl enable --now omnimind-gemelo-daemon omnimind-erika-server
python3 scripts/supervisor_erika.py status --mode systemd --root /opt/omnimind
python3 scripts/supervisor_erika.py once --mode systemd --root /opt/omnimind
```

- Se o módulo não estiver carregado, `auto` cai para `simulated` (WARN) e as
  unidades usam os arquivos simulados. Para exigir proc:
  `--kernel-mode proc` (falha se ausente) ou `--allow-missing-kernel`.
- O systemd cuida do restart; o supervisor em `--mode systemd` faz auditoria
  e restart por unhealthy/inativo (e pode ser chamado por timer se quiser
  auditoria mais frequente).

## 5. Uso: VM/QEMU/Colab (loop)

```bash
cd /content/omnimind-native
python3 scripts/supervisor_erika.py run --mode loop --root /content/omnimind-native \
  --gemelo-db /tmp/omnimind/gemelo.sqlite \
  --machine-db /tmp/omnimind/machine.sqlite \
  --shm /dev/shm/omnimind_gemelo_observer.bin \
  --kernel-write /tmp/omnimind/ternary \
  --kernel-read /tmp/omnimind/ternary_state \
  --kernel-mode auto --port 8081 --interval 15
```

- `--kernel-mode auto` usa `/proc` se o módulo estiver no guest; senão
  simulated/echo. Para forçar: `proc` (exige) ou `simulated`.
- `status` e `once` (sem `--start`) funcionam em outro processo, lendo pid
  files e DB; `once --start` sobe brevemente, checa e **encerra** (sem órfãos).
- Reconciliação: daemon com `--db-path` override, servidor com env de
  DB/SHM/kernel; `build_daemon_cmd` inclui `--kernel-ternary-env simulated`
  quando aplicável.
- Logs: `logs/erika-supervisor.log`, `logs/gemelo-daemon.log`,
  `logs/erika-server.log`; PIDs em `runtime_config/pids/`.

## 6. Continuidade e auditoria

- Health: daemon = PID + frescor de `shadow_telemetry.ts_utc` (com grace);
  server = `/health` HTTP.
- Restart com backoff 5→10→20→40→60s (limite), circuit breaker (N falhas
  consecutivas → abertura por `open_s`), sem restart por falha só de auditoria.
- PID files consistentes: `gemelo-daemon.pid` / `erika-server.pid`; o stop
  limpa o mesmo nome (antes havia mismatch e PID órfão).
- Restart **só do serviço doente** (`services_to_restart`), não dos dois; em
  `--mode systemd`, `run` é loop de auditoria/reconciliação (systemd mantém
  `Restart=always`), e `once` continua one-shot.
- Auditoria a cada ciclo (`audit_kernel_system.py`: integrity, user_version,
  `_migrations`, tabelas/colunas, última sync, proc/shim, daemon/.ko). FAIL
  é registrado; serviços saudáveis não são derrubados por auditoria.
- Sinais SIGTERM/SIGINT encerram filhos e removem PIDs.

## 7. Testes/demo

```bash
python3 -m pytest -q tests/test_supervisor_erika.py tests/test_erika_server.py tests/test_audit_kernel_system.py
cargo test -p omnimind-shadow
```

- 14 testes do supervisor (detecção forçada, auto proc/simulado, proc
  obrigatório com fallback, off, comando do daemon, backoff, circuit, echo só
  em simulated, print-plan, write-env, PID names, restart só doente).
- 38 testes Python no conjunto explícito (14 supervisor, 13 server, 3 audit,
  8 MCP); 28 no crate (inclui `echo_mode_reports_sent_without_read`).
- Demo loop + simulated: `status` healthy, `/daemon/tick` com bridge ok
  (280→280, `environment=simulated`), último sync `ok=1`, `once` check-only
  ok/audit ok, sem processos órfãos após o stop.

## 8. Limites/pendências

- Sem `sd_notify`/WatchdogSec no daemon; no i5 o systemd usa `Restart=always`,
  e o loop é o watchdog em VM/Colab.
- `simulated` é echo, não prova de registrador de kernel; para auditoria real
  use i5 com módulo ou guest QEMU com o módulo (modo `proc`).
- NPZ/swap/cérebro LLM ficam para depois; este supervisor cobra a base.

## 9. Hardening/pendências (auditoria com Hermes/Cline)

- Control plane: binding padrão `127.0.0.1` e auth fail-closed (token quando
  habilitado; loopback auto-auth; non-loopback sem token recusa 503) para
  `/kernel/ternary/write`, `/daemon/tick` e proxy LLM. Antes de exposição
  externa, adicione rate limit/semaphore e use `OMNI_ERIKA_REQUIRE_AUTH=1` com
  token atrás de proxy (Hermes, risco 1).
- C shim com `0666` em `/proc/omnimind/ternary` e no device: endurecer para
  `0660`/grupo dedicado quando o serviço tiver usuário/grupo, com audit/rate.
  Escrita do `/kernel/ternary/write` ficou atômica (tmp+rename) fora de `/proc`;
  procfs continua usando escrita direta.
- `omnimind_hf_mcp.py` (parquet/DuckDB) tem caveats de path/SQL arbitrário:
  study-only, não exponher multiusuário.
- SQLite `mode=ro` com writer/WAL: não usar `immutable=1`; cópia/backup se
  necessário.

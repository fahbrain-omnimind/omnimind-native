# Runtime da VM — manifesto, supervisor e métricas

Este documento descreve a camada de **runtime/orquestração** do `omnimind-native`:
quais crates viram serviço, como subir/parar sem systemd, como as métricas são
agregadas e quais limites existem no container/Colab e no QEMU sem KVM.

Contrato de serviço (CLI, DB, métricas, sinais): [`docs/RUNTIME_CONTRACT.md`](RUNTIME_CONTRACT.md).
Receita QEMU TCG: [`docs/QEMU_TCG_NO_KVM.md`](QEMU_TCG_NO_KVM.md).

## 1. Princípio: VM-first (GPU L4), i5 só pesquisa/kernel

- **Esta VM é o ambiente de implementação e execução** dos serviços user-space.
  Ela expõe uma **NVIDIA L4 (23 GiB)**; é aqui que o loop, workspace, engines,
  DBs e métricas rodam.
- **O i5 é ambiente de pesquisa e de kernel** (módulo, `/proc/omnimind`, eBPF),
  sem GPU. Nada de inferência GPU no i5.
- **Kernel-space não roda neste container**: sem `CAP_SYS_MODULE`, sem headers
  do kernel em execução e sem `/dev/kvm`. Caminho de kernel é QEMU guest (TCG)
  ou i5 bare metal — ver §6 e §7.
- Regra de honestidade: serviço que não existe é `absent`; o que depende de
  kernel e não está disponível é `degraded`/`simulated` **explicitamente**, com
  motivo. Nunca inventar PID, métrica ou status `operational`.

## 2. Manifesto: todos os 14 crates

Fonte de verdade: [`runtime/manifest.yaml`](../runtime/manifest.yaml). Cada crate
do workspace aparece exatamente uma vez, com serviço/binário esperado, DB,
métricas, dono, onda e status.

Layout canônico por serviço:

```
/tmp/omnimind/run/<run_id>/
  service.pid          # PID do processo (escrito pelo supervisor)
  service.log          # stdout/stderr do serviço
  supervisor.log       # eventos start/stop do supervisor
  state.sqlite         # DB WAL, synchronous=NORMAL (contrato)
  metrics.json         # métricas atômicas (.tmp + rename)
```

| crate | onda | dono | serviço esperado | status |
|---|---:|---|---|---|
| `omnimind-integration-loop` | 1 | agent-A | `omnimind-integration-loop-service` | **present** |
| `omnimind-workspace-core` | 1 | agent-B | `omnimind-workspace-service` | **present** |
| `omnimind-shm` | 1 | agent-B | `omnimind-shm-service` | **present** |
| `omnimind-kernel-core` | 1 | agent-C | `omnimind-kernel-core-service` | **present** |
| `omnimind-admissibility` | 2 | unassigned-wave2 | `omnimind-admissibility-service` | **present** |
| `omnimind-affect` | 2 | unassigned-wave2 | `omnimind-affect-service` | **present** |
| `omnimind-bayesian` | 2 | unassigned-wave2 | `omnimind-bayesian-service` | **present** |
| `omnimind-consciousness` | 2 | unassigned-wave2 | `omnimind-consciousness-service` | **present** |
| `omnimind-iit` | 2 | unassigned-wave2 | `omnimind-iit-service` | **present** |
| `omnimind-py` | 2 | unassigned-wave2 | — (cdylib `omnimind_native`) | not_applicable |
| `omnimind-septenary` | 2 | unassigned-wave2 | `omnimind-septenary-service` | **present** |
| `omnimind-shadow` | 2 | unassigned-wave2 | `omnimind-shadow-service` | **present** (observer) |
| `omnimind-ternary` | 2 | unassigned-wave2 | `omnimind-ternary-service` | **present** |
| `omnimind-vector` | 2 | unassigned-wave2 | `omnimind-vector-service` | **present** |

Notas verificáveis:

- `omnimind-py` é `cdylib` PyO3; não é serviço de longa duração, por isso não tem
  `run_id`/DB/métricas e o supervisor o marca `not_applicable`.
- `omnimind-workspace-core` usa o nome canônico `omnimind-workspace-service` e
  `run_id=workspace` (default do crate), não `workspace-core`.
- `omnimind-kernel-core-service` é um alias fino de
  `omnimind-kernel-engines-service` (mesmo `state_dir` e schema de métricas);
  ambos aparecem como targets do crate.
- `omnimind-shadow` tem binários auxiliares (`omnimind-gemelo-daemon`,
  `omnimind-mps-export`) e o serviço de contrato `omnimind-shadow-service` em
  modo observer. O gêmeo nativo completo é o `omnimind-gemelo-daemon`; observer
  não deve ser apresentado como gêmeo operacional.
- `omnimind-kernel-core-service` presente não significa kernel-space disponível:
  o `omnimind-freud10d-loader` depende de `/proc/omnimind`, que só existe em
  guest/i5 com módulo. O serviço de engines é user-space.

Consulta rápida:

```bash
python3 scripts/omnimind_runtime_manifest.py list
python3 scripts/omnimind_runtime_manifest.py get integration-loop status
```

## 3. Supervisor sem systemd

`scripts/omnimind_vm_supervisor.sh` gerencia processos com PID files e logs.
Não chama `systemctl`; funciona em container/Colab/QEMU guest.

```bash
./scripts/omnimind_vm_supervisor.sh start   integration-loop
./scripts/omnimind_vm_supervisor.sh status  all
./scripts/omnimind_vm_supervisor.sh status  integration-loop --json
./scripts/omnimind_vm_supervisor.sh logs    integration-loop --lines 120
./scripts/omnimind_vm_supervisor.sh restart all
./scripts/omnimind_vm_supervisor.sh stop    all
./scripts/omnimind_vm_supervisor.sh aggregate
./scripts/omnimind_vm_supervisor.sh validate --json
```

O alvo aceita `run_id` (`integration-loop`), nome do serviço
(`omnimind-integration-loop-service`) ou nome do crate. `all` percorre o
manifesto; serviços sem fonte/binário são reportados `ABSENT` e **não** são
iniciados.

### 3.1 Variáveis de ambiente

| variável | default | efeito |
|---|---|---|
| `OMNIMIND_ROOT` | pai de `scripts/` | raiz do workspace |
| `OMNIMIND_RUN_ROOT` | `/tmp/omnimind/run` | diretório de PIDs/logs/DB/métricas |
| `OMNIMIND_BIN_DIR` | — | diretório de binários (prioridade máxima) |
| `OMNIMIND_TARGET_DIR` | — | target cargo; busca `release/` e `debug/` |
| `OMNIMIND_START_TIMEOUT` | `10` | segundos de janela de startup |
| `OMNIMIND_STOP_TIMEOUT` | `10` | grace de SIGTERM antes de SIGKILL |
| `OMNIMIND_STALE_AFTER` | `30` | frescor de `metrics.json` em segundos |
| `OMNIMIND_LOG_LINES` | `80` | linhas default de `logs` |

Resolução do binário, nesta ordem: `OMNIMIND_BIN_DIR`, `OMNIMIND_TARGET_DIR/release`,
`OMNIMIND_TARGET_DIR/debug`, `$ROOT/target/release`, `$ROOT/target/debug`, `PATH`.

Exemplo de build e subida na VM (target isolado por agente):

```bash
cd /content/omnimind-native
CARGO_TARGET_DIR=/tmp/omnimind/target-agent-d \
  cargo build --release -p omnimind-integration-loop \
  --bin omnimind-integration-loop-service

OMNIMIND_TARGET_DIR=/tmp/omnimind/target-agent-d \
  ./scripts/omnimind_vm_supervisor.sh start integration-loop
```

### 3.2 Comportamento e códigos de saída

- `start`: se já há PID vivo, não duplica. Se o `service.pid` sumiu mas o
  processo exato (binário + `--state-dir`) está em `/proc`, o supervisor
  recupera o PID e reconhece o serviço como rodando. Sobe com `nohup`,
  `</dev/null`, stdout/stderr em `service.log`, e argumentos do manifesto
  (`--ticks 0 --interval-ms 1000`) + `--state-dir`.
- Sem fonte ou sem binário compilado: `ABSENT`, exit **3** (para alvo
  explícito). Em `all`, ausência conta como `absent`, não como falha.
- Processo morre na janela de startup: `FAILED`, mostra o fim do log, remove o
  PID file, exit **4**.
- `stop`: valida `/proc/<pid>/cmdline` contra o binário, envia SIGTERM, espera
  `OMNIMIND_STOP_TIMEOUT`, depois SIGKILL; remove o PID file. Se o PID file
  sumiu/está obsoleto, recupera o processo pelo cmdline exato antes de desistir.
- `status`: somente leitura (usa `--no-write` do agregador); não cria diretório
  nem métrica.
- `logs`: mostra `service.log`; se não existir, mostra `supervisor.log`.
- Códigos: `0` ok; `2` uso/serviço desconhecido; `3` ausente; `4` falha.
- Não há auto-restart/watchdog: `restart` é explícito (ou um cron externo pode
  chamar `restart`). Isso é deliberado — sem systemd, não fingimos supervisão
  automática que não existe.

## 4. Agregação de métricas

`scripts/omnimind_metrics_aggregate.py` lê `/tmp/omnimind/run/*/metrics.json` e
grava atomicamente `/tmp/omnimind/run/metrics_aggregate.json`. O supervisor usa
o mesmo script para `status` (com `--no-write`).

```bash
python3 scripts/omnimind_metrics_aggregate.py            # grava + tabela
python3 scripts/omnimind_metrics_aggregate.py --format json --pretty
python3 scripts/omnimind_metrics_aggregate.py --run-root /tmp/omnimind/run-empty \
  --no-write --format table
./scripts/omnimind_vm_supervisor.sh aggregate
```

Saída (resumo):

```json
{
  "schema": "omnimind-runtime-aggregate/v1",
  "run_root": "/tmp/omnimind/run",
  "stale_after_s": 30,
  "services_total": 14,
  "services_with_metrics": 3,
  "running": 0,
  "counts_by_state": {"absent": 10, "not_applicable": 1, "stopped": 3},
  "counts_by_status": {"absent": 10, "not_applicable": 1, "stopped": 3},
  "services": [
    {
      "run_id": "integration-loop",
      "crate": "omnimind-integration-loop",
      "service": "omnimind-integration-loop-service",
      "wave": 1,
      "owner": "agent-A",
      "manifest_status": "present",
      "state": "stopped",
      "status": "stopped",
      "reported_status": "operational",
      "pid": 144421,
      "pid_alive": false,
      "metrics_present": true,
      "metrics_fresh": true,
      "cycles_total": 7,
      "reason": "serviço parado; último status=operational"
    }
  ],
  "orphan_metrics": []
}
```

### 4.1 Estados observados (`state`)

| state | significado |
|---|---|
| `running` | PID vivo e `metrics.json` fresco |
| `running_stale` | PID vivo, mas `metrics.json` velho ou sem `updated_at` |
| `running_no_metrics` | PID vivo e nenhum `metrics.json` |
| `stopped` | sem processo vivo; métricas finais podem existir |
| `stale_pid` | `service.pid` aponta para PID morto |
| `absent` | sem fonte/binário; nada foi iniciado |
| `not_applicable` | binding/`cdylib` sem serviço |

### 4.2 Status efetivo (`status`)

`operational`, `degraded`, `simulated` vêm do `metrics.json` e só valem se
frescos. O agregador adiciona `stale`, `missing`, `invalid`, `stopped`,
`absent` e `not_applicable`. O valor bruto do serviço fica em
`reported_status`.

- Métricas de um serviço parado continuam no agregado (histórico), mas
  `state=stopped` e `status=stopped` deixam claro que não há processo vivo;
  `reported_status` preserva o último valor publicado.
- Diretórios com `metrics.json` fora do manifesto vão para `orphan_metrics` em
  vez de serem atribuídos a um crate.
- `manifest_mismatch` aparece quando o manifesto diz `absent` mas existe
  fonte/binário/processo; é sinal para revalidar e atualizar o manifesto.
- Escrita atômica: `.tmp` + `fsync` + `os.replace`.

## 5. Validação do manifesto contra `cargo metadata`

```bash
python3 scripts/omnimind_runtime_manifest.py validate
python3 scripts/omnimind_runtime_manifest.py validate --json
./scripts/omnimind_vm_supervisor.sh validate --strict
```

O validador executa `cargo metadata --no-deps --format-version 1` e verifica:

- conjunto de crates do manifesto == workspace members (14/14);
- `path` do manifesto == diretório do package;
- `service` segue `omnimind-<módulo>-service`; `run_id`/`service` únicos;
- `db_path` e `metrics_path` dentro de `/tmp/omnimind/run/<run_id>/`;
- DB `sqlite` + WAL e schema de métricas `omnimind-runtime-metrics/v1`;
- status `present` exige target `bin` no metadata **e** arquivo `src/bin/...`;
- status `absent` falha se o target/arquivo já existir (manifesto obsoleto);
- `binding` exige target `cdylib` e status `not_applicable`;
- auxiliares declarados existem como targets;
- heurística de CLI: `present` deve mencionar `--status` e `--once` na fonte;
- divergência de nome de DB vs `state.sqlite` do contrato vira `WARN`.

Códigos: `0` sem erros; `1` erro (ou warning com `--strict`); `2` manifesto
inválido/ausente. Divergências são reportadas como `ERROR`/`WARN` com crate e
detalhe — não são escondidas.

## 6. Limites do container e do Colab

Verificado nesta VM (Ubuntu 24.04, kernel 6.6.159+, QEMU 8.2.2):

| limite | evidência | consequência |
|---|---|---|
| sem systemd | PID1 = `docker-init`; `/run/systemd/system` ausente | supervisor por PID file; `systemctl` não é usado |
| sem `CAP_SYS_MODULE` | `CapEff` sem bit 16 | `insmod`/`rmmod` falham; `.ko` não carrega |
| sem headers do kernel | `/lib/modules/$(uname -r)/build` ausente | não compila módulo para o kernel em execução |
| sem `/dev/kvm` | caminho inexistente | QEMU só TCG (emulação), não KVM |
| virtualização | `systemd-detect-virt` = `docker` | sem virt aninhada confiável |
| GPU | NVIDIA L4, 23034 MiB, driver 580.82.07 | serviços user-space e inferência futura na VM |

**Colab** repete os mesmos limites (sem virt aninhada, sem Docker funcional,
systemd não é PID1, sem `/dev/kvm`): módulo de kernel não carrega. As saídas
reais são **QEMU TCG guest** ou **i5 bare metal** (§8).

O que **roda** neste container: serviços user-space (loop, workspace, engines,
SQLite, métricas). O que **não roda**: `/proc/omnimind`, `.ko`, eBPF privilegiado.
Nada disso é mascarado como `operational`.

## 7. QEMU TCG (sem KVM)

Receita completa e prova de boot em [`docs/QEMU_TCG_NO_KVM.md`](QEMU_TCG_NO_KVM.md).
Resumo:

```bash
qemu-system-x86_64 \
  -M q35 \
  -accel tcg,thread=multi,tb-size=256 \
  -cpu max \
  -smp 2 -m 512 \
  -nographic -no-reboot \
  -kernel vmlinuz-lts -initrd initramfs.gz \
  -append "console=ttyS0 quiet panic=-1"
```

- `-accel tcg` é o acelerador disponível sem `/dev/kvm`; `thread=multi` usa uma
  thread TCG por vCPU e `tb-size` ajusta o cache de tradução.
- TCG é ~5–20× mais lento que KVM: serve para correção funcional/ABI e para
  validar `.ko`/eBPF no guest, **não** para benchmark de desempenho.
- Para OMNIHOT1: `ivshmem-plain` com `memory-backend-file` compartilhado;
  para host share: `-virtfs local,...,mount_tag=hostshare`.
- O guest QEMU é o caminho para kernel-space sem tocar no kernel do host.

## 8. Saídas possíveis para kernel-space

| saída | quando usar | o que valida | status esperado |
|---|---|---|---|
| **QEMU TCG guest** | validar `.ko`, `/proc/omnimind`, eBPF, ABI OMNIHOT1 sem risco | módulo e protocolo no guest | `operational` no guest; `absent`/`simulated` no host |
| **i5 bare metal** | produção de kernel, testes com hardware real, systemd disponível | módulo DKMS real, `/proc`, daemon | `operational` no i5 |
| container/Colab | serviços user-space, DB, loop, métricas | lógica nativa, persistência, orquestração | kernel-space `absent`; nunca fingir |

Regras:

1. Se `/proc/omnimind/*` não existe, a interface de kernel (`.ko`/procfs) é
   `absent` ou `degraded` com `reason` — não `operational`. O serviço
   user-space de engines pode estar `operational` sem tornar kernel-space
   disponível.
2. `simulated` só é aceitável para shim/fixture **rotulado**; echo de valor não
   é prova de registrador de kernel.
3. O supervisor deste repositório gerencia apenas processos user-space; não
   inicia QEMU nem carrega módulo.

## 9. Runbook

```bash
cd /content/omnimind-native

# 1. validar inventário
python3 scripts/omnimind_runtime_manifest.py validate

# 2. compilar o serviço da onda 1 (target isolado)
CARGO_TARGET_DIR=/tmp/omnimind/target-agent-d \
  cargo build --release -p omnimind-integration-loop \
  --bin omnimind-integration-loop-service

# 3. subir e observar
export OMNIMIND_TARGET_DIR=/tmp/omnimind/target-agent-d
./scripts/omnimind_vm_supervisor.sh start integration-loop
sleep 2
./scripts/omnimind_vm_supervisor.sh status all
python3 scripts/omnimind_metrics_aggregate.py --format table

# 4. logs e métricas
./scripts/omnimind_vm_supervisor.sh logs integration-loop --lines 40
python3 - <<'PY'
import json
m=json.load(open('/tmp/omnimind/run/integration-loop/metrics.json'))
print({k:m.get(k) for k in ('service','status','cycles_total','cycles_ok','cycles_failed')})
PY

# 5. parar (SIGTERM gracioso)
./scripts/omnimind_vm_supervisor.sh stop all
```

Solução de problemas:

- `ABSENT ... binário não compilado`: compile com o comando impresso ou aponte
  `OMNIMIND_BIN_DIR`.
- `FAILED ... exit=N`: veja `service.log`; o supervisor já imprime as últimas
  linhas.
- `stale_pid`: PID morreu sem limpar o arquivo; `stop` tenta recuperar o
  processo pelo cmdline e remove o PID file.
- `status` mostra `missing` para serviço parado sem métricas: é esperado antes
  do primeiro start; não é `operational`.
- `validate` com `ERROR status_absent_but_source_exists`: alguém adicionou o
  serviço; atualize `runtime/manifest.yaml` (status `present`).

## 10. Evidência e revalidação

Os comandos abaixo são a evidência mínima de que a camada está íntegra:

```bash
bash -n scripts/omnimind_vm_supervisor.sh
./scripts/omnimind_vm_supervisor.sh --help
./scripts/omnimind_vm_supervisor.sh status all
./scripts/omnimind_vm_supervisor.sh status all --json | python3 -m json.tool >/dev/null
python3 scripts/omnimind_runtime_manifest.py validate
python3 scripts/omnimind_metrics_aggregate.py --no-write --format table
```

Estado atual (onda 2 concluída): 14 crates de serviço no manifesto,
14 `present` (`integration-loop`, `workspace`, `kernel-core`, `mesh`, `ternary`,
`septenary`, `vector`, `admissibility`, `shm`, `affect`, `bayesian`,
`consciousness`, `iit`, `shadow`), 0 `absent`, 1 `not_applicable`
(`omnimind-py`). Serviços presentes podem estar `running`, `stopped` ou
`degraded`; o status real vem do processo/DB/métricas, não do manifesto.
`present` significa fonte/binário de serviço presente — não que o processo
esteja rodando nem que o binário já foi compilado no target atual.

Snapshot real desta VM em 2026-12-12, após subir os três serviços da onda 1
(`start all`) e parar com SIGTERM (`stop all`):

```
total=14 running=0 with_metrics=3
states={'absent': 10, 'not_applicable': 1, 'stopped': 3}
status={'absent': 10, 'not_applicable': 1, 'stopped': 3}
```

Durante a execução, o status foi `2 operational + 1 degraded` (workspace, com
`kernel_proc_organs ausente: /proc/omnimind não existe`, entre outras razões
explícitas). Nenhum dos 10 ausentes foi iniciado.

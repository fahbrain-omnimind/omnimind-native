# Ponte Ternária Kernel ↔ Gêmeo (`kernel_ternary`)

> **Status:** implementada em `crates/omnimind-shadow` (módulo `kernel_ternary.rs`),
> validada em 2026-12-09 nesta VM Colab com arquivos proc simulados.
> **Desligada por padrão.** Nenhum módulo de kernel, SSH, túnel ou host remoto é
> necessário para usar o gêmeo normalmente.

## 1. O que a ponte faz

A cada tick, o `ShadowVerdict` produz um tryte de 6 trits balanceados
(`packed_tryte`, valor em `[-364, 364]`). A ponte:

1. escreve esse valor no endpoint de escrita do shim do kernel;
2. lê o estado publicado pelo kernel de volta;
3. compara valor, `seq` e `writes`;
4. grava uma linha de auditoria na tabela `kernel_ternary_sync` (SQLite WAL).

É uma ponte **advisory / somente leitura no sentido de decisão**: ela nunca
altera o veredito do gêmeo, nunca faz kill/restart e nunca falha o tick. Uma
falha de readback vira `ok = 0` + mensagem em `error`, e o ciclo continua.

```
ShadowVerdict::packed_tryte.to_i16()
        │  KernelTernaryBridge::sync(cycle, value)
        ▼
/proc/omnimind/ternary              (escrita: decimal ou 6 trits)
        ▼  kernel module (shim v1.1)
/proc/omnimind/ternary_state        (leitura: JSON)
        ▼
kernel_ternary_sync (WAL)  +  DaemonTickOutcome.kernel_ternary
```

## 2. Contrato dos arquivos proc

| Endpoint | Direção | Formato |
|----------|---------|---------|
| `/proc/omnimind/ternary` | escrita | `123\n` (padrão) ou `1 0 1 1 0 1\n` (`write_as_trits`) |
| `/proc/omnimind/ternary_state` | leitura | `{"tryte_6_value": 123, "seq": 4, "writes": 4}` |

- `tryte_6_value`: valor balanceado de 6 trits visto pelo kernel.
- `seq`: sequência monotônica de escritas do shim (prova que a escrita chegou).
- `writes`: total de escritas registradas no registrado do kernel.

No modo trits, a ordem é **LSB primeiro** (trit 0 = peso 3⁰), com `-1`, `0`
ou `1` por posição, separados por espaço. Exemplo: `1 0 1 1 0 1` = 280.

Os caminhos são configuráveis. Em VM/Colab ou num guest QEMU sem o módulo
carregado, os arquivos não existem — isso é tratado como falha não-fatal.

## 3. Configuração

### 3.1 Variáveis de ambiente

| Variável | Valores | Efeito |
|----------|---------|--------|
| `OMNIMIND_KERNEL_TERNARY` | `off` (padrão), `0`, `false`, `no` | ponte desligada |
| | `local`, `vm`, `native` | ponte ligada; valor também vira `environment` |
| `OMNIMIND_KERNEL_TERNARY_ENV` | texto livre | sobrescreve o rótulo `environment` (ex.: `i5-bare-metal`) |
| `OMNIMIND_KERNEL_TERNARY_WRITE` | caminho | endpoint de escrita (padrão `/proc/omnimind/ternary`) |
| `OMNIMIND_KERNEL_TERNARY_READ` | caminho | endpoint de leitura (padrão `/proc/omnimind/ternary_state`) |
| `OMNIMIND_KERNEL_TERNARY_TRITS` | `1`, `true`, `yes`, `on` | escreve 6 trits em vez do decimal |

Um modo inválido **desliga** a ponte com aviso no stderr (fail-safe).

### 3.2 Flags da CLI

```
omnimind-gemelo-daemon [--once | --ticks N] [--mode observer|full-twin|auto-failover]
  [--project-root PATH] [--shm-path PATH] [--db-path PATH]
  [--kernel-ternary off|local|vm|native]
  [--kernel-ternary-write PATH] [--kernel-ternary-read PATH]
  [--kernel-ternary-env LABEL]
```

Precedência: variáveis de ambiente são a base; as flags da CLI sobrescrevem.
Se `--project-root` for usado sem `--kernel-ternary`, o env ainda é aplicado —
isso evita que a config da ponte seja silenciosamente ignorada.

### 3.3 Exemplos prontos

- `configs/kernel_ternary/vm.env.example` — VM/Colab com proc files locais.
- `configs/kernel_ternary/native_i5.env.example` — host i5 bare metal, modo trits.
- `configs/kernel_ternary/off.env.example` — desligada (padrão explícito).

## 4. Executando

### 4.1 build (Colab)

```bash
source ~/.cargo/env
export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1
cd /content/omnimind-native
cargo build -p omnimind-shadow --bin omnimind-gemelo-daemon
```

### 4.2 um tick, ponte ligada

```bash
set -a; source configs/kernel_ternary/vm.env.example; set +a
target/debug/omnimind-gemelo-daemon --once --mode observer \
  --project-root /content/omnimind-native
```

Saída esperada (trecho):

```
[gemelo] tick=1 kind=Observer failover=false kleene=0 syndrome=0 nsh=true kernel=ok seq=Some(4)
```

Estados possíveis do campo `kernel`:

| Saída | Significado |
|-------|-------------|
| `off` | ponte desligada (padrão) |
| `ok seq=Some(n)` | valor lido confere com o enviado |
| `FAIL <motivo>` | escrita/leitura/JSON/mismatch falhou; tick ainda terminou com sucesso |

### 4.3 serviço contínuo (host i5 / VM com módulo)

```ini
[Service]
Type=simple
EnvironmentFile=/content/omnimind-native/configs/kernel_ternary/native_i5.env.example
ExecStart=/content/omnimind-native/target/release/omnimind-gemelo-daemon \
  --mode observer --project-root /content/omnimind-native
Restart=on-failure
```

> No Colab, sem `/dev/kvm` e sem headers do kernel da VM, o módulo `.ko` não é
> construído aqui. Use os crates de usuário para testar a ponte com arquivos
> simulados, e o host i5 (Linux + headers) ou um guest QEMU com
> `CONFIG_RUST=y` para o módulo real. Ver `QEMU_KERNEL_MODULE.md`,
> `PORTING_LOG.md` (fase 3) e `docs/QEMU_TCG_NO_KVM.md`.

## 5. Auditoria SQLite

A tabela é criada por `GemeloStorage::init_db` junto com `gemelo_snapshots` e
`shadow_telemetry`:

```sql
CREATE TABLE kernel_ternary_sync (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    recorded_at REAL NOT NULL,
    cycle INTEGER NOT NULL,
    environment TEXT NOT NULL,
    sent_value INTEGER NOT NULL,
    read_value INTEGER,
    read_seq INTEGER,
    read_writes INTEGER,
    ok INTEGER NOT NULL,
    skipped INTEGER NOT NULL,
    error TEXT
);
```

Consultas úteis:

```sql
-- última rodada
SELECT cycle, environment, sent_value, read_value, read_seq, read_writes, ok, skipped, error
FROM kernel_ternary_sync ORDER BY id DESC LIMIT 10;

-- taxa de falha por ambiente
SELECT environment, COUNT(*) AS n, SUM(ok) AS ok, SUM(1-ok) AS falhas
FROM kernel_ternary_sync GROUP BY environment;
```

O valor enviado também continua disponível em
`shadow_telemetry.kernel_tryte_val`, e os trits do tryte em
`shadow_telemetry.trits_json`. O script Python
`scripts/run_shadow_benchmark.py::fetch_qemu_kernel_ternary` lê o mesmo
`tryte_6_value` via SSH do guest QEMU — a ponte Rust faz o equivalente local.

## 6. Diagnóstico

| Sintoma | Causa provável | Ação |
|---------|----------------|------|
| `kernel=off` | env/flag não aplicada | verifique `OMNIMIND_KERNEL_TERNARY` e `--kernel-ternary` |
| `FAIL read ... No such file` | módulo `omnimind` não carregado naquele kernel | carregar módulo no i5/guest, ou usar paths simulados para teste |
| `FAIL invalid JSON` | shim incompatível | conferir formato `tryte_6_value`/`seq`/`writes` |
| `FAIL readback mismatch` | valor lido diferente do enviado | conferir `seq`/`writes`: escrita pode não ter chegado ao registrado |
| `skipped=1` | ponte desligada no momento da chamada direta a `sync()` | ligar via env/CLI (o daemon já evita chamar quando desligada) |

Falhas nunca interrompem o daemon: `tick_once()` continua retornando
`DaemonTickOutcome` com `kernel_ternary` preenchido para inspeção.

## 7. Testes

```bash
source ~/.cargo/env && export PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1
cargo test -p omnimind-shadow
```

Cobertura adicionada:

- `kernel_ternary::tests` — config default/off, parsing dos modos, escrita
  decimal, escrita em trits, readback ok, mismatch, arquivo de estado ausente,
  ponte desligada sem I/O.
- `daemon::tests::kernel_ternary_sync_roundtrip` — persistência/leitura da
  tabela de auditoria.
- `daemon::tests::observer_tick_kernel_ternary_failure_is_nonfatal` — readback
  falho continua gerando `shadow_telemetry` e gravando `ok = 0`.

Validação manual com proc simulado (sem kernel module):

```bash
D=/tmp/opencode/omni_bridge_test   # qualquer diretório temporário
# ... criar data/current_sovereign_state.json, data/consciousness/dodecatiad_live.json,
#     runtime_config/kernel_basal_pulse_latest.json (ver tests/gemelo_daemon.rs)
printf '{"tryte_6_value":279,"seq":1,"writes":1}' > "$D/ternary_state"
target/debug/omnimind-gemelo-daemon --once --mode observer --project-root "$D" \
  --kernel-ternary vm --kernel-ternary-write "$D/ternary" \
  --kernel-ternary-read "$D/ternary_state"
```

Resultado observado nesta VM: `kernel=off` (desligada), `kernel=ok seq=Some(1)`
(readback idêntico), `kernel=FAIL readback mismatch: sent 279, kernel reported
278` com `exit=0`, e `1 0 1 1 0 1` / `0 0 1 1 0 1` no modo trits.

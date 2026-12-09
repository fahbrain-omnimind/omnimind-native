# Auditoria da base kernel/sistema (antes do cérebro LLM)

Escopo: shim C do kernel, bridge Rust, daemon, bancos SQLite, modelo de máquina
ternária e o lab QEMU. **Não** cobri inferência GGUF/cérebro.

## 1. Auditoria rápida (`scripts/audit_kernel_system.py`)

Read-only, stdlib puro, exit 0 sem FAILs (WARN não bloqueia):

```bash
python3 scripts/audit_kernel_system.py \
  --gemelo-db data/monitor/sovereign_gemelo_runtime.sqlite \
  --machine-db data/monitor/machine_ternary.sqlite \
  --proc-read /proc/omnimind/ternary_state \
  --proc-write /proc/omnimind/ternary \
  --daemon-bin target/release/omnimind-gemelo-daemon \
  --ko kernel_module/omnimind_ternary.ko \
  --json /tmp/audit_kernel_system.json
```

Checa:

- cada SQLite existente: `PRAGMA integrity_check`, `user_version >= 1`,
  tabelas/colunas obrigatórias, contagens e última sincronização
  (`ok` vs mismatch/skipped);
- `kernel_ternary_sync`: última linha com cycle/sent/read/ok/skipped/error;
- `machine_ternary_state`: schema e (via servidor) health/tier;
- `_migrations(version, name, applied_at)` nos dois bancos: v1 baseline
  registrado no open; `user_version = MAX(version)`; entradas novas apenas
  (nunca editar migração aplicada);
- shim proc: JSON válido, `tryte_6_value` em `[-364,364]`, `seq`/`writes` inteiros;
- escrita proc disponível;
- binário do daemon (executável) e `.ko` (não vazio) — WARN se ausentes.

Falhas duras: integridade, DB ilegível, tabela/coluna obrigatória ausente.
WARN: DB sem `user_version`, sem linhas de sync, proc/ko/daemon ausentes
(host/Colab sem módulo ou build pendente).

## 2. Bancos: schema, versão e índices

- `kernel_ternary_sync`: índices em `recorded_at`, `cycle` e `ok` (adição);
  `_migrations` v1 e `PRAGMA user_version = 1` (via runner).
- `server/machine_ternary.py`:
  - `machine_ternary_state(...)`;
  - índice em `ts`; `_migrations` v1 e `user_version` via `_apply_migrations`
    (adição). Para nova mudança: acrescente entrada em `MIGRATIONS` (Python)
    ou em `GemeloStorage::MIGRATIONS` (Rust) com SQL idempotente; o runner
    executa só se a versão não existir e atualiza `user_version`.
- Migrações futuras devem usar `user_version` e `CREATE INDEX/TABLE IF NOT EXISTS`;
  o auditor é o gate antes de subir.

Conexões: daemon usa WAL/busy_timeout 30s; servidor abre leitura com `mode=ro`
e timeout curto; o modelo de máquina escreve em DB próprio (não compartilha
conexão com o daemon), evitando lock entre tick e auditoria.

## 3. Módulo C: contrato e casos de borda

`kernel_module/omnimind_ternary.c` (GPL-2.0):

- escrita `/proc/omnimind/ternary`: decimal `[-364,364]` ou 6 trits LSB-first
  (`-1/0/1`, separados por espaço); leitura `/proc/omnimind/ternary_state`
  (`tryte_6_value`, `seq`, `writes`, `trits`, schema); `/dev/omnimind_ternary`.
- `seq`/`writes` só incrementam em escrita válida; valores fora de faixa
  (`365`) e trits inválidos (`2 0 0 0 0 0`) retornam erro e **não** alteram
  estado/seq.
- Correção de bug: `value_to_trits` usava ajuste incorreto para restos negativos
  (C `%`/`/` truncam para zero), produzindo 728 para −1 e 365 para −364.
  Agora normaliza `2 → -1` e `-2 → +1` e mantém `-1` como −1.
- O lab QEMU cobre: 364, −364, 0, −1, trits de −1, rejeição de decimal/ trits
  inválidos (seq intacto) e leitura por `/dev`.

## 4. Lab QEMU (`scripts/qemu_ternary_lab.sh`)

```bash
WITH_DAEMON=1 scripts/qemu_ternary_lab.sh full
```

- build do `.ko` contra `KDIR` (default 6.8.0-155-generic), initramfs BusyBox,
  boot TCG (`-accel tcg,thread=multi,tb-size=256 -cpu max`), smoke shim + `/dev`,
  **edge cases** e, opcionalmente, o daemon estático.
- `full` exige `OMNIMIND_QEMU_EDGE_OK`; `boot` não exige borda. `REQUIRE_EDGE=0`
  força aceitar só o shim.
- `interactive` monta `/INTERACTIVE` e deixa shell no console (`exit` sai).
- O guest termina com `poweroff -f` (antes panic de init).
- In-guest, o log do daemon ainda não é capturado (rc=0, log vazio) — anomaly de
  empacotamento do initramfs mínimo; não bloqueia. O caminho
  daemon→proc→SQLite é validado pelo servidor/testes HTTP (`ok=1`).

Variáveis: `KERNEL`, `KDIR`, `WORK`, `WITH_MODULE=0`, `WITH_DAEMON=0`,
`REQUIRE_EDGE=0/1`.

## 5. Testes

```bash
python3 -m pytest -q tests/test_erika_server.py tests/test_audit_kernel_system.py
cargo test -p omnimind-shadow
```

Regressões cobradas: coluna `ts_utc` em `/production/state`, faixa de escrita
em trits, ausência de métrica como POSITIVO (UNKNOWN=0), exclusão de eixos
não aplicáveis sem GPU, `_migrations`/user_version, auditoria com tabela
faltante ou versão de migração ausente (FAIL) e DBs válidos (OK), negativos
no C (QEMU), entrada inválida sem side effect.

## 6. Pendências da base (próximas)

1. Fechar o log do daemon in-guest (empacotamento do initramfs), se quiser
   100% in-guest.
2. Padronizar NPZ (`vectors` vs `vectors.npy`) antes de conectar captura/steering.
3. Swap/reload do upstream e supervisor/continuidade no Colab (ainda base,
   mas depois do núcleo kernel/bancos).
4. Migrações versionadas (`_migrations` + `user_version`) já implementadas
   nos dois DBs; novos esquemas entram como nova versão em
   `GemeloStorage::MIGRATIONS` (Rust) ou `MIGRATIONS` (Python), com teste.

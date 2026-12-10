# CXX_AFFECT_REFERENCE — `cxx_workspace` e `affect_engine_c` como referência/fixtures

Status: auditoria read-only de 2026-12-10. Não portou C++, não compilar/rodar OLMoE,
não commitou/pushou. Este documento registra o que é referência, o que é contrato
e os gaps encontrados.

---

## 0. Não-objetivos (válidos para este repo e para a decisão de porting)

- **Não existe C++ no nativo.** Nada em `omnimind-native` compila `cxx_workspace`
  nem `omnimind_affect_patch.cpp`. A API pybind é **contrato**, não implementação
  paralela.
- **O motor OLMoE fica em C** (`affect_engine_c/olmoe_affect.c`). Não há motor nativo
  a criar, e nenhum cliente nativo é exigido pelos bridges.
- Não se roda modelo OLMoE (nem `make test`, que carregaria pesos) nesta auditoria.
- `omnimind-native` e o repo live (`omnimind-kilombo-sovereign-live`) têm fontes
  distintas: o live é a referência operacional do motor C; o nativo é Rust/Python.

---

## 1. `cxx_workspace` (Kilombo) — referência C++/pybind

Local (repo live): `src/kernel/kernel_compute/cxx_workspace/`

Arquivos e papel:

| Arquivo | Papel |
|---|---|
| `shared_workspace_core.cpp` / `.hpp` | Núcleo C++: `WorkspaceConfig`, `ModuleState`, `CrossPredictionMetrics`, `SharedWorkspaceCore` |
| `pybind_workspace.cpp` | Módulo Python `omnimind_workspace_cxx`; expõe as classes/métodos abaixo |
| `module_state.hpp` | Tipos auxiliares (`MetadataMap`, etc.) |
| `setup.py` / `pyproject.toml` | Build do extensibilizer (só no repo live) |
| `test_shared_workspace_parity.py` | Fixture/paridade de comportamento (referência de expected) |

Surface pybind (contrato):

- `WorkspaceConfig` — `embedding_dim`, `max_history_size`
- `ModuleState` — `module_name`, `embedding`, `timestamp`, `cycle`, `metadata`
- `CrossPredictionMetrics` — `source_module`, `target_module`, `r_squared`,
  `correlation`, `mutual_information`, `granger_causality`, `transfer_entropy`,
  `score`, `timestamp`
- `SharedWorkspaceCore` — `write_module_state`, `read_module_state`,
  `read_module_metadata`, `get_all_modules`, `get_module_history`,
  `compute_cross_prediction`, `compute_cross_prediction_causal`

Por que é contrato e não implementação:

- A semântica vive no Rust nativo (`omnimind-workspace-core`: types, cross-prediction,
  hot memory, storage, workspace). O C++/pybind é a *surface* histórica.
- Duas implementações (C++ + Rust) não podem divergir em silêncio: manter C++ como
  build nativo criaria segunda fonte de verdade.
- Regra: usar C++/pybind como **contrato de comportamento e fixtures**; o nativo
  implementa (ou não) via Rust; se a surface pybind mudar, atualizar o contrato e os
  fixtures — não criar um módulo pybind paralelo no nativo.

Uso aceitável: ler `pybind_workspace.cpp` para a lista de métodos/assinaturas, rodar
`test_shared_workspace_parity.py` como referência de expected, e mapear gaps de
paridade. Uso vetado: portar o .cpp para o nativo ou duplicar a API em C++.

---

## 2. `affect_engine_c` — motor C, sem cliente nativo

Diretório: `src/erika/affect_engine_c/`

| Arquivo | Papel |
|---|---|
| `olmoe_affect.c` | Motor OLMoE em C com os 4 pontos de injeção; aceita pacote afetivo por AF_UNIX DGRAM e modos `valid` (ref.json), `--server`, `--pipe`, chat |
| `olmoe_base.c` | Base pré-affect (referência de core, **não compilada** pelo Makefile) |
| `affect_inject.h` | Dimensões, enum de afetos, `AffectState`/`InjectConfig`, `parse_affect_packet()`, pontos 1–4 |
| `st.h`, `json.h`, `compat.h`, `tok.h`, `tok_unicode.h` | Runtime/matmul/JSON/tokenizer em C |
| `omnimind_affect_patch.cpp` | Patch para o llama.cpp (Ponto 2/1/4). **Não compilado por nada aqui**; referência de integração |
| `PATCH_INSTRUCOES.md` | Instruções do patch em `src/models/olmoe.cpp` etc. (arquivos do llama.cpp, não deste repo) |
| `Makefile` | Compila `olmoe_affect.c` e roda testes/parâmetros |
| `AF_UNIX_132D_CONTRACT.md` | Contrato declarado do pacote (ver §2.3 — há divergência) |
| `affect_socket_client.py` | Cliente sintético (`test`/`loop`) que envia o pacote |
| `omnimind_affect_bridge.py` | Bridge do runtime: lê SQLite (afetos/dodeca) + psutil e envia |
| `affect_proxy.py` | Proxy HTTP na frente do llama-server; ouve o socket e injeta temperature/top_p/top_k (Ponto 3) |
| `olmoe_affect_chat.py` | Chat CLI via pipe `GEN/OUT` com o motor C + tokenizer |

Os 4 pontos de injeção (definidos em `affect_inject.h`):

1. hidden state entre layers (`W_proj` 132→D_hidden, `hs_alpha`);
2. bias no router de experts (`rb_alpha`, curiosidade/fadiga);
3. sampling dinâmico (temperature/top_p/top_k via `get_dynamic_sampling`);
4. modulação do KV cache (repressão/reforço por posição, off por default).

Ponto 3 também é coberto pelo proxy HTTP (sem patch C); Pontos 1/2/4 exigem o patch
C ou o motor C próprio.

### 2.1 Contrato de wire (layout **implementado**, não o do `.md`)

Fonte de verdade: `parse_affect_packet()` em `affect_inject.h` + as quatro produtoras.

- Transporte: `AF_UNIX` + `SOCK_DGRAM`; path default `/tmp/omnimind_affect.sock`
  (sobrepôs-se por `argv[3]` no motor e por `--sock`/argv nos bridges).
- Pacote fixo de **576 bytes**; little-endian; sem versão/flags/magic.
- Layout real:

| Offset | Size | Conteúdo |
|---:|---:|---|
| 0 | 528 | 132 × float32: 104 dodeca + 28 affect |
| 528 | 32 | 8 × float32: hardware |
| 560 | 8 | timestamp float64 (Unix seconds) |
| 568 | 8 | padding zero |

- Os 8 floats de hardware, **nesta ordem** (idêntica ao struct em `affect_inject.h`):

  `cpu_temp, cpu_percent, mem_percent, gpu_temp, gpu_percent, swap_gb, io_wait, body_integrity`

- Produtores reais (todas embutem os 8 floats no bloco de floats, não como campo
  separado):
  - `affect_socket_client.py`: `104 + 28 + 8` → `<140f` + `<d` + pad;
  - `omnimind_affect_bridge.py`: idem (com clamp e derivação dos dims 18–27);
  - `olmoe_affect_chat.py`: idem;
  - `affect_proxy.py` (consumidor): desempacota `<140f` e `<d` em 560.
- Consequência numérica: timestamp em **560**, não 528; 568 bytes úteis, 8 de pad.

> **Divergência crítica:** `AF_UNIX_132D_CONTRACT.md` descreve 132 floats em 0–527,
> timestamp em 528 e 40 bytes de pad — layout que **nenhum código produz nem consome**.
> Seguir o `.md` gera pacote de 536 bytes (ou 576 com 40 de pad) que o motor C
> descarta (`n != 576`) ou, se for 576 com ts em 528, lê hardware/timestamp
> corrompidos em 560. Ver §5.1.

### 2.2 Matriz produtor/consumidor

| Componente | Envia | Recebe | Formato |
|---|---|---|---|
| `olmoe_affect.c` | — | sim (`affect_sock_poll`) | 576 exatos; `parse_affect_packet` |
| `affect_socket_client.py` | sim (`test`/`loop`) | — | `<140f` + `<d` + pad |
| `omnimind_affect_bridge.py` | sim (`once`/`loop`) | — | idem |
| `olmoe_affect_chat.py` | sim (1 pacote/turno) | — | idem |
| `affect_proxy.py` | — | sim (`<140f` em 560) | idem, `len >= 568` |

- Permissão: motor e proxy fazem `chmod 0600` no socket após bind; path em `/tmp`
  (sticky). Sender não precisa de permissão especial.
- Erros: produtor loga e retorna `False`; motor descarta pacote != 576 **sem log**
  (gap §5.2). Sem retransmissão/ACK: datagrama é melhor esforço.

---

## 3. Makefile (verificado com `make -n`)

Variáveis: `CC`, `CFLAGS` (`-O2 -fopenmp -Wall -Wno-unused-function -Wno-unused-variable`),
`LDFLAGS` (`-lm`), `AFFECT_SNAP`, `AFFECT_VENV`, `AFFECT_SOCK`, `TARGET`, `SRC`.

`make -n` (dentro do diretório; `make -C` a partir de fora):

```
gcc -O2 -fopenmp -Wall -Wno-unused-function -Wno-unused-variable -o olmoe_affect olmoe_affect.c -lm
```

Com override:

```
$ make -n AFFECT_SNAP=/x/models AFFECT_VENV=/y test
gcc ... -o olmoe_affect olmoe_affect.c -lm
SNAP=/x/models ./olmoe_affect 16 8 /tmp/omnimind_affect.sock

$ make -n AFFECT_SNAP=/x/models AFFECT_VENV=/y AFFECT_SOCK=/z/sock test-affect
gcc ... -o olmoe_affect olmoe_affect.c -lm
SNAP=/x/models ./olmoe_affect 16 8 /z/sock &
sleep 2
/y/bin/python3 affect_socket_client.py test
kill %1 2>/dev/null
```

Alvos: `all` (compila), `clean`, `test` (motor com SNAP), `test-affect` (motor em
background + cliente sintético).

Gaps do Makefile (ver §5):

- `test-affect` **não repassa `$(AFFECT_SOCK)`** ao cliente Python; o cliente usa o
  path hardcoded `/tmp/omnimind_affect.sock`. Com `AFFECT_SOCK` customizado, o motor
  escuta em um path e o cliente envia em outro → teste falso-negativo/falso positivo.
- `test` não passa `ref.json` (argv 4) nem `--server/--pipe`; sem ref, o motor entra
  em modo chat e o "teste" não valida nada (pode bloquear em stdin).
- Não há alvo de verificação de contrato (offset/layout) nem de `make -n` explícito.
- `CFLAGS` traz `-fopenmp` na linha de link (ok no gcc), mas `LDFLAGS` não; depende
  do driver — não é bug hoje.

---

## 4. Caminhos hardcoded (inventário)

| Caminho | Onde | Parametrizável? |
|---|---|---|
| `/tmp/omnimind_affect.sock` | default do motor (`argv[3]`), `affect_socket_client.py` (`SOCK_PATH`), `olmoe_affect_chat.py` (`DEFAULT_SOCK`), `omnimind_affect_bridge.py` (`SOCK_PATH`), `affect_proxy.py` (`--sock`) | Motor: argv; bridges: argv/`--sock`; **client sintético: não** (sem flag/env) |
| `/mnt/offload/omnimind_hot/models/olmoe-snap` | `Makefile` (`AFFECT_SNAP` default) e `olmoe_affect_chat.py` (`DEFAULT_SNAP`) | Só Makefile; o chat não tem default override por env |
| `.venv` | `Makefile` (`AFFECT_VENV` default) | Sim via `make` |
| `/home/fahbrain/projects/omnimind/data/monitor/*.sqlite` | `omnimind_affect_bridge.py` (`AFFECT_DB`, `DODECA_DB`, `KERNEL_DB`) | **Não** (constantes; `KERNEL_DB` não usado) |

Observação: `/tmp` é aceito por contrato declarado (sticky, mesmo uid) com `0600`;
não é falha de segurança aqui, mas é path fixo e não sobreposto no cliente sintético.

---

## 5. Gaps e inconsistências

### 5.1 Layout no contrato ≠ código — CRÍTICO
`AF_UNIX_132D_CONTRACT.md` (tabela + "current bridges pack `<132f` ... `<d` at 528")
descreve 132 floats; código faz 140 floats e timestamp em 560 (`parse_affect_packet`,
`affect_socket_client.py`, `omnimind_affect_bridge.py`, `olmoe_affect_chat.py`,
`affect_proxy.py`).
Ação recomendada (sem mudança de wire): corrigir o `.md` para a tabela §2.1
(140f, ts 560, pad 8) e remover a frase "`<132f`". Se preferir contrato "limpo",
adicionar magic+version e migrar os cinco arquivos juntos — **não** fazer só um lado.

### 5.2 Sem versão/magic → incompatibilidade silenciosa
Dois layouts (132f/ts528 vs 140f/ts560) ambos cabem em 576. O motor só aceita
`n == 576` e não valida magic, então um sender legado gera hardware/timestamp
errados (ou drop) sem aviso. Ação: campos de versão/flags (ou magic dos 4 primeiros
bytes) verificados no consumidor, com migração explícita; aceitar 568 sem pad só se
documentado.

### 5.3 `make test-affect` não propaga `AFFECT_SOCK`
Confirmado em `make -n`: motor com `/z/sock`, cliente com `/tmp/omnimind_affect.sock`.
Ação: passar `"$(AFFECT_SOCK)"` como argumento/flag ao cliente (ou exportar env lido
pelo cliente) e checar saída/exit code em vez de `kill %1` cego.

### 5.4 `make test` não é teste funcional
Sem `ref.json` (argv 4) o motor cai em chat mode; não há asserção. Ação: target
separado `validate` com `ref.json` (só em ambiente com modelo) ou remover/`docs` do
que `test` promete.

### 5.5 `olmoe_affect_chat.py` zera o estado afetivo a cada turno
`chat_loop` chama `send_affect_packet()` sem args → dodeca/affect zerados (só hw).
O motor sobrescreve os 132 floats a cada pacote, então o estado afetivo é apagado
antes de cada geração. Ação: carregar estado do runtime (ou manter último estado)
em vez de zeros.

### 5.6 `omnimind_affect_bridge.py` — robustez
- `read_dodeca_state()` monta `SELECT` com nomes de coluna cruzados (não entre
  aspas) e filtra por substring; nome com espaço/quebra quebra a query; qualquer
  erro cai para `[0.0]*104` (degradação silenciosa).
- `KERNEL_DB` declarado e não usado.
- Clamp `if v is None or math.isnan(v) if isinstance(v, float) else False:` funciona
  por precedência, mas é ambíguo de ler; refs a `numpy`/ints podem passar sem clamp.
- `read_affect_state` usa `ORDER BY id DESC LIMIT 18`: pega as 18 últimas linhas,
    não necessariamente uma por token (o mesmo afeto pode repetir e outro faltar).

### 5.7 Código/C comentários
- `affect_inject.h`: comentário diz "132*4 + 8*4 + 8 = 576" — a soma é 568 (o resto
  é pad). Aritmética enganosa.
- `parse_affect_packet` faz cast de `buf+560` para `double*` (alinhamento não
  garantido; UB estrito). Usar `memcpy` para portabilidade.
- `omnimind_affect_patch.cpp` e `PATCH_INSTRUCOES.md` referenciam `olmoe.cpp`/
  `llama-kv-cache.cpp` do llama.cpp — não existem neste repo; são referência de
  patch, não buildável aqui.
- `olmoe_base.c` duplica o motor sem ser compilado: risco de divergência se o core
  mudar; idealmente arquiivar ou marcar como snapshot imutável.

---

## 6. Verificação executada (real)

- `make -n`, `make -n test`, `make -n test-affect`, e com `AFFECT_SNAP/AFFECT_VENV/
  AFFECT_SOCK` sobrescritos (saídas em §3).
- Compilação do motor com as flags do Makefile, saída para `/tmp` (sem rodar modelo):
  `gcc -O2 -fopenmp -Wall ... -o /tmp/affect_build_test olmoe_affect.c -lm`
  → **compila (exit 0)**, 2 warnings de indentação em modo validação (linhas 743/745),
  sem erro.
- `python3 -m py_compile` em todos os `.py` → OK.
- Conta de offsets por `struct.pack`: 140f = 560 B, ts em 560, total 568 → pad 576;
  132f = 528 B, ts em 528, total 536. Confirma a divergência §5.1.
- `grep` de `'<132f'`: só no `.md`; nenhum código usa literal 132f.
- `git status` no live: árvore limpa (findings estão em arquivos commitados).

Não executado (por definição da tarefa): carregamento/rodada do modelo OLMoE,
`make test`/`test-affect` reais, qualquer build/port C++.

---

## 7. Checklist para corrigir o contrato (quando houver autoridade)

1. Escolher **um** layout: 140f/ts560 (status quo, 5 arquivos) ou 132f/ts528
   (requer migrar motor + 3 produtores + proxy).
2. Se 140f: corrigir `AF_UNIX_132D_CONTRACT.md` (tabela, offsets, pad 8, remover
   "`<132f`") e deixar explícito que 132D é a semântica (dodeca+affect), não o
   tamanho do wire.
3. Adicionar `magic/version` e validação no consumidor; decidir accept de 568 vs 576.
4. Corrigir `make test-affect` (propagação de socket + asserção) e `make test`
   (ref.json ou remover promessa).
5. Corrigir `olmoe_affect_chat.py` para não zerar estado; sanear `read_dodeca_state`
   (colunas quoted/validadas, erro explícito) e remover `KERNEL_DB` se inútil.
6. Ajustar comentário do header (`568` + pad) e trocar cast de `double` por `memcpy`.
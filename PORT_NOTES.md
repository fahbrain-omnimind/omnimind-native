# Port notes — OpenCode rodada (ToolComposer + OMNI3)

Worktree: `/content/port_work/opencode` (branch worktree do `omnimind-native`,
`gitdir: /content/omnimind-native/.git/worktrees/opencode`).
Nada foi commitado/pushado; alterações ficam para revisão.

## Escopo executado

| Item | Crate | Módulo | Origem (Kilombo, somente leitura) |
|---|---|---|---|
| ToolComposer (grafo) | `omnimind-orchestration` | `tool_composer` | `/content/omnimind-kilombo/src/tools/tool_composer.py` |
| Frame OMNI3 | `omnimind-ipc` | `omni3` | `/content/omnimind-kilombo/src/infrastructure/integration_loop_state_publisher.py` |

Ambos os crates são novos; adicionados a `[workspace] members` do
`Cargo.toml` da raiz. Nenhum outro crate foi tocado.

Observação de fonte: os caminhos citados em `PORT_CANDIDATES.md`
(`/content/omnimind-native/src/...`) **não existem** na cópia atual
(`/content/omnimind-native` só tem `python/`, `server/`, `runtime/` etc.).
O código de referência real estava em `/content/omnimind-kilombo/src/...`
(Leia apenas, nunca editado) e nos docs `docs/studies/*.md` deste worktree.

## API

### `omnimind-orchestration` — `omnimind_orchestration::tool_composer`

- `ToolNode { name, category: Option<ToolCategory>, dependencies: Vec<String> }`
  - `ToolNode::new(name, deps)`, `with_category(...)`, `ToolNode::from_json(&Value)`
    (rejeita `name` ausente/vazio, `category` desconhecida, `dependencies`
    não-array ou com entradas não-string/vazias — sem coerção silenciosa).
- `ToolCategory` (só subset usado pelo heurístico, com `as_str`/`from_str`).
- `ToolGraph`
  - `new(tools)` / `from_json(&[Value])` — rejeita nomes duplicados.
  - `len`, `is_empty`, `tool_names`.
  - `validate()` — toda dependência deve existir no registro.
  - `topological_order()` — Kahn; ordenação canônica (ver decisões).
  - `auto_dependencies()` — heurística do Python (`action` + nome com `write`
    depende de `perception` + nome com `read`; analogia `read_file` →
    `write_file`), devolve pares `(dependent, dependency)`.
  - `metadata() -> serde_json::Value` — `{schema, source, tool_count,
    total_dependencies, tools[], diagnostics}`; `diagnostics` é
    `{"status":"ok","order":[...]}` ou `{"status":"error","error":...}`.
- `ComposerError`: `DuplicateTool{name}`, `MissingDependency{tool,dependency}`,
  `Cycle{members}`, `InvalidTool{name,reason}`; `Display` e `Error`.

### `omnimind-ipc` — `omnimind_ipc::omni3`

Frame big-endian: `"OMNI3"` (5) | `version` u8 (=1) | `length` u32 BE | payload.

- `MAGIC` (5 bytes `b"OMNI3"`), `VERSION`, `HEADER_LEN` (=10), `MAX_PAYLOAD` (=4 MiB, cap do
  producer JSON do Python).
- `encode_frame(payload) -> Vec<u8>`.
- `decode_frame<R: Read>(&mut R) -> Result<Vec<u8>, FrameError>` — lê exatamente
  um frame (lê em pedaços; `Interrupted` é retentado).
- `decode_frame_slice(&[u8])` — convenção para slices (1 frame, resto ignorado).
- `FrameError`: `TruncatedHeader`, `TruncatedPayload{expected,got}`,
  `InvalidMagic([u8;4])`, `UnsupportedVersion(u8)`, `LengthTooLarge(u32)`.
  Erros são explícitos (a referência Python devolve `None`/loga warning).

## Decisões

1. **Diretório de leitura**: referenciar o Kilombo é permitido (somente-leitura),
   mas não é dependência: nada do Python é embutido/gerado.
2. **Ordenação determinística**: o Python usava FIFO de inserção
   (`queue.pop(0)`), que não é estável sob reordenação da entrada. O port usa
   "escolha o menor nome lexicograficamente entre os prontos" (Kahn). Registro
   e ordenação ficam independentes; teste `ordering_is_stable_under_registry_reordering`
   cobre isso e a ordem `["a","b","c","d"]` para `d` dependendo de `b` e `c`.
3. **Ciclo**: o Python *não falha* — loga warning e devolve a ordem original
   (inválida para execução). O port falha com `Cycle{members}` nos nós ainda
   pendentes e sinaliza em `metadata` (`status: error`). Manter falha explícita
   preserva o contrato "validar antes de executar"; se o runtime preferir o
   fallback do Python, basta trocar `topological_order` por uma variante que
   devolva a ordem de entrada — documentado como limite.
4. **Dependências ausentes**: o Python levanta `ValueError` em `compose_tools`
   e reporta em `validate_composition`; o port retorna
   `MissingDependency` (e `validate` falha). Construtor não rejeita grafo
   inconsistente — falha em `validate`/`topological_order`/`metadata` (erro
   localizado, não no parsing).
5. **Heurística de dependências**: replicada apenas por `auto_dependencies`
   (não aplicada automaticamente), com escopo reduzido ao par read/write que o
   Python implementa; categorias de `ToolBase` são strings, sem Enum nativo.
6. **Frame OMNI3**: o cliente Rust (`sovereign_daemon/ipc.rs`) usa magic de
   **5 bytes** (`b"OMNI3"`) e lê versão em `header[5]` / length em `header[6..10]`,
   ou seja, 10 bytes de header (magic 5 + versão 1 + length 4), exatamente como
   o produtor Python `_frame_encode` (`MAGIC_HEADER=b"OMNI3"`). A primeira
   versão deste porte usou 4 bytes/9 de header por engano; corrigido e coberto
   por `frame_layout_offsets` e `cargo test -p omnimind-ipc`.
   `MAX_PAYLOAD = 4 MiB` casa com o cliente (`MAX_PAYLOAD` em `ipc.rs`).
7. **`decode_frame` é estrito**: EOF antes de qualquer byte do header é
   `TruncatedHeader` (o Python retorna `None`). Em boundary de stream,
   chamadores podem mapear esse erro para "sem mais frames".

## Testes

- `crates/omnimind-orchestration/src/tool_composer.rs` (unit, 7):
  pipeline válido, dependência inexistente, ciclo, estabilidade de ordem
  (inclui reordenação do registro), entrada vazia/duplicata, parsing JSON
  (incl. category inválida), heurística `auto_dependencies`.
- `crates/omnimind-orchestration/tests/graph_compose.rs` (2): compose a partir
  de JSON e variantes de erro/ordem de ciclo.
- `crates/omnimind-ipc/src/omni3.rs` (unit, 8): roundtrip (payload vazio,
  binário, 5000 B), magic inválido, length truncado (payload e header),
  payload vazio, versão inválida, length > cap, stream parcial (leitura em
  chunks de 3 bytes).
- `crates/omnimind-ipc/tests/omni3_frames.rs` (4): offsets do frame, stream
  multi-frame, limite de 4 MiB, versão 0.

## Saída de `cargo test -p omnimind-orchestration -p omnimind-ipc`

```text
running 8 tests
test omni3::tests::empty_payload_roundtrips ... ok
test omni3::tests::empty_stream_is_truncated_header ... ok
test omni3::tests::invalid_magic_rejected ... ok
test omni3::tests::oversized_length_rejected_before_reading_payload ... ok
test omni3::tests::roundtrip ... ok
test omni3::tests::stream_reader_handles_partial_reads ... ok
test omni3::tests::truncated_length_rejected ... ok
test omni3::tests::unsupported_version_rejected ... ok
test result: ok. 8 passed; 0 failed

Running tests/omni3_frames.rs
test frame_layout_offsets ... ok
test multi_frame_stream ... ok
test max_payload_boundary ... ok
test version_zero_rejected ... ok
test result: ok. 4 passed; 0 failed

Running unittests src/lib.rs (omnimind-orchestration)
running 7 tests
test tool_composer::tests::auto_dependencies_reproduce_heuristic ... ok
test tool_composer::tests::empty_and_duplicate_inputs ... ok
test tool_composer::tests::cycle_detected ... ok
test tool_composer::tests::json_parsing_and_metadata ... ok
test tool_composer::tests::missing_dependency ... ok
test tool_composer::tests::ordering_is_stable_under_registry_reordering ... ok
test tool_composer::tests::valid_pipeline_ordering ... ok
test result: ok. 7 passed; 0 failed

Running tests/graph_compose.rs
test compose_from_json_config ... ok
test error_variants_display ... ok
test result: ok. 2 passed; 0 failed
```

Total: 21 passed, 0 failed. (Saída completa em `/tmp/opencode/test_output.txt`.)

`cargo fmt`/`cargo clippy` não estão instalados no toolchain (`stable-x86_64-
unknown-linux-gnu`); compilação e testes passam sem warnings.

## Limites / fora de escopo

- `omnimind-orchestration`: execução real de ferramenta (registry,
  `execute_tool`, timeout, paralelismo/condicional/loop, `CompositionResult`
  com tempos/erros) **não portado** — só o grafo estático. Sem I/O, sem
  `ToolsFramework`; composições persistidas (`compositions` por id) não
  modeladas (sem estado de runtime).
- `omnimind-ipc`: servidor socket completo (accept loop, threads, push-on-
  connect, EOF/broken pipe, timeout, rotação de chave HMAC da lane v2) **fora**;
  só codec do frame v1. Sem serde/JSON: payload é opaco (o producer Python
  serializa JSON; o consumidor Rust pode deserializar por cima).
- Compatibilidade: o cliente Rust existente usa magic de 5 bytes/offset de
  versão diferente; este port é o frame canônico de 9 bytes descrito no
  publisher — integrar exigirá ajuste no cliente (não feito aqui).
- Nenhum commit/push; `Cargo.lock` pode ter sido atualizado pelo cargo (só
  se houve resolução nova — ver `git status`).
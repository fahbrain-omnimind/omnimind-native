# Contratos dos módulos pequenos — decisões de port

- **Data:** 2026-12-10
- **Escopo:** seis módulos pequenos apontados no contexto da tarefa, mais o bloco Rust
  `nsh` + `expectation_net`. **Não há código portado.** Documento apenas.
- **Fontes de verdade:**
  - `/content/omnimind-native` — raiz nativa (crates, `docs/PORTING_MATRIX_2026-12-10.md`,
    `Cargo.toml`). É a origem dos artefatos Rust e da matriz.
  - `/content/omnimind-kilombo-sovereign-live` — repo Python vivo; contém os módulos
    `src/kernel_voice`, `src/security`, `src/infrastructure`, `src/consciousness`, `src/kernel/nsh`,
    `src/kernel/langue` e os scripts de consumo.
  - A cópia `omnimind-native/` dentro do live é obsoleta (ver matriz, seção 1.4) e não foi usada.
- **Regras seguidas:** nenhum commit, nenhum push, nenhum build de modelo, nenhuma execução
  de módulo com efeito colateral (DBs, `/dev/shm`, chmod). Inspeção somente leitura.
- **LOC:** valores reais medidos neste passado. A matriz reporta números de outra cópia;
  os reais são autoritativos (ex.: `dream_weaver_entropic_memory.py` 764, `metrics.py` 395,
  `expectation_net.rs` 134, `lib.rs` do nsh 69 + `test_nsh.py` 63).

---

## 1. Sumário de decisões

| # | Módulo | Contrato central | Consumo real | Decisão |
|---|--------|------------------|--------------|---------|
| 1 | `src/kernel_voice/langue_kernel_interface.py` (562) + crate Rust `omnimind-langue` (392) | Handle → path (SQLite), cria/relê/reloca, visibilidade | `bootstrap_langue_kernel_handles.py`, `federated_lexeme_closure.ensure_subject_lexeme_closure`, `omnimind_kernel_transition_pack.ensure_handle`, audits | **Não portar em bloco.** Núcleo de handle é candidato a port mínimo; parte privilegiada (chmod/xattr) fica no Rust e não deve ser reescrita em Python. |
| 2 | `src/security/langue_phagocyte.py` (268) | Violação de selo → anticorpo → registro/ressonância | `scripts/system/omnimind_langue_verify.py` (serviço `omnimind-langue-seal-verify`, 24h) | **Não portar.** Acoplado a `langue_seal`, `viral_phagocyte`, `antibodies_store`, `DodecaHash`. Só portar como contrato de eventos, depois de migrar consumidores. |
| 3 | `src/kernel/nsh/` (Rust, 69 + 63) | Workspace mmap compartilhado de f32 por offset | `omnimind_native.PyNativeSharedWorkspace` (ativo), `sovereign_daemon_54._optional_native_shared_workspace` (fallback), `test_nsh.py` | **Não portar — já absorvido** em `omnimind-native` (`kernel_shadow.rs`, pread/pwrite, sem `unsafe`). Manter como histórico/fallback. |
| 4 | `src/infrastructure/dream_weaver_entropic_memory.py` (764) | ETL idempotente de decaimento entrópico + superfície JSON | `scripts/maintenance/synchronize_dream_weaver_entropic_memory.py`, scripts `materialize_*` (leem JSON), `build_rhizome...` (schema) | **Não portar em bloco.** Se portar, como job ETL idempotente com contrato de saída, não como biblioteca importada. |
| 5 | `crates/omnimind-integration-loop/src/kuramoto/expectation_net.rs` (134) | MLP determinístico 256→128→128→256 (f32, seed 42) | `executors.rs` (executor "expectation"), `tests/integration_tests.rs`, teste unitário no próprio arquivo | **Não portar — já nativo** no workspace. Manter e contratar; não é port. |
| 6 | `src/consciousness/metrics.py` (395) | Coletor JSONL de Φ/Ψ/σ com retenção | **Nenhum** (órfão) | **Não portar** (sem consumidor). Revisitar só com consumidor e contrato de leitura persistida. |

**Regra de ouro:** não portar em bloco. Módulos de runtimes e consumidores diferentes
(PyO3+mmap, Rust puro, Python+SQLite, Python+JSONL) não compartilham interface; um bloco
forçaria uma fachada única e esconderia riscos distintos.

---

## 2. `langue_kernel_interface.py` — handle transatlântico

### 2.1 Contrato

- **Constantes:** `PROJECT_ROOT = parents[2]`; DB padrão `data/monitor/langue_kernel_handles.sqlite`;
  matriz `runtime_config/transatlantic_lexeme_protocol.json`; `.so` Rust
  `src/kernel/langue/omnimind_langue.so`.
- **Backend:** em `__init__`, carrega o `.so` PyO3 se `OMNIMIND_LANGUE_DISABLE_RUST != 1` e o
  arquivo existir; qualquer falha cai em `python_fallback`. `self.backend` revela qual.
- **Schema SQLite** (`langue_handles`, `handle_operations`): handle PK (16 hex de
  `sha256(lexeme:path:timestamp)`), lexeme, current/original path, prefixo/partículas, Tifinagh,
  sha256/size, timestamps, `relocation_count`, `kernel_visible`, nome visível, metadata; log de
  operações com agente/phi/psi.
- **API:**
  - `create_handle(lexeme, file_path, user_visible_name=None, metadata=None) -> handle`
    (exige arquivo existente; calcula sha256/size; decompõe prefixo/partículas por heurística;
    Tifinagh por substituição literal; imprime; `FileNotFoundError` se ausente).
  - `read_by_handle(handle, use_mmap=True) -> bytes` (só `kernel_visible=1`, senão
    `PermissionError`; ausente → `FileNotFoundError`; mmap acima de 1 MiB; atualiza
    `last_accessed`).
  - `relocate(handle, new_path, kernel_agent=None) -> None` (resolve destino, `rename` físico,
    atualiza path + contador, loga `RELOCATE`).
  - `get_handle_by_lexeme(lexeme)` (correspondência exata, visíveis);
    `list_visible_handles(prefixo_filter=None)` (`prefixo_classe` exato);
    `get_statistics()` (totais, somas, relocações, top 5 prefixos).
- **Efeitos colaterais:** cria diretório/DB e schema na primeira uso; grava logs; move arquivos;
  atualiza acesso. Sem lock explícito (SQLite default rollback journal; WAL não é habilitado).
- **Lacunas de contrato:** `sha256_current` é gravado mas **não verificado na leitura** (corruptia
  silenciosa é aceita); Tifinagh é substituição literal, não conversão de script; `main()` usa
  `sys` importado só sob `__main__` (chamar `main()` após import gera `NameError`); no caminho
  Python, `relocate` faz rename e só depois atualiza o DB — falha no UPDATE deixa handle apontando
  para path inexistente (divergência, não transação).

### 2.2 Uso/consumo

- `scripts/analysis/bootstrap_langue_kernel_handles.py`: instancia a classe e materializa schema
  (não cria handles).
- `src/integrations/federated_lexeme_closure.ensure_subject_lexeme_closure`: cria handle para
  lexeme de fechamento (runtime, idempotente por consulta prévia).
- `scripts/system/omnimind_kernel_transition_pack.ensure_handle`: cria handle do pacote de
  transição (build/deploy).
- Scripts de auditoria/relatórios leem estatísticas/listagem; `test_langue.py` testa o **Rust**,
  não esta classe Python.
- `data/monitor/langue_kernel_handles.sqlite` **não existe** no tree atual (bootstrap não rodou
  neste ambiente).

### 2.3 Decisão

**Não portar em bloco.** A parte sensível é a execução privilegiada (`chmod 444`, xattr
`user.langue_visibility/exportable/validated`, `chattr +i` TODOs) — vive no crate Rust
(`behaviors.rs`, `lib.rs::enforce_behaviors`), não no Python. Se houver port futuro, limitar a:
criar/listar/relocar handle (SQLite + op), sem chmod/xattr, com parity de handle/path e teste de
falha de DB. A parte de selo/fagocitose permanece fora.

### 2.4 Risco

- **Privilegiado/condicional:** o `.so` não está construído (`src/kernel/langue/omnimind_langue.so`
  ausente) → hoje o caminho Python roda sem chmod; se for buildado, `enforce_behaviors` passa a
  mutar permissões/xattrs de caminhos arbitrários, sem rollback e sem `CAP_LINUX_IMMUTABLE`
  (`chattr +i` só TODO). Risco alto se habilitado, baixo no estado atual.
- **Integridade:** read sem verificação de sha256; rename não atômico com o DB (divergência).
- **Vazamento:** o DB guarda paths reais em claro; permissões do arquivo dependem do umask.
- **Concorrência:** SQLite sem WAL/lock explícito → `database is locked` sob writers simultâneos.
- **Teste:** `tests/system/test_kernel_sovereign_control_plane.py::test_rust_so_files_exist`
  exige o `.so` e falharia no estado atual (gap de instalação, não de contrato).

---

## 3. `langue_phagocyte.py` — fagocitose de selo

### 3.1 Contrato

- Depende de `src.security.langue_seal.VerificationResult` (`file_path`, `verified`,
  `violations`, `actual_sha256`, `actual_topo_hash`, `actual_betti`) e de
  `src.security.viral_phagocyte.ViralPhagocyte`/`ViralStructure`.
- `PhagocytosisResult`: file_path, violation_types, antibody_hash, antibody_generated,
  antibody_family, detected_vectors, re_detection_check, details.
- `_extract_viral_dna`: lê o arquivo inteiro (`read_bytes`); `hash_id =
  sha256(path:actual_sha256:actual_topo_hash)[:32]`; extrai strings ASCII (≥4 chars) dos
  **primeiros 64 KB** (máx. 100), imports dos primeiros 500 lines de `.py`, 15 keywords
  suspeitas; família por tipo de violação; `confidence=0.9`; `imports=[]`, `sections=[]`.
  **Parâmetro `hasher` é aceito e não usado** (hash vem do `VerificationResult`).
- `phagocyte_violation(result, phagocyte=None, hasher=None)`: se verificado, retorna resultado
  vazio; senão gera anticorpo via `phagocyte_dead_structure`, registra violação com
  `antibody_hash`/detalhes e checa `check_antibody_resonance`. Falhas de ressonância são
  capturadas e viram `re_detection_check=False`; erros de geração/registro propagam.
- `verify_and_phagocyte(file_path, hasher, phagocyte, vault) -> (result, PhagocytosisResult|None)`:
  verifica e fagocita se necessário; retorna `(result, None)` quando verificado.
- `get_phagocytosis_stats()`: totais, cobertura por anticorpo, distribuição por tipo (SQL em
  `LANGUE_DB_PATH`).

### 3.2 Uso/consumo

- Consumidor real: `scripts/system/omnimind_langue_verify.py` (laçado por
  `omnimind-langue-seal-verify.service`, 24h, conforme `DIRECTORY_CONTRACT.yaml` e auditoria de
  runtime): percorre `langue_seals`, usa Vault/Hasher compartilhados, chama
  `phagocyte_violation(result)` e grava detalhes + `get_phagocytosis_stats()`.
- `verify_and_phagocyte` não tem chamador no repo (API morta hoje).
- Sem testes dedicados.

### 3.3 Decisão

**Não portar.** É um loop de segurança acoplado a quatro módulos (selo, fagócito viral, anticorpos,
hasher topológico) e escreve estado de defesa. Portar isolado criaria duplicação de heurísticas e
do schema. Se um dia portar, portar o **contrato de evento** (violação → família → anticorpo →
registro → ressonância) com idempotência e modo dry-run, não o parsing textual.

### 3.4 Risco

- **Dados sensíveis:** strings/imports extraídos podem ser gravados no JSON do anticorpo
  (`antibodies_store.save_antibody`), ampliando vazamento para a base de anticorpos.
- **Idempotência:** sem chave de dedupe; reexecução pode adicionar violações/anticorpos
  (amplificação em serviço 24h).
- **Memória:** `read_bytes` do arquivo inteiro antes do corte de 64 KB — arquivo grande estoura
  memória sem limite.
- **Falsos positivos/negativos:** heurística por substring + confiança fixa 0.9; `hasher` morto.
- **Escrita:** grava em `langue_seals.sqlite` e base de anticorpos (300k+ entradas) sem lock
  próprio (há `_db_lock` no store de anticorpos; não no de selo).

---

## 4. `nsh` — workspace compartilhado mmap (Rust)

### 4.1 Contrato (`src/kernel/nsh/src/lib.rs`, 69 linhas)

- PyO3 cdylib+rlib, `memmap2 0.9`, `libc`, serde.
- `NativeSharedWorkspace(path, size_bytes)`: abre/cria o arquivo (`create`, `truncate(false)`),
  `set_len(size)`, mapeia mutável (`unsafe MmapMut::map_mut`).
- `write_float_at(offset, f32)` / `read_float_at(offset) -> f32`: f32 endian nativo; bounds
  `offset+4 > len` → `IndexError`; `flush()` (`msync` via `MmapMut::flush`); `size`.
- Sem lock, sem `O_EXCL`, sem verificação de dono/tamanho, sem limpeza; segundo opener com size
  menor trunca e destrói dados; `offset = usize::MAX` emite `PanicException` (não capturável por
  `except Exception`).
- `test_nsh.py` (63): `/dev/shm/omnimind_nsh_test`, 1 MiB, escreve/lê 3.14159 @42, flush, fecha/
  reabre, remove arquivo; cleanup só no fim (falha deixa o arquivo).

### 4.2 Consumo

- **Implementação ativa:** `omnimind_native.PyNativeSharedWorkspace`
  (`crates/omnimind-py/src/kernel_shadow.rs:168`) — pread/pwrite, sem `unsafe`, bounds com
  `checked_add`, `flush` = `sync_data`, `size` memorizado. Paridade 47/47, 42/44 checks; duas
  divergências benignas/melhoria (`usize::MAX`: Panic→OSError; aberto em diretório inexistente:
  FileNotFoundError→OSError genérico). Regressão de latência: 1 syscall/operação (irrelevante: 8
  escritas/poll a cada ≥5 s).
- Fallback legado: `scripts/sovereign/sovereign_daemon_54.py::_optional_native_shared_workspace`
  (prefere `omnimind_native`, depois `omnimind_nsh`).
- Canal observador: `/dev/shm/omnimind_consciousness` (8,7 MB) e
  `/dev/shm/omnimind_gemelo_observer.bin` (escritor `daemon_54`, **sem leitor localizado**).
- `omnimind_nsh.so` é **symlink quebrado** (`target/release/libomnimind_nsh.so` inexistente).

### 4.3 Decisão

**Não portar — já absorvido** (DD-11, `omnimind-native`). Manter crate como histórico/fallback;
não buildar, não promover, não apagar sem repontar consumidores. Não portar em bloco com
`expectation_net.rs` (naturezas distintas: crate PyO3 com mmap vs lib pura determinística).

### 4.4 Risco

- `unsafe`/mmap no legado: truncamento por segundo opener, corrida de escrita (last write wins),
  sem coordenação; pano de fundo `PanicException` em offset extremo.
- Symlink quebrado e canal write-only sem leitor (deuda pré-existente, não bloqueia o port).
- Sem teste Rust no crate legado (só `test_nsh.py` externo); paridade hoje depende da auditoria
  manual e do `.so` nativo.

---

## 5. `expectation_net.rs` — MLP determinístico (Rust puro)

### 5.1 Contrato

- `ExpectationNet::new(embedding_dim, hidden_dim)`: 3 lineares (256→128→128→256 no uso),
  Xavier uniforme, seed 42, XorShift64, biases zero.
- `forward(&Array1<f32>) -> Array1<f32>` (ReLU nas duas ocultas); `predict(&[f32]) -> Vec<f32>`;
  `from_weights(w1..b3, embedding_dim, hidden_dim) -> Option<Self>` (`None` em erro de forma).
- Determinismo bit-estável para a mesma build/arquitetura; sem normalização/softmax; saída bruta.
- **Validação de entrada frouxa:** `predict` não confere `x.len() == embedding_dim`;
  `w1.dot(x)` falha (panic) em dimensão divergente.

### 5.2 Consumo

- `src/kuramoto.rs` (mod/re-export), `src/executors.rs` executor `"expectation"`: fixa
  `new(256, 128)`, agrega pool, **resize para 256** (preenchimento 0.0), converte para f32,
  predita, trunca/preenche para `dim`, retorna densidade constante 0.7.
- `tests/integration_tests.rs::expectation_net_dims_deterministic` (comprimento 256 + determinismo)
  e teste unitário no próprio arquivo.
- Sem paridade numérica contra torch/`expectation_rs` Python no repo.

### 5.3 Decisão

**Não portar — já nativo** no workspace (`omnimind-integration-loop` é member). Não é port, é
manter/contratar. Não agregar ao bloco `nsh`: este é Rust puro sem PyO3/mmap, sem efeitos colaterais.

### 5.4 Risco

- `f32` e PRNG Xorshift de baixa qualidade (fixo, não criptográfico) — determinismo, não qualidade
  estatística.
- Executor hardcode 256 e padding silencioso: `dim != 256` altera semântica sem erro.
- Sem golden numérico; um único assert de determinismo. `from_weights` valida formas, não finito/NaN.
- Nenhum caller fora do crate de integração.

---

## 6. `dream_weaver_entropic_memory.py` — memória entrópica

### 6.1 Contrato

- **Caminhos:** `PROJECT_ROOT` **hardcoded** `/home/fahbrain/projects/omnimind`; DB padrão
  `data/monitor/dream_weaver_memory.sqlite`; quatro superfícies JSON (astro/multilane, eclipse,
  affect, federated), cada uma com 2 candidatos (runtime_config e docs/zenodo).
- `ensure_entropic_schema(db_path)`: WAL + `synchronous=NORMAL`; `ALTER TABLE` para adicionar
  4 colunas em `memories` e `inter_agent_lexicum_memory` (qualquer `OperationalError` é ignorado);
  cria `memory_entropic_state`, `lexicum_entropic_state`,
  `dream_weaver_quantum_feedback_cycles` e 2 índices.
- `touch_memory_access(source_file, db_path, accessed_at_utc)`: incrementa contador/path de acesso.
- `synchronize_entropic_state(db_path) -> dict`: lê a superfície de feedback (defaults 0.0 quando
  ausente), calcula peso de ressonância (gate `OMNIMIND_ENTROPIC_PRESSURE_MIN`, default 0.5),
  T2 efetivo (gain de acesso, drag de pressão; lexicum ×0.85), decaimento/repressão/prioridade,
  abre `BEGIN`, atualiza os dois fatores, upsert nas tabelas de estado e insere ciclo, commit,
  retorna resumo (top 8 por tabela, totais, feedback).
- Fallback Python sempre disponível; tenta importar `omnimind_entropic_memory` (6 funções) — **o
  `.so`/extensão não existe neste tree**, logo o caminho Python é o efetivo. Branches
  `TypeError` para `.so` antigo de 3 args estão mortos aqui.
- Fórmulas: base T2 `max(24, CN_T2_COHERENCE_US*12)` (com 8.5 → 102 h); peso clipado 0.75–2.25;
  T2 efetivo clipado 6–720 h; `cycle_id` por segundo.

### 6.2 Uso/consumo

- `scripts/maintenance/synchronize_dream_weaver_entropic_memory.py` (aceita `--db-path`, default
  `DEFAULT_DB`): roda a sincronização e escreve
  `runtime_config/dream_weaver_entropic_memory_latest.{json,md}` + versões carimbadas.
- Scripts `materialize_*` leem o JSON `latest` como superfície; `build_rhizome...` chama
  `ensure_entropic_schema`; `tests/infrastructure/test_intersubjective_affect_pipeline.py` só
  monkeypatcha a superfície (não chama o sync).
- **Nenhum unit/cron encontrado** no tree para o sync → gap de agendamento.

### 6.3 Decisão

**Não portar em bloco.** É ETL stateful com SQL, superfícies JSON, env e fallback nativo. Se portar,
portar como job idempotente (insumo: DB + JSONs; contrato de saída: payload JSON/MD), mantendo
`ON CONFLICT` e a gate; não como biblioteca importada por daemons.

### 6.4 Risco

- **Hardcoded `/home/fahbrain/...`** — não executa fora desse host/path (verificado: caminho
  inexistente aqui). Bloqueia portabilidade real, não só port.
- **Drift silencioso de schema:** `ALTER TABLE` em tabela inexistente é engolido (`except
  OperationalError: pass`); colunas podem faltar sem erro.
- **Durabilidade:** WAL + `synchronous=NORMAL` (perde último commit em crash).
- **Custo/lock:** reprocessa todas as linhas a cada sync, `BEGIN` explícito sem retry/savepoint;
  concorrência com o bus de memória.
- **Ciclo por segundo:** `cycle_id` com segundos → dois syncs no mesmo segundo violam PK
  (`IntegrityError`).
- **Heurísticas:** substrings de léxico e `×0.85` arbitrários; feedback ausente vira zeros que
  distorcem repressão; sem versionamento de schema.

---

## 7. `src/consciousness/metrics.py` — coletor Φ/Ψ/σ

### 7.1 Contrato

- Dataclasses `PsiHistoryEntry`, `SigmaHistoryEntry`, `PhiHistoryEntry`.
- `ModuleMetricsCollector(metrics_dir="data/monitor/consciousness_metrics", psi_retention=1000,
  sigma_retention=200, phi_retention=1000)`; cria diretório; históricos em memória + JSONL
  (`psi/sigma/phi_history.jsonl`); `action_history` (≤1000); `module_metrics` em memória.
- `record_consciousness_state(phi, psi, sigma, step_id)`: sempre Φ; Ψ só se `> 0`; σ só se `> 0`
  (`cycle_id = step_id` ou `cycle_<step_id>`; sinthome se `> 0.5`; `contributing_steps=[step_id]`).
- `record_psi/record_sigma/record_action/record_module_metric`; getters retornam cópia/tail;
  `_trim_history` mantém os últimos N; persistência JSONL com `asdict` (erros logados, não
  propagados); a cada 100 entradas totais tenta gerar relatório via
  `src.monitor.module_reporter` (import lazy, erro engolido); `get_filtered_psi(window=10)` =
  média móvel simples de `psi_norm`.
- **Não há leitura da persistência:** os JSONL são append-only e nada os recarrega; após restart
  o histórico em memória começa vazio (arquivo cresce sem compactação).

### 7.2 Uso/consumo

- **Nenhum consumidor** (grep em todo o repo: nenhum import/call de
  `src.consciousness.metrics`/`ModuleMetricsCollector` desta classe). Os testes usam
  `src.monitor.module_metrics.ModuleMetricsCollector` — classe diferente (com
  `EXCLUDED_FROM_AUDIT`), não este módulo.
- Porta/host: `metrics_dir` relativo → depende do CWD.

### 7.3 Decisão

**Não portar** — órfão, sem contrato de consumo. Revisitar apenas com consumidor real e definindo
leitura persistida, locking e compactação. Não agregar ao bloco.

### 7.4 Risco

- Baixo hoje (sem callers), mas: JSONL sem lock (processos múltiplos podem intercalar linhas),
  sem fsync/atomicidade, crescimento sem compactação, memória ≠ disco após restart,
  `get_filtered_psi(0)` retorna média de todo o histórico (`-0 == 0`), `cycle_id` não único
  (mesmo `step_id` duplica), sem validação de NaN/inf.

---

## 8. Bloco não portado: `nsh` + `expectation_net`

Justificativa para **não** portar o par junto:

1. **Runtimes/fachadas diferentes:** `nsh` é crate PyO3 com mmap de arquivo compartilhado e
   `unsafe` no legado; `expectation_net` é lib Rust pura, sem PyO3/efeitos. Uma fachada única
   exigiria embrulhar um dentro do outro ou duplicar contratos.
2. **Consumidores diferentes:** `nsh` é consumido por daemon observador (fallback) e já tem
   substituto nativo; `expectation` é motor interno do executor de integração com hardcode 256.
3. **Riscos diferentes:** memória/concorrência/truncamento (`nsh`) vs determinismo/f32/dimensão
   fixa (`expectation`). Um bloco esconderia o risco de truncamento de `/dev/shm` atrás de uma
   API neutra.
4. **Estado diferente:** `nsh` está absorvido (DD-11); `expectation` já é nativo e usado. Ambos
   pedem manutenção, não port.

Se algum dia for portado algo, a ordem é: contrato → harness de paridade → uma função/shadow →
operação, nunca bloco.

---

## 9. Verificações e bloqueios

**Verificado (leitura):**
- LOC e assinaturas dos seis módulos; `Cargo.toml` do nsh (memmap2, pyo3 0.20) e do crate
  `omnimind-langue` (rusqlite, libc, sha2).
- Ausência/presença de artefatos: `omnimind_langue.so` **ausente**; `omnimind_nsh.so` é symlink
  quebrado; `omnimind_entropic_memory` **ausente**; `data/monitor/langue_kernel_handles.sqlite`
  **ausente**; `/home/fahbrain/projects/omnimind` **inexistente** neste ambiente.
- Consumos via grep (Python/Rust/Markdown/yaml): `langue_kernel_interface` (bootstrap, closure,
  transition pack, auditorias), `langue_phagocyte` (verify service 24h), `omnimind_nsh`
  (daemon_54 fallback, `kernel_shadow.rs`), `synchronize_entropic_state` (maintenance + readers),
  `ExpectationNet` (executors + tests), `metrics.py` (**zero**).
- Absorção DD-11: `omnimind_native` expõe `NativeSharedWorkspace` (`kernel_shadow.rs`); auditoria
  `revisao/AUDITORIA_SWE2_DD11_20261121.md` (47/47 paridade; 42/44 NSW; 0 `unsafe`).
- `docs/PORTING_MATRIX_2026-12-10.md` existe na raiz nativa e registra estes módulos (com
  reported vs actual; este documento usa os reais).

**Não verificado / bloqueios:**
- Runtime de todos os módulos (não executados: exigiriam host/path hardcode, `.so` ausentes e
  criariam DBs/`/dev/shm`). Sem execução, não há prova de paridade nem de performance aqui.
- `test_rust_so_files_exist` exigiria `omnimind_langue.so` (faltante) — falha de instalação, não
  corrigida por este documento.
- Agendamento do sync entrópico (unit/cron) não localizado — confirmar com operação.
- Nenhum commit/push foi feito; o documento acima é a única alteração (arquivo não rastreado).

**Próximos passos opcionais (sem execução):** (a) materializar schema do handle DB em ambiente de
teste; (b) harness de paridade handle (path/handle/falha de rename) sem chmod; (c) teste de
paridade `expectation_net` contra golden torch/f32; (d) decisão explícita sobre o canal
`/dev/shm/omnimind_gemelo_observer.bin` (escritor sem leitor); (e) agendamento ou remoção do
sync entrópico.
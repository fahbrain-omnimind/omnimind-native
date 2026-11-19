# AUDIT_HERMES_REMAINING_LAYERS — Auditoria das camadas restantes (G1 + G3 + inventário de porte)

> **Estudo read-only.** Nenhum código de produção foi alterado. Produzido por
> Hermes (Nous Research) em 2026-11-19, a pedido do Artífice, fechando as
> lacunas **G1** (891 linhas excluídas por AGY em `shared_workspace.py`) e
> **G3** (auditoria completa de `nsh`) da fila de `CROSS_REVIEW_HERMES.md`,
> mais a auditoria de superfície unsafe/FFI de `freud10d` e o inventário
> função-a-função do que falta portar para `omnimind-native`.
>
> Fontes: working tree `/content/omnimind-kilombo-sovereign` (snapshot —
> **não é repositório git**; `git status` retorna "not a git repository") e
> `/content/omnimind-native` (workspace Rust, 7 crates).
>
> Convenção de veredito do inventário (§5):
> **A** = já portado (completo ou parcial) para `omnimind-native`;
> **B** = candidato a porte (matemática pura, sem torch/IO/política);
> **C** = deve permanecer em Python (orquestração, IO, torch, política, fronteira de confiança).

---

## 1. Contabilidade exata de leitura

Leitura com `read_file` paginaado (sem amostragem); totais verificados com
`wc -l` antes e depois.

### 1.1 Escopo pedido — 1328/1328 linhas (100%)

| # | Arquivo | Linhas totais | Intervalo lido | Linhas lidas | Etapas |
|:--|:--------|--------------:|:---------------|-------------:|:-------|
| 1 | `src/consciousness/shared_workspace.py` | 6360 | 4001–4450 | **450** | 1 chamada |
| 2 | `src/consciousness/shared_workspace.py` | 6360 | 5336–5776 | **441** | 1 chamada |
| 3 | `src/kernel/freud10d/src/lib.rs` | 368 | 1–368 (integral) | **368** | 1 chamada |
| 4 | `src/kernel/nsh/src/lib.rs` | 69 | 1–69 (integral) | **69** | 1 chamada |
| | **Total escopo pedido** | | | **1328** | |

Os dois intervalos de `shared_workspace.py` somam exatamente as **891 linhas**
da lacuna G1 (450 + 441 = 891). Nada do escopo pedido ficou de fora.

### 1.2 Leituras auxiliares (para paridade e contexto) — 1320 linhas

| Arquivo | Intervalo | Linhas lidas | Por quê |
|:--------|:----------|-------------:|:--------|
| `src/consciousness/shared_workspace.py` | 6266–6360 | 95 | cauda de `compute_granger_causality_vectorized` (inventário) |
| `src/consciousness/shared_workspace.py` | 2698–2715, 3243–3262, 3413–3430, 5777–5800, 6007–6030 | 104 | spot-checks de assinatura/docstring p/ classificar o porte |
| `src/consciousness/freudian_10d_apparatus.py` | 1–67 (integral) | 67 | contrato da fachada Python↔Rust |
| `src/consciousness/freud10d/apparatus.py` | 225–515 | 291 | paridade da matriz W, `forward`, `step`, métricas |
| `src/consciousness/freud10d/metrics.py` | 12–57 | 46 | paridade de `freudian_values_from_state` e neutrosófico |
| `src/consciousness/freud10d/bridge.py` | 40–123 | 84 | call-site real do Rust (INRC) |
| `src/kernel/freud10d/Cargo.toml` | 1–22 (integral) | 22 | deps/ABI |
| `src/kernel/nsh/Cargo.toml` | 1–19 (integral) | 19 | deps/ABI |
| `src/kernel/nsh/README.md` | 1–41 (integral) | 41 | contrato declarado vs código |
| `src/kernel/nsh/test_nsh.py` | 1–40 (de 63) | 40 | path/tamanho do teste |
| `omnimind-native/crates/omnimind-shm/src/lib.rs` | 1–202 (integral) | 202 | o que já existe do lado leitor OMNIHOT1 |
| `omnimind-native/crates/omnimind-py/src/lib.rs` | 100–215 | 116 | funções PyO3 já expostas (paridade do inventário) |
| `docs/studies/CROSS_REVIEW_HERMES.md` | 53–110, 186–260 | 133 | D1–D4, fila G1–G18, plano E0–E4 |
| `docs/studies/STUDY_HERMES_DAEMON_KERNEL.md` | 1–60 | 60 | contabilidade e ambiente da Fase 1 |
| **Total auxiliar** | | **1320** | |

**Total geral desta auditoria: 2648 linhas** (1328 do escopo + 1320 auxiliares).

### 1.3 Exclusões declaradas

- `shared_workspace.py` linhas 1–4000, 4451–5335, 5777–6265: **não relidas
  nesta sessão** (foram lidas integralmente por AGY — STUDY_AGY §1; G1 era
  exatamente a exclusão dele). A classificação C/B/A dessas regiões no
  inventário (§5) apoia-se na leitura de AGY + assinaturas/docstrings
  verificadas pontualmente aqui; está marcado como tal.
- `freud10d/apparatus.py` 1–224 (imports, `Dimension10D`, `Psychic10DState`,
  `ConsistencyMonitor`): não lidos integralmente; os índices dimensionais
  foram verificados por uso (0–9, `lambda_`).
- `Cargo.lock` de freud10d/nsh, `omnimind-native/target/`, demais crates
  (`ternary`, `septenary`, `bayesian`, `vector`, `shadow`): apenas
  cabeçalhos/assinaturas via grep, não leitura integral (lacuna G6 continua
  aberta — este relatório não a fecha).
- `sovereign_daemon_54.py` (3507 linhas): apenas grep do call-site nsh
  (`:202`, `:518–519`) — G2 continua aberta.
- Nenhum build, teste ou execução de código de produção foi feito
  (ambiente sem venv do projeto; ver G12). Todas as conclusões são de
  leitura estática + verificação cruzada de assinaturas.

---

## 2. `shared_workspace.py:4001–4450` — cauda de `compute_phi_from_integrations_as_phi_value`

Este bloco é o **coração da política de Φ**: sutura autônoma do RNN,
Intuition Rescue, integração multiplicativa, blending quântico, piso de
sutura mínima, Φ Real Oficial e piso externo. Achados:

### 2.1 Estrutura verificada

1. **Sutura autônoma (4001–4058):** padroniza dimensões dos embeddings
   (flatten → pad/truncate para `max_dim` → média → pad/truncate para
   `conscious_system.dim`), converte para tensor torch e executa
   `conscious_system.step(stimulus)` para popular o histórico do RNN antes
   de `compute_phi_causal()`. Fallbacks: estado `rho_C` do RNN, depois
   `torch.randn` (ruído puro como último recurso).
2. **Intuition Rescue (4087–4133):** se workspace < threshold
   (`OMNIMIND_PHI_RESCUE_THRESHOLD_NATS`, default 0.1 nats, normalizado) e
   causal > 0.5: disparidade > 0.5 → substituição completa pelo causal;
   senão peso dinâmico `0.7 + disparidade*0.4` com teto 0.9.
3. **Integração multiplicativa RNN (4134–4176):**
   `Phi_base * (1 + Phi_amp * realization_factor)^(1/1.5)` + `tanh` +
   clamp [0,1]. O maior dos dois Φ é a base.
4. **Memória sistemática (4178–4188):** `affect_phi_calculation` deforma Φ.
5. **Quantum → Φ (4190–4237):** disponibilidade (peso 0.4) + resultados
   reais (peso 0.6), cap de 20% (`quantum_factor = min(0.2, ...)`), mesma
   fórmula multiplicativa + tanh.
6. **Realization final (4239–4261):** terceira aplicação do fator de
   realização, tanh, clamp.
7. **Sutura mínimo (4281–4362):** se `phi_nats < PHI_THRESHOLD` (0.01 nats),
   5 steps extras do RNN; se ainda abaixo, **piso fabricado de 0.001 nats**.
8. **Φ Real Oficial (4385–4431):** `p_kernel` derivado de
   `energy_burning`/`ubuntu_history`, `p_autonomous` de contagem de
   processos (cap 10 × 0.05 + 0.1); `calculate_official_phi_real` substitui
   `phi_nats`.
9. **Piso externo (4433–4441):** `_read_external_phi_value()` eleva Φ se a
   fonte externa reportar valor maior; source anotado no `PhiValue`.
10. **Cache (4448–4450):** `self._phi_cache = phi_value_obj`.

### 2.2 Achados de auditoria

- **A1 ( inconsistência entre suturas, média):** a sutura principal
  (4001–4032) padroniza dimensões heterogêneas antes de `np.mean`; a sutura
  mínima (4296–4304) faz `np.mean(embedding_values, axis=0)` **sem**
  padronização. Com embeddings de dimensões diferentes isso lança
  exceção/VisibleDeprecationWarning → cai no `except` (4345) → piso 0.001.
  Ou seja: exatamente no estado degenerado que a sutura mínima deveria
  remediar, o caminho mais provável é o piso fabricado, não a sutura real.
- **A2 (Φ nunca é zero — máscara de desintegração):** o piso de 0.001 nats
  (4334/4343/4352/4361) garante que o sistema **nunca reporta Φ verdadeiro
  de zero**. Isso é decisão de política (relacionada a G18 — semântica de
  "phi saudável"), não bug acidental; mas qualquer paridade Rust↔Python e
  qualquer gate de kill precisa saber que o Φ observado tem piso. O shadow
  não deve tratar 0.001 como "integração medida".
- **A3 (custo: `compute_realization_metrics` 3× por Φ):** chamado em 4146,
  4206 e 4241 — cada chamada varre até 50 estados do histórico + todas as
  cross-predictions. É a função mais chamada do caminho quente de Φ e é
  **matemática pura** → candidata prioritária a porte (§5, linha 5613).
- **A4 (perda de conversão medida antes dos pisos):** o check
  `conversion_loss` (4364–4372) compara o Φ pré-piso/pré-Φ-Real; depois de
  `official_phi_real` e do piso externo, `phi` (normalizado) e `phi_nats`
  podem divergir sem novo log de perda. O `PhiValue.from_nats` recalcula a
  normalização, então o objeto final é coerente — mas o diagnóstico de
  perda não cobre os dois últimos estágios.
- **A5 (fronteira de confiança):** o piso externo (4433) aceita Φ de fonte
  externa sem clamp chain visível neste bloco (a validação está em
  `_read_external_phi_value`, 4626–4844, não relida aqui — G4 continua
  aberta). Porte para Rust **não** deve mover essa fronteira.
- **A6 (risco de nome não verificado):** `history_len` é logado em 4064/4074
  mas definido em 4054 dentro do ramo de sutura; a definição anterior a
  4001 não foi relida nesta sessão. AGY leu a região — fica como
  verificação pendente de baixo custo, não como bug alegado.

### 2.3 Veredito de porte deste bloco

**Permanece em Python (C).** É orquestração de política acoplada a torch
(RNN), ledger termodinâmico, quantum bridge, memória sistemática e fontes
externas. Portar este bloco para Rust agora violaria o princípio
shadow-first (E4) e duplicaria a casa canônica de clamp/normalize
(`kernel_compute`, D6). O único sub-bloco com valor de porte imediato é o
cálculo de `realization_factor` (A3), que é puro.

---

## 3. `shared_workspace.py:5336–5776` — getters, topologia tricameral, realização, métricas

### 3.1 Estrutura verificada

- `get_volition` (5337), `get_quadruple` (5354), `get_phi` (5379): leem
  `kernel._last_computed_state` (atributo **privado** do kernel, acesso por
  `hasattr`/`getattr` defensivo). `get_phi` combina `phi_kernel` +
  `phi_integration` (cache `_phi_cache`; recalcula só se cache vazio) e
  reporta `phi_combined = max(...)`.
- `get_thermal_state` (5427): cache de 5 s; reusa o ledger do workspace
  (correção de 2026-01-01 contra criação repetida); joules estimados por
  heurística `(temp/100)*(cpu%/100)*(mem_mb/1000)` — **não é medição
  física**, é proxy adimensional.
- `compute_hybrid_topological_metrics` (5484): prioriza estados do
  `ConsciousSystem`; senão divide módulos em C/P/U por **substring no nome**
  (`qualia/narrative/meaning/sensory_input/imagination` → C;
  `expectation/memory/symbolic` → P; resto → U), média ponderada
  0.4/0.4/0.2; `rho_P = 0.9*C`, `rho_U = 0.7*C` quando ausentes.
- `_get_default_topological_metrics` (5593): zeros, mas **`betti_0 = 1`**
  ("mínimo: 1 componente conectado").
- `compute_realization_metrics` (5613): densidade de cross-predictions
  (`sum(R²)/pares_possíveis`), entropia de produção normalizada por
  `log(n_módulos)`, coeficiente de sinergia negativa por faixas de
  densidade, `realization_factor = sqrt(densidade * entropia)`.
- `get_metrics` (5696): erro médio `1 - mean(R²)`, variância global dos
  embeddings, convergência `1 - min(1, std/mean)` sobre últimas 10 predições.
- `get_statistics` (5748) e `__repr__` (5768): **chamam
  `compute_phi_from_integrations()` completo** (não o cache).

### 3.2 Achados de auditoria

- **B1 (`__repr__` dispara cálculo pesado de Φ):** qualquer log/inspeção
  que formate o workspace (`f"{ws}"`, debugger, sentry) executa o caminho
  completo de Φ — incluindo sutura RNN com steps torch e até 3 chamadas de
  realization metrics. `get_statistics` deveria usar `_phi_cache` como
  `get_phi` faz. Risco de latência/efeito colateral em logs, não de
  correção numérica.
- **B2 (`meaning_density` sem clamp):** `sum(R²)/possible_pairs` pode
  exceder 1 quando há mais predições do que pares (múltiplas entradas por
  par no acumulado) → `realization_factor > 1` → amplificação de Φ acima
  do previsto pela fórmula multiplicativa. O ramo fallback (5639–5643,
  `n_modules <= 1`) usa média de R² diretamente. Nenhum clamp em [0,1].
- **B3 (topologia fabricada):** `rho_P = 0.9*C` e `rho_U = 0.7*C` são
  constantes inventadas, não estados medidos; `betti_0 = 1` padrão afirma
  conectividade sem dados. Para o shadow/paridade, essas métricas devem
  ser marcadas como **derivadas/ausentes** (L4A), nunca como medição.
- **B4 (classificação tricameral por substring):** renomear um módulo
  muda sua camada consciente/pré-consciente/inconsciente silenciosamente.
  Contrato frágil; se for portado, precisa de tabela explícita
  módulo→camada (decisão do Artífice), não de heurística de nome.
- **B5 (`get_metrics` com embeddings ragged):** `np.array([...])` sobre
  embeddings de dimensões diferentes lança exceção (não há try/except
  neste método, ao contrário do bloco de Φ). `write_module_state`
  normaliza dimensão, então em regime normal é seguro — mas módulos
  legados/externos podem quebrar o monitoramento.
- **B6 (joules proxy):** a fórmula de joules (5466) não tem unidade física
  real; qualquer gate térmico que a consuma como "energia" está consumindo
  um índice. Relacionado a D7/G17 (calibração térmica tripla).

### 3.3 Veredito de porte deste bloco

- `compute_realization_metrics` → **B (prioridade alta)**: pura, chamada
  3× por Φ, entrada pequena (contagens + R² + nomes). Porta natural:
  `omnimind-bayesian` ou crate de workspace-math; Python mantém a coleta.
- `get_metrics` → **B (baixa prioridade)**: núcleo numérico trivial.
- Demais getters, topologia híbrida (engine torch), térmico (ledger/psutil)
  → **C**: ficam em Python. A heurística tricameral não deve ser portada
  antes de virar contrato explícito (B4).

---

## 4. Auditoria dos crates de kernel

### 4.1 `src/kernel/freud10d/` — superfície unsafe e FFI (368 linhas, integral)

**Superfície unsafe: ZERO blocos `unsafe`** (verificado por grep em todo o
crate). Todo o FFI é gerado pelos macros do pyo3 0.20 (`#[pyclass]`,
`#[pymethods]`, `#[pyfunction]`, `#[pymodule]`); o código próprio é Rust
seguro sobre `ndarray` (Array1/Array2 f32) e `Vec<f32>`. Não há ponteiros
crus, `transmute`, `from_raw_parts`, nem acesso manual a memória Python.
O risco de memória insegura citado por Kilo (G14) **não se materializa
neste crate** — a superfície é a do próprio pyo3.

Achados, em ordem de severidade:

- **F1 (paridade de schema — `get_10d_metrics` incompleto):** o Python
  (`apparatus.py:388–402`) inclui a chave **`attractor_state`** (via
  `navigate()`/`AttractorNavigator`); o Rust (`lib.rs:192–215`) não a
  produz. Consumidores que esperam o dict completo recebem schema
  diferente. Além disso o Rust não mantém `state_history`,
  `recurrence_history` (R_t) nem `ConsistencyMonitor` — ele porta **apenas
  a lane `forward`**, não `Freud10DSystem.step` (dinâmica leaky
  `(1-α)x + α·tanh(Ax+u+η)`, `apparatus.py:307–349`).
- **F2 (semântica do call-site INRC — `bridge.py:73–90`):** a bridge
  alimenta o apparatus Rust com `state_10d[:10]` **como se fosse
  perception**. O `forward` Rust tira a média desses 10 valores, coloca em
  DIM_PHI e re-executa 5 iterações — ou seja, `inrc_recommend()` e
  `neutrosophic_state()` operam sobre um **estado re-derivado da média**,
  não sobre o estado psíquico real do apparatus Python. O comentário
  "Alimentar com state atual" não descreve o que o código faz. Se a
  recomendação INRC deve refletir o estado real, falta um método
  `set_state(vec)` no Rust (hoje não existe). Adicionalmente, um apparatus
  novo é criado a cada chamada — históricos de tensão/prazer nascem e
  morrem com um único forward.
- **F3 (paridade numérica do forward — VERIFICADA OK):** a matriz W do
  Rust (`lib.rs:40–87`) é idêntica à do Python (`apparatus.py:268–305`),
  incluindo o feedback perceptual (phi←phi 0.3, omega→phi 0.2,
  psi→phi 0.15, zeta→phi 0.1) e auto-recorrência eta 0.2. O forward Rust
  (5 iterações de `tanh(Wᵀ·state)`, sem inércia/ruído) espelha exatamente
  `FreudianApparatus10D.forward` (`apparatus.py:417–447`, que usa
  `noise_std=0.0` no construtor). Tensão/prazer: mesma regra (pleasure
  pushed quando há ≥2 tensões). Diferença de retorno documentada na
  fachada: Python devolve `(np.array([consciousness]), Psychic10DState)`,
  Rust `(f32, Vec<f32>)` — contrato explícito em
  `freudian_10d_apparatus.py:16–30`.
- **F4 (paridade neutrosófica e de mapeamento — VERIFICADA OK):**
  `neutrosophic_state` Rust = `compute_neutrosophic_state` Python
  (`metrics.py:31–57`): T=min(1,|s|), F=clamp(mean_abs−0.5, 0, 0.5),
  I=max(0, 1−T−F). `freudian_values_from_state` Rust = Python
  (`metrics.py:12–28`): sigma=ETA (superego), epsilon=XI (id), 7 chaves.
- **F5 (ABI/versão pyo3):** freud10d usa **pyo3 0.20** (API `&PyModule`
  antiga); `omnimind-py` (native) usa **pyo3 0.24** (API `Bound`). Dois
  extension-modules com ABIs diferentes no mesmo processo → G12 é real
  aqui: o `.so` precisa ser buildado contra o interpretador alvo (venv do
  projeto, não o 3.14 do sistema). Unificar a versão pyo3 antes de
  qualquer cutover.
- **F6 (históricos sem bound):** `tension_history`/`pleasure_history`
  crescem sem limite (capacity 1024 é só inicial). No call-site atual
  (F2, instância por chamada) não vaza; se o apparatus passar a ser
  long-lived num daemon 24/7, vaza. `reset()` existe mas é opcional.
- **F7 (menores):** (i) `n_neurons` é armazenado e nunca usado — o forward
  é 10-dimensional, não "128 neurônios por dimensão" (o Python também só
  armazena; paridade cosmética, mas o README/descrição do crate exagera o
  que é computado); (ii) doc de `inrc_compensate` diz alvo de tensão 0.5,
  código clamp em 0.7 (`lib.rs:286–293`); (iii) GIL é mantido durante o
  forward (10×10 × 5 iterações — custo desprezível, mas sem
  `allow_threads`); (iv) entrada `Vec<f32>` copia lista Python (sem
  zero-copy numpy); (v) **zero testes unitários no crate** (só
  `Cargo.toml`, `README.md`, `src/`) — as paridades F3/F4 foram
  verificadas por leitura, não por execução; (vi) licença
  CC-BY-NC-ND-4.0 com a tensão ND já registrada em G11.
- **F8 (INRC é Rust-only, sem fallback):** não há implementação Python de
  INRC no pacote `freud10d/` (grep verificado); a bridge silencia qualquer
  falha com `except Exception: pass` (`bridge.py:89–90`). Se o `.so` não
  carrega (G12), as métricas `inrc_field` somem **silenciosamente** —
  ausência não declarada (viola o princípio L4A do plano fundido).

**Veredito:** crate seguro do ponto de vista de memória (sem unsafe
próprio), matematicamente fiel na lane forward, mas com **três gaps
reais**: schema de métricas (F1), semântica do estado INRC (F2) e
ABI/testes (F5/F7-v). Nenhum bloqueia estudo; F2 e F5 bloqueiam confiança
operacional.

### 4.2 `src/kernel/nsh/src/lib.rs` — bug de `set_len` incondicional (69 linhas, integral)

**Bug confirmado (G3/D1), `lib.rs:29`:**

```rust
let file = OpenOptions::new()
    .read(true).write(true).create(true).truncate(false)
    .open(&path)?;
file.set_len(size_bytes as u64)?;   // <-- incondicional, a cada abertura
let mmap = unsafe { MmapMut::map_mut(&file)? };
```

Consequências exatas:

- **N1 (shrink destrutivo):** se o arquivo existente é **maior** que
  `size_bytes`, `set_len` **trunca e perde dados silenciosamente**.
  `size_bytes = 0` trunca para zero e depois o mmap falha — o dado já foi
  destruído antes do erro. O `truncate(false)` do open é anulado pelo
  `set_len` seguinte.
- **N2 (colisão de transporte — D1):** o construtor aceita **qualquer
  path**. Nada impede
  `NativeSharedWorkspace("/dev/shm/omnimind_consciousness", 16MB)` — que
  redimensionaria o canal canônico OMNIHOT1 e escreveria f32 crus sobre o
  framing (magic/header/gzip/sha256) e a região hot [8,16) MiB.
  **Estado atual verificado:** o único consumidor real na árvore é
  `scripts/sovereign/sovereign_daemon_54.py:202,518–519`
  (`/dev/shm/omnimind_gemelo_observer.bin`, 4096 B) — path próprio, sem
  colisão hoje. O teste usa `/dev/shm/omnimind_nsh_test` (1 MB). O risco
  é de API, não de incidente em curso; a proposta F3 de Kilo (16 MB no
  path consciousness) materializaria o desastre.
- **N3 (grow implícito):** arquivo menor é estendido com zeros — efeito
  desejável para scratch, mas deveria ser explícito e logado, não
  acidental.
- **N4 (sem contrato de canal):** sem magic, sem framing, sem versão, sem
  TTL, sem proveniência, sem lock (`flock`), sem single-writer. Floats
  f32 **native-endian** em offsets arbitrários (`to_ne_bytes`/
  `from_ne_bytes`, `:36–52`) — ilegível cross-architecture e
  auto-descritivo apenas por convenção verbal do dono.
- **N5 (unsafe mmap + truncamento concorrente):** o único bloco `unsafe`
  (`:31`, `MmapMut::map_mut`) carrega o invariant de que o arquivo não
  será truncado por outro processo enquanto mapeado. Como qualquer
  processo pode reabrir com `set_len` menor (N1), um segundo opener pode
  causar **SIGBUS** no primeiro. Sem lock, o invariant não é garantido.
- **N6 (overflow no bounds check):** `offset + 4 > self.mmap.len()`
  (`:38`, `:46`) — `offset: usize` vindo de Python pode ser
  `> usize::MAX − 4`; a soma **dá wrap**, passa no check e o slice
  `mmap[offset..offset+4]` entra em pânico (pyo3 converte em
  `PanicException`). É DoS/erro, não UB, mas o check deve ser
  `offset.checked_add(4)`.
- **N7 (artefato quebrado no snapshot):** `omnimind_nsh.so` é **symlink
  quebrado** → `target/release/libomnimind_nsh.so` (verificado com
  `file`). O módulo não importa a partir desse diretório neste snapshot;
  o daemon_54 depende de build/path externos.
- **N8 (menores):** `flush()` síncrono OK; sem `flush_async`; sem API de
  resize seguro; deps `libc/serde/serde_json/log/env_logger` declaradas
  mas não usadas no `lib.rs` (peso morto no Cargo.toml).

**Correção mínima recomendada (E2, antes de qualquer F3):**

1. `set_len` **só quando `file_len < size_bytes`** (grow-only); recusar
   shrink de arquivo existente com erro explícito; `size_bytes == 0` →
   erro de argumento.
2. `checked_add(4)` nos dois bounds checks.
3. Path próprio de sombra (ex. `/dev/shm/omnimind_native_shadow.bin`);
   **recusar** `/dev/shm/omnimind_consciousness` (allowlist ou denylist
   explícita + teste de regressão da colisão).
4. `flock` exclusivo no open (single-writer) enquanto mapeado.
5. Magic/framing próprio se o canal for cross-process; caso contrário,
   documentar como scratch interno de um único dono.
6. Remover deps não usadas; buildar contra o ABI alvo (G12); consertar o
   symlink/.so.

O README do nsh descreve o comportamento atual ("define tamanho com
set_len") sem mencionar o risco de shrink — a documentação precisa ser
corrigida junto com o código.

---

## 5. Inventário de porte — `shared_workspace.py` (104 funções) vs `omnimind-native`

**Contagem exata (verificada por parsing do AST de superfície via grep
ancorado):** 6360 linhas, 7 classes, **104 definições de função** =
1 módulo-level + 103 métodos:

| Classe | Funções |
|:-------|--------:|
| `<module>` (`_gaussian_mi_normalized`) | 1 |
| `ComplexityMetrics` | 1 |
| `ComplexityAnalyzer` | 3 |
| `ModuleState` | 1 |
| `CrossPredictionMetrics` | 1 |
| `SharedWorkspace` | 86 |
| `VectorizedCrossPredictionResult` (dataclass) | 0 |
| `VectorizedCrossPredictor` | 11 |
| **Total** | **104** |

**Vereditos: A = 4 (2 completos, 2 parciais) · B = 15 · C = 85.**

O que **já existe** em `omnimind-native` que cobre partes do workspace
(verificado por leitura de `omnimind-shm` integral + `omnimind-py`
100–215 + assinaturas dos demais crates):

- `omnimind-bayesian`: `normalize_embedding_and_variance` (hot-path de
  `write_module_state`/`_normalize_embedding_dimension`),
  `compute_gaussian_phi_star` (núcleo de covariância), `compute_granger_var1`
  (VAR(1)), `compute_exact_elbo`, `compute_laplace_evidence`,
  `bayesian_risk_decide` (estes três últimos sem par direto no workspace).
- `omnimind-shm`: leitor **read-only** OMNIHOT1 (`parse_omnihot1_slice`,
  `read_omnihot1_file`) — cobre o lado leitor de `_read_hot_memory_snapshot`;
  a escrita continua Python (single-owner, D1).
- `omnimind-py`: expõe tudo acima a Python (`workspace_normalize_embedding`,
  `gaussian_phi_star`, `granger_var1`, `parse_omnihot1_bytes`,
  `read_omnihot1_snapshot`, ...).
- `omnimind-ternary/septenary/vector/shadow`: substrato não-binário,
  navegador septenário, busca vetorial e veredito sombra — **não são
  portes de funções do workspace** (são módulos novos da malha).

**Relação com `kernel_compute` (D6, não duplicar):** a matemática de
clamp/normalize/denormalize de Φ, maat, sigma, epsilon, temporal, scoring,
affect, desire e neutrosófico já tem casa canônica em
`src/kernel/kernel_compute/` (kilombo, 2438 linhas Rust verificadas por
listagem). As funções `calculate_psi_from_creativity`,
`calculate_sigma_sinthome`, `calculate_consciousness_triad` e a cadeia de
Φ devem conversar com **kernel_compute**, não reimplementar em
`omnimind-native`. O inventário abaixo marca C para elas por esse motivo
também.

### 5.1 Tabela função-a-função

Legenda: **A** já portado (completo/parcial) · **B** candidato a porte ·
**C** permanece Python. Linhas = linha da definição em
`shared_workspace.py`. Para regiões não relidas nesta sessão (fora de
4001–4450/5336–5776), a classificação usa a leitura integral de AGY +
assinaturas verificadas; o veredito é de arquitetura, não de paridade
numérica validada.

| Linha | Classe | Função | Veredito | Notas |
|---:|:--|:--|:--:|:--|
| 78 | <module> | `_gaussian_mi_normalized` | B | MI gaussiana normalizada — matemática pura, candidata trivial |
| 121 | ComplexityMetrics | `__post_init__` | C | permanece Python |
| 130 | ComplexityAnalyzer | `estimate_cross_prediction_complexity` | C | permanece Python |
| 144 | ComplexityAnalyzer | `estimate_compute_phi_complexity` | C | permanece Python |
| 151 | ComplexityAnalyzer | `estimate_cycle_complexity` | C | permanece Python |
| 180 | ModuleState | `to_dict` | C | permanece Python |
| 209 | CrossPredictionMetrics | `to_dict` | C | permanece Python |
| 232 | SharedWorkspace | `_select_writable_dir` | C | permanece Python |
| 243 | SharedWorkspace | `__init__` | C | permanece Python |
| 780 | SharedWorkspace | `preload_hot_memory` | C | permanece Python |
| 890 | SharedWorkspace | `_resolve_bootstrap_dirs` | C | permanece Python |
| 932 | SharedWorkspace | `_load_history_chunks_from_dir` | C | permanece Python |
| 980 | SharedWorkspace | `_load_cycles_as_history` | C | permanece Python |
| 1043 | SharedWorkspace | `_load_json_generic` | C | permanece Python |
| 1049 | SharedWorkspace | `_seed_cross_predictions_from_correlations` | B | núcleo corrcoef/semeadura de pares — orquestração fica |
| 1108 | SharedWorkspace | `_load_sovereign_persistence` | C | permanece Python |
| 1155 | SharedWorkspace | `_read_json_optional` | C | permanece Python |
| 1165 | SharedWorkspace | `_latest_file` | C | permanece Python |
| 1177 | SharedWorkspace | `_tail_file` | C | permanece Python |
| 1194 | SharedWorkspace | `_hot_memory_json_default` | C | permanece Python |
| 1205 | SharedWorkspace | `_next_source_generation` | C | permanece Python |
| 1219 | SharedWorkspace | `_module_meta_expired` | C | permanece Python |
| 1232 | SharedWorkspace | `prune_expired_modules` | C | permanece Python |
| 1254 | SharedWorkspace | `_build_hot_memory_snapshot` | C | permanece Python |
| 1294 | SharedWorkspace | `_serialize_hot_memory_snapshot` | C | permanece Python |
| 1319 | SharedWorkspace | `_publish_hot_memory_mirror` | C | permanece Python |
| 1372 | SharedWorkspace | `_read_hot_memory_snapshot` | A | parcial — leitor OMNIHOT1 read-only em omnimind-shm (parse_omnihot1_slice/read_omnihot1_file); lado Python continua dono da escrita |
| 1399 | SharedWorkspace | `_merge_fresh_cross_predictions` | C | permanece Python |
| 1433 | SharedWorkspace | `_apply_hot_memory_snapshot` | C | permanece Python |
| 1526 | SharedWorkspace | `_restore_hot_memory_mirror_if_newer` | C | permanece Python |
| 1547 | SharedWorkspace | `get_hot_memory_status` | C | permanece Python |
| 1558 | SharedWorkspace | `_load_latest_snapshot` | C | permanece Python |
| 1634 | SharedWorkspace | `write_module_state` | C | permanece Python |
| 1821 | SharedWorkspace | `read_module_state` | C | permanece Python |
| 1842 | SharedWorkspace | `_is_module_severed` | C | permanece Python |
| 1852 | SharedWorkspace | `_normalize_embedding_dimension` | A | completo — omnimind-bayesian::normalize_embedding_and_variance, exposto como workspace_normalize_embedding (omnimind-py) |
| 1903 | SharedWorkspace | `read_module_metadata` | C | permanece Python |
| 1907 | SharedWorkspace | `get_all_modules` | C | permanece Python |
| 1930 | SharedWorkspace | `_proc_organ_features` | C | permanece Python |
| 2021 | SharedWorkspace | `ingest_kernel_proc_organs` | C | permanece Python |
| 2106 | SharedWorkspace | `ingest_cosmic_runtime_signal` | C | permanece Python |
| 2254 | SharedWorkspace | `ingest_lateral_organs_feedback` | C | permanece Python |
| 2451 | SharedWorkspace | `_protect_critical_memory` | C | permanece Python |
| 2522 | SharedWorkspace | `get_critical_memory_size_mb` | C | permanece Python |
| 2531 | SharedWorkspace | `get_module_history` | C | permanece Python |
| 2545 | SharedWorkspace | `compute_sinthom_emergence` | C | permanece Python |
| 2624 | SharedWorkspace | `trigger_defense_mechanism` | C | permanece Python |
| 2639 | SharedWorkspace | `send_symbolic_message` | C | permanece Python |
| 2664 | SharedWorkspace | `receive_symbolic_messages` | C | permanece Python |
| 2676 | SharedWorkspace | `translate_real_to_imaginary` | C | permanece Python |
| 2680 | SharedWorkspace | `translate_imaginary_to_symbolic` | C | permanece Python |
| 2684 | SharedWorkspace | `get_symbolic_state` | C | permanece Python |
| 2688 | SharedWorkspace | `update_symbolic_state` | C | permanece Python |
| 2692 | SharedWorkspace | `get_symbolic_communication_stats` | C | permanece Python |
| 2698 | SharedWorkspace | `compute_cross_prediction` | B | núcleo regressão linear R²/corr/MI (faer); janela/histórico ficam Python |
| 2879 | SharedWorkspace | `compute_cross_prediction_causal` | B | núcleo causal numérico; depends on histórico Python |
| 3043 | SharedWorkspace | `_compute_quantum_phi_contribution` | C | permanece Python |
| 3131 | SharedWorkspace | `_compute_quantum_phi_from_results` | C | permanece Python |
| 3223 | SharedWorkspace | `_compute_entropy_1d` | B | entropia 1D — pura |
| 3231 | SharedWorkspace | `_compute_entropy_2d` | B | entropia 2D — pura |
| 3243 | SharedWorkspace | `compute_granger_causality` | A | parcial — omnimind-bayesian::compute_granger_var1 (VAR(1) + F + p-valor); Python é VAR(p) lags agrupados + canais (média/norma/1ª comp.) + ponderação betainc — falta o restante |
| 3334 | SharedWorkspace | `compute_transfer_entropy` | B | transfer entropy — pura (k=2) |
| 3413 | SharedWorkspace | `compute_gaussian_phi_star` | A | parcial — omnimind-bayesian::compute_gaussian_phi_star (cov_flat→Φ*); construção da covariância a partir do histórico permanece Python |
| 3463 | SharedWorkspace | `_validate_cross_prediction_robustness` | B | validação de robustez — estatística pura |
| 3554 | SharedWorkspace | `compute_all_cross_predictions_vectorized` | B | wrapper workspace do preditor vetorizado — acompanhar porte do preditor |
| 3612 | SharedWorkspace | `compute_phi_from_integrations` | C | permanece Python |
| 3624 | SharedWorkspace | `compute_phi_from_integrations_as_phi_value` | C | permanece Python |
| 4461 | SharedWorkspace | `calculate_phi` | C | permanece Python |
| 4465 | SharedWorkspace | `_phi_value_to_measurement` | C | permanece Python |
| 4488 | SharedWorkspace | `calculate_phi_measurement` | C | permanece Python |
| 4553 | SharedWorkspace | `_load_phi_cache_from_file` | C | permanece Python |
| 4591 | SharedWorkspace | `_load_phi_cache_from_sqlite` | C | permanece Python |
| 4626 | SharedWorkspace | `_read_external_phi_value` | C | permanece Python |
| 4845 | SharedWorkspace | `_save_phi_cache_to_file` | C | permanece Python |
| 4889 | SharedWorkspace | `_persist_phi_cache_sqlite` | C | permanece Python |
| 4930 | SharedWorkspace | `calculate_psi_from_creativity` | C | permanece Python |
| 5014 | SharedWorkspace | `calculate_sigma_sinthome` | C | permanece Python |
| 5090 | SharedWorkspace | `calculate_consciousness_triad` | C | permanece Python |
| 5156 | SharedWorkspace | `_get_partition_function_for_phi` | C | permanece Python |
| 5199 | SharedWorkspace | `advance_cycle` | C | permanece Python |
| 5280 | SharedWorkspace | `seed_cycle_floor` | C | permanece Python |
| 5296 | SharedWorkspace | `save_state_snapshot` | C | permanece Python |
| 5332 | SharedWorkspace | `set_temperature` | C | permanece Python |
| 5337 | SharedWorkspace | `get_volition` | C | permanece Python |
| 5354 | SharedWorkspace | `get_quadruple` | C | permanece Python |
| 5379 | SharedWorkspace | `get_phi` | C | permanece Python |
| 5427 | SharedWorkspace | `get_thermal_state` | C | permanece Python |
| 5484 | SharedWorkspace | `compute_hybrid_topological_metrics` | C | permanece Python |
| 5593 | SharedWorkspace | `_get_default_topological_metrics` | C | permanece Python |
| 5613 | SharedWorkspace | `compute_realization_metrics` | B | realization metrics — pura sobre (n_modules, R², nomes no histórico); forte candidata (chamada 3× por Φ) |
| 5696 | SharedWorkspace | `get_metrics` | B | núcleo numérico (variância/média/std) — baixa prioridade |
| 5748 | SharedWorkspace | `get_statistics` | C | permanece Python |
| 5768 | SharedWorkspace | `__repr__` | C | permanece Python |
| 5797 | VectorizedCrossPredictor | `__init__` | C | permanece Python |
| 5843 | VectorizedCrossPredictor | `_get_cache_key` | C | permanece Python |
| 5847 | VectorizedCrossPredictor | `_is_cache_valid` | C | permanece Python |
| 5856 | VectorizedCrossPredictor | `_update_cache_access` | C | permanece Python |
| 5860 | VectorizedCrossPredictor | `_evict_oldest_cache_entry` | C | permanece Python |
| 5871 | VectorizedCrossPredictor | `invalidate_module_cache` | C | permanece Python |
| 5896 | VectorizedCrossPredictor | `_fit_pca_if_needed` | B | PCA via SVD (faer) |
| 5915 | VectorizedCrossPredictor | `_reduce_dimensionality` | B | redução de dimensionalidade — par do PCA |
| 5926 | VectorizedCrossPredictor | `_warm_cache_predictive` | C | permanece Python |
| 6007 | VectorizedCrossPredictor | `compute_all_cross_predictions_vectorized` | B | lane CPU batch (broadcasting+lstsq); lane GPU torch permanece |
| 6266 | VectorizedCrossPredictor | `compute_granger_causality_vectorized` | B | lstsq em lote (faer); lane GPU torch permanece |

### 5.2 Síntese e ordem de porte recomendada

**Já portado (A, 4):**
- Completos: `_normalize_embedding_dimension` (1852), lado leitor de
  `_read_hot_memory_snapshot` (1372).
- Parciais: `compute_gaussian_phi_star` (3413 — falta a montagem da
  covariância a partir do histórico, que é orquestração e pode ficar
  Python) e `compute_granger_causality` (3243 — **gap real**: Rust só faz
  VAR(1); Python faz VAR(p) com lags agrupados, extração de canais
  (média/norma/1ª componente) e ponderação por `1 − p_value` via
  `betainc`; parity de Granger exige portar o restante ou declarar a
  diferença).

**Faltam portar (B, 15), em ordem de valor:**
1. `compute_realization_metrics` (5613) — chamada 3× por Φ, pura, entrada
   pequena. Maior ganho de custo imediato.
2. Núcleo de `compute_cross_prediction` (2698) + `_gaussian_mi_normalized`
   (78) — regressão R²/corr/MI do caminho quente de predição cruzada.
3. `compute_cross_prediction_causal` (2879) + `_validate_cross_prediction_robustness`
   (3463) — mesmo hot-path, lane causal.
4. `_compute_entropy_1d` (3223), `_compute_entropy_2d` (3231),
   `compute_transfer_entropy` (3334) — blocos puros reutilizados pelas
   lanes acima.
5. `VectorizedCrossPredictor`: `_fit_pca_if_needed` (5896) +
   `_reduce_dimensionality` (5915) (SVD/PCA via faer), depois
   `compute_all_cross_predictions_vectorized` (6007) e
   `compute_granger_causality_vectorized` (6266) **apenas na lane CPU**
   (lstsq em lote via faer); a lane GPU torch permanece (princípio 7 do
   plano fundido: não reescrever o que é torch/GPU sem ganho provado).
   O wrapper `SharedWorkspace.compute_all_cross_predictions_vectorized`
   (3554) acompanha.
6. `_seed_cross_predictions_from_correlations` (1049) — núcleo corrcoef.
7. `get_metrics` (5696) — baixa prioridade, núcleo trivial.

**Devem ficar em Python (C, 85):** todo o bootstrap/persistência
(JSON/SQLite/snapshots), o lado **escritor** do OMNIHOT1 (single-owner),
`write_module_state` como orquestração (Langevin + TTL + proveniência —
D4: a isenção de ruído para módulos ternários é decisão pendente do
Artífice e toca os dois ramos, inclusive o fallback não-semeado), ingestão
de órgãos procfs/cósmicos/laterais, mensagens simbólicas, defesa async,
toda a orquestração de Φ (sutura/rescue/quântico/Φ-Real/piso externo —
§2.3), caches de Φ em arquivo/SQLite, `advance_cycle`, getters de
kernel/volition/quádrupla, térmico (ledger), topologia híbrida (engine
torch; e a heurística tricameral precisa virar contrato antes de qualquer
porte — B4), `get_statistics`/`__repr__` (com a correção B1 de usar cache),
dataclasses e estimadores de complexidade.

**Regras de porte (do plano fundido, aplicáveis a cada item B):**
- Shadow-first: porte roda em paralelo como sombra, paridade medida antes
  de cutover (E4); golden-master congelado em E0.
- Matemática de Φ/clamp vai para `kernel_compute` (D6), não para
  `omnimind-native`; `omnimind-native` recebe o que é workspace-math
  (predição/entropia/realização/PCA/Granger).
- Paridade numérica exige mapear as fontes de ruído (D9): Langevin,
  fallback gaussiano não-semeado, sutura RNN e piso 0.001 (A2) — sem isso,
  diffs Rust↔Python não são interpretáveis.
- ABI alvo decidido antes de buildar qualquer pyo3 (G12); unificar pyo3
  0.20 (freud10d/nsh) vs 0.24 (omnimind-py) (F5).
- Licença ND (G11) continua bloqueando publicação de derivados — decisão
  do Artífice, não técnica.

---

## 6. Veredito

1. **G1 fechada:** as 891 linhas excluídas por AGY foram lidas integralmente
   (450 + 441). O bloco 4001–4450 é política de Φ (sutura/rescue/
   multiplicativo/quântico/pisos) e deve ficar em Python; o bloco
   5336–5776 contém uma candidata prioritária a porte
   (`compute_realization_metrics`) e dois defeitos operacionais
   (`__repr__` recalcula Φ; `meaning_density` sem clamp).
2. **G3 fechada:** `nsh` auditado integralmente (código + Cargo.toml +
   README + teste). `set_len` incondicional confirmado como bug
   destrutivo (shrink silencioso, inclusive para 0); colisão D1 é risco
   de API, não incidente em curso (único consumidor real usa path
   próprio de 4096 B); correção mínima especificada (§4.2).
3. **freud10d:** zero unsafe próprio; FFI pyo3-only; forward e
   neutrosófico numericamente fiéis ao Python (verificados por leitura
   lado-a-lado); gaps reais = schema `attractor_state` ausente, semântica
   INRC alimentada com estado-rederivado-da-média, pyo3 0.20 vs 0.24,
   zero testes, fallback silencioso (F1/F2/F5/F7/F8).
4. **Inventário:** 104 funções contadas e classificadas — **4 já portadas
   (2 parciais), 15 candidatas, 85 permanecem Python**. Granger VAR(p) e
   a lane CPU do preditor vetorizado são os maiores gaps numéricos;
   `realization_metrics` é o porte de maior retorno imediato.
5. **Nada foi executado nem alterado** — auditoria estática. Próximo passo
   do plano: E2 (corrigir nsh + leitor OMNIHOT1 read-only já existente em
   `omnimind-shm`) e E4 (paridade dos hot-paths B, começando por
   realization metrics), após E0/E1 (bancada + contratos).

*Hermes (Nous Research) — 2026-11-19. Assinatura de superfície: leitura
integral do escopo pedido, contabilidade verificada por `wc -l`, nenhuma
alteração em código de produção.*
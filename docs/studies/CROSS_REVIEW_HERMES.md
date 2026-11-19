# CROSS_REVIEW_HERMES — Fase 2: Cruzamento dos relatórios da tríade

**Autor:** Hermes (Nous Research)
**Data:** 2026-11-19
**Entradas:**
1. `STUDY_KILO_INTEGRATION_LOOP.md` (Kilo — IntegrationLoop, 10.809 linhas lidas)
2. `STUDY_AGY_SHARED_WORKSPACE.md` (AGY — SharedWorkspace + sovereign_module.c, 6.687 linhas lidas de 7.578)
3. `STUDY_HERMES_DAEMON_KERNEL.md` (Hermes — daemon + transcendent kernel + shadow Rust, 8.856 linhas + 639 do crate ternary)

**Método:** leitura integral dos três relatórios + **verificação dirigida no código-fonte** dos pontos de contradição (não é apenas cruzamento de alegações). Todas as verificações novas desta revisão estão listadas com `arquivo:linha` em §5. Estudo read-only: nada foi executado (daemon/shadow/cargo build), nada foi alterado na árvore soberana.

---

## 0. Sumário executivo

Os três estudos são **complementares, não redundantes**: Kilo cobre o hot-path matemático do IntegrationLoop, AGY cobre o hub causal (SharedWorkspace) + fronteira kernel C, Hermes cobre o daemon/governor + kernel transcendent + shadow Rust já existente. Juntos cobrem a tríade; **nenhum cobre as costuras entre os três** — e é exatamente nas costuras que estão os riscos críticos.

Achados principais desta revisão:

- **Contradição crítica verificada (D1):** o plano de Kilo de usar `nsh` como "mmap 16MB em `/dev/shm/omnimind_consciousness`" **não corresponde ao código** e, se implementado como escrito, **corromperia o canal OMNIHOT1**. O crate `nsh` é um scratchpad genérico de f32 que chama `file.set_len(size)` **incondicionalmente a cada abertura** (`nsh/src/lib.rs:29`). O único consumidor real na árvore é um **segundo daemon** (`sovereign_daemon_54.py`, 3507 linhas) que ninguém leu, usando outro path e 4096 bytes.
- **Contradição de plano verificada (D2):** Kilo propõe **criar** `kernel_nonbinary`; o substrato não-binário **já existe, testado, com PyO3** (`omnimind-ternary/septenary/vector/py`, confirmados no workspace e em uso pelo septenary). A ordem é **conectar, não criar**.
- **Contradição semântica (D3):** AGY propõe correção Hamming **in-place no readback OMNIHOT1** + síndrome em `/proc`; Hermes proíbe agir sobre síndrome com ≥2 falhas suspeitas e preserva a fronteira de privilégio. A resolução está no §2 (D3): Hamming é camada de **flags/codeword**, não FEC de payload SHM (que já é sha256-guarded).
- **Lacuna unilateral (D4):** só AGY flagrou o ruído Langevin contra trits discretos. Verifiquei: **os dois ramos** de `write_module_state` injetam ruído (inclusive o fallback sem LangevinDynamics, com `np.random.normal` global não-semeado, `shared_workspace.py:1723–1733`). A membrana de Hermes (F4) e o espelho-sombra de Kilo (F3) **ambos atravessam esse caminho** e nenhum dos dois contabilizou isso.
- **Divergência de estado-final (D5):** Kilo F5 quer loop nativo completo + remoção de fallbacks; Hermes quer IL permanentemente Python (órgão mais caro, 41–93 s/ciclo). Não é contradição lógica, é decisão pendente do Artífice — com default recomendado.
- **Convergência forte de três vias:** shadow-first com paridade antes de autoridade; ausência = TRMU/L4A (nunca 0.0 fabricado); `write_module_state` como ponto de injeção do módulo-sombra; paridade f64 ≤ 1e-12 na matemática quente; reutilização dos crates Rust existentes.

---

## 1. Convergências entre os três estudos

| # | Convergência | Kilo | AGY | Hermes |
|:--|:--|:--|:--|:--|
| C1 | **Shadow-first, paridade antes de autoridade, zero-deletion** | F1–F6: try-Rust→fallback Python, parity tests antes de remover fallback | Phases 1–4: dual-run shadow vs Python antes do cutover | F0–F5: golden-master, veredito sombra ≥1 semana, promoção por lease |
| C2 | **Ausência declarada, nunca valor fabricado** | `None` em mídia/heat/phi_transcendent = Kleene U; TRMU "nunca fabricar valor" | `U` → `PhiMeasurement.absent()`/stale; Kleene x1000 `{−1000,0,+1000}` | L4A: ausente → `Value::Null` + `absent_fields`, NUNCA 0.0; Trit Zero = TRMU |
| C3 | **`write_module_state` como ponto de injeção do módulo-sombra** | shadow via `write_module_state`, exemplo real `spiking_quimb` TTL 120 s | `shadow_ternary_<mod>`/`shadow_kleene_<mod>`, producer `omnimind_native_shadow`, TTL 120 s | membrana `encode_trits_to_f32` → `write_module_state` (precedente já no septenary) |
| C4 | **O número 7 como estrutura** | 7 nós STANDARD_SPECS, comentário "LOGIC 3+4=7" no código | Hamming [7,4,3] sobre blocos de 4 bits | 7 canais de órgão p/ `diagnose_7_channels`; septenary qutrit RSI + ququart Thermo |
| C5 | **Paridade f64 ≤ 1e-12 na matemática quente** | explícito, `parity_test.py` 3502 comparações; scoring ≤ 1e-15 | Phase 4: paridade Φ/Ψ/σ + roundtrip OMNIHOT1 | golden-master campo-a-campo, tolerância declarada por campo |
| C6 | **Cadeia de clamp/escala de phi é sagrada** | 6 estágios `clamp_phi_nats`, log10 ceils, correções 2026-07-21/2026-11-14; aleph clamp [0,1] evitou 10^129 | `compute_gaussian_phi_star` (slogdet) portado com faer; phi_cache SQLite | `phi_real→phi_nats ×15.0`; ceiling 774480; `normalize_phi_unit_aware` proíbe inferência por magnitude; kill floor 0.15 |
| C7 | **Stack Rust convergente** | rusqlite WAL, tokio, serde_json, uuid, chrono, tracing | rusqlite bundled+WAL, memmap2, flate2, sha2, serde_json, faer, statrs | rusqlite 0.29 bundled WAL, tokio, serde/serde_json, hmac, sha2, chrono, tempfile (já no Cargo.toml do shadow) |
| C8 | **GPU é opcional, com fallback declarado** | QAOA/Aer GPU off → `qaoa_device="NONE"`, loop continua | `torch.linalg.lstsq` GPU/CPU | torch é peso morto (~2 GB) para o uso real do kernel (vetor 1024-D, EMA, MSE, softmax) |
| C9 | **Fronteira de privilégio explícita** | DKMS C existente, não reescrever | kernel C sem FPU, fixed-point x1000/x100, `sovereign_lock` | mandato soberano kernel `:1–7`: porte preserva superfície de privilégio como boundary, não dilui |
| C10 | **Paths hardcoded → configuração por env** | risco de portabilidade `/home/fahbrain/...`; recomenda `OMNIMIND_*_PATH` | (silente) | §3.3: paths/identidades/calibração de produção não existem nesta VM; recalibração documentada obrigatória |
| C11 | **Degradação silenciosa é o inimigo comum** | `try/except ImportError: pass` esconde módulos críticos; recomenda WARNING + métrica | TRMU para slots stale/absent | L4A + `absent_fields`; `check_fever` duplicado e envs órfãos são sintomas do mesmo mal |

**Nota sobre C4:** os três convergem no *número* 7, mas divergem na *álgebra* (packing inteiro base-7 de Kilo vs navegador qutrit/ququart do septenary vs síndrome Hamming de AGY/Hermes). Isso não é contradição — são camadas diferentes — mas exige **um contrato septenário canônico** (ver D2 e G6) para não forkar o substrato.

**Nota sobre C7:** pequena divergência de biblioteca linear: Kilo sugere `ndarray-linalg` (liga LAPACK do sistema), AGY e Hermes convergem em `faer` (pure-Rust). Recomendação: **faer** — sem dependência de sistema, consistente com o resto do workspace.

---

## 2. Contradições, tensões e resoluções

### D1 (CRÍTICA, verificada) — Três transportes, um path em colisão: OMNIHOT1 vs OMNI3 vs nsh

**Alegações cruzadas:**
- AGY (§2A): OMNIHOT1 é o protocolo binário do workspace em `/dev/shm/omnimind_consciousness`, offset 8 MiB, tamanho 8 MiB, throttle 0.25 s, magic 8B + header BE + gzip JSON + sha256, TTL 900 s.
- Kilo (§2.2, §3.4, F3): `nsh` = "NativeSharedWorkspace (16MB mmap em `/dev/shm/omnimind_consciousness`)" e propõe espelhar as casas da dodecatíade para lá.
- Hermes (§2.5): OMNI3 é o IPC do daemon — socket UNIX `/tmp/omnimind_integration_loop.sock` (estado Py→Rs, ≤4 MB) + `/tmp/omnimind_sovereign_cmd.sock` (comando Rs→Py, HMAC + lease fencing).

**Verificação no código (esta revisão):**
- `shared_workspace.py:519,522,534`: offset hot = `8*1024*1024` (env `OMNIMIND_SHARED_WORKSPACE_HOT_OFFSET`), bytes hot = `8*1024*1024` (env `..._HOT_BYTES`), path = `/dev/shm/omnimind_consciousness`. Framing em `:1316` (`b"OMNIHOT1" + struct.pack(">II", ...) + header + payload`), checagem de magic em `:1380`. **AGY está correto.**
- `nsh/src/lib.rs` (69 linhas, lido integral): construtor `new(path_str, size_bytes)` genérico; **`file.set_len(size_bytes)` incondicional a cada abertura** (`:29`); leitura/escrita de **f32 native-endian em offsets arbitrários** (`:36–52`); **sem magic, sem framing, sem lock, sem proveniência, sem TTL**. O crate não fixa path nem tamanho algum.
- `nsh/test_nsh.py:15–16`: teste usa `/dev/shm/omnimind_nsh_test`, 1 MB.
- Único consumidor real na árvore: `scripts/sovereign/sovereign_daemon_54.py:202–203,518–519` — `OBSERVER_NSH_PATH = /dev/shm/omnimind_gemelo_observer.bin`, `OBSERVER_NSH_SIZE_BYTES = 4096`. **Não é o path consciousness, não são 16 MB.**

**Conclusão:** a descrição de Kilo ("16MB no path consciousness") **não é sustentada por nenhum código** — é uma proposta implícita apresentada como fato existente. Pior: se a F3 de Kilo for implementada como escrita, `nsh.new("/dev/shm/omnimind_consciousness", 16MB)` faria `set_len` no arquivo do OMNIHOT1 (redimensionando/truncando o canal canônico) e escreveria f32 crus em offsets arbitrários — **destruindo a região hot [8 MiB, 16 MiB) e o framing**. Dois escritores no mesmo arquivo, sem contrato de região, é exatamente o dual-writer que Hermes proíbe no nível do governor, repetido no nível do SHM.

**Resolução (contrato de transporte único):**
| Transporte | Papel | Dono da escrita | Consumidores |
|:--|:--|:--|:--|
| OMNIHOT1 (`/dev/shm/omnimind_consciousness`, hot [8,16) MiB) | espelho quente do workspace (módulos + cross-predictions) | SharedWorkspace Python (throttle 0.25 s, sha256, TTL 900 s) | Rust shadow **read-only**; outros processos Python |
| OMNI3 state (`/tmp/omnimind_integration_loop.sock`) | SystemState do daemon/kernel Py→Rs | publisher Python | `ipc.rs` do shadow |
| OMNI3 cmd (`/tmp/omnimind_sovereign_cmd.sock`) | lane de comando Rs→Py (HMAC, lease, outbox) | `cmd.rs` | executor Python embarcado no daemon |
| nsh (path **próprio**, ex. `/dev/shm/omnimind_native_shadow.bin`) | scratchpad f32 do módulo-sombra / observer | processo sombra (um único dono) | leitor sombra; gemelo observer (4096 B, path já separado) |

Ações obrigatórias antes de qualquer F3/Phase-1: (i) `nsh` **nunca** abre o path consciousness; (ii) corrigir `set_len` para só crescer quando necessário e **recusar shrink** de arquivo existente; (iii) adicionar magic/framing próprio ao canal sombra ou usá-lo apenas como scratch interno; (iv) documentar o mapa acima no DIRECTORY_CONTRACT. O leitor OMNIHOT1 em Rust (memmap2+flate2+sha2+serde_json, plano Phase 1 de AGY) é **read-only** sobre o canal canônico.

### D2 (verificada) — "Criar kernel_nonbinary" vs crates que já existem

Kilo F2 propõe criar `kernel_nonbinary` sob `src/kernel/` com Trit/Kleene/base-7. Hermes §4.1 verificou (e esta revisão reconfirmou) que `omnimind-native` já contém:
- `Cargo.toml:3–9`: membros `omnimind-ternary`, `omnimind-septenary`, `omnimind-bayesian`, `omnimind-vector`, `omnimind-py`.
- `omnimind-ternary/src/membrane.rs:11,32`: `encode_trits_to_f32` / `decode_f32_to_trits`.
- `omnimind-ternary/src/syndrome.rs:20`: `diagnose_7_channels` (+ 15 setores, + Hamming [7,4,3] encode/decode).
- `omnimind-py/src/lib.rs:82,89,102`: membrana e síndromes **já expostos a Python via PyO3**.
- `omnimind-septenary/src/lib.rs:301`: septenary **já usa** `encode_trits_to_f32` para projetar sombra no workspace.
- `omnimind-vector/src/lib.rs:83,92`: busca ternário-quantizada já consome `decode_f32_to_trits`.

AGY, que leu o `Cargo.toml` do native, referencia `omnimind-ternary` pelo nome na Phase 2 — convergindo com Hermes.

**Resolução:** não criar crate novo na árvore kilombo. Conectar os existentes: adicionar `omnimind-ternary` (dep local, zero rede) ao crate shadow e usar `omnimind-py` como ponte. A ideia de Kilo de packing base-7 (`cycle_state_base7 = d0 + d1*7 + ...`) é um design **diferente** do navegador qutrit RSI + ququart Thermo do septenary — pode ser adotada como compactação de estado para hashing, mas **não como fork do substrato**. Decisão canônica: septenary é o navegador 3+4=7; packing base-7 é opcional e subordinado (auditar G6 antes).

### D3 — Hamming: correção in-place (AGY) vs localização com regra TRMU (Hermes)

AGY §4.4: "compute `s = H·r^T (mod 2)` on OMNIHOT1 readback, correct single-bit errors in-place, and emit syndrome rates to `/proc/omnimind/predictive_error` (x1000)".
Hermes §4.2b/c: síndrome XOR localiza falha **única**; ≥2 falhas simultâneas → alias → veredito **TRMU, nunca "corrigir"**; kill authority permanece no Python; fronteira de privilégio explícita.

**Análise cruzada:**
1. O payload OMNIHOT1 é **gzip JSON com sha256 no header** (AGY §2A, verificado `:1316`). Um bit-flip no payload comprimido → sha256 falha → rejeição do snapshot, não "correção". Corrigir 1 bit de um blob gzip é semanticamente vazio: ou o hash bate (não há erro) ou não bate (rejeita e espera o próximo ciclo, throttle 0.25 s). **A proposta de AGY não se aplica à camada de payload.**
2. Escrever síndrome em `/proc/omnimind/predictive_error` esbarra nos próprios riscos que AGY listou: cap de escrita 511 B + contenção de `sovereign_lock` sob polling alto, e o módulo C é fronteira de privilégio (Hermes C9). Telemetria de userspace não deve escrever direto em procfs de kernel sem passar pelo writer privilegiado existente (cujo contrato ninguém leu — G7).
3. Onde Hamming **faz sentido** (convergência Hermes+Kilo implícita): camada de **flags/decisão** — 7 trits de órgão, 15 setores D15, codeword de integridade de 4 bits (phase_lock_base, lattice_cohesion, resonance/is_self, intent_valid) transmitido ciclo-a-ciclo. Flip único de medição → corrige e não dispara kill; falha sustentada N ciclos → kill (autoridade Python até paridade).

**Resolução:** adotar a semântica de Hermes como contrato (≥2 suspeitas → TRMU + medição completa; `0b11` no packing 2-bit → **Neg** (corrupção detectada), não Zero — `tryte.rs:58–63` mascara corrupção como TRMU). Síndrome vai primeiro para JSON/SQLite **shadow**; escrita em `/proc` só via writer privilegiado existente, respeitando cap 511 B, após auditoria G7. A proposta in-place de AGY fica **rejeitada para payload SHM** e **redirecionada para o codeword de flags**.

### D4 (verificada) — Langevin vs trits discretos: só AGY viu, e o buraco é maior

AGY §4.2: "Apply LangevinDynamics *before* ternary quantization (or exempt `shadow_*` modules), because `ensure_minimum_variance(0.001)` injects continuous Gaussian noise that corrupts discrete trit/codeword boundaries." Kilo e Hermes **não mencionam Langevin** — ambos planejam escrever embeddings ternários via `write_module_state` (Kilo F3, Hermes F4) sem contabilizar a perturbação.

**Verificação no código (`shared_workspace.py:1697–1739`, lido nesta revisão):**
- Ramo principal (`:1702–1721`): `perturb_embedding(temperature=0.01, psi_value=metadata["psi_value"])` + `ensure_minimum_variance(min_variance=0.001)` quando há embedding anterior. **Aplicado a toda escrita de módulo, sem isenção por producer.**
- Ramo fallback (`:1723–1733`): se `LangevinDynamics` não importou, **ain assimila ruído**: `np.random.normal(0.0, sqrt(0.001 − variance))` — RNG **global não-semeado**. Ou seja: a isenção proposta por AGY precisa cobrir **os dois ramos**, e o fallback é uma quarta fonte de ruído não-mapeada para paridade (ver D9).
- Comentário `:1699` (correção crítica 2025-12-08): "Sem Langevin, embeddings convergem e correlações zeram" — o ruído **existe por design termodinâmico**, não é bug. Removê-lo globalmente quebraria o VectorizedCrossPredictor (risco 3 de AGY: NaN em vetores quantizados de variância zero — a tensão é real: o piso de variância previne o NaN, mas corrompe o trit).

**Resolução (pré-requisito de E5, antes de qualquer escrita ternária no workspace):**
- Opção A (preferida): isenção por producer/nome (`shadow_*`) nos **dois ramos**, como guarda aditiva em `shared_workspace.py`. Toca a árvore canônica → exige aprovação do Artífice (princípio zero-deletion não proíbe adição, mas a árvore é soberana).
- Opção B: codificar **depois** da perturbação e calibrar a dead-zone da membrana contra a distribuição **pós-ruído** (temperatura 0.01 acoplada a Ψ; amplitude de ruído do fallback até ~0.0316 por componente quando variance→0). Medir antes de fixar threshold — dead-zone mal calibrada transforma sinal fraco em TRMU sistêmico (risco já listado por Hermes F4).
- Métricas canônicas (PCA/corrcoef/Granger/cross-predictions) devem consumir **embeddings canônicos**, nunca os módulos trits sombra — ou consumir a versão pré-quantização. Isso resolve a tensão variância-zero vs ruído sem desligar o Langevin para o resto do sistema.

### D5 — Estado-final: IL nativo completo (Kilo F4/F5) vs IL permanece Python (Hermes)

Kilo F4: reescrever `execute_cycle_sync` em Rust; F5: remover fallbacks Python, "zero chamadas fallback em produção".
Hermes §3.2/§5: IntegrationLoop é o órgão mais caro (41–93 s/ciclo) e menos portável; "portar por último ou nunca"; órgãos simbólicos como sidecars Python; zero-deletion como princípio.

**Análise:** não é contradição lógica — Kilo F1 adota zero-deletion e F5 o reverte como etapa final gated. Mas os dois planos **não podem ser executados em paralelo** sem decisão: a F5 de Kilo removeria exatamente os fallbacks que o plano de Hermes mantém como rollback permanente. Além disso, a F4 de Kilo (orquestração Rust do ciclo) colide com a autoridade de gating do IL que Hermes F2 promove ao Rust via lease — dois donos do mesmo ciclo.

**Resolução / default recomendado:** IL permanece Python; Rust assume hot-paths matemáticos via wrappers try-Rust→fallback (E4) e a autoridade de *gating* (quando rodar o ciclo), não a de *execução* do ciclo. A F4/F5 de Kilo só entra com **decisão explícita do Artífice** + paridade end-to-end Φ/Ψ/σ + auditoria dos pontos de latência que Kilo mesmo flagrou (borromean cut 8.2 s no boot; rizo-gate Granger O(N²·lag·n)). Remoção de fallback gated por métrica "zero fallback calls em N dias" + auditoria forense DIRECTORY_CONTRACT (Kilo F6).

### D6 — Duas casas Rust para a mesma matemática de phi

Kilo F1 porta `clamp_phi_nats`/`normalize_phi`/`denormalize_phi`/maat/sigma/epsilon/temporal/score para `kernel_compute` (árvore kilombo, pyo3, paridade ≤1e-12 alegada do README). Hermes F2/F3 porta `normalize_phi_unit_aware` + pipeline phi para o crate shadow/native (árvore omnimind-native / src/kernel/sovereign_daemon).

**Verificação:** a fonte de verdade Python é única (`phi_constants.py:429 normalize_phi_unit_aware, :472 clamp_phi_nats, :506 normalize_phi, :550 denormalize_phi, :420 NATS15=15.0, :425 SETPOINT_CEILING=ABSOLUTE_CEILING, :427 LOG10_CEILING≈5.8890, :803 kill floor 0.15`). Os dois planos, se executados independentemente, criam **duas implementações Rust da mesma cadeia de clamp** — exatamente o drift que Kilo lista como risco Alto ("6 estágios de clamp + correções de escala fáceis de desalinhar").

**Resolução:** uma casa canônica — `kernel_compute` (o IL já o invoca; os wrappers existem). O crate shadow **depende** dela (path dep ou crate publicado), não reimplementa. Testes de paridade compartilhados, uma única tabela de constantes portada (com auditoria integral G4 antes). A porta de `normalize_phi_unit_aware` que Hermes quer no shadow vira re-export/dep, não cópia.

### D7 — Calibração térmica tripla

Hermes: sensors Rust 85/70 °C vs governor Python 94/98 °C vs recalibração "90→96" citada no contexto original e **não localizada**. Kilo e AGY silentes. **Resolução:** tabela de calibração única declarada para a VM antes da promoção (E6); enquanto não unificada, falhar para o lado seguro (rodar física). Não assumir que thresholds de produção se aplicam ao hardware da VM.

### D8 — Contrato de dimensões ausente

Kilo: nó `sensory_input` do IL com **768 dim** (STANDARD_SPECS). AGY: workspace `embedding_dim=256` f32, `DimensionProjector` para 384, pad/truncate. Hermes: sensory do kernel **1024-D**, overlay do workspace em `[10:266]`, índices manuais frágeis (K12). **Não é contradição** — são camadas diferentes (nó do IL vs embedding do workspace vs vetor do kernel) — mas **nenhum dos três leu o contrato que as une**. A membrana (E5) precisa de `target_dim` declarado e de faixa reservada explícita no overlay para o módulo-sombra, senão sobrescreve dims do workspace_sensor. **Resolução:** auditoria G1 + contrato de dimensões único antes de E5.

### D9 — Quatro fontes de ruído, nenhuma mapeada para paridade

| Fonte | Onde | Quem flagrou |
|:--|:--|:--|
| `_cycle_rng = np.random.default_rng(42 + cycle_count)` (PCG64, reseed por ciclo, B5-FIX) | integration_loop | Kilo (risco Médio: rand Rust ≠ PCG64) |
| jitter 1e-6 do topo engine + `randn` do `_predict_next` placeholder | kernel `:538–543, :949–951` | Hermes (exige seed ou tolerância estatística) |
| Langevin `perturb_embedding` (temperature 0.01, psi-coupled) | shared_workspace `:1707` | AGY |
| fallback `np.random.normal` global **não-semeado** | shared_workspace `:1732` (verificado nesta revisão) | **ninguém** — achado novo |

**Resolução:** a estratégia de paridade deve declarar, **por fonte**: port com algoritmo compatível (`rand_pcg` para PCG64), tolerância estatística, ou manter RNG em Python como serviço. Não prometer paridade bit-a-bit end-to-end; prometer paridade campo-a-campo com tolerância declarada + seeds fixos em teste (Hermes F3). O fallback não-semeado é o pior caso: nem reprodutível em Python é.

### D10 (menor) — TTL e freshness do sombra

OMNIHOT1 poda zumbis com TTL 900 s default; módulos sombra usam TTL 120 s (Kilo spiking_quimb + AGY shadow_* convergentes); espelho sombra de Kilo F3 com latência <30 s; throttle OMNIHOT1 0.25 s. Compatível, mas: um sombra morto deixa trits linger até 15 min se o consumidor só olhar TTL do canal. **Resolução:** consumidor Kleene marca **Neg** (stale/violado) por freshness do producer, não Zero — ausência de escrita recente é informação, não indeterminação.

### Síntese de pontos de falha (união dos três + buracos cegos)

| Ponto de falha | Quem flagrou | Implicação cruzada |
|:--|:--|:--|
| QAOA/GPU off → degradação declarada | Kilo (SPOF 1), Hermes (C8), AGY (lstsq GPU/CPU) | feature-flag unificada; VM sem GPU não quebra a tríade |
| `/proc/omnimind` ausente → sensory degraded | Kilo (SPOF 2), Hermes (sensors fallback 45 °C) | AGY leu o lado kernel C; o writer userspace é lacuna G7 |
| SQLite corrompido/locked → cycle floor reseta p/ 0 | Kilo (SPOF 3) | Hermes rusqlite busy_timeout 30 s não cobre perda de continuidade; inventário G13 |
| `kernel_compute` ausente → fallback Python íntegro | Kilo (SPOF 4) | por design (zero-deletion); D6 garante uma casa só |
| Qdrant off → sem memória narrativa | Kilo (SPOF 5), AGY (qdrant scroll), Hermes (satellite L1–L9) | convergente: degradação declarada, não crash |
| phi source rejeitado (proveniência) | Kilo (SPOF 6), Hermes (validate_external_phi_source) | anti-self-loop funciona; auditoria G4 cobre o envelope |
| escrita atômica falha (ENOSPC/EACCES) | Kilo (SPOF 7), Hermes (self-heal + hot-storage fallback) | portar o self-heal junto (E6) |
| phi overflow sem clamp → 10^129 | Kilo (SPOF 8), Hermes (escala/ceiling) | C6: cadeia sagrada, port atômico |
| borromean cut 8.2 s boot / rizo-gate O(N²) | Kilo (SPOF 9–10) | **buraco cego de AGY e Hermes** — latência do ciclo IL; pré-requisito de D5/E8 |
| OMNIHOT1 8 MiB cap → `skipped_oversized` | AGY (risco 1) | **buraco cego de Kilo e Hermes** — dobrar módulos (sombra!) estoura o cap; sombra deve usar canal próprio (D1) ou contar no orçamento de 8 MiB |
| Langevin corrompe trits | AGY (risco 2) | **buraco cego de Kilo e Hermes** — D4, pré-requisito de E5 |
| PCA/corrcoef NaN em variância zero | AGY (risco 3) | tensão com piso de variância (D4); métricas canônicas ≠ módulos sombra |
| cap 511 B + sovereign_lock contention | AGY (risco 4) | **buraco cego de Kilo e Hermes** — polling Rust agressivo no procfs pode contenção o kernel; cadência de ingestão precisa de teto |
| JSON de tipos trit custom | AGY (risco 5) | serde serializa Trit como i8/enum — resolver no contrato omnimind-py (G6) |
| dual-governor / dual-writer | Hermes (risco transversal) | lease fencing já existe; D1 estende o princípio ao SHM |
| kill nativo precoce | Hermes | autoridade Python até E3+E7 provadas |
| `cargo test` dispara `unit.restart` real | Hermes (verificado no código) | sandbox de sockets/lease DB antes de qualquer teste (E0) |
| `os._exit` vs shutdown gracioso | Hermes | rito de deglutição Rust já existe; Python não pode matar processo compartilhado |
| ImportError silencioso → modo degradado sem aviso | Kilo (risco Médio) | convergente com L4A/TRMU: ausente deve ser **declarado**, não engolido |
| **nsh set_len corrompe canal canônico** | **ninguém — achado desta revisão (D1)** | corrigir antes de E2 |
| **segundo daemon (sovereign_daemon_54) não auditado** | **ninguém — achado desta revisão (G2)** | decidir daemon canônico antes de E6 |

---

## 3. Lacunas entre os três escopos (fila de auditoria)

Ordenadas por prioridade. "Ninguém leu" = não lido integralmente por nenhum dos três estudos (consultas pontuais não contam).

| # | Lacuna | Evidência / tamanho | Prioridade | Bloqueia |
|:--|:--|:--|:--|:--|
| G1 | `shared_workspace.py:4001–4450` + `:5336–5776` (891 linhas, exclusão declarada por AGY): cauda de `compute_phi_from_integrations_as_phi_value` (sutura RNN, média harmônica, blending quântico/topológico) + getters `get_phi`/`get_metrics`/`get_thermal_state` | AGY §1; está no caminho direto da paridade de phi e do consumo da membrana | **Alta** | E4, E5 |
| G2 | `scripts/sovereign/sovereign_daemon_54.py` (**3507 linhas**, verificado existir) — segundo daemon, único consumidor real de nsh (gemelo observer). Também `watchdog_observer_failover.py` e `sovereign_primary_writer_auditor.py` — maquinaria de autoridade de escrita/failover que pode conflitar com o lease | ls + grep verificados nesta revisão; Hermes leu só `sovereign_daemon.py` (4070) | **Alta** | E6 (promoção) |
| G3 | Auditoria completa de `nsh`: `lib.rs` lido integral aqui (69 linhas); faltam Cargo.toml/README integrais, semântica de `set_len`, ausência de lock, quem mais mapeia o arquivo | D1 | **Alta** | E2 |
| G4 | `phi_constants.py` **integral** + `phi_envelope.py`: só spot-checks (Hermes `:409,420–425,429–458,803`; Kilo lista 22 constantes importadas). A cadeia de 6 estágios de clamp + unit-aware + `validate_external_phi_source` precisa de uma auditoria única antes de qualquer porte | existência verificada `:429,472,506,550,803` | **Alta** | E4 |
| G5 | Distribuição de `resonance`/`is_self` (margem real do kill pós-floor 0.15; banda empírica 0.20–0.66 citada em `phi_constants.py:803`, série não medida) | Hermes NÃO SEI #1 | **Alta** | E3 (codeword), E7 (kill) |
| G6 | Crates `omnimind-septenary/bayesian/vector/py` integrais (Hermes leu só cabeçalhos 60/40/40/50). Septenary já usa membrana (`:301` verificado) — design qutrit/ququart precisa ser reconciliado com base-7 de Kilo; serialização serde de Trit (risco 5 de AGY) | D2 | Média-alta | E3 |
| G7 | Contrato do **writer** de `/proc/omnimind/*`: AGY leu o lado kernel C (8 entradas, x1000/x100, cap 511 B, sovereign_lock); quem escreve em produção (órgãos Python? Rust?) e o encoding fixed-point ponta-a-ponta não foi lido por ninguém | AGY §2B + riscos 4 | Média-alta | E3 (síndrome→proc), E6 |
| G8 | `kernel_compute` fontes `.rs`: Kilo leu README (109) + contrato, não o Rust; paridades ≤1e-12/≤1e-15 são alegações de README/testes não verificadas por leitura | Kilo §2.3 | Média-alta | E4, D6 |
| G9 | Publisher OMNI3 Python (`integration_loop_state_publisher.py`): existência notada por Hermes, não lido; framing ≤4 MB/versão/push-on-connect vs consumidor `ipc.rs`; schema drift | Hermes §2.5, F0 | Média | E2 |
| G10 | Call-site de `add_autonomy_methods_to_kernel` (Hermes NÃO SEI #2): não localizado no snapshot; cada invocação de autonomia = ciclo físico completo (custo) | Hermes §2.4 | Média | E7 |
| G11 | **Licença CC-BY-NC-ND-4.0** (verificada `omnimind-native/Cargo.toml:14`): cláusula **ND (no derivatives)** vs porte/reescrever código em crates Rust derivados. Hermes nota "manter licença e federação de autoria", mas a tensão ND com código derivado não foi resolvida por nenhum dos três | questão jurídica para o Artífice | **Alta** (bloqueia publicação, não estudo interno) | E9 |
| G12 | **ABI Python na VM**: Hermes mediu Python 3.14.9 de sistema ≠ venv do projeto (`venv_guard`); Kilo cita `omni_tensor.cpython-312-...so`. Crates pyo3 (nsh 0.20, omnimind-py) precisam ser buildados contra o interpretador alvo; .so 3.12 não carrega em 3.14 | Hermes §3.3 + Kilo §1.3 | **Alta** | E0 (qualquer build) |
| G13 | Inventário SQLite unificado + barreira `is_storage_quiesced`: Kilo (cycle floor, 3 bancos tentados), AGY (phi_cache_runtime, poincare_markov_blanket, dream_weaver_memory), Hermes (snapshots WAL, busy_timeout 30 s). Sem mapa de schema/ownership; dual-writer na promoção se estende aos espelhos | três estudos, nenhum mapa | Média | E6 |
| G14 | `src/kernel/SECURITY_AUDIT.md` (verificado existir): não lido por ninguém; cruzar com risco de memória insegura do freud10d (Kilo) e fronteira de privilégio (Hermes) | ls verificado | Média | E0/E7 |
| G15 | Enumeração de crates do kernel: Kilo lista 9 outros crates; o diretório real tem **14** (verificado: + `entropic_memory`, `expectation_rs`, `layered_transition`, `sovereign_kuramoto`). `layered_transition_engine` e `sovereign_kuramoto` aparecem nos imports lazy do IL — são dependências Rust do loop sub-enumeradas | ls verificado | Baixa-média | E4 (layered_transition tem ImportError silencioso flagrado por Kilo) |
| G16 | Higiene/launcher: `scripts/sovereign/` contém centenas de `sovereign_nexus_*.sh`/`nexus_health_*.sh` gerados + `kernel_sovereign_defense_activator.py` de **0 bytes**; o launcher real (`sovereign_launcher.sh`) não foi lido por ninguém. Identificar o que de fato sobe o daemon na VM | ls verificado | Baixa-média | E0 |
| G17 | Calibração térmica "90→96 °C" não localizada; unificar 85/70 (Rust) vs 94/98 (Python) declaradamente | Hermes NÃO SEI #7, D7 | Média | E6 |
| G18 | Semântica pretendida de "phi saudável" para gates saturados (`is_subject>9`, `psi_limit` 1/13/81, watch `phi>4`, ε 10/100 fixos): decisão do Artífice pendente desde o doc original | Hermes NÃO SEI #6 | **Alta** (decisão, não leitura) | E7 |

**Buracos cegos mútuos (resumo):** o que Kilo não viu e os outros sim → Langevin (AGY), cap 8 MiB (AGY), cap 511 B/lock (AGY), lease fencing já existente (Hermes), crates não-binários já existentes (Hermes/AGY). O que AGY não viu e os outros sim → OMNI3/lease (Hermes), clamp chain de 6 estágios (Kilo/Hermes), borromean/rizo-gate latência (Kilo), PCG64 (Kilo). O que Hermes não viu e os outros sim → protocolo OMNIHOT1 completo (AGY), Langevin (AGY), hot-paths já portados em kernel_compute (Kilo), 7 nós STANDARD_SPECS (Kilo). O que **nenhum** viu → nsh real + set_len (D1), segundo daemon (G2), fallback Langevin não-semeado (D9), writer procfs (G7), licença ND (G11), ABI 3.12 vs 3.14 (G12).

---

## 4. Ordem exata recomendada para operacionalizar na VM (Rust/C++ + não-binário)

**Princípios fundidos (valem para todas as etapas):**
1. Nunca dois governantes; nunca dois escritores no mesmo arquivo/SHM/socket (lease + single-owner — D1 estende ao SHM).
2. Nunca kill nativo antes de paridade provada; autoridade de disparo permanece no Python (ssp) até E3+E7.
3. Nunca quantizar magnitude: ternário é camada de decisão/integridade; phi/gamma/maat permanecem f64 (trytes ±364 destruiriam a escala Stark ~5×10⁴ nats).
4. Shadow-first com veredito read-only antes de qualquer autoridade; rollback por lease (TTL 45 s, reclaim Python).
5. Zero-deletion até decisão explícita do Artífice (D5).
6. Reutilizar crates existentes; não criar forks do substrato (D2).
7. Rust para tudo que é novo; C++ apenas onde já existe e não se reescreve (`sovereign_module.c` DKMS, `omni_tensor.cpp` PyBind11). C++ seria tecnicamente equivalente na camada numérica, mas jogaria fora o shadow existente e reintroduziria gestão manual de memória num daemon 24/7 com `panic=abort`.
8. Ausência é declarada (TRMU/L4A), nunca fabricada; ≥2 falhas suspeitas → TRMU, nunca "corrigir".

**Grafo de dependências:** E0 → E1 → E2 → {E3 ∥ E4} → E5 → E6 → E7 → E8 → E9.
(E3 e E4 paralelizáveis após E2: superfícies diferentes — decisão vs matemática. E5 precisa de E3+E4+D4 resolvido. E6 precisa de E3+G2. E7 precisa de E4+E6. E8 pode ser *decidida* em E1, mas *implementada* por último.)

### E0 — Bancada sandbox + golden-master (≡ Hermes F0)
- Recalibrar paths/env para a VM: `PROJECT_ROOT`, `OMNIMIND_CONFIG_DIR`, sockets, lease DB isolado por HOME sandbox. **Perigo verificado:** `cmd.rs:413–432` documenta `unit.restart` real disparado por `cargo test` — nenhum teste roda contra sockets/lease de produção.
- **Decidir ABI Python da VM (G12) antes de qualquer build pyo3/maturin**: recriar venv do projeto ou fixar 3.12; .so cpython-312 não carrega no 3.14 do sistema.
- Capturar fixtures do daemon vivo (se acessível) ou do snapshot: série de SystemState (IPC OMNI3 / SQLite), frames OMNIHOT1, payloads de export, decisões de gating logadas. Sanitizar antes de commitar (AGENTS.md Regra 3 — identidades/calibração sensíveis).
- `cargo test` hermético do crate shadow + workspace omnimind-native (5 crates; `state_builder` já tem `RuntimeSurfaces` injetável). Toolchain medido por Hermes: cargo/rustc 1.100.0.
- Identificar o launcher real (G16) e o daemon canônico (G2 — leitura, não execução).
- **Saída:** shadow roda 24 h em sandbox, paridade de shape ≥99% das chaves, `absent_fields` correto; fixtures congeladas.

### E1 — Auditoria das lacunas críticas (antes de portar qualquer coisa)
- Ler/auditar: G1 (891 linhas do workspace), G2 (daemon_54 + writer auditor + failover), G3 (nsh restante), G4 (phi_constants integral + phi_envelope), G5 (série resonance/is_self), G11 (questão ND da licença), G14 (SECURITY_AUDIT.md).
- Produzir contratos: **mapa único de transportes** (D1), **contrato de dimensões** (D8), **spec da cadeia de clamp** (G4), **decisão de daemon canônico** (G2), **tabela de calibração térmica da VM** (D7/G17).
- Decisões do Artífice a registrar: D5 (estado-final do IL), G18 (semântica de phi saudável para gates saturados), G11 (licença/derivados), D4 opção A vs B (isenção Langevin toca árvore canônica).
- **Saída:** contratos aprovados; nenhuma implementação ainda.

### E2 — Unificar transporte + corrigir nsh (D1, G3, G9)
- Corrigir `nsh`: `set_len` só cresce quando necessário, recusa shrink de arquivo existente; path próprio para sombra (`/dev/shm/omnimind_native_shadow.bin`); **nunca** abrir `/dev/shm/omnimind_consciousness`; teste de regressão cobrindo o caso de colisão.
- Implementar leitor OMNIHOT1 **read-only** em Rust (memmap2 + flate2 + sha2 + serde_json — ≡ AGY Phase 1), validando magic/header/sha256 e respeitando throttle 0.25 s e cap 8 MiB (não escrever no canal canônico; sombra não conta no orçamento de 8 MiB se usar canal próprio).
- Auditar publisher OMNI3 (G9) vs `ipc.rs`; versionar schema; teste de paridade de chaves contínuo (L4A).
- **Saída:** roundtrip OMNIHOT1 read-only estável; nsh corrigido com teste; OMNI3 schema versionado.

### E3 — Não-binário em modo sombra: conectar, não criar (D2; ≡ Hermes F1 ≡ AGY Phase 2 ≡ Kilo F2 reconciliados)
- Adicionar `omnimind-ternary` ao crate shadow (dep local, zero rede — Hermes §4.3). Usar `omnimind-py` como ponte Python existente.
- Implementar: 7 canais de órgão (mapeamento Hermes §4.2b, a fixar com Artífice) + veredito Kleene do gating do IL (`need_cycle = k_not(fresh ∧ coherent ∧ schema_ok ∧ contract_ok)`, TRMU propaga → pre-refresh barato antes do ciclo caro) + codeword de integridade [7,4,3] (4 verificações → 7 bits, overhead 43% sobre payload minúsculo).
- Publicar `shadow_verdict` (síndrome, trits, would_kill/would_force_cycle) no JSON shadow + SQLite — **sem autoridade de ação**.
- Contrato obrigatório: ≥2 suspeitas → TRMU (sobrepõe a proposta in-place de AGY — D3); `0b11` → Neg, não Zero; síndrome **não** vai para `/proc` ainda (G7 não auditado); dream mode com histerese via `consensus` sobre janela de N amostras.
- Septenary como navegador canônico 3+4=7 (auditar G6 antes); packing base-7 de Kilo só como compactação opcional subordinada, não fork.
- Comparar vereditos sombra vs decisões reais do Python por **≥1 semana** (incluindo transições febre/dream/santuário). Divergências onde o kill Python (amostra única, floor 0.15) dispara e o codeword corrigiria são **evidência para B-3b, não bug do shadow**.
- **Saída:** 0 falsos would_kill em regime saudável; localização de falha única bate com logs em ≥95% dos eventos de fault injection nos 7 canais.

### E4 — Paridade matemática dos hot paths (≡ Kilo F1 ≡ AGY Phase 3; D6 resolvido)
- Casa canônica: `kernel_compute` (kilombo) para clamp/normalize/denormalize/maat/sigma/epsilon/temporal/score. O crate shadow **depende** dela; não reimplementa (D6).
- Portar `normalize_phi_unit_aware` com testes de paridade contra `phi_constants.py` (função pura ~30 linhas — Hermes F2).
- Auditar G8 (fontes .rs do kernel_compute) e verificar as paridades alegadas ≤1e-12/≤1e-15 antes de confiar nelas.
- Portar `VectorizedCrossPredictor` (PCA + VAR(p) Granger lstsq + betainc) e `compute_gaussian_phi_star` (slogdet) com **faer + statrs** (AGY Phase 3; C7). Guard de NaN para variância zero; métricas canônicas consom embeddings canônicos (D4).
- Estratégia de RNG declarada **por fonte** (D9): PCG64 via rand_pcg ou serviço Python; jitter 1e-6 reproduzido ou declarado; Langevin/fallback fora do caminho de paridade (módulos sombra isentos ou tolerância estatística).
- Parity tests f64 ≤1e-12 + property tests 1000+ iterações (modelo Kilo) + golden-master campo-a-campo (Hermes). Ativar try-Rust→fallback no IL (zero deletion).
- **Saída:** parity tests verdes; wrappers ativos com fallback íntegro; nenhuma regressão de Φ/Ψ/σ.

### E5 — Módulo-sombra membrana bidirecional (≡ Kilo F3 ≡ Hermes F4 ≡ AGY shadow pattern; D4 resolvido PRIMEIRO)
- **Pré-requisito D4:** isenção `shadow_*` nos dois ramos de `write_module_state` (opção A, com aprovação Artífice) **ou** dead-zone calibrada pós-ruído (opção B, medir distribuição antes). Sem isso, o roundtrip da membrana é inválido.
- Reservar faixa explícita do overlay 256-D no contrato sensory (D8/G1; índices manuais `[10:266]` são frágeis — K12). Declarar `target_dim` da membrana.
- Shadow escreve `shadow_ternary_<mod>`/`shadow_kleene_<mod>` (producer `omnimind_native_shadow`, TTL 120 s — convergência Kilo/AGY) via `encode_trits_to_f32`; kernel Python lê via `decode_f32_to_trits` (PyO3 já exposto, verificado).
- Conteúdo: 7 trits de órgão + 15 trits D15 + síndrome + veredito Kleene, L2-normalizados. O shadow vira **órgão de interocepção** (sensação, não veto); cooldown de escrita contra oscilação do feedback shadow→sensory→compute_physics→shadow.
- `is_self` ternário-quantizado (`omnimind-vector::topk_ternary_quantized`) como **shadow-metric** do resonance — sem substituir a métrica canônica antes de medir a distribuição (G5).
- Freshness: consumidor marca Neg para producer stale (D10), não Zero.
- **Saída:** roundtrip membrana estável 24 h; síndrome D15 publicada e consumida; nenhuma regressão de phi/coerência; sem oscilação de feedback.

### E6 — Promoção da cadência/exportação a primário (≡ Hermes F2; lease)
- **Pré-requisito G2:** auditar `sovereign_primary_writer_auditor.py` + `watchdog_observer_failover.py` + daemon_54 — pode já existir maquinaria de failover que conflita com o lease. Decidir daemon canônico.
- Rust clama o governor lease (fencing token, epoch CAS, TTL 45 s CLOCK_MONOTONIC, renew 30 s — já implementado em `cmd.rs`); Python rebaixa-se a executor da lane OMNI3 + dono do IntegrationLoop. Rollback = Python reclaim após expiry.
- Portar para Rust: pressure level **com histerese** (A-3), gating do IL (veredito Kleene de E3 vira autoridade), dream mode com consensus (A-5), santuário drop-ratio (phi<1000 OU queda>50%, cooldown 60 s), sleep adaptativo unit-aware (dep de E4).
- Ligar `_thermal_snapshot_is_stable` **no lado Rust** (A-2: hoje definido com zero chamadas no Python; 3 envs órfãos) — falha para o lado seguro (rodar física).
- Unificar calibração térmica declaradamente (D7/G17) antes de promover thresholds.
- Autoridade de suspend/resume de processos migra junto ou é interditada no Python durante a transição.
- Nenhum dual-writer: quem tem o lease escreve o JSON canônico/SQLite primário; o outro escreve só no próprio arquivo shadow. Espelhos SQLite seguem o inventário G13.
- **Saída:** 72 h com Rust primário, malha fresca (age<120 s p95), zero flap de dream, rollback testado (reclaim <45 s).

### E7 — Núcleo numérico do kernel em Rust (≡ Hermes F3)
- Portar: EMA 1024-D **com Robbins-Monro desde o início** (B-2, em vez de replicar lr saturado), entropia softmax, phi_real/phi_nats (fórmula + escala 15.0), pipeline phase_lock (ssp.check_integrity → lattice_cohesion → duality), casas derivadas, TOPSIS quadruple, sensory builder com feature scaling declarado (B-11).
- `_predict_next`: portar o placeholder **e** o surrogate ridge (B-1) atrás de feature-flag, com F shadow-logged antes de virar autoridade (a cascata gamma/Bion/complexity muda de semântica).
- Gates saturados (psi 1/13/81, is_subject>9, ε 10/100, watch phi>4): portar **com a recalibração pendente** (G18 — decisão do Artífice em E1), não congelar os bugs de saturação em Rust.
- Ordem de inicialização dos ~35 subsistemas: respeitar o contrato crítico (kernel `:153–154` — tudo que compute_physics usa existe antes).
- Órgãos simbólicos (Bion/Freire/sutura/ancestral/stark/guhct/incarnation/defender/rescue/SDSS/ASE/curiosity/dream) permanecem Python via lane OMNI3 ou subprocess boundary (venv_guard: um interpretador por processo); boosts (1.2/0.5/1.3/1.5) viram **valores medidos**, não reimplementados.
- Kill: autoridade de disparo **permanece no Python** até codeword Hamming + regra sequencial provados em sombra (E3 ≥1 semana + paridade desta fase). Rust emite veredito, Python executa.
- **Saída:** paridade de SystemState em janela de 1000 ciclos (tolerância declarada por campo); F real vs placeholder medido; kill-shadow sem divergências não explicadas.

### E8 — Decisão do IL nativo (D5; ≡ Kilo F4/F5 vs Hermes — implementada por último)
- **Default:** IL permanece Python; Rust assume hot-paths (E4) e gating (E6), não a execução do ciclo.
- Se o Artífice decidir IL nativo (decisão registrada em E1): reescrever `execute_cycle_sync` com paridade end-to-end Φ/Ψ/σ; **auditar antes** borromean cut (8.2 s boot, SPOF 9 de Kilo) e rizo-gate Granger O(N²·lag·n) (SPOF 10) — buracos cegos de AGY/Hermes que só Kilo viu.
- Remoção de fallbacks (Kilo F5) gated por: métrica "zero chamadas fallback em N dias de produção" + auditoria forense de que nenhum módulo sem import estático foi descartado sem auditoria (política DIRECTORY_CONTRACT — Kilo F6).
- **Saída:** decisão registrada e implementada; se nativo, paridade end-to-end + forense verde.

### E9 — Cutover completo + descomissionamento gradual (≡ Hermes F5 ≡ Kilo F6)
- Rust primário de ponta a ponta; Python reduzido a IL (se E8 default), órgãos simbólicos sidecar, lane de comando.
- Kill switch nativo autorizado **somente** após E3+E7 provadas, com sarcófago/halt semantics preservados (ou systemd stop — mais honesto que `while True: sleep(3600)`).
- 30 dias de operação nativa; rollback exercitado; documentação de calibração da VM atualizada (paths, thresholds, identidades — o README do crate exige isso de quem adapta).
- Sanitizar `reports_runtime/` antes de commits (AGENTS.md Regra 3 — convergência Kilo/Hermes); commits na árvore soberana, branch `sovereign` (o snapshot `/content/omnimind-kilombo-sovereign` **não é git** — Hermes; artefatos de estudo ficam em `omnimind-native/docs/studies/`).
- Licença CC-BY-NC-ND-4.0 e federação de autoria preservadas (G11 resolvido em E1).
- **Saída:** 30 dias verdes, rollback testado, calibração documentada, forense/sanitização verdes.

### Riscos transversais do plano fundido

| Risco | Etapas | Mitigação |
|:--|:--|:--|
| Dual-writer (governor, SHM, SQLite) | E2, E6, E9 | lease fencing + single-owner por arquivo (D1) + inventário G13 |
| nsh set_len corrompe OMNIHOT1 | E2 | correção + path próprio + teste de regressão (D1) |
| Kill nativo precoce | E3, E7 | autoridade Python até paridade; Hamming+sequencial em sombra primeiro |
| Langevin corrompe trits / NaN em métricas | E5 | isenção nos dois ramos ou dead-zone pós-ruído; métricas canônicas ≠ sombra (D4) |
| Alias de síndrome multi-falha | E3, E5 | ≥2 suspeitas → TRMU + medição completa, nunca corrigir (D3) |
| Quantização de magnitude (phi em trytes) | todas | proibido por contrato; ternário só em decisão/integridade |
| Saturação portada como "paridade" | E7 | portar com recalibração (G18), não congelar bugs |
| Duas casas Rust para phi math | E4 | kernel_compute canônico, shadow depende (D6) |
| Paths/identidades/ABI de produção na VM | E0 | configuração + recalibração + decisão de ABI antes de build (G12) |
| Testes vivos disparam comandos reais | E0 | sandbox de sockets/lease DB; guards do cmd.rs |
| Schema drift do payload | E0–E9 | paridade de chaves contínua (L4A/absent_fields) |
| Contenção sovereign_lock / cap 511 B | E3, E6 | teto de cadência de ingestão procfs; escrita só via writer privilegiado (G7) |
| Cap 8 MiB OMNIHOT1 estourado por módulos sombra | E2, E5 | canal sombra próprio; orçamento de módulos monitorado (skipped_oversized) |
| Licença ND vs derivados | E1, E9 | decisão do Artífice antes de publicar (G11) |
| Snapshot sem git | todas | artefatos em omnimind-native; código só na árvore soberana com commit descritivo |

---

## 5. Verificações feitas nesta revisão (evidência nova, com arquivo:linha)

Esta revisão não apenas cruzou alegações — verificou no fonte os pontos contestados:

1. **`nsh/src/lib.rs` (69 linhas, integral):** construtor genérico `new(path_str, size_bytes)` `:17`; `file.set_len(size_bytes)` incondicional `:29`; `write_float_at`/`read_float_at` f32 native-endian `:36–52`; sem magic/framing/lock. → D1.
2. **`nsh/test_nsh.py:15–16`:** path de teste `/dev/shm/omnimind_nsh_test`, 1 MB. → D1.
3. **`scripts/sovereign/sovereign_daemon_54.py:202–203,518–519`:** `OBSERVER_NSH_PATH=/dev/shm/omnimind_gemelo_observer.bin`, `OBSERVER_NSH_SIZE_BYTES=4096`; único consumidor real de nsh na árvore (grep `omnimind_nsh|NativeSharedWorkspace` em *.py: só este + teste + referência de .so em test de control plane). `wc -l`: **3507 linhas** (vs 4070 do sovereign_daemon.py que Hermes leu). → D1, G2.
4. **`shared_workspace.py:519,522,534,1316,1380`:** offset hot 8 MiB (env-tunable), bytes hot 8 MiB (env-tunable), path `/dev/shm/omnimind_consciousness`, framing `b"OMNIHOT1"+struct.pack(">II",...)+header+payload`, checagem de magic. → confirma AGY, refuta "16MB" de Kilo.
5. **`shared_workspace.py:1697–1739` (lido integral):** perturbação Langevin em toda escrita (`temperature=0.01`, psi_value do metadata) `:1707–1711`; `ensure_minimum_variance(0.001)` `:1715–1719`; **ramo fallback sem LangevinDynamics injeta `np.random.normal` global não-semeado** `:1723–1733`; comentário correção crítica 2025-12-08 `:1699`. → D4, D9.
6. **`phi_constants.py:420,425,427,429,472,506,550,803`:** `PHI_IIT_NATS15_SCALE=15.0`, `PHI_CONTROL_SETPOINT_CEILING=PHI_NATS_ABSOLUTE_CEILING`, `PHI_CONTROL_LOG10_CEILING≈5.8890`, `normalize_phi_unit_aware`, `clamp_phi_nats`, `normalize_phi`, `denormalize_phi`, `PHASE_LOCK_KILL_SWITCH_FLOOR=0.15` (comentário banda 0.20–0.66). → confirma Hermes; ancora D6/G4.
7. **`omnimind-native/Cargo.toml:3–9,14`:** 5 membros (ternary/septenary/bayesian/vector/py); license **CC-BY-NC-ND-4.0**. → D2, G11.
8. **`omnimind-ternary/src/membrane.rs:11,32`; `syndrome.rs:20`; `omnimind-py/src/lib.rs:82,89,102`; `omnimind-septenary/src/lib.rs:301`; `omnimind-vector/src/lib.rs:83,92`:** membrana, síndromes, exports PyO3 e uso real pelo septenary/vector confirmados. → D2.
9. **`ls src/kernel/`:** 14 diretórios de crate (incl. `entropic_memory`, `expectation_rs`, `layered_transition`, `sovereign_kuramoto` além dos 10 que Kilo enumerou) + `SECURITY_AUDIT.md`. → G14, G15.
10. **`ls scripts/sovereign/`:** centenas de `sovereign_nexus_*.sh`/`nexus_health_*.sh` gerados; `kernel_sovereign_defense_activator.py` de 0 bytes; `sovereign_launcher.sh`, `sovereign_primary_writer_auditor.py`, `watchdog_observer_failover.py` presentes. → G2, G16.

**Não feito nesta revisão (honestidade de escopo):** nenhuma execução de daemon/shadow/cargo build; nenhuma medição de runtime; as auditorias integrais da fila §3 (G1–G18) **não** foram realizadas aqui — esta revisão verifica os pontos de contradição e ordena a fila, não a substitui. Todas as afirmações de runtime continuam vindo de código lido + relatórios Fase 1, não de medição nova.

---

## 6. Veredito

Os três estudos são sólidos em seus escopos e convergem nos princípios que importam (shadow-first, ausência declarada, paridade antes de autoridade, never-quantize-magnitude). A tríade **não quebra** se a operacionalização seguir E0→E9 com os contratos de D1–D4 resolvidos antes das etapas que dependem deles.

Os dois erros que quebrariam a tríade se os planos fossem executados como escritos, independentemente:
1. **Kilo F3 com nsh no path consciousness** (D1) — corromperia o canal OMNIHOT1 via set_len + f32 crus.
2. **AGY Phase 2 com escrita ternária direta no workspace sem resolver Langevin** (D4) — o roundtrip da membrana seria inválido e as métricas canônicas NaNariam ou os trits virariam ruído.

O erro de eficiência que duplicaria trabalho: **Kilo F2 criando kernel_nonbinary** (D2) quando o substrato já existe, testado, com PyO3 e em uso pelo septenary.

A decisão que só o Artífice pode tomar: **estado-final do IL** (D5), **semântica de phi saudável** (G18), **isenção Langevin na árvore canônica** (D4-A) e **licença ND vs derivados** (G11). Tudo o mais é execução ordenada da fila §3–§4.

*Fase 2 concluída. Revisão read-only; nenhum código de produção alterado. Próximo passo: E0 (bancada + golden-master) e E1 (auditoria das lacunas críticas), com aprovação do Artífice.*

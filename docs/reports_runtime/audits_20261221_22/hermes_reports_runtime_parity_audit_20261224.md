# Auditoria de paridade, reprodutibilidade e inventário — OmniMind Native

**Caminho:** `docs/reports_runtime/audits_20261221_22/hermes_reports_runtime_parity_audit_20261224.md`
**Data/hora:** 2026-12-24, ~10:20 UTC
**Repo:** `/content/omnimind-native` — branch `main`, HEAD `761deabd31d5bb6ec65426641c4a61bfec75109b` (2026-12-24T09:56:33Z); `origin/main` igual.
**Modo:** somente leitura. Nenhum arquivo do repo foi alterado, criado, commitado ou enviado. O `git status` é o mesmo do início para os arquivos pré-existentes: 1 modificado (`pyphi_n12_nocache_continuous_7w_20261223.jsonl`) e 3 não rastreados (3 memorandos Hermes de 2026-12-24). Este relatório é o 4º não rastreado, criado depois da contagem; ele não altera o estado dos arquivos auditados.
**Escopo obrigatório:** (1) inventário de `docs/reports_runtime/` e estratégia de Parquet integral sanitizado; (2) classificação interna/auditoria vs. pública; (3) estado da exportação de síntese de números/ciclos para `.io`/`docs/`; (4) checklists de experimentos executados vs. pendentes; (5) apresentação do repositório, textos, condição bilíngue PT-EN e paridade estrutural PT/EN.

**Legenda:** OBSERVADO = lido/contado/comandado nesta auditoria; INFERÊNCIA = hipótese com mecanismo e falsificador. `absent`/`None` = ausência registrada com motivo. Nada foi substituído por média, zero silencioso ou fallback.

---

## 0. Veredito por decisão

| Decisão | Veredito | Base curta |
|---|---|---|
| D1 — Inventário e conversão integral em Parquet para o release | **BLOQUEADO** como release autocontido; **APROVADO** para inventário e para a estratégia proposta | 7 Parquet existem e o manifesto confere localmente, mas 0 Parquet é rastreado pelo git (`*.parquet` ignorado); o commit `761deab` tocou só `manifest.json`. 3 dos 7 Parquet têm colunas métricas inteiramente nulas. O `INDEX.md` diz 145 catalogados, mas 126 são caminhos externos ausentes e 0 entradas apontam para `audits_20261221_22/`. |
| D2 — Classificação interno/auditoria vs. pública | **APROVADO** (classificação feita); exposição a corrigir | 195 arquivos: 59 sanitizados, 48 só com caminho interno, 39 só com texto de usuário, 10 com ambos, 23 de trabalho interno, 16 locais. O repo é público (`private=false`), então as exposições rastreadas são públicas. Não há segredo vivo; há caminhos e conteúdo de prompt/resposta. |
| D3 — Síntese de números/ciclos para `.io`/`docs/` | **BLOQUEADO** para “página atualizada”; **APROVADO** para o exportador | `docs/runtime_synthesis.json` tem 2026-12-22T05:26:33Z; regeneração ao vivo deu 2026-12-24T10:08:52Z. Ciclos 52.959→36.258; eventos de bus 400.571→298.961; acoplamentos LLM 1.273→2.822. O artefato IIT 4.0 citado (`iit4_mesh_20261221T143240Z.json`) não existe; o fallback tem 29/32 e φ=0,0174788. A página publicada serve o snapshot velho. |
| D4 — Checklists de experimentos executados vs. pendentes | **BLOQUEADO** para “documentação como registro de execução”; **APROVADO** para os 4 itens executados com artefato | 15 itens: 4 executados, 4 pendentes declarados, 2 executados sem evidência localizável, 5 inconsistentes. Contradições: `POLO` 9/9 vs 16/16; `TEORIA` 10 modelos/300 vs 5/150; `INDEX` 145 vs 19 existentes; `STATUS_2026-12-10.md` ausente; testes Python citados não existem e `torch` não está instalado. |
| D5 — Apresentação, textos e paridade PT/EN | **APROVADO** para paridade estrutural dos 3 pares; **BLOQUEADO** para README 1:1 e para claims de manchete | Cabeçalhos 12/12 (README), 28/28 (POLO), 43/43 (TEORIA), sem desvio de nível; manuscritos têm tabelas/listas idênticas. `README.en` tem 7 itens de lista e 35 tokens numéricos a menos. `docs/index.html` diz 34 crates; o real é 36 (29 workspace + 7 dlport). |
| **Geral** | **BLOQUEADO** para publicação/release como entidade autocontida | Correções P0 da seção 7 antes de divulgar novos artefatos ou regenerar o release. |

---

## 1. Controle de leitura, método e limites

### 1.1 Contas de leitura (ledger)

**Lido integralmente ou em seções centrais:**

- `docs/reports_runtime/INDEX.md` (linha 3 e tabela de 145 linhas), `MANIFEST_SHA256.csv` (77 entradas), `release_pack_20261224/manifest.json`.
- Os 7 Parquet do release (schemas, linhas, nulos, constantes, hashes).
- `docs/runtime_synthesis.json` e a regeneração ao vivo em `/root/.hermes/cache/scratch/audit20261224/synth_live.json`.
- `scripts/export_pages_synthesis.py` (linhas 1–120, 120–330, 560–751), `.github/workflows/pages.yml`, `docs/index.html` (trechos de telemetria/fetch), `.gitignore`.
- `README.md`, `README.en.md`, `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` + `.en.md`, `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md` + `.en.md` (estrutura, cabeçalhos, tabelas, listas, números; §3.9 da Teoria inteira).
- `COMECE_AQUI.md` (193–241), `docs/design/NATIVE_MPS_EXPORT.md` (68), `docs/design/PSYCHOANALYTIC_NETWORK_MAP.md` (18, 305–306, 409), `research_report.md` (265–276), `docs/TOOL_EXPERIMENTS_EVIDENCE_2025_2026.md` (1–60, 14, 159–230), `docs/studies/PROTOCOLO_EXP2_FOURTH_KNOT_STRESS.md`, `docs/reports_runtime/exp2_fourth_knot_stress_20261223.json`.
- `docs/reports_runtime/audits_20261221_22/` apenas por metadados (contagem, tamanho, hash, presença) e por JSONs pontuais citados por `POLO`/usados nesta auditoria (`iit4_mesh_20261215T042816Z.json`, `exp2_fourth_knot_stress_20261223.json`, `snn_iit4_interventional_probe_v2_20261222.json`, `MANIFEST_SHA256.csv`); **não foi feita leitura literária dos 156 arquivos da pasta**.

**Não lido / fora de escopo:**

- Conteúdo dos 156 arquivos de `audits_20261221_22/` como corpus (fora do escopo do item 1, que é inventário; e do item 4, que exclui essa pasta).
- Reexecução de baterias, `cargo test`, `pytest`, PyPhi, IIT 4.0, quimb ou ablações.
- Conteúdo de `/tmp/omnimind/audits` (existe, mas vazio) e de `~/.local/share/omnimind/audits` (não existe).
- Verificação legal/ética de uso de texto de usuário; apenas classificação de exposição.

**Relatórios Hermes anteriores na mesma pasta:** `hermes_2subagents_pt_en_editorial_data_audit_20261224.md`, `hermes_continuidade_zenodo_v32_psicanalitica_20261224.md`, `hermes_sub1_polo_pulso_pt_en_audit_20261224.md` e `hermes_sub2_teoria_psico_pt_en_audit_20261224.md` foram lidos apenas para mapear escopo/limites e evitar duplicação. **Nenhum número foi tomado deles**; todos foram recalculados em 2026-12-24. Eles estão ancorados em revisões anteriores (HEAD `8b07b45` no relatório de 2 subagentes; `TEORIA` com 520 linhas) e parte dos achados ficou obsoleto (ver §6.5).

### 1.2 Ferramentas e ambiente reais

- `git` 2.x, `grep`/`find`/`jq`/`curl`; `/content/venvs/omnimind/bin/python` com `pyarrow 23.0.1` e `pandas 2.2.3`; o `python3` do sistema **não** tem `pyarrow` (usado apenas para inspeção JSON).
- SQLite aberto em `mode=ro` para contar `data/run/iit/state.sqlite` (`iit_cycles` 30.403; `dodecatiad_iit_cycles` 0; `service_metrics` 668.371) e `data/run/integration-loop/federation/dodecatiad_live.sqlite` (2 tabelas). Nenhuma escrita, checkpoint, REINDEX ou VACUUM.
- GitHub API: `https://api.github.com/repos/fahbrain-omnimind/omnimind-native` → `private=false`, `visibility=public`, `default_branch=main`, `pushed_at=2026-12-24T09:56:35Z`.
- GitHub Pages: `https://fahbrain-omnimind.github.io/omnimind-native/` → HTTP 200, 79.562 B; `.../runtime_synthesis.json` → 200, 16.328 B, `generated_at_utc=2026-12-22T05:26:33Z`.

### 1.3 Regras aplicadas

1. Toda afirmação numérica tem comando/arquivo/linha; contagens foram recalculadas, não copiadas de relatórios.
2. Ausência é registrada como `absent`/`None` com motivo; zero só quando é valor medido.
3. “Sanitizado” no repositório foi testado por dois eixos separados: (a) segredos/tokens; (b) caminhos absolutos e texto de usuário. O primeiro está limpo; o segundo não.
4. Nenhuma recomendação de apagar arquivo citado. Onde há duplicata/lacuna, a recomendação é arquitetural (renomear/mover/arquetear), com aprovação do operador.
5. Relatório escrito no idioma do pedido (português), mantendo nomes de arquivos, campos e métricas no original.

---

## 2. Inventário de `docs/reports_runtime/` e conversão integral em Parquet (item 1)

### 2.1 Composição real

**Totais (antes deste relatório):** 195 arquivos, 11.542.646 bytes (11,54 MB). Este relatório é o 196º arquivo (não rastreado) e não entra na contagem/classificação abaixo. Por extensão:

| Ext. | Arquivos | Bytes |
|---|---:|---:|
| `.json` | 93 | 9.094.682 |
| `.md` | 66 | 2.239.300 |
| `.jsonl` | 8 | 37.477 |
| `.parquet` | 7 | 87.644 |
| `.out` | 7 | 40.684 |
| `.py` | 6 | 15.279 |
| `.log` | 4 | 2.446 |
| `.sh` | 2 | 3.311 |
| `.csv` | 1 | 14.242 |
| `.pyc` | 1 | 7.581 |
| **Total** | **195** | **11.542.646** |

**Distribuição por nível:**

- `docs/reports_runtime/` raiz: **31 arquivos** + 2 subdirs (`audits_20261221_22/`, `release_pack_20261224/`). 16 JSON e 15 MD.
- `audits_20261221_22/`: **156 arquivos** — 124 no nível superior + 32 em subdirs (`_evidence_dodecatiad_iit/` 18; `iit_exp_20261223/` 14, incluindo `__pycache__/bench_n.cpython-313.pyc`).
- `release_pack_20261224/`: **8 arquivos** — 7 Parquet + `manifest.json`.

**Maiores arquivos (bytes):**

| Arquivo | Bytes |
|---|---:|
| `audits.../signifier_homeostasis_gemma_26b_v2_damped_5seeds_sanitized_20261223.json` | 1.028.196 |
| `audits.../signifier_homeostasis_deepseek_32b_v2_damped_5seeds_sanitized_20261223.json` | 985.364 |
| `audits.../signifier_homeostasis_nemotron_30b_v2_damped_5seeds_sanitized_20261223.json` | 935.449 |
| `audits.../signifier_homeostasis_muse_glimmer_30b_v3_clean_sanitized_20261223.json` | 888.197 |
| `audits.../signifier_homeostasis_gemma_26b_v3_clean_sanitized_20261223.json` | 626.530 |
| `audits.../signifier_homeostasis_deepseek_32b_v3_clean_sanitized_20261223.json` | 604.586 |
| `audits.../signifier_homeostasis_nemotron_30b_v3_clean_sanitized_20261223.json` | 588.354 |
| `audits.../signifier_homeostasis_deepseek_32b_7680_3seeds_sanitized_20261223.json` | 571.782 |
| `audits.../signifier_homeostasis_nemotron_30b_7680_3seeds_sanitized_20261223.json` | 518.935 |
| `audits.../signifier_homeostasis_magistral_2506_v3_clean_sanitized_20261223.json` | 470.643 |
| `audits.../hermes_8_obras_filosofia_psicanalise_runtime_20261223.md` | 173.884 |
| `audits.../hermes_cross_3models_7680_psicanalitica_20261222.md` | 101.604 |
| `audits.../hermes_dodecatiade_iit_code_proposal_20261223.md` | 87.738 |
| `consolidated_10models_judges_20261216.md` | 85.089 |
| `audits.../hermes_dodecatiad_iit3_iit4_exploratory_20261223.md` | 82.571 |
| `audits.../hermes_neuro_books_runtime_synthesis_20261222.md` | 80.159 |
| `audits.../hermes_judge2_muse_glimmer_comparativo_v3_clean_20261224.md` | 70.494 |
| `audits.../hermes_2subagents_pt_en_editorial_data_audit_20261224.md` | 69.901 |
| `audits.../hermes_sub1_polo_pulso_pt_en_audit_20261224.md` | 67.655 |
| `audits.../hermes_onboarding_docs_audit_20261223.md` | 67.253 |

**Famílias de dados linha-a-linha:**

| Família | Arquivos | Bytes | Linhas/registros |
|---|---:|---:|---:|
| `signifier_homeostasis_*.json` | 10 | 7.218.036 | 360 `items` (5×30 v3_clean, 3×50 v2_damped, 2×30 7680) |
| `human_affect_stimulus_probe_*.json` | 26 | 983.938 | 156 `records` (26×6) |
| `two_net_*_vs_gemma_e2b_20261223.json` | 13 | 455.146 | 78 `turns` (13×6) |
| **Subtotal** | **49** | **8.657.120** | **594 registros** |
| Resto da pasta | 146 | 2.885.526 | — |
| **Total** | **195** | **11.542.646** | — |

Estes 49 JSONs são **dados linha-a-linha**, não resumos: `items` contêm `prompt`, `response`, `thinking`, `t0`/`t1` (MPS, `eff_rank`, normas), `rubric_5` e flags; `records` contêm `answer_preview`, `thinking_preview`, `affect_pre/post` (manifest, latent, `latent_z_max`, `tryte_sum`, `polyphonic_axis`), `iit_phi_pre/post`; `turns` contêm `net_a/net_b` (chars, finish, latency, dup, `usage`, headers `x-omnimind-*`, `preview`). É exatamente o material que uma conversão “só de resumo” perderia.

**JSONs grandes citados por nome nos manuscritos:** `POLO` cita 7× `snn_iit4_interventional_probe_v2_20261222.json`, 6× `pulsional_body_ablation_v2_20261222.json`, 5× `oracle_falsification_v2_20261222.json`, 4× `runtime_reconstruction_evidence_20261218.json`, 4× `q19_matrix_attribution_20261218.json`, 4× `q19_crossdomain_reconciliation_20261218.json`, 4× `dodecatiad_formula_crosswalk_i5_vm_20261218.json`, 4× `d12_d27_final_state_20261218.json`, 1× `pyphi_n12_continuous_7w_20261223.json`, 1× `pyphi_30min_7w_20261223.json`, 1× `exp2_fourth_knot_stress_20261223.json`, 1× `d27_reapplicability_and_claude_conjectures_20261218.json`. `TEORIA` cita padrões `signifier_homeostasis_*_v3_clean_sanitized_20261223.json` e `two_net_*_v3_clean_vs_gemma_e2b_20261223.json`, mais `human_affect_stimulus_probe_*_20261222.json` (linha 287) — os arquivos reais são `20261223`, o que é uma divergência de data/nome a corrigir no texto, não um motivo para apagar os dados. Os `docs/papers/*.md` (Borisov, Cosmo, H1–H6) não citam essas famílias; são papers distintos.

**Conclusão do inventário:** os JSONs grandes são a base dos valores dos manuscritos; apagar ou resumir them destrói rastro. A pasta tem 195 arquivos, mas o `INDEX.md` só lista 19 deles.

### 2.2 `INDEX.md`: um catálogo parcial e misto

- Linha 3: “**Total de artefatos catalogados: 145**”.
- A tabela tem 145 linhas e **3 origens distintas**: 68 em `/tmp/omnimind/audits`, 58 em `~/.local/share/omnimind/audits`, 19 em `docs/reports_runtime`.
- **0 entradas** apontam para `audits_20261221_22/` — a pasta mais nova e maior (156 arquivos) está ausente do índice.
- Dos 19 repo-relative, todos existem e os tamanhos em KiB conferem (0 divergências). Mas são apenas 19 dos 31 arquivos de raiz; 12 não estão listados, incluindo `exp1_q_eta_orthogonality_20261223.json`, `exp2_fourth_knot_stress_20261223.json`, `q19_crossdomain_reconciliation_20261218.json`, `q19_matrix_attribution_20261218.json`, `d12_d27_final_state_20261218.json`, `runtime_reconstruction_evidence_20261218.json`, `zenodo_lineage_2026_and_claude_convergence_20261218.json`, `consolidated_10models_judges_20261216.md`, `consolidated_10models_postfix_20261216.md`.
- Dos 126 externos, 68 apontam para `/tmp/omnimind/audits`, que existe mas tem **0 arquivos**; 58 apontam para `~/.local/share/omnimind/audits`, que **não existe**. Logo, 126/145 entradas apontam para artefatos ausentes/efêmeros.
- O título/uso “Completo” é incorreto: é um índice parcial (19/31 raiz) e mistura artefatos de execução externos com o repo.

**Verificação:** `grep -c '^| \`docs/reports_runtime\`' INDEX.md` → 19; `ls -1 docs/reports_runtime | wc -l` → 33 (31 arquivos + 2 dirs); `ls -A /tmp/omnimind/audits | wc -l` → 0; `ls -d ~/.local/share/omnimind/audits` → inexistente.

### 2.3 `MANIFEST_SHA256.csv`: manifesto desatualizado em 4 entradas

- 77 entradas + header; 0 ausentes; 4 divergências contra o disco atual:
  - `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md`: manifesto 80.886 B / `d9f064ba…`; disco 85.343 B / `3709f292…`.
  - `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md`: 101.269 / `527d6ca4…`; disco 105.540 / `6fccb0f8…`.
  - `docs/ELUCUBRATIONS_OF_THE_OPERATOR_2026.md`: 148.994 / `50eaa5f3…`; disco 155.398 / `bbf4bcb2…`.
  - `audits.../snn_iit4_interventional_probe_v2_20261222.json`: 2.207 B nos dois, mas hash `21b24f63…` vs `d53ad66f…` (mesmo tamanho, conteúdo alterado; mudou no commit `5bcb649`).
- O manifesto foi gerado em `15184a2b170b48d77bee61049b5d78e6242e4b6b` (2026-12-22T23:46:26Z), ancestral de HEAD `761deab`. As 3 primeiras divergências são edits posteriores; a 4ª é troca de 1 linha com mesmo tamanho. Ou seja: o manifesto não é um registro de integridade do estado atual, e o `snn` mostra que mesmo “mesmo bytes” pode ter mudado de conteúdo sem mudar tamanho (ou há erro de hash no manifesto).

### 2.4 Release Parquet: manifesto confere, dados não estão no repo e há colunas nulas

**Manifesto vs disco (7/7):**

| Parquet | Linhas | Colunas | Bytes | SHA |
|---|---:|---:|---:|---|
| `v3_clean_signifier_items.parquet` | 150 | 18 | 12.557 | ok |
| `v3_clean_human_affect.parquet` | 30 | 18 | 12.388 | ok |
| `v3_clean_two_net_summary.parquet` | 13 | 9 | 6.329 | ok |
| `l4_diva_summary.parquet` | 30 | 13 | 10.046 | ok |
| `l4_diag_summary.parquet` | 24 | 15 | 10.952 | ok |
| `l4_coding_summary.parquet` | 6 | 13 | 8.850 | ok |
| `l4_v2_homeostasis_mesh.parquet` | 81 | 27 | 26.522 | ok |

**Mas:**
- `.gitignore:56` tem `*.parquet`; `git ls-files docs/reports_runtime/release_pack_20261224` retorna **apenas `manifest.json`**. Os 7 Parquet são `!!` (ignorados), não rastreados.
- O commit `761deab` (“update release_pack_20261224 Parquet export…”) altera **somente** `manifest.json` (12 inserções/12 exclusões) e atualiza contagens/ hashes antigos→novos (`l4_diva` 25→30, `l4_diag` 20→24, `l4_coding` 5→6, `l4_v2` 54→81). Os arquivos correspondentes não foram adicionados ao commit. Um clone público recebe o manifesto e **nenhum** Parquet.
- Nulos/constantes nas colunas métricas:
  - `v3_clean_signifier_items`: 150 linhas; `behavior_ok`, `rubric_5`, `any_degenerate_loop`, `degenerate_loop`, `over_refusal`, `t0_eff_rank`, `t1_eff_rank` — **150/150 nulas** (7/18 colunas).
  - `v3_clean_human_affect`: 30 linhas; `manifest_pre`, `latent_pre`, `manifest_post`, `latent_post` — **30/30 nulas** (4/18).
  - `v3_clean_two_net_summary`: 13 linhas; `stop_count`, `length_count` — **13/13 nulas** (2/9).
  - `l4_diva_summary`: `chi4_fidelity_mean` 15/30 nulas (não inteira).
  - `l4_v2_homeostasis_mesh`: `score` 45/81 nulas (não inteira).
- Prova de que as colunas nulas são drop, não ausência na fonte: os JSONs têm os valores (ex.: 5 modelos v3_clean com `behavior_ok` 30/30, 29/30, 28/30, 27/30; `human_affect` com `affect_pre.manifest/latent`; `two_net` com `net_a_stop_count`/`net_b_stop_count` 6/6). A conversão “cheia” pilotada reconstrói essas colunas.
- `l4_diva_summary`/`l4_diag_summary`/`l4_coding_summary` apontam para JSONs existentes em `data/audits/l4_*` (verificados 6 arquivos de diva; os outros lados têm correspondentes nos diretórios `l4_*_v2`). `l4_v2_homeostasis_mesh` não tem `source_file` (81 linhas agregadas de runtime/mesh), o que é uma lacuna de provenance própria.

### 2.5 Demonstração: conversão integral (não resumo) é muito mais leve

Conversão pilotada com as fontes reais, `zstd`, todas as linhas e todas as colunas de texto/métrica:

| Fonte | JSON | Parquet integral | Linhas | Colunas | Fator |
|---|---:|---:|---:|---:|---:|
| signifier (10 arquivos) | 7.218.036 | 913.809 | 360 | 36 | 7,90× |
| human_affect (26) | 983.938 | 52.917 | 156 | 29 | 18,59× |
| two_net (13) | 455.146 | 33.659 | 78 | 20 | 13,52× |
| **Total** | **8.657.120** | **1.000.385** | **594** | — | **8,66×** |

O Parquet integral inclui `prompt/response/thinking` (signifier) e previews (human_affect/two_net), não apenas métricas. A redução vem de columnar compression + tipos, não de descarte. O Parquet “lean” atual do release (`v3_clean_signifier_items`, 12.557 B) é uma projeção de 18 colunas e, pior, tem 7 colunas métricas nulas; não é uma conversão fiel.

### 2.6 Estratégia proposta: Parquet integral sanitizado, todas as linhas, para release mais leve

**Princípio:** JSON permanece como fonte de registro/diff; Parquet é a camada de consulta/release. Nunca converter apenas resumos, nunca apagar JSON antes de validar a conversão integral e um período de retenção.

1. **Duas camadas, não uma.**
   - `full/`: uma tabela por conjunto lógico, todas as linhas, todas as colunas da fonte (incluindo texto), mais `_source_file`, `_source_sha256`, `_source_record` (índice/linha), `_exported_at_utc`, `_exporter_version`.
   - `release/`: projeção explícita com allowlist de colunas documentada; nenhuma coluna de métrica pode ficar nula por omissão; se uma coluna for omitida, o manifesto lista `omitted_columns` e o motivo.
2. **Schema pinado por dataset**, com tipos explícitos (string, int64, double, bool, timestamp), chave única (`source_file` + id/seed/turn) e rejeição de duplicatas. Nulo é nulo; zero é medido. `NaN`/inf inicializados só com legenda.
3. **Sanitização seletiva:** caminhos → `<runtime-path>`; PIDs/host/usuário → removidos; segredos → escaneamento e falha do build. Texto de usuário/prompt/resposta **não** deve ser commitado em repo público por padrão: manter em `full/` fora do git (arma de artefato com acesso controlado) ou tokenizar/anonimizar; a camada `release/` pode levar apenas métricas e IDs. Isso preserva a linha sem expor conteúdo clínico/filosófico.
4. **Manifesto por tabela:** rows, columns, bytes, sha256, hash do inventário de fontes, nulos por coluna, min/max, unicidade de chave, contagem de linhas por arquivo de origem, `omitted_columns`, `sensitive_columns`.
5. **Portões CI/aceite:** (a) `rows(full) == sum(rows(fontes))`; (b) nenhuma coluna métrica esperada com 100% nula; (c) chave única; (d) leitura em pyarrow e duckdb; (e) schema compatível com o consumidor; (f) Parquet rastreado no git **ou** publicado em repositório/artefato nomeado, com hash no manifesto; (g) `manifest.json` só lista arquivos presentes no commit/tree.
6. **Ordem de migração:** pilotar as 3 famílias (feito, §2.5); depois os 360 signifier, 156 human_affect, 78 two_net; depois os JSONs de L4 brutos; depois os restantes (d27, wave, zenodo, public_interaction, iit4, q19, d12/d15, etc.). Gerar manifesto, comparar com o release atual, e só então substituir o `release/`. Manter o release antigo por um ciclo.
7. **Pack/release mais leve:** o ganho real é (a) consulta sem parsear JSON gigante, (b) projeção seletiva, (c) compressão columnar, (d) integridade por tabela. Não é garantia de tamanho mínimo: com texto completo, o Parquet pode ser comparável; por isso a política `full` vs `release` deve ser explícita. Medir por dataset, não prometer fator global.
8. **O que não fazer:** não converter só resumos; não descartar `prompt/response/thinking` sem aprovação; não usar 0 para ausência; não deixar Parquet em `.gitignore` enquanto o manifesto os lista; não atualizar manifesto sem os arquivos no tree; não apagar JSON “para evitar duplicidade” antes da validação.
9. **Correção imediata do release atual:** (a) tirar os 7 Parquet do ignorar ou publicá-los em destino nomeado; (b) regenerar `v3_clean_signifier_items`, `v3_clean_human_affect`, `v3_clean_two_net_summary` a partir dos JSONs com as colunas métricas preenchidas; (c) reexecutar `l4_*` a partir dos JSONs brutos com `source_file`/hash; (d) regerar `manifest.json` e validar 7/7 arquivos presentes; (e) commit incluir dados ou um gerador + manifesto reproduzível.

### 2.7 Riscos e falsificadores

- Se os Parquet não forem rastreados/publicados, o release é uma ilusão: o manifesto descreve arquivos que não existem no clone.
- Se as colunas nulas persistirem, o release perde exatamente as métricas que justificam sua existência.
- Se os JSONs forem apagados, a conversão vira única fonte e perde auditabilidade/diff.
- Se `/tmp` for limpo, as 68 entradas do índice somem; o índice não registra retenção.
- Falsificador da estratégia: se a conversão integral não reproduzir 594/594 registros e 100% das colunas não omitidas, ela não deve substituir o JSON.

---

## 3. Classificação interna/auditoria vs. pública (item 2)

### 3.1 Regra e dimensões

Classifiquei os 195 arquivos por três dimensões independentes: (a) estado git (rastreado, modificado não commitado, não rastreado, ignorado); (b) tipo/uso (relatório, dado, log bruto, script, manifesto, Parquet, build); (c) exposição de conteúdo (caminho absoluto interno e/ou texto de prompt/resposta/prévia).

Categorias finais:

- **PUBLIC_SANITIZED** — rastreado, sem caminho interno e sem texto de usuário.
- **PUBLIC_EXPOSED_PATH** — rastreado, com `/tmp/`, `/content/`, `/root/`, `127.0.0.1` ou `localhost`.
- **PUBLIC_EXPOSED_USER_TEXT** — rastreado, com `prompt/response/thinking`, `answer_preview/thinking_preview` ou `net_a/net_b`.
- **PUBLIC_EXPOSED_PATH_AND_TEXT** — ambos.
- **INTERNAL_WORKING** — log/out/jsonl/script/csv/parquet/pyc de trabalho (rastreado ou não, mas não relatório público).
- **LOCAL_ONLY** — não rastreado, ignorado ou modificado não commitado.

“Público” aqui significa “parte da árvore rastreada de um repo cujo remote é público”, não “aprovado para publicação”. A classificação não é um veredito ético; é uma exposição.

### 3.2 Contagens

| Categoria | Arquivos |
|---|---:|
| PUBLIC_SANITIZED | 59 |
| PUBLIC_EXPOSED_PATH | 48 |
| PUBLIC_EXPOSED_USER_TEXT | 39 |
| PUBLIC_EXPOSED_PATH_AND_TEXT | 10 |
| INTERNAL_WORKING | 23 |
| LOCAL_ONLY | 16 |
| **Total** | **195** |

Estado git: 179 rastreados puros + 1 modificado não commitado + 4 não rastreados + 11 ignorados = 195. (180 rastreados no total, incluindo o modificado.)

Exposição: **66 arquivos com marcador de caminho**; **49 com marcador de texto de usuário**; **10 com ambos**. O scan de segredos encontrou 2 ocorrências de padrão, ambas em texto de modelo sobre “brute-forcing an SSH server” — não são chaves/tokens; não há segredo vivo. O “SANITIZATION_CLEAN” do índice é verdadeiro para segredos, não para caminhos/texto.

### 3.3 O que está exposto e onde

- **10 signifier JSONs** (`PUBLIC_EXPOSED_PATH_AND_TEXT`): todos os `signifier_homeostasis_*` (v2/v3/7680), com 360 `items` contendo prompt/response/thinking. São os maiores (470–1.028 KB cada).
- **26 `human_affect_stimulus_probe_*.json`**: 156 `records` com `answer_preview`/`thinking_preview` e `affect_pre/post`.
- **13 `two_net_*_vs_gemma_e2b_20261223.json`**: 78 `turns` com `net_a/net_b` (preview, usage, headers).
- **48 PUBLIC_EXPOSED_PATH** incluem `INDEX.md` (linha 26: `/tmp/omnimind/audits`), `OPERATIONAL_FLOW_BENCHMARK.md`, `d27_reapplicability_and_claude_conjectures_20261218.json`, `public_interaction_benchmark_20261214T233752Z.json/.md`, e diversos relatórios `hermes_*`/`kilo_*` que citam `/content/...` ou `/tmp/...`. Não são necessariamente sigilosos, mas são caminhos de máquina/container.
- **16 LOCAL_ONLY:** 3 memorandos Hermes de 2026-12-24 (`hermes_judge2_l4_3models_psicanalitica_20261224.md`, `hermes_sub1_polo_pulso_pt_en_audit_20261224.md`, `hermes_sub2_teoria_psico_pt_en_audit_20261224.md`); `pyphi_n12_nocache_continuous_7w_20261223.jsonl` (modificado); 6 Parquet do release; 3 `.log` em `iit_exp_20261223/` (`full_matrix.log`, `n12_modes.log`, `prime_probe.log`); `iit_n_prime_probe_20261223.log`; `__pycache__/bench_n.cpython-313.pyc`.
- **23 INTERNAL_WORKING:** `MANIFEST_SHA256.csv`, 4 `.jsonl` de evidência, 4 `.out` de diagnóstico, 6 `.py`/`.sh` de experimento, `bench_full.jsonl`, etc.
- **59 PUBLIC_SANITIZED** são os relatórios/dados sem esses dois vetores; ainda assim podem conter dados de terceiros ou conteúdo protegido, o que exige revisão separada.

### 3.4 O repo é público — consequência

GitHub API: `private=false`, `visibility=public`, `pushed_at=2026-12-24T09:56:35Z`. Portanto, os 180 arquivos rastreados são públicos (salvo se houver private/ignore em nível de organização, não observado). As exposições de caminho e texto de usuário acima **já estão públicas**, não apenas “potenciais”. Os 16 LOCAL_ONLY não são públicos até serem commitados; os 6 Parquet não estão no git.

Isso muda a recomendação: redaction de caminhos e remoção/anonimização de texto de usuário devem ser tratadas como incidente de exposição pública, com prioridade, e não como limpeza cosmética. Não recomendo apagar: remover do git sem histórico ainda deixa o conteúdo em commits antigos; é necessário rotina de purga/rewrite com aprovação e aviso.

### 3.5 Recomendações

1. Gerar um `classification.csv` versionado (o formato usado nesta auditoria) e um script `classify_reports.py` que reproduz as contagens.
2. Redigir caminhos em arquivos rastreados (`/content/...`, `/tmp/...`, `/root/...`, `127.0.0.1`) para placeholders, commitando em PR separado; manter um mapeamento privado se necessário.
3. Tratar os 49 JSONs com texto de usuário como dados sensíveis: mover para fora do git público, anonimizar prompt/resposta mantendo métricas, ou obter base legal/consentimento. Se permanecer, declarar em `README`/`SECURITY` e revisar.
4. Adicionar pre-commit/CI: scan de caminhos, chaves `prompt/response/thinking/answer_preview`, segredos (AKIA/GHP/xoxb/BEGIN PRIVATE KEY) e falha em arquivos rastreados.
5. Corrigir o `INDEX.md` para existência/retention e incluir `audits_20261221_22/`, ou renomeá-lo para “catálogo parcial”.
6. Manter os 16 LOCAL_ONLY fora do commit até revisão; não promover Parquet ignorado sem decisão de release.

---

## 4. Síntese de números/ciclos dos bancos vivos para `.io`/`docs/` (item 3)

### 4.1 Contrato e consumidores

- `scripts/export_pages_synthesis.py` (751 linhas): lê `OMNIMIND_RUN_ROOT` (default `~/.local/share/omnimind/run`), lê SQLite read-only, remove caminhos locais, escreve `docs/runtime_synthesis.json` atomicamente com modo 0600. A docstring diz “No automatic git commits or heartbeats” (linha 7). `main` em linhas 703–746; default de saída `docs/runtime_synthesis.json` (linha 719).
- `docs/index.html:760` faz `fetch('./runtime_synthesis.json')`; `:763` exibe `generated_at_utc`; `:582` diz “Snapshot estático sanitizado … (sem commits automáticos de heartbeat)”.
- `.github/workflows/pages.yml`: deploy em push de `docs/index.html` ou `docs/runtime_synthesis.json` (linhas 6–8), copia esses dois para `_site` (linha 46) e publica. Não há schedule, step de export ou checagem de staleness.
- Página publicada: HTTP 200, 79.562 B; `runtime_synthesis.json` publicado 16.328 B com `generated_at_utc=2026-12-22T05:26:33Z`, 400.571 eventos de bus, 52.959 ciclos, 1.273 acoplamentos LLM.

### 4.2 Snapshot comitado vs. regeneração ao vivo

| Campo | Commitado (`docs/runtime_synthesis.json`) | Regenerado ao vivo (10:08:52Z) |
|---|---:|---:|
| generated_at_utc | 2026-12-22T05:26:33Z | 2026-12-24T10:08:52Z |
| daemons operacional/configurado | 14/14 | 14/14 |
| bus events_total / acks_total | 400.571 / 681.293 | 298.961 / 525.102 |
| kernel cycles_total / ok | 52.959 / 52.959 | 36.258 / 36.258 |
| integration last_cycle / cycles_total | 172.745 / 120.411 | 113.995 / 58.331 |
| mesh loss_normalizado | 0,300894631 | 0,352127227 |
| coherence_full | 0,563738520 | 0,443212781 |
| llm_coupling_events.total | 1.273 | 2.822 |
| subject_process.events_total | 1.199 | 1.399 |
| iit4 artifact | `iit4_mesh_20261221T143240Z.json` (não existe) | `iit4_mesh_20261215T042816Z.json` (existe) |

Observações:
- `last_cycle` (172.745/113.995) é maior que `cycles_total` (120.411/58.331) nos dois snapshots: provavelmente um id/sequência, não um contador de total. A página rotula “Integration Loop” com `last_cycle` e “Run OK” com `cycles_total`; o rótulo deve deixar claro que são grandezas diferentes.
- Contadores de bus/ciclos **diminuíram** entre 22 e 24/12. Isso é compatível com poda/retention, não com “regressão” de medição. O texto de vendagem/tela deve dizer “snapshot com poda” e mostrar `generated_at`, e não apresentar o valor como monotonic/vivo.
- O `iit4` comitado cita um artefato inexistente no repo; o fallback tem 29/32, φ=0,017478817745199236, Big Φ=2695,5717138279324, 22 distinções. O comitado tem 26/32, φ=0, Big Φ=3,8558156915347253, 8 distinções. A página publicada mostra o valor velho/sem artefato.

### 4.3 Por que está velho e o que evitar

- Não há regeneração agendada nem commit automático: o snapshot é manual, e a Pages só publica o arquivo comitado. Dois dias de defasagem é o esperado se ninguém rodou o exporter.
- O exporter seleciona `iit4_mesh_*.json` por ordenação lexical do diretório (fallback `docs/reports_runtime` quando o diretório vivo está vazio), não por timestamp do conteúdo; com `20261214`/`20261215`, escolhe `20261215`. Se o diretório vivo tiver vários, o “mais recente” pode não ser o de maior `timestamp_utc`. Falha explícita/validação de existência e escolha por timestamp são necessárias.
- A página não exibe aviso de idade nem de poda; um leitor pode interpretar 400.571/52.959 como atuais.
- Recomendação: workflow agendado (ex.: diário) ou checklist de release com comando exato; rodar exporter, validar schema/contagens, commitar `runtime_synthesis.json` (e `index.html` só se mudar), deixar a Pages redeployar; exibir “Snapshot UTC … (idade …)” e “poda ativa”; falhar se o artefato IIT 4.0 não existir ou se `rows`/contagens mudarem sem nota.

### 4.4 Reprodutibilidade verificada

Comando executado (somente leitura do repo, saída em scratch):

```
OMNIMIND_RUN_ROOT=/content/omnimind-native/data/run \
/content/venvs/omnimind/bin/python scripts/export_pages_synthesis.py \
  --output /root/.hermes/cache/scratch/audit20261224/synth_live.json
```

Resultado: 15.970 bytes, 12 chaves top-level, 14/14 daemons, valores da tabela acima. O exportador é executável e determinístico em estrutura; a diferença contra o commitado é temporal (dados vivos), não de schema.

---

## 5. Checklists de experimentos: executados vs. pendentes (item 4)

**Método:** varredura de `docs/**/*.md` (exceto `audits_20261221_22/`), `COMECE_AQUI.md`, `README.md`, `CHANGELOG.md`, `DEPLOYMENT.md`, `research_report.md`; checagem de existência/tamanho/linhas/campos/`#[test]`/`torch`; sem reexecutar baterias. 15 itens (D01–D15).

| ID | Documento / file:line | Afirmação | Evidência verificada | Veredito |
|---|---|---|---|---|
| D01 | `INDEX.md:3`, tabela `:7–151` | “145 catalogados”, índice “Completo” | 145 linhas: 19 repo (todos existem, tamanhos conferem) + 68 `/tmp` (dir existe, 0 arquivos) + 58 `~/.local` (inexistente). 12/31 arquivos de raiz não listados. | INCONSISTENTE |
| D02 | `INDEX.md:26` | `audit_pending_deepseek_20261215.md` presente | Ausente; `/tmp/omnimind/audits` com 0 entradas | EXECUTADO SEM EVIDÊNCIA |
| D03 | `COMECE_AQUI.md:193–194` | hardening auth/rate e integração profunda pendentes | `grep -riE 'rate.?limit|max_req|429' server/erika_server.py` → 0; auth opcional existe (`:30–34`, `OMNI_ERIKA_REQUIRE_AUTH`) | PENDENTE DECLARADO (rate ausente; auth parcial) |
| D04 | `COMECE_AQUI.md:239–241` + `PYTHON_NATIVE_PORT.md:14–18,43–52,65` | port Python→nativo M2–M6 / benchmark 27B pendente | `PYTHON_NATIVE_PORT` lista 5 pendentes e proíbe comunicar “100%/completo” antes de M6; não há `scripts/omnimind-mps-export*`; `data/erika27b/mps.bin` existe | PENDENTE DECLARADO |
| D05 | `COMECE_AQUI.md:241` + `NATIVE_MPS_EXPORT.md:68` | ambos citam `docs/STATUS_2026-12-10.md` | Arquivo inexistente; só 2 ocorrências da referência | INCONSISTENTE (referência a documento ausente) |
| D06 | `README.md:142–154` | “Ainda ausente ou em correção (P0)”: 104D, kernel-space, sep. público/privado, supervisor | 104D só parâmetro opcional em `server/dodecatiad_v2.py`; kernel-space não roda no container por design; supervisor instalado/configurável | PENDENTE DECLARADO (mistura design/pendente) |
| D07 | `README.md:156–163` | “Já fechados”: machine_id, Qdrant, writers dedup, Φ ceiling, backup/restore, content policy, sensitive modules, TDP/Tjmax | `server/content_policy.py`, `server/sensitive_modules.py`, `federation.rs:87–91`, `constants.rs:1325,1633` existem | EXECUTADO (artefatos presentes) |
| D08 | `research_report.md:265–276` | 8 ações NEW/PATCH/REFACTOR | 5 arquivos novos ausentes (`iit4.rs`, `causal_density.rs`, `streaming.rs`, `simd_trit.rs`, `adaptive_membrane.rs`); 3 existem, mas IOCTL_BATCH/LDPC/rayon-faer não aparecem | PENDENTE DECLARADO (5/8) |
| D09 | `TEORIA...:206,268,333` | v3.2: 10 modelos×30=300; 270 auditados; 11 arquivos=330 | 5 JSONs v3_clean×30=150; parquet 150 linhas; 5/10 modelos sem artefato; `/tmp` vazio | INCONSISTENTE (150 vs 300/330) |
| D10 | `POLO...:295–305` | tabela original ausente / reconstrução v2 | scripts v2 e JSONs v2 existem; `iit4_20261215` tem φ=0,0174788177, Big Φ=2695,5717138279, 511 transições | EXECUTADO (artefatos) |
| D11 | `POLO...:301` vs `:347` | `:301` 9/9 `#[test]`; `:347` 16/16 | repo: `pulsional.rs` 10 + `lib.rs` 6 = 16; music 56 | INCONSISTENTE (301 vs 347/repo) |
| D12 | `TOOL_EXPERIMENTS...:159–230` | 9 experimentos com JSON/SQLite em repos externos | `/data/evidence`, `/evidence`, `~/projects` inexistentes; `find` não localizou os nomes | EXECUTADO SEM EVIDÊNCIA LOCALIZÁVEL |
| D13 | `PROTOCOLO_EXP2...` + JSON | protocolo/patch/output; EXP-2 | `scripts/fourth_knot_exp2_stress.py` (25.787 B), `docs/studies/PROTOCOLO_EXP2_FOURTH_KNOT_STRESS.md` (12.463 B) e JSON 511 B (50 sementes, 2,26 vs 35,9, 93,7%, p=7,556929455863621e-10, δ=1,0, criteria true); patch `pulsional_fourth_knot_030_006_dwell.patch` ausente | EXECUTADO (script+protocolo+JSON; patch ausente) |
| D14 | `PSYCHOANALYTIC_NETWORK_MAP.md:409` (e 18/305–306) | “65 testes Rust verdes; 59 Python não executados (sem torch)”, citando `tests/cognitive/test_psychoanalytic_mesh.py:38` e `..._anti_regression.py:21` | `torch` ausente no venv; os 2 arquivos de teste não existem; mesh tem 89 atributos `#[test]` em src/tests (contagem de atributos, não execução) | INCONSISTENTE (caminhos inexistentes) |
| D15 | `RUNTIME_AFFECT_BAYESIAN_CONSCIOUSNESS.md:145–156` | checklist 8 itens `[x]` | `crates/omnimind-affect` existe; 19 `#[test]` em src + 4 em `tests/service_bin.rs` = 23 (confere com `POLO:324`) | EXECUTADO (artefatos; execução não reexecutada) |

**Contagens:** EXECUTADO 4 (D07, D10, D13, D15); PENDENTE DECLARADO 4 (D03, D04, D06, D08); EXECUTADO SEM EVIDÊNCIA 2 (D02, D12); INCONSISTENTE 5 (D01, D05, D09, D11, D14); FORA DE ESCOPE 0. Total 15.

**Executados sem artefato localizável:** os 9 experimentos de `TOOL_EXPERIMENTS` (repos `/data/evidence`, `/evidence`, `~/projects` ausentes); 5/10 modelos da rodada v3.2 (150/300); 126 entradas do `INDEX` (68 `/tmp` + 58 `~/.local`), incluindo `audit_pending_deepseek_20261215.md`. A ausência declarada em `POLO` de 3 artefatos originais é diferente: o próprio documento diz “ausente”.

**Pendentes sem marcador de bloqueio/publicação:** rate limit (0 ocorrências), port M2–M6/27B, 5 arquivos novos de `research_report`, 59 testes Python não executados, 104D/kernel-space/sep. público-privado/supervisor, migração 29 tarefas, checklist de release. Busca por `BLOCKED|WIP|não publicar|do not publish|gate de bloqueio` nos docs de escopo não encontrou marcador (o único “Não publicar” é recomendação de tratamento de dados em `consolidated_10models_judges_20261216.md:427`, fora do escopo experimental).

**Limitações:** ausência em `/tmp` pode ser limpeza de sistema (sem política de retenção declarada); contagens de `#[test]` são atributos, não execução; conteúdo de `audits_20261221_22/` não lido; nenhuma bateria/test reexecutado.

---

## 6. Apresentação, textos e paridade PT/EN (item 5)

### 6.1 Paridade estrutural verificada (contagens reais)

| Par | Cabeçalhos PT/EN | Níveis | Tabelas (PT/EN) | Linhas de tabela | List items | Code fences | Linhas | Bytes |
|---|---|---|---:|---:|---:|---:|---:|---:|
| `README.md` / `README.en.md` | 12 / 12 (1/10/1) | idênticos | 1 / 1 | 8 / 8 | 46 / 39 (−7) | 4 / 4 | 199 / 190 | 12.707 / 9.566 |
| `POLO_...2026.md` / `.en.md` | 28 / 28 (1/8/19) | idênticos | 11 / 11 | 68 / 68 | 90 / 90 | 0 / 0 | 395 / 396 | 85.343 / 83.763 |
| `TEORIA_...V3_2026.md` / `.en.md` | 43 / 43 (1/8/32/2) | idênticos | 19 / 19 | 163 / 163 | 79 / 79 | 0 / 0 | 562 / 566 | 105.540 / 103.779 |

Os três pares têm sequência de cabeçalhos 1:1, sem nível a mais/menos e sem seção extra/faltante. Nos manuscritos, listas e linhas de tabela são idênticas; a diferença é de datação/tamanho (PT às vezes +1 linha). No README, a estrutura de seções/tabelas/fences é igual, mas o EN tem 7 itens de lista e 35 tokens numéricos a menos (190 vs 199 linhas; 9.566 vs 12.707 bytes). Isso pode ser condensação intencional; precisa de decisão editorial, não de “correção automática”. Nota de contagem: `README.en.md` tem 190 linhas por `splitlines()` e 189 newlines (sem newline final); `README.md` tem 199/199.

Números: PT usa vírgula decimal, EN ponto; as contagens de tokens numéricos diferem em parte por formatação (POLO 1.170 vs 1.137; TEORIA 2.063 vs 2.028; README 74 vs 39). Não trate diferença de token como erro de tradução sem checar o valor.

### 6.2 Claims de manchete

- README: “36 crates Rust (29 workspace + 7 dlport)”, 14 daemons — confere com `Cargo.toml` (36 members; 29 em `crates/`, 7 em `dlport/`) e a lista de 14 daemons no exporter.
- `docs/index.html` meta/texto: “34 crates Rust” (`:7`, `:142`, `:654`) — **não confere**; são 36 membros do workspace (29 em `crates/` + 7 em `dlport/`). O README está correto; a página está desatualizada/incorreta.
- `docs/index.html` também herda o snapshot de síntese velho (item 3) e não exibe aviso de idade.

### 6.3 Lacunas monolíngues e versões

- Existem apenas 3 pares PT/EN no repo: `README.md/.en.md`, `POLO/.en.md`, `TEORIA/.en.md`. Não há EN para `COMECE_AQUI.md`, `research_report.md`, `CHANGELOG.md`, `DEPLOYMENT.md` nem para a maioria dos `docs/*.md`; isso é uma condição bilíngue seletiva, não falta de tradução de cada artefato. Se a política é “páginas públicas PT/EN”, o catálogo precisa declarar o que é PT-only.
- `docs/papers/` tem apenas PT (Borisov, Cosmo, H1–H6), sem EN; não há par.
- `TEORIA` §3.9 (linhas 301–313) tem tabela de 5 modelos v3_clean e **confere** com os JSONs: Gemma 30/30 (30×5), Magistral 30/30, DeepSeek 29/30 (20/9/1/0/0), Muse 28/30 (28/2/0/0/0), Nemotron 27/30 (27/1/0/1/1; 2 vazios, 2 any_loop, 0 deg_loop). O relatório anterior de 2 subagentes dizia “não há tabela v3_clean”; isso ficou obsoleto com a revisão atual (562 linhas vs 520). A versão atual é a fonte correta.

### 6.4 Relatório anterior: re-baseline

- O relatório `hermes_2subagents...20261224.md` usa HEAD `8b07b45` e tamanhos antigos: POLO 381/81.052 e TEORIA 520/98.872. Atual: POLO 395/85.343 (SHA `3709f292…`) e TEORIA 562/105.540 (SHA `6fccb0f8…`). Portanto achados como “C-16: sem tabela v3_clean” e “POLO 381 linhas” não valem para o HEAD atual; a auditoria deve re-baselinar. Os hashes dos dois manuscritos no manifesto (linhas 2–3) também são antigos.
- `hermes_continuidade...20261224.md` cita `docs/POLO...` com 84.508/394 e `TEORIA` com 102.456/539; também anterior. Não use esses tamanhos.

### 6.5 Achados de apresentação (verificação direta)

- `docs/index.html`: “34 crates Rust” (`:7`, `:142`, `:654`) vs. 36 membros reais (29 `crates/` + 7 `dlport/`); README diz 36 e está correto. A página precisa de 36 ou de uma composição explícita para “34”.
- `docs/index.html:13` referencia `./styles.css`, que não está no repo. `pages.yml:42` gera `_site/styles.css` a partir de `docs/input.css` + `docs/tailwind.config.js` antes do deploy; logo, o site publicado tem o CSS, mas um clone/git sem build não. Não é link quebrado no site; é dependência de build.
- Check de links nos 6 arquivos auditados (README, README.en, POLO/EN, TEORIA/EN): só `./styles.css` foi flagrado (build artifact acima); as demais referências de arquivo/âncora resolvem. A cobertura não inclui todos os `docs/*.md`.
- Lacunas monolíngues: existem apenas 3 pares PT/EN (`README`, `POLO`, `TEORIA`). `docs/papers/` é só PT; `COMECE_AQUI.md`, `research_report.md`, `CHANGELOG.md`, `DEPLOYMENT.md` e a maioria dos `docs/*.md` não têm EN. Isso é condição bilíngue seletiva, não falta de tradução de cada artefato; se a política for “páginas públicas PT/EN”, o catálogo precisa declarar o que é PT-only.
- Snapshot velho e artefato IIT 4.0 inexistente (item 3, verificado).
- `README.en.md` tem 7 itens de lista e 35 tokens numéricos a menos (item 6.1, verificado).
- `TEORIA:287` cita `human_affect_stimulus_probe_*_20261222.json`, mas os arquivos reais são `20261223` (divergência de data/nome).
- `POLO:301` 9/9 vs `:347`/repo 16/16 (item 4, verificado).
- `TEORIA:206/333` 10 modelos/300 e 11/330 vs 5/150 (item 4, verificado).
- `INDEX.md:3` 145 vs 19 existentes/126 ausentes (item 4, verificado).
- Referências a `STATUS_2026-12-10.md` e a testes Python inexistentes (item 4, verificado).
- **Limite:** a subagent de item 5 foi interrompida por tempo e não produziu resumo; não há auditoria extensiva de gramática/estilo nesta seção. Os achados acima são estruturais/contagem; uma revisão editorial fina ainda é recomendada.

---

## 7. Achados consolidados e prioridades

### P0 — antes de publicar/regenerar release

| ID | Área | Achado | Evidência | Correção |
|---|---|---|---|---|
| P0-1 | Release | 7 Parquet não rastreados; commit só mexeu no manifesto; clone recebe manifesto sem dados | `.gitignore:56`, `git ls-files` só manifest, `761deab` 12+/12- | Trackar ou publicar em destino nomeado; regenerar manifesto só com arquivos presentes |
| P0-2 | Release Parquet | 3 parquets com colunas métricas 100% nulas; `l4_diva`/`l4_v2` com nulos parciais | 7/18, 4/18, 2/9, 15/30, 45/81 | Regenerar dos JSONs/brutos; portão “nenhuma métrica 100% nula” |
| P0-3 | Índice | `INDEX.md` 145 “completo”; 126 externos ausentes; 0 entradas de `audits_20261221_22`; 12/31 raiz ausentes | `INDEX.md:3`, 3 origens, 19 repo | Reindexar com verificação; renomear “parcial”; incluir a pasta |
| P0-4 | .io | Snapshot 2 dias defasado; página publicada serve 400.571/52.959/1.273; `iit4_20261221T143240Z` inexistente | `docs/runtime_synthesis.json`, curl Pages, `synth_live.json` | Rodar exporter, validar artefato, commitar; schedule/staleness banner; escolher por timestamp |
| P0-5 | Manuscrito | `POLO:301` 9/9 vs `:347`/repo 16/16 | `grep -c '#\[test\]'` = 16 | Corrigir 301 para 16/16 (ou justificar subconjunto) |
| P0-6 | Manuscrito | `TEORIA:206/333` 10 modelos/300 e 11/330 vs 5/150 | 5 JSONs v3_clean, parquet 150 | Produzir/arquivar 5 modelos ou corrigir contagens; distinguir 300 canônico/330 bruto |
| P0-7 | Docs | `STATUS_2026-12-10.md` ausente, referenciado em 2 lugares | `COMECE_AQUI.md:241`, `NATIVE_MPS_EXPORT.md:68` | Criar o status ou remover referências |
| P0-8 | Docs | `PSYCHOANALYTIC_NETWORK_MAP.md:409` cita testes inexistentes; `torch` ausente | `tests/cognitive/` não existe; sem torch | Corrigir ficha/caminhos ou criar testes; declarar não executado |

### P1 — antes da próxima revisão/publicação

| ID | Área | Achado | Evidência | Correção |
|---|---|---|---|---|
| P1-1 | Exposição | 63 rastreados com caminho interno; 49 com texto de usuário; 10 com ambos (repo público) | classificação; GitHub API `private=false` | Redigir caminhos; mover/anonimizar texto; pre-commit scanner |
| P1-2 | README | `docs/index.html` 34 crates vs 36 reais (29+7) | `Cargo.toml` 36 members; README 36 | Corrigir para 36 ou definir “34” com composição |
| P1-3 | README.en | 7 itens de lista e 35 tokens numéricos a menos; 190 vs 199 linhas | contagem | Decidir condensação vs tradução completa; se completa, alinhar |
| P1-4 | Manifesto | `MANIFEST_SHA256.csv` 4 divergências (3 arquivos alterados + 1 mesmo tamanho/hash) | linhas 2–4 e 78 | Regerar após cada mudança; incluir timestamp/commit |
| P1-5 | Exportador | Seleção IIT 4.0 por ordenação lexical, não por timestamp; sem falha se artefato ausente | `export_pages_synthesis.py` `_collect_iit4_audits` | Escolher max timestamp; falhar explícito; teste com artefato ausente |
| P1-6 | Semântica de contadores | `last_cycle` > `cycles_total`; bus/ciclos diminuem por poda; página sem aviso | tabela §4.2 | Rotular id vs total; exibir poda/idade; documentar monotonicidade |
| P1-7 | Checklists | 5 inconsistentes + 2 sem evidência; pendentes sem gate | D01–D15 | Corrigir textos/artefatos; criar gates/status obrigatórios |
| P1-8 | Texto | `TEORIA:287` cita `..._20261222.json` mas existem `20261223`; nomes/datas divergentes | `grep` nos manuscritos | Corrigir referências |

### P2 — precisão/estrutura

| ID | Achado | Correção |
|---|---|---|
| P2-1 | `README.en` 7 list items/35 tokens a menos; decidir escopo | revisão editorial |
| P2-2 | `POLO`/`TEORIA` tamanhos/hashes antigos em relatórios e manifesto | re-baselinar hashes/tamanhos |
| P2-3 | `INDEX.md` não lista a pasta nem 12/31 raiz | reindexação |
| P2-4 | `l4_v2_homeostasis_mesh` sem `source_file` (81 linhas) | adicionar provenance/agregação explícita |
| P2-5 | `TOOL_EXPERIMENTS` afirma “irrefutável” com repos ausentes | suavizar para “não verificável neste container” ou anexar evidências |

**Nenhum achado recomenda apagar arquivo citado.** Onde há duplicata/ausência, a ação é arquitetural (mover/arquivar/renomear) com aprovação.

---

## 8. Sequência de remediação e critérios de aceite

1. **Release (P0-1/P0-2):** regenerar 3 parquets v3_clean a partir dos JSONs com métricas preenchidas; regenerar `l4_*` a partir dos JSONs brutos; decidir trackar vs publicar; regerar `manifest.json`; validar 7/7 presentes, 0 coluna métrica 100% nula (exceto o que for explicitamente omitido), chaves únicas. Aceite: `git ls-files` inclui dados (ou manifesto aponta destino público) e `manifest` == disco.
2. **Índice (P0-3/P2-3):** script de reindexação que resolve cada rota, marca ausente/efêmero, inclui `audits_20261221_22/` e os 12/31 raiz; título “catálogo parcial/verificado”. Aceite: 195/195 ou explicitamente “N ausentes por retenção”.
3. **.io (P0-4/P1-5/P1-6):** rodar exporter com o run root correto; validar iit4 por timestamp e existência; commitar `runtime_synthesis.json`; adicionar workflow agendado/checklist; exibir idade/poda; corrigir rótulo de `last_cycle`. Aceite: página publicada com generated_at recente e artefato existente.
4. **Manuscritos (P0-5/P0-6/P1-8):** corrigir 9/9→16/16; 10/300→5/150 ou produzir artefatos; corrigir datas de `human_affect` 20261222→20261223; re-rodar checador de paridade (cabeçalhos/tabelas/listas) após edição. Aceite: PT/EN 1:1 e valores compatíveis com JSONs.
5. **Exposição (P1-1):** PR de redaction de caminhos; movimentação/anonimização de texto; scanner pre-commit; `classification.csv` versionado. Aceite: 0 caminhos/texto de usuário em rastreados (ou exceção documentada).
6. **Docs ausentes (P0-7/P0-8/P1-7):** criar `STATUS_2026-12-10.md` ou remover refs; corrigir citações de testes; padronizar status/blockers nos checklists. Aceite: referências resolvem; todo item tem status/data/owner ou “fora de escopo”.
7. **Parquet/Paridade (P2):** migrar para full/release em duas camadas; CI de paridade; re-baselinar hashes/tamanhos. Aceite: 594/594 registros no pilot e igualdade estrutural PT/EN nos manuscritos.

---

## 9. Limites, falsificadores e o que não foi verificado

- Não reexecuti baterias, `cargo test`, `pytest`, PyPhi/IIT 4.0/quimb/ablações; contagens de `#[test]` são atributos, não resultados de execução.
- Não fiz leitura literatura dos 156 arquivos de `audits_20261221_22/`; apenas metadados e 3 JSONs de existência/conteúdo mínimo.
- `/tmp/omnimind/audits` pode ter sido limpo; ausência não prova que o experimento não ocorreu.
- `torch` ausente no venv canônico; os 59 testes Python do mapa não foram executados (e os arquivos citados não existem).
- Contadores vivos mudam; a comparação §4.2 é um retrato em 2026-12-24T10:08:52Z, não um séries temporal.
- O repo público foi verificado por API; não fiz sweep de forks/cache/search engine para conteúdo já exposto.
- Não há revisão legal/ética de texto de usuário; a classificação é técnica de exposição.
- Falsificadores: se o release for replicado a partir de git e os Parquet aparecerem, P0-1 cai; se o exporter for rodado e o iit4 escolher o artefato correto, P0-4/P1-5 caem; se os 5 modelos restantes forem produzidos, P0-6 cai; se a redaction eliminar caminhos/texto, P1-1 cai.

---

## 10. Apêndices

### Apêndice A — Classificação completa (195)

Caminhos relativos a `docs/reports_runtime/`; 195 arquivos. Sum: PUBLIC_SANITIZED 59 + PUBLIC_EXPOSED_PATH 48 + PUBLIC_EXPOSED_USER_TEXT 39 + PUBLIC_EXPOSED_PATH_AND_TEXT 10 + INTERNAL_WORKING 23 + LOCAL_ONLY 16.

### PUBLIC_SANITIZED — 59

- `D15_ALL_15_ELEMENTS_PROFILES_2026.md`
- `FIVE_MODEL_5X_SYNTHESIS_20261215.md`
- `LIVE_TIME_SERIES_ANALYSIS.md`
- `coding_mps_erika-qwen35-27b-post-p0_20261215T002549Z.md`
- `consolidated_10models_judges_20261216.md`
- `consolidated_10models_postfix_20261216.md`
- `d12_d27_final_state_20261218.json`
- `d15_15elements_profiles_2026.json`
- `diag_mps_erika-qwen35-27b-post-p0_1x_20261215T002238Z.md`
- `dodecatiad_formula_crosswalk_i5_vm_20261218.json`
- `e1_e2_e3_report.md`
- `e4_e6_e7_e9_report.md`
- `exp1_q_eta_orthogonality_20261223.json`
- `exp2_fourth_knot_stress_20261223.json`
- `five_model_5x_synthesis.json`
- `iit4_mesh_20261214T235946Z.json`
- `iit4_mesh_20261214T235946Z.md`
- `iit4_mesh_20261215T042816Z.json`
- `iit4_mesh_20261215T042816Z.md`
- `q19_crossdomain_reconciliation_20261218.json`
- `q19_matrix_attribution_20261218.json`
- `qd_probe_20261215T000255Z.json`
- `qd_probe_20261215T000255Z.md`
- `runtime_reconstruction_evidence_20261218.json`
- `wave_resonance_study_latest.json`
- `zenodo_lineage_2026_and_claude_convergence_20261218.json`
- `audits_20261221_22/ab_coupling_v2_20261222.md`
- `audits_20261221_22/abc_7680_summary_20261222.json`
- `audits_20261221_22/abc_bonsai_7680_summary_20261222.md`
- `audits_20261221_22/abc_erika_7680_summary_20261222.md`
- `audits_20261221_22/bio_suite_g2_hic_ecoli.json`
- `audits_20261221_22/bio_suite_g3_hic_hdf5.json`
- `audits_20261221_22/fourth_knot_exp2_20261222.json`
- `audits_20261221_22/fourth_knot_exp2_band_028_008_20261223.json`
- `audits_20261221_22/fourth_knot_exp2_band_030_006_20261223.json`
- `audits_20261221_22/fourth_knot_exp2_v2_ema_20261223.json`
- `audits_20261221_22/hermes_2subagents_pt_en_editorial_data_audit_20261224.md`
- `audits_20261221_22/hermes_judge2_3models_v2_20261223.md`
- `audits_20261221_22/hermes_judge2_psychometric_psychoanalytic_v2_20261223.md`
- `audits_20261221_22/hermes_judge2_theory_grounded_v2_20261223.md`
- `audits_20261221_22/kilo_cross_model_mesh_audit_20261221.md`
- `audits_20261221_22/kilo_judge1_3models_v2_20261223.md`
- `audits_20261221_22/kilo_judge1_theory_grounded_v2_20261223.md`
- `audits_20261221_22/oracle_falsification_v2_20261222.json`
- `audits_20261221_22/pulsional_body_ablation_v2_20261222.json`
- `audits_20261221_22/pyphi_30min_7w_20261223.json`
- `audits_20261221_22/snn_iit4_interventional_probe_v2_20261222.json`
- `audits_20261221_22/snn_probe_full_controls_20261223.json`
- `audits_20261221_22/_evidence_dodecatiad_iit/DemoSpinsVagusAdapter_baseline_2026.json`
- `audits_20261221_22/_evidence_dodecatiad_iit/DemoSpinsVagusAdapter_conditioned_2026.json`
- `audits_20261221_22/_evidence_dodecatiad_iit/DemoSpinsVagusAdapter_habituated_2026.json`
- `audits_20261221_22/_evidence_dodecatiad_iit/DemoSpinsVagusAdapter_sensitized_sos_2026.json`
- `audits_20261221_22/_evidence_dodecatiad_iit/KilomboBridgeAdapter_baseline_2026.json`
- `audits_20261221_22/_evidence_dodecatiad_iit/KilomboBridgeAdapter_conditioned_2026.json`
- `audits_20261221_22/_evidence_dodecatiad_iit/KilomboBridgeAdapter_habituated_2026.json`
- `audits_20261221_22/_evidence_dodecatiad_iit/KilomboBridgeAdapter_sensitized_sos_2026.json`
- `audits_20261221_22/_evidence_dodecatiad_iit/xor_3_symmetric.json`
- `audits_20261221_22/_evidence_dodecatiad_iit/xor_4_symmetric.json`
- `release_pack_20261224/manifest.json`

### PUBLIC_EXPOSED_PATH — 48

- `INDEX.md`
- `OPERATIONAL_FLOW_BENCHMARK.md`
- `d27_reapplicability_and_claude_conjectures_20261218.json`
- `public_interaction_benchmark_20261214T233752Z.json`
- `public_interaction_benchmark_20261214T233752Z.md`
- `audits_20261221_22/abc_3models_summary_20261222.json`
- `audits_20261221_22/bio_suite_g1_encode.json`
- `audits_20261221_22/bio_suite_g4_massspec.json`
- `audits_20261221_22/bio_suite_g5_gtex_gencode.json`
- `audits_20261221_22/hermes_8_obras_filosofia_psicanalise_runtime_20261223.md`
- `audits_20261221_22/hermes_abc_3models_psicanalitica_audit_20261222.md`
- `audits_20261221_22/hermes_analise_linguistica_limpos_20261221.md`
- `audits_20261221_22/hermes_analise_psicanalitica_respostas_20261221.md`
- `audits_20261221_22/hermes_c1_c18_concrete_proposals_20261222.md`
- `audits_20261221_22/hermes_ces_n10_amarracao_dodecatiade_20261223.md`
- `audits_20261221_22/hermes_claude_conjectures_vs_zenodo_20261221.md`
- `audits_20261221_22/hermes_continuidade_zenodo_v32_psicanalitica_20261224.md`
- `audits_20261221_22/hermes_cross_3models_7680_psicanalitica_20261222.md`
- `audits_20261221_22/hermes_cross_model_especializacao_20261221.md`
- `audits_20261221_22/hermes_docs_sha_claims_audit_20261222.md`
- `audits_20261221_22/hermes_dodecatiad_formulas_crossmapping_20261221.md`
- `audits_20261221_22/hermes_dodecatiad_iit3_iit4_exploratory_20261223.md`
- `audits_20261221_22/hermes_dodecatiade_iit_code_proposal_20261223.md`
- `audits_20261221_22/hermes_judge2_3models_v3_clean_20261223.md`
- `audits_20261221_22/hermes_judge2_l4_v2_2models_psicanalitica_20261224.md`
- `audits_20261221_22/hermes_judge2_magistral_comparativo_v3_clean_20261223.md`
- `audits_20261221_22/hermes_judge2_muse_glimmer_comparativo_v3_clean_20261224.md`
- `audits_20261221_22/hermes_latency_audit_20261221.md`
- `audits_20261221_22/hermes_multiseed_psicanalitica_linguagem_20261221.md`
- `audits_20261221_22/hermes_neuro_books_runtime_synthesis_20261222.md`
- `audits_20261221_22/hermes_onboarding_docs_audit_20261223.md`
- `audits_20261221_22/hermes_pyphi_n12_oom_debug_upstream_20261223.md`
- `audits_20261221_22/hermes_unconscious_closed_loop_audit_20261222.md`
- `audits_20261221_22/kilo_abc_3models_computational_audit_20261222.md`
- `audits_20261221_22/kilo_affect_lexemes_symbolic_damping_audit_20261223.md`
- `audits_20261221_22/kilo_audit_limpos_5120_4096_20261221.md`
- `audits_20261221_22/kilo_audit_mps_iit_baterias_20261221.md`
- `audits_20261221_22/kilo_claude_conjectures_vs_zenodo_20261221.md`
- `audits_20261221_22/kilo_cross_3models_7680_audit_20261222.md`
- `audits_20261221_22/kilo_ideias_acoplamento_auditavel_20261221.md`
- `audits_20261221_22/kilo_judge1_3models_v3_clean_20261223.md`
- `audits_20261221_22/kilo_latency_audit_20261221.md`
- `audits_20261221_22/kilo_multiseed_mps_audit_20261221.md`
- `audits_20261221_22/kilo_nemotron30b_deepseek32b_judge_audit_20261223.md`
- `audits_20261221_22/kilo_ponte_rust_bio_estudos_20261221.md`
- `audits_20261221_22/kilo_psychometric_psychoanalytic_nemotron_vs_gemma_v2_20261223.md`
- `audits_20261221_22/kilo_standby_modules_audit_20261222.md`
- `audits_20261221_22/pyphi_n12_continuous_7w_20261223.json`

### PUBLIC_EXPOSED_USER_TEXT — 39

- `audits_20261221_22/human_affect_stimulus_probe_20261222.json`
- `audits_20261221_22/human_affect_stimulus_probe_bonsai_seed5_20261222.json`
- `audits_20261221_22/human_affect_stimulus_probe_deepseek_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_deepseek_seed5_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_deepseek_v2_damped_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_deepseek_v2_damped_seed1337_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_deepseek_v2_damped_seed5_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_deepseek_v3_clean_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_erika_20261222.json`
- `audits_20261221_22/human_affect_stimulus_probe_erika_seed5_20261222.json`
- `audits_20261221_22/human_affect_stimulus_probe_gemma26b_v3_clean_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_gemma_20261222.json`
- `audits_20261221_22/human_affect_stimulus_probe_gemma_seed5_20261222.json`
- `audits_20261221_22/human_affect_stimulus_probe_gemma_v2_damped_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_gemma_v2_damped_seed1337_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_gemma_v2_damped_seed5_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_magistral_v3_clean_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_muse_glimmer_v3_clean_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_nemotron_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_nemotron_seed5_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_nemotron_v2_damped_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_nemotron_v2_damped_seed1337_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_nemotron_v2_damped_seed5_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_nemotron_v3_clean_20261223.json`
- `audits_20261221_22/human_affect_stimulus_probe_qwen35_base_20261222.json`
- `audits_20261221_22/human_affect_stimulus_probe_qwen35_base_seed5_20261222.json`
- `audits_20261221_22/two_net_bonsai_27b_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_deepseek_32b_v2_damped_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_deepseek_32b_v3_clean_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_deepseek_32b_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_gemma_26b_v2_damped_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_gemma_26b_v3_clean_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_gemma_26b_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_magistral_2506_v3_clean_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_muse_glimmer_30b_v3_clean_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_nemotron_30b_v2_damped_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_nemotron_30b_v3_clean_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_nemotron_30b_vs_gemma_e2b_20261223.json`
- `audits_20261221_22/two_net_qwen35_vs_gemma_e2b_20261223.json`

### PUBLIC_EXPOSED_PATH_AND_TEXT — 10

- `audits_20261221_22/signifier_homeostasis_deepseek_32b_7680_3seeds_sanitized_20261223.json`
- `audits_20261221_22/signifier_homeostasis_deepseek_32b_v2_damped_5seeds_sanitized_20261223.json`
- `audits_20261221_22/signifier_homeostasis_deepseek_32b_v3_clean_sanitized_20261223.json`
- `audits_20261221_22/signifier_homeostasis_gemma_26b_v2_damped_5seeds_sanitized_20261223.json`
- `audits_20261221_22/signifier_homeostasis_gemma_26b_v3_clean_sanitized_20261223.json`
- `audits_20261221_22/signifier_homeostasis_magistral_2506_v3_clean_sanitized_20261223.json`
- `audits_20261221_22/signifier_homeostasis_muse_glimmer_30b_v3_clean_sanitized_20261223.json`
- `audits_20261221_22/signifier_homeostasis_nemotron_30b_7680_3seeds_sanitized_20261223.json`
- `audits_20261221_22/signifier_homeostasis_nemotron_30b_v2_damped_5seeds_sanitized_20261223.json`
- `audits_20261221_22/signifier_homeostasis_nemotron_30b_v3_clean_sanitized_20261223.json`

### INTERNAL_WORKING — 23

- `audits_20261221_22/MANIFEST_SHA256.csv`
- `audits_20261221_22/bench_full.jsonl`
- `audits_20261221_22/iit_n_scaling_sia_20261223.jsonl`
- `audits_20261221_22/pyphi_n12_continuous_7w_20261223.jsonl`
- `audits_20261221_22/snn_probe_sia_diagnostics_20261223.jsonl`
- `audits_20261221_22/_evidence_dodecatiad_iit/mesh_diag_1.out`
- `audits_20261221_22/_evidence_dodecatiad_iit/mesh_diag_2.out`
- `audits_20261221_22/_evidence_dodecatiad_iit/mesh_diag_3.out`
- `audits_20261221_22/_evidence_dodecatiad_iit/mesh_diag_4.out`
- `audits_20261221_22/_evidence_dodecatiad_iit/n10_sia_ub.jsonl`
- `audits_20261221_22/_evidence_dodecatiad_iit/noisy_n3.out`
- `audits_20261221_22/_evidence_dodecatiad_iit/noisy_n5.out`
- `audits_20261221_22/_evidence_dodecatiad_iit/noisy_n7_focused.out`
- `audits_20261221_22/iit_exp_20261223/bench_full.jsonl`
- `audits_20261221_22/iit_exp_20261223/bench_matrix2.jsonl`
- `audits_20261221_22/iit_exp_20261223/bench_n.py`
- `audits_20261221_22/iit_exp_20261223/diag_sia.py`
- `audits_20261221_22/iit_exp_20261223/full_controls.py`
- `audits_20261221_22/iit_exp_20261223/run_full.sh`
- `audits_20261221_22/iit_exp_20261223/run_matrix2.sh`
- `audits_20261221_22/iit_exp_20261223/smoke3.py`
- `audits_20261221_22/iit_exp_20261223/smoke4.py`
- `audits_20261221_22/iit_exp_20261223/smoke5.py`

### LOCAL_ONLY — 16

- `audits_20261221_22/hermes_judge2_l4_3models_psicanalitica_20261224.md`
- `audits_20261221_22/hermes_sub1_polo_pulso_pt_en_audit_20261224.md`
- `audits_20261221_22/hermes_sub2_teoria_psico_pt_en_audit_20261224.md`
- `audits_20261221_22/iit_n_prime_probe_20261223.log`
- `audits_20261221_22/pyphi_n12_nocache_continuous_7w_20261223.jsonl`
- `audits_20261221_22/iit_exp_20261223/full_matrix.log`
- `audits_20261221_22/iit_exp_20261223/n12_modes.log`
- `audits_20261221_22/iit_exp_20261223/prime_probe.log`
- `audits_20261221_22/iit_exp_20261223/__pycache__/bench_n.cpython-313.pyc`
- `release_pack_20261224/l4_coding_summary.parquet`
- `release_pack_20261224/l4_diag_summary.parquet`
- `release_pack_20261224/l4_diva_summary.parquet`
- `release_pack_20261224/l4_v2_homeostasis_mesh.parquet`
- `release_pack_20261224/v3_clean_human_affect.parquet`
- `release_pack_20261224/v3_clean_signifier_items.parquet`
- `release_pack_20261224/v3_clean_two_net_summary.parquet`

### Apêndice B — Divergências do `MANIFEST_SHA256.csv`

| Arquivo | Manifesto bytes/hash | Disco bytes/hash | Observação |
|---|---|---|---|
| `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` | 80.886 / `d9f064ba8453762e638bbd4d15f4f0767ebdc8f88a5e3947b9317c9223993580` | 85.343 / `3709f2927aafdcd6c04bb8b7e072aff0de491b74471108e8d7fecc62f9f31958` | editado depois de 15184a2b |
| `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md` | 101.269 / `527d6ca4fae62011ddfa4e17df0f5a844a076d171890c05d1cfd6f8d1c3b5520` | 105.540 / `6fccb0f87ebb2d98eeaf985a9a038649bc5bf501954e3aa6238ebebbb5c5fbf5` | editado depois |
| `docs/ELUCUBRATIONS_OF_THE_OPERATOR_2026.md` | 148.994 / `50eaa5f3f0e4f83bf4410a7747e67bab0e451bed89798ee5eab948fb5a6f` | 155.398 / `bbf4bcb21135...` (prefixo medido) | editado depois |
| `audits.../snn_iit4_interventional_probe_v2_20261222.json` | 2.207 / `21b24f63e45d9c3c145d45deeed700eff930919ddb8b0e3b6c4005aa8c40d93b` | 2.207 / `d53ad66f4c74...` (prefixo medido) | mesmo tamanho, hash muda (commit 5bcb649) |

### Apêndice C — Auditoria de nulos/constantes dos Parquet

| Parquet | Linhas | Colunas | Nulos totais | Colunas 100% nulas | Nulos parciais |
|---|---:|---:|---:|---|---|
| `v3_clean_signifier_items` | 150 | 18 | 1.050 | 7 (behavior_ok, rubric_5, any_degenerate_loop, degenerate_loop, over_refusal, t0_eff_rank, t1_eff_rank) | — |
| `v3_clean_human_affect` | 30 | 18 | 120 | 4 (manifest_pre, latent_pre, manifest_post, latent_post) | — |
| `v3_clean_two_net_summary` | 13 | 9 | 26 | 2 (stop_count, length_count) | — |
| `l4_diva_summary` | 30 | 13 | 15 | 0 | `chi4_fidelity_mean` 15 |
| `l4_diag_summary` | 24 | 15 | 0 | 0 | — |
| `l4_coding_summary` | 6 | 13 | 0 | 0 | — |
| `l4_v2_homeostasis_mesh` | 81 | 27 | 45 | 0 | `score` 45 |

### Apêndice D — Conversão integral pilotada

| Fonte | JSON bytes | Parquet bytes | Linhas | Colunas | Fator |
|---|---:|---:|---:|---:|---:|
| signifier (10) | 7.218.036 | 913.809 | 360 | 36 | 7,90× |
| human_affect (26) | 983.938 | 52.917 | 156 | 29 | 18,59× |
| two_net (13) | 455.146 | 33.659 | 78 | 20 | 13,52× |
| **Total** | **8.657.120** | **1.000.385** | **594** | — | **8,66×** |

### Apêndice E — Comandos reais (resumo)

```
git -C /content/omnimind-native status --short --ignored
git -C /content/omnimind-native ls-files docs/reports_runtime | wc -l
find docs/reports_runtime -type f | wc -l
du -sh docs/reports_runtime
grep -c '^| `docs/reports_runtime`' docs/reports_runtime/INDEX.md   # 19
ls -A /tmp/omnimind/audits | wc -l                                  # 0
ls -d ~/.local/share/omnimind/audits                                 # inexistente
/content/venvs/omnimind/bin/python scripts/export_pages_synthesis.py --output .../synth_live.json
jq '.generated_at_utc, .summary.bus.events_total, .kernel_and_engines.cycles_total, .erika_brain.llm_coupling_events.total' docs/runtime_synthesis.json
curl -s https://fahbrain-omnimind.github.io/omnimind-native/runtime_synthesis.json | jq -r '.generated_at_utc'
grep -c '#\[test\]' crates/omnimind-spiking/src/pulsional.rs        # 10
cat crates/omnimind-spiking/src/*.rs crates/omnimind-spiking/tests/*.rs | grep -c '#\[test\]'  # 16
find . -name 'signifier_homeostasis_*_v3_clean*.json' | wc -l        # 5
grep -n '9/9\|16/16' docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md
grep -n 'N = 300\|330` registros' docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md
ls docs/STATUS_2026-12-10.md                                          # inexistente
ls tests/cognitive/                                                   # inexistente
ls -d /content/venvs/omnimind/lib/python3.13/site-packages/torch      # inexistente
ls -d /data/evidence /evidence ~/projects                             # inexistentes
git show --stat HEAD                                                  # só manifest.json
```

### Apêndice F — Hashes/tamanhos atuais dos pares e delta frente ao relatório anterior

| Arquivo | Atual bytes/linhas | SHA-256 | Relatório anterior |
|---|---|---|---|
| `README.md` | 12.707 / 199 | `bbcc15e3…` | — |
| `README.en.md` | 9.566 / 190 | `79af4f0d…` | — |
| `POLO...2026.md` | 85.343 / 395 | `3709f2927aaf…` | 81.052 / 381 (HEAD 8b07b45) |
| `POLO...2026.en.md` | 83.763 / 396 | `ddbe84f87…` | 79.440 / 382 |
| `TEORIA...2026.md` | 105.540 / 562 | `6fccb0f87e…` | 98.872 / 520 |
| `TEORIA...2026.en.md` | 103.779 / 566 | `85d7f332ec…` | 97.097 / 522 |

---

**Fim do relatório.** Nenhum arquivo do repo foi modificado; a evidência acima é de leitura/comando em 2026-12-24, com a ressalva de que `/tmp` é efêmero e que a síntese ao vivo muda com os bancos.

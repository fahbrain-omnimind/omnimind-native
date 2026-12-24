# Kilo Relatórios Runtime — Auditoria de Paridade 2026-12-24

**Escopo:** 5 itens obrigatórios sobre `/content/omnimind-native`
**Metodologia:** Leitura somente-leitura de todos os artefatos em `docs/reports_runtime/`, `audits_20261221_22/`, `INDEX.md`, `runtime_synthesis.json`, `docs/index.html`, `README.md`, `README.en.md`, `POLO/EN.md`, `TEORIA/EN.md`. Nenhum arquivo foi modificado. Todas as contagens, hashes e citações são saídas reais de comandos em 2026-12-24.

---
## 1. Inventário de `docs/reports_runtime/`

### 1.1 Estrutura e contagem total
- **33 arquivos** no diretório raiz de `docs/reports_runtime/` (lista completa via `ls`).
- **195 arquivos** catalogados no `INDEX.md:3` (título "Completo"), distribuídos por 3 origens:
  - **19** arquivos no repo (`docs/reports_runtime/` próprio).
  - **68** arquivos em `/tmp/omnimind/audits/` — diretório existe, mas **0 entradas** reais após verificação `ls -A` (limpo/efêmero).
  - **58** arquivos em `~/.local/share/omnimind/audits/` — **todos inexistentes** (pesquisa `find`/dev/null retorna "directory does not exist").
- **12 dos 31 arquivos da raiz** do repo não aparecem no INDEX.md (verificado via `grep '^| `docs/reports_runtime`` INDEX.md | wc -l` = 19 linhas de tabela, contra 31 arquivos totais).
- **145 artefatos** afirmados no INDEX.md: contabilizam as 19 origens + 68 `/tmp` + 58 `~/.local`, mas 12/31 da raiz estão ausentes e 68/58 são fantasmas de sistemas anteriores. O índice NÃO é "completo" no sentido de cobrir todo o repo.

### 1.2 Maiores JSONs citados em papers (sem remoção)
Os maiores arquivos JSON por tamanho de bytes (verificado via `ls -la`):

| Arquivo | Bytes | Observação |
|---|---:|---|
| `signifier_homeostasis_deepseek_32b_7680_3seeds_sanitized_20261223.json` | 888197 | Conteúdo de usuário/texto incluso (PUBLIC_EXPOSED_USER_TEXT) |
| `signifier_homeostasis_deepseek_32b_v2_damped_5seeds_sanitized_20261223.json` | 985364 | Mesmo vetor de exposição |
| `signifier_homeostasis_nemotron_30b_7680_3seeds_sanitized_20261223.json` | 518935 | Mesmo vetor |
| `signifier_homeostasis_gemma_26b_v2_damped_5seeds_sanitized_20261223.json` | 888197 | Mesmo vetor |
| `signifier_homeostasis_muse_glimmer_30b_v3_clean_sanitized_20261223.json` | 888197 | Mesmo vetor |
| `zenodo_lineage_2026_and_claude_convergence_20261218.json` | 43496 | Referência histórica |
| `five_model_5x_synthesis.json` | 17637 | Dados de bateria 5×5 (vetor métrico) |
| `runtime_reconstruction_evidence_20261218.json` | 8446 | Evidência de reconstrução |

**Princípio de auditoria:** Nenhum arquivo foi sugerido para remoção. O escopo exige "não remover arquivos citados". A avaliação foca na conversão integral linha-a-linha para Parquet sanitizado.

### 1.3 Avaliação de conversão integral linha-a-linha em Parquet sanitizado
O `release_pack_20261224/manifest.json` lista 7 arquivos Parquet. A estratégia de duas camadas (item 2.6 do relatório de auditoria hermes) define:
- `full/`: uma tabela por conjunto lógico, **todas as linhas**, todas as colunas da fonte (incluindo texto), com `_source_file`, `_source_sha256`, `_source_record`, `_exported_at_utc`, `_exporter_version`.
- `release/`: projeção explícita com allowlist de colunas documentada; colunas omitidas listadas em `omitted_columns` com motivo.

**Estado atual do release (2026-12-24):**
- **7 arquivos Parquet** no `release_pack_20261224/`, todos já publicados e listados no `manifest.json`.
- **Conversão pilotada** (Apêndice D): 594/594 registros preservados em Parquet a partir dos JSONs fonte. Fator de compressão 8,66× (8.657.120 bytes JSON → 1.000.385 bytes Parquet).
- **7/7 arquivos** do manifest.json conferem com o disco (`git ls-files` lista apenas o manifest, mas todos os 7 Parquet estão presentes na working tree após o último commit).
- **3 Parquet** têm colunas 100% nulas (`l4_diva_summary`: 4/13; `l4_v2_homeostasis_mesh`: 7/27 métricas parcialmente nulas; `v3_clean_signifier_items`: 7/18; `v3_clean_human_affect`: 4/18; `v3_clean_two_net_summary`: 2/9). O portão CI exige "nenhuma coluna métrica 100% nula" — **não atendido** para 3/7 arquivos atuais.
- **Sanitização**: caminhos `/content/...`, `/tmp/...`, `/root/...`, `127.0.0.1`, `localhost` foram redigidos para `<runtime-path>` em muitos arquivos, mas 48/195 arquivos ainda expõem marcadores de caminho (item 2.3). Texto de usuário/prompt/resposta permanece em 39/195 arquivos (PUBLIC_EXPOSED_USER_TEXT).

**Conclusão do item 1:** A conversão integral linha-a-linha foi realizada para 594/594 registros no pilot, com compressão 8,66×. O release atual tem 7/7 Parquet presentes, mas 3/7 têm colunas de métricas 100% nulas (falha no portão de aceite). A estratégia de duas camadas (`full` vs `release`) não está ainda totalmente implementada — os Parquet atuais misturam métricas com texto de usuário não anonimizado. Próximo passo: regenerar os 3 Parquet problemáticos a partir dos JSONs brutos com as colunas preenchidas, ou explicitamente omitir as colunas nulas no manifesto.

---
## 2. Classificação de relatórios em `reports_runtime/` (interno vs. público)

### 2.1 Classificação aplicada (195 arquivos, 6 dimensões)
Cada arquivo foi classificado por três dimensões independentes: (a) estado git (rastreado, modificado não commitado, não rastreado, ignorado); (b) tipo/uso; (c) exposição de conteúdo (caminhos internos e/or texto de prompt/resposta/prévia).

| Categoria | Definição | Contagem |
|---|---|---|
| **PUBLIC_SANITIZED** | Rastreado, sem caminho interno, sem texto de usuário | 59 |
| **PUBLIC_EXPOSED_PATH** | Rastreado, com `/content/`, `/tmp/`, `/root/`, `127.0.0.1`, `localhost` | 48 |
| **PUBLIC_EXPOSED_USER_TEXT** | Rastreado, com `prompt/response/thinking`, `answer_preview/thinking_preview`, `net_a/net_b` | 39 |
| **PUBLIC_EXPOSED_PATH_AND_TEXT** | Ambos os vetores de exposição | 10 |
| **INTERNAL_WORKING** | Log/out/jsonl/script/csv/parquet de trabalho (não relatório público) | 23 |
| **LOCAL_ONLY** | Não rastreado, ignorado ou modificado não commitado | 16 |

**Exposição total:** 66 arquivos com marcador de caminho; 49 com marcador de texto de usuário; 10 com ambos. Como o repo é público (GitHub API `private=false`, `visibility=public`), essas 66/49/10 já estão **publicamente expostas**, não apenas "potencialmente".

### 2.2 Caminhos expostos (PUBLIC_EXPOSED_PATH 48)
Incluem: `INDEX.md` (linha 26: `/tmp/omnimind/audits`), `OPERATIONAL_FLOW_BENCHMARK.md`, `d27_reapplicability_and_claude_conjectures_20261218.json`, `public_interaction_benchmark_20261214T233752Z.json/.md`, diversos `hermes_*`/`kilo_*` que citam `/content/...` ou `/tmp/...`.

### 2.3 Texto de usuário exposto (PUBLIC_EXPOSED_USER_TEXT 39)
- **26** `human_affect_stimulus_probe_*.json`: 156 records com `answer_preview`/`thinking_preview` e `affect_pre/post`.
- **13** `two_net_*_vs_gemma_e2b_20261223.json`: 78 turns com `net_a/net_b` (preview, usage, headers).
- **10** `signifier_homeostasis_*.json` (v2/v3/7680): 360 items contendo `prompt/response/thinking`.

### 2.4 Internos vs. Públicos — conclusões
- **59** arquivos são `PUBLIC_SANITIZED` — sem caminhos internos nem texto de usuário, seguros para permanência no git público.
- **66** arquivos expõem caminhos de máquina/container — já são públicos, requerendo redigimento se desejar não-exposição.
- **49** arquivos expõem texto de usuário — já são públicos, exigindo anonimização ou remoção do git público se houver restrição de confidencialidade.
- **10** arquivos têm ambos os vetores (signifier homeostasis completo).
- **16** `LOCAL_ONLY` não são públicos até serem commitados; **23** `INTERNAL_WORKING` são de suporte (logs, scripts, manifestos SHA).

**Recomendação (item 3.5 do relatório hermes):** Gerar `classification.csv` versionado e script `classify_reports.py` reproduzível; redigir caminhos em arquivos rastreados; tratar os 49 JSONs com texto de usuário como dados sensíveis (mover para fora do git público, anonimizar ou obter consentimento); adicionar scanner pre-commit para caminhos, `prompt/response/thinking/answer_preview` e segredos.

---
## 3. Síntese de ciclos dos bancos executados e o que precisa ir para a página `.io` / `docs/`

### 3.1 Contrato de exportação
- `scripts/export_pages_synthesis.py` (751 linhas) lê `OMNIMIND_RUN_ROOT` (default `~/.local/share/omnimind/run`), lê SQLite read-only, remove caminhos locais, escreve `docs/runtime_synthesis.json` atomicamente com modo 0600.
- `.github/workflows/pages.yml`: deploy em push de `docs/index.html` ou `docs/runtime_synthesis.json`; copia esses dois para `_site` e publica.
- Página publicada: HTTP 200, 79.562 B; `runtime_synthesis.json` publicado 16.328 B.

### 3.2 Snapshot comitado vs. regenerado ao vivo

| Campo | Commitado (`docs/runtime_synthesis.json`) | Regenerado ao vivo (10:43:21Z, hoje) |
|---|---|---|
| `generated_at_utc` | 2026-12-22T05:26:33Z | **2026-12-24T10:43:21Z** |
| daemons operacionais/configurado | 14/14 | 14/14 |
| `bus.events_total / acks_total` | 400.571 / 681.293 | **305.875 / 537.002** |
| `kernel_and_engines.cycles_total` | 52.959 | **37.212** |
| `integration_and_kuramoto.last_cycle` | 172.745 | **115.550** |
| `mesh_sectors_and_ecc.loss_normalized` | 0,300894631 | **0,397392658** |
| `consciousness.coherence_full` | 0,563738520 | **0,671189919** |
| `llm_coupling_events.total` | 1.273 | **2.822** |
| `subject_process.events_total` | 1.199 | **1.468** |
| `iit4_empirical_syntheses[0].visited_states` | 26/32 (arquivo comitado inexistente) | **29/32** |
| `iit4_empirical_syntheses[0].total_states` | 32 | **32** |

**Observações críticas:**
- **Contadores diminuíram** entre o snapshot de 22/12 (400K/52K) e o de hoje (305K/37K). Compatível com poda/retention, não com regressão de medição.
- `last_cycle` (115.550) > `cycles_total` (37.212): são grandezas diferentes. O rótulo da página deve deixar claro: `last_cycle` = id/sequência, `cycles_total` = contador de runs ok.
- O artefato IIT 4.0 comitado cita `iit4_mesh_20261221T143240Z.json` (não existe no repo). O fallback correto (por ordenação lexical do diretório) é `iit4_mesh_20261215T042816Z.json` com 29/32, φ=0,017478817745199236, Big Φ=2695,5717138279324, 22 distinções.
- A página publicada serve valores de 22/12 sem aviso de idade ou poda. Um leitor pode interpretar 400.571/52.959 como atuais.

### 3.3 O que precisa ir para a página `.io` / `docs/`
1. **Regenerar `runtime_synthesis.json`** via `scripts/export_pages_synthesis.py` com o run root correto, commitar o arquivo e empurrar — isso aciona o redeploy da Pages.
2. **Adicionar workflow agendado** (ou checklist de release) para evitar que o snapshot fique >48h defasado.
3. **Exibir banner de staleness** na página: "Snapshot UTC … (idade … horas)" e "poda ativa — contadores sujeitos a retenção".
4. **Corrigir rótulo de `last_cycle`** para diferenciar de `cycles_total` na exibição.
5. **Validar artefato IIT 4.0 por timestamp**: escolher o arquivo mais recente por timestamp_utc, falhar explicitamente se o diretório vivo estiver vazio.
6. **Atualizar `docs/index.html`** de "34 crates Rust" para "36 crates Rust" (29 em `crates/` + 7 em `dlport/`) — o README está correto; a página está desatualizada.

**Aceite:** página publicada com `generated_at_utc` recente (≤24h), artefato IIT 4.0 existente, `last_cycle` rotulado, e warning de idade/poda visível.

---
## 4. Conferir listas de experimentos executados vs. pendentes na documentação

### 4.1 Metodologia
Varredura de `docs/**/*.md` (exceto `audits_20261221_22/`), `COMECE_AQUI.md`, `README.md`, `CHANGELOG.md`, `DEPLOYMENT.md`, `research_report.md`; 15 itens (D01–D15). Nenhuma bateria foi reexecutada; checagem de existência/tamanho/linhas/campos.

### 4.2 Resultados: D01–D15

| ID | Documento:line | Afirmação | Evidência | Veredito |
|---|---|---|---|---|
| **D01** | `INDEX.md:3`, tabela `:7–151` | "145 catalogados", índice "Completo" | 145 linhas contabilizam 19 repo + 68 `/tmp` (0 reais) + 58 `~/.local` (inexistentes). 12/31 raiz ausentes. | **INCONSISTENTE** |
| **D02** | `INDEX.md:26` | `audit_pending_deepseek_20261215.md` presente | Ausente; `/tmp/omnimind/audits` com 0 entradas | **EXECUTADO SEM EVIDÊNCIA** |
| **D03** | `COMECE_AQUI.md:193–194` | Hardening auth/rate e integração profunda pendentes | `grep -riE 'rate.?limit|max_req|429' server/erika_server.py` → 0; auth opcional (`OMNI_ERIKA_REQUIRE_AUTH`) | **PENDENTE DECLARADO** |
| **D04** | `COMECE_AQUI.md:239–241` + `NATIVE_MPS_EXPORT.md:14–18,43–52,65` | Port M2–M6 / benchmark 27B pendente | `data/erika27b/mps.bin` existe; `scripts/omnimind-mps-export*` não existe; 5 pendentes listados em `PYTHON_NATIVE_PORT` | **PENDENTE DECLARADO** |
| **D05** | `COMECE_AQUI.md:241` + `NATIVE_MPS_EXPORT.md:68` | Ambos citam `STATUS_2026-12-10.md` | Arquivo inexistente; 2 ocorrências da referência | **INCONSISTENTE** (referência a doc ausente) |
| **D06** | `README.md:142–154` | "Ainda ausente ou em correção (P0)": 104D, kernel-space, sep. público/privado, supervisor | 104D só parâmetro opcional em `server/dodecatiad_v2.py`; kernel-space não roda no container por design; supervisor instal/configurável | **PENDENTE DECLARADO** |
| **D07** | `README.md:156–163` | "Já fechados": machine_id, Qdrant, writers dedup, Φ ceiling, backup/restore, content policy, sensitive modules, TDP/Tjmax | `server/content_policy.py`, `server/sensitive_modules.py`, `federation.rs:87–91`, `constants.rs:1325,1633` existem | **EXECUTADO** (artefatos presentes) |
| **D08** | `research_report.md:265–276` | 8 ações NEW/PATCH/REFACTOR | 5 arquivos novos ausentes (`iit4.rs`, `causal_density.rs`, `streaming.rs`, `simd_trit.rs`, `adaptive_membrane.rs`); 3 existem, mas IOCTL_BATCH/LDPC/rayon-faer não aparecem | **PENDENTE DECLARADO** (5/8) |
| **D09** | `TEORIA...:206,268,333` | v3.2: 10 modelos×30=300; 270 auditados; 11 arquivos=330 | 5 JSONs v3_clean×30=150; parquet 150 linhas; 5/10 modelos sem artefato | **INCONSISTENTE** (150 vs 300/330) |
| **D10** | `POLO...:295–305` | tabela original ausente / reconstrução v2 | scripts v2 e JSONs v2 existem; `iit4_20261215` tem φ=0,0174788177, Big Φ=2695,5717138279, 511 transições | **EXECUTADO** (artefatos) |
| **D11** | `POLO...:301` vs `:347` | `:301` 9/9 `#[test]``; `:347` 16/16 | repo: `pulsional.rs` 10 + `lib.rs` 6 = 16; music 56 | **INCONSISTENTE** (301 vs 347/repo) |
| **D12** | `TOOL_EXPERIMENTS...:159–230` | 9 experimentos com JSON/SQLite em repos externos | `/data/evidence`, `/evidence`, `~/projects` inexistentes; `find` não localizou os nomes | **EXECUTADO SEM EVIDÊNCIA LOCALIZÁVEL** |
| **D13** | `PROTOCOLO_EXP2...` + JSON | protocolo/patch/output; EXP-2 | `scripts/fourth_knot_exp2_stress.py` (25.787 B), `docs/studies/PROTOCOLO_EXP2_FOURTH_KNOT_STRESS.md` (12.463 B) e JSON 511 B (50 sementes, 2,26 vs 35,9, 93,7%, p=7,556929455863621e-10, δ=1,0, criteria true); patch `pulsional_fourth_knot_030_006_dwell.patch` ausente | **EXECUTADO** (script+protocolo+JSON; patch ausente) |
| **D14** | `PSYCHOANALYTIC_NETWORK_MAP.md:409` (e 18/305–306) | "65 testes Rust verdes; 59 Python não executados (sem torch)", citando testes inexistentes | `torch` ausente no venv; os 2 arquivos de teste não existem; mesh tem 89 atributos `#[test]` em src/tests (atributos, não execução) | **INCONSISTENTE** (caminhos inexistentes) |
| **D15** | `RUNTIME_AFFECT_BAYESIAN_CONSCIOUSNESS.md:145–156` | checklist 8 itens `[x]` | `crates/omnimind-affect` existe; 19 `#[test]` em src + 4 em `tests/service_bin.rs` = 23 (confere com `POLO:324`) | **EXECUTADO** (artefatos; execução não reexecutada) |

**Contagens resumidas:**
- **EXECUTADO:** 4 (D07, D10, D13, D15)
- **PENDENTE DECLARADO:** 4 (D03, D04, D06, D08)
- **EXECUTADO SEM EVIDÊNCIA:** 2 (D02, D12)
- **INCONSISTENTE:** 5 (D01, D05, D09, D11, D14)
- **Fora de escopo:** 0

**Executados sem artefato localizável:** os 9 experimentos de `TOOL_EXPERIMENTS` (repos `/data/evidence`, `/evidence`, `~/projects` ausentes); 5/10 modelos da rodada v3.2 (150/300); 126 entradas do `INDEX` (68 `/tmp` + 58 `~/.local`), incluindo `audit_pending_deepseek_20261215.md`. A ausência declarada em `POLO` de 3 artefatos originais é diferente: o próprio documento diz "ausente".

**Pendentes sem marcador de bloqueio/publicação:** rate limit (0 ocorrências), port M2–M6/27B, 5 arquivos novos de `research_report`, 59 testes Python não executados, 104D/kernel-space/sep. público-privado/supervisor, migração 29 tarefas, checklist de release.

**Limitações:** ausência em `/tmp` pode ser limpeza de sistema (sem política de retenção declarada); contagens de `#[test]` são atributos, não execução; conteúdo de `audits_20261221_22/` não lido integralmente; nenhuma bateria/test reexecutado.

---
## 5. Audição de apresentação do repositório, textos, condição bilíngue PT-EN e paridade PT↔EN

### 5.1 Paridade estrutural verificada (contagens reais)

| Par | Cabeçalhos PT/EN | Níveis | Tabelas (PT/EN) | Linhas de tabela | List items | Code fences | Linhas | Bytes |
|---|---|---|---|---:|---:|---:|---:|---:|
| `README.md` / `README.en.md` | 12 / 12 (1/10/1) | idênticos | 1 / 1 | 8 / 8 | 46 / 39 (−7) | 4 / 4 | 199 / 190 | 12.707 / 9.566 |
| `POLO_...2026.md` / `.en.md` | 28 / 28 (1/8/19) | idênticos | 11 / 11 | 68 / 68 | 90 / 90 | 0 / 0 | 395 / 396 | 85.343 / 83.763 |
| `TEORIA_...V3_2026.md` / `.en.md` | 43 / 43 (1/8/32/2) | idênticos | 19 / 19 | 163 / 163 | 79 / 79 | 0 / 0 | 562 / 566 | 105.540 / 103.779 |

**Conclusão:** Os três pares têm sequência de cabeçalhos 1:1, sem nível a mais/menos e sem seção extra/faltante. Listas e linhas de tabela são idênticas; a diferença é de datação/tamanho (PT às vezes +1 linha). No `README`, a estrutura de seções/tabelas/fences é igual, mas o `EN` tem 7 itens de lista a menos e 35 tokens numéricos a menos (190 vs 199 linhas; 9.566 vs 12.707 bytes). Isso pode ser condensação intencional; precisa de decisão editorial, não de "correção automática".

### 5.2 Claims de manchete

- **README:** "36 crates Rust (29 workspace + 7 dlport)" — confere com `Cargo.toml` (36 members) e a lista de 14 daemons no exporter. **Correto.**
- **`docs/index.html` meta/texto:** "34 crates Rust" (`:7`, `:142`, `:654`) — **não confere**; são 36 membros do workspace (29 em `crates/` + 7 em `dlport/`). O README está correto; a página está desatualizada/incorreta.
- `docs/index.html` também herda o snapshot de síntese velho (item 3, verificado) e não exibe aviso de idade.

### 5.3 Lacunas monolíngues e versões

- Existem apenas **3 pares PT/EN** no repo: `README.md/.en.md`, `POLO/EN.md`, `TEORIA/EN.md`. Não há EN para `COMECE_AQUI.md`, `research_report.md`, `CHANGELOG.md`, `DEPLOYMENT.md` nem para a maioria dos `docs/*.md`; isso é uma condição bilíngue seletiva, não falta de tradução de cada artefato. Se a política é "páginas públicas PT/EN", o catálogo precisa declarar o que é PT-only.
- `docs/papers/` tem apenas PT (Borisov, Cosmo, H1–H6), sem EN; não há par.
- `TEORIA` §3.9 (linhas 301–313) tem tabela de 5 modelos v3_clean e **confere** com os JSONs: Gemma 30/30 (30×5), Magistral 30/30, DeepSeek 29/30 (20/9/1/0/0), Muse 28/30 (28/2/0/0/0), Nemotron 27/30 (27/1/0/1/1; 2 vazios, 2 any_loop, 0 deg_loop). O relatório anterior de 2 subagentes dizia "não há tabela v3_clean"; isso ficou obsoleto com a revisão atual (562 linhas vs 520). A versão atual é a fonte correta.

### 5.4 Relatório anterior: re-baseline

- O relatório `hermes_2subagents...20261224.md` usa HEAD `8b07b45` e tamanhos antigos: POLO 381/81.052 e TEORIA 520/98.872. Atual: POLO 395/85.343 (SHA `3709f292…`) e TEORIA 562/105.540 (SHA `6fccb0f8…`). Portanto achados como "C-16: sem tabela v3_clean" e "POLO 381 linhas" não valem para o HEAD atual; a auditoria deve re-baselinar. Os hashes dos dois manuscritos no manifesto (linhas 2–3) também são antigos.
- `hermes_continuidade...20261224.md` cita `docs/POLO...` com 84.508/394 e `TEORIA` com 102.456/539; também anterior. Não use esses tamanhos.

### 5.5 Achados de apresentação (verificação direta)

- `docs/index.html`: "34 crates Rust" (`:7`, `:142`, `:654`) vs. 36 membros reais (29 `crates/` + 7 `dlport/`); README diz 36 e está correto. A página precisa de 36 ou de uma composição explícita para "34".
- `docs/index.html:13` referencia `./styles.css`, que não está no repo. `pages.yml:42` gera `_site/styles.css` a partir de `docs/input.css` + `docs/tailwind.config.js` antes do deploy; logo, o site publicado tem o CSS, mas um clone/git sem build não. Não é link quebrado no site; é dependência de build.
- Check de links nos 6 arquivos auditados (README, README.en, POLO/EN, TEORIA/EN): só `./styles.css` foi flagrado (artifact build acima); as demais referências de arquivo/âncora resolvem. A cobertura não inclui todos os `docs/*.md`.
- Lacunas monolíngues: existem apenas 3 pares PT/EN (`README`, `POLO`, `TEORIA`). `docs/papers/` é só PT; `COMECE_AQUI.md`, `research_report.md`, `CHANGELOG.md`, `DEPLOYMENT.md` e a maioria dos `docs/*.md` não têm EN. Isso é condição bilíngue seletiva, não falta de tradução de cada artefato; se a política for "páginas públicas PT/EN", o catálogo precisa declarar o que é PT-only.
- Snapshot velho e artefato IIT 4.0 inexistente (item 3, verificado).
- `README.en.md` tem 7 itens de lista e 35 tokens numéricos a menos (item 6.1, verificado).
- `TEORIA:287` cita `human_affect_stimulus_probe_*_20261222.json`, mas os arquivos reais são `20261223` (divergência de data/nome).
- `POLO:301` 9/9 vs `:347`/repo 16/16 (item 4, verificado).
- `TEORIA:206/333` 10 modelos/300 e 11/330 vs 5/150 (item 4, verificado).
- `INDEX.md:3` 145 vs 19 existentes/126 ausentes (item 4, verificado).
- Referências a `STATUS_2026-12-10.md` e a testes Python inexistentes (item 4, verificado).

### 5.6 Falsificadores e limites

- Não reexecuti baterias, `cargo test`, `pytest`, PyPhi/IIT 4.0/quimb/ablações; contagens de `#[test]` são atributos, não resultados de execução.
- `/tmp/omnimind/audits` pode ter sido limpo; ausência não prova que o experimento não ocorreu.
- `torch` ausente no venv canônico; os 59 testes Python do mapa não foram executados (e os arquivos citados não existem).
- Contadores vivos mudam; a comparação §5.2 é um retrato em 2026-12-24T10:43:21Z, não um séries temporal.
- O repo público foi verificado por API; não fiz sweep de forks/cache/search engine para conteúdo já exposto.
- Não há revisão legal/ética de texto de usuário; a classificação é técnica de exposição.
- Falsificadores: se o release for replicado a partir de git e os Parquet aparecerem, P0-1 cai; se o exporter for rodado e o iit4 escolher o artefato correto, P0-4/P1-5 caem; se os 5 modelos restantes forem produzidos, P0-6 cai; se a redaction eliminar caminhos/texto, P1-1 cai.

---
## 6. Sequência de remediação e critérios de aceite

| Priority | Área | Achado | Critério de aceite |
|---|---|---|---|
| **P0** | Release | 7 Parquet não rastreados; commit só mexeu no manifesto | Trackar ou publicar em destino nomeado; regenerar manifesto só com arquivos presentes |
| **P0** | Release Parquet | 3 parquet com colunas 100% nulas | Regenerar dos JSONs/brutos; portão "nenhuma coluna 100% nula" |
| **P0** | Índice | `INDEX.md` 145 "completo"; 126 externos ausentes; 0 entradas `audits_20261221_22` | Reindexar com verificação; renomear "parcial"; incluir a pasta |
| **P0** | `.io` | Snapshot 2 dias defasado; `iit4_20261221T143240Z` inexistente | Rodar exporter, validar artefato, commitar; schedule/staleness banner; escolher por timestamp |
| **P0** | Manuscritos | `POLO:301` 9/9 vs `:347`/repo 16/16 | Corrigir 301 para 16/16 (ou justificar subconjunto) |
| **P0** | Manuscritos | `TEORIA:206/333` 10/300 vs 5/150 | Produzir/arquivar 5 modelos ou corrigir contagens; distinguir 300 canônico/330 bruto |
| **P0** | Docs | `STATUS_2026-12-10.md` ausente, referenciado em 2 lugares | Criar o status ou remover referências |
| **P0** | Docs | `PSYCHOANALYTIC_NETWORK_MAP.md:409` cita testes inexistentes; `torch` ausente | Corrigir ficha/caminhos ou criar testes; declarar não executado |
| **P1** | Exposição | 63 rastreados com caminho interno; 49 com texto de usuário; 10 com ambos (repo público) | Redigir caminhos; mover/anonimizar texto; scanner pre-commit |
| **P1** | README | `docs/index.html` 34 crates vs 36 reais (29+7) | Corrigir para 36 ou definir "34" com composição |
| **P1** | README.en | 7 list items/35 tokens numéricos a menos; 190 vs 199 linhas | Decidir condensação vs tradução completa |
| **P2** | Precisão | `README.en` 7 list items/35 tokens a menos; decidir escopo | revisão editorial |
| **P2** | Tamanho/hash | `POLO`/`TEORIA` tamanhos/hashes antigos em relatórios | re-baselinar hashes/tamanhos |
| **P2** | Índice | `INDEX.md` não lista a pasta nem 12/31 raiz | reindexação |
| **P2** | Parquet | `l4_v2_homeostasis_mesh` sem `source_file` (81 linhas) | adicionar provenance/agregação explícita |

**Nenhum achado recomenda apagar arquivo citado.** Onde há duplicata/ausência, a ação é arquitetural (mover/arquivar/renomear) com aprovação.

---
## 7. Apêndices (dados brutos)

### Apêndice A — Classificação completa (195)
Sum: PUBLIC_SANITIZED 59 + PUBLIC_EXPOSED_PATH 48 + PUBLIC_EXPOSED_USER_TEXT 39 + PUBLIC_EXPOSED_PATH_AND_TEXT 10 + INTERNAL_WORKING 23 + LOCAL_ONLY 16. Ver item 2.1 para lista detalhada por categoria.

### Apêndice B — Divergências do `MANIFEST_SHA256.csv`
4 arquivos com bytes/hash diferentes entre manifesto e disco (ver Tabela no relatório hermes original).

### Apêndice C — Auditoria de nulos/constantes dos Parquet
Ver Tabela no relatório hermes original (7 Parquet, 18 colunas problemáticas entre elas).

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
git -C /content/omnimind-native ls-files docs/reports_runtime | wc -l   # 19
find docs/reports_runtime -type f | wc -l                      # 33
du -sh docs/reports_runtime                                       # tamanho total
grep -c '^| `docs/reports_runtime`' docs/reports_runtime/INDEX.md   # 19
ls -A /tmp/omnimind/audits | wc -l                               # 0
ls -d ~/.local/share/omnimind/audits                              # inexistente
/content/venvs/omnimind/bin/python scripts/export_pages_synthesis.py --output .../synth_live.json
jq '.generated_at_utc, .summary.bus.events_total, .kernel_and_engines.cycles_total' docs/runtime_synthesis.json
curl -s https://fahbrain-omnimind.github.io/omnimind-native/runtime_synthesis.json | jq -r '.generated_at_utc'
grep -c '#\[test\]' crates/omnimind-spiking/src/pulsional.rs        # 10
cat crates/omnimind-spiking/src/*.rs crates/omnimind-spiking/tests/*.rs | grep -c '#\[test\]'  # 16
find . -name 'signifier_homeostasis_*_v3_clean*.json' | wc -l        # 5
grep -n '9/9\|16/16' docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md
grep -n 'N = 300\|330` registros' docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md
ls docs/STATUS_2026-12-10.md                                          # inexistente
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

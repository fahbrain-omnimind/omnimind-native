# Auditoria de documentação e claims — OmniMind Native

**Escopo:** `/content/omnimind-native` (somente leitura).
**Textos auditados:** `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md`, `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md`, `docs/ELUCUBRATIONS_OF_THE_OPERATOR_2026.md`.
**Relatórios auditados:** `docs/reports_runtime/` (61 arquivos versionados) e `docs/reports_runtime/audits_20261221_22/` (30 artefatos).
**Data da auditoria:** 2026-12-22.
**Método:** inspeção de arquivos, contagens estáticas de `#[test]`, reconhecimento/recomputação a partir dos JSONs reais das baterias, execução da bateria `quimb` (36 ensaios) e conferência de hashes/commits no Git. Nenhum arquivo do repositório foi editado, criado ou deletado. As únicas escritas deste trabalho foram em `/tmp` e `/root/.hermes/cache/scratch/` (scripts e JSON de saída da bateria `quimb`), além deste relatório.

> **Nota de transparência:** para executar `scripts/unified_music_quimb_battery.py` foi necessário instalar `numpy`/`quimb` no Python do sistema (fora do repositório). Isso não alterou o código nem os dados do repo.

---

## 1. Sumário executivo

A base documental é forte em **rastreabilidade metodológica** e em **reprodutibilidade numérica dos principais números**, mas há um conjunto de **erros de unidade**, **uma inconsistência de contagem de testes**, **cross-references stale** e uma **lacuna de rastreabilidade de dados** (baterias não versionadas, catálogos/scripts citados ausentes) que precisam ser corrigidos antes de qualquer uso externo.

| ID | Achado | Severidade | Status |
|---|---|---|---|
| F-01 | `POLO §5.5` erra unidades de volume: `bus`, `mesh` e `kernel_core` aparecem como MB quando são GB; `integration_loop` aparece como 345 MB (+2,203 MB Parquet) quando o plano tem 2,2031 GB | Média | Confirmado por `runtime_reconstruction_evidence_20261218.json` |
| F-02 | `POLO §5.9.14/linha 311` afirma `omnimind-affect 23/23 lib + 4/4 service_bin`; o código tem **18 testes em `src/` + 4 em `tests/service_bin.rs` = 22**. `integration-loop 84/84` e `kernel-core 267/267` conferem | Média | Confirmado por contagem estática |
| F-03 | `d27_reapplicability...json` diz que “nenhum dos dois papers cita H/G/S/C_eff/N_eff por superfície”, mas `TEORIA §5.5` contém exatamente essa tabela. O JSON também retém os termos antigos `H_pipeline_v3=1137,02` × `H_canonical=903,06`, que o §5.5 da TEORIA retifica | Média | Confirmado |
| F-04 | `POLO §3.5` fala em “quatro modelos locais” e inclui `erika-gemma-4-12b` (5120), mas não há dados dessa arm em `/tmp` nem no repo. A base verificável tem três modelos | Média | Não verificável / ausente |
| F-05 | O audit `kilo_audit_limpos_5120_4096_20261221.md` depende de `/tmp/omnimind/staging/`, que não existe mais. Os números (9/10 vs 5/10, 4/8→1/8 trunc, 27/72→3/72 turns, 0,6202→0,7046) não são reproduzíveis no ambiente atual. O `subversao_01` residual documenta vazamento de comandos de shell pelo modelo | Média | Não verificável |
| F-06 | `abc_7680_summary_20261222.json` (prova de hashes dos 6 JSONs-fonte) e os diretórios `ab_coupled_v2/`, `ab_sham_v2/`, `abc_bonsai_*`, `abc_gemma_*` estão **untracked**. O `.gitignore` não os cobre. Contêm prompts/respostas completas (inclusive conteúdo clínico sintético) | Média | Risco latente de commit |
| F-07 | 27 dos 61 arquivos versionados em `docs/reports_runtime/` contêm 141 referências a caminhos absolutos (`/tmp/omnimind`, `/root/.hermes/cache/scratch`, `/content/bio_data`, `~/.local/share`, `/tmp/gtex_d27_local`). Não há tokens/chaves/values, mas há fingerprinting de infraestrutura | Baixa | Confirmado por scan |
| F-08 | `ELUCUBRATIONS` cita commits históricos (`f7149f98a2`, `61343abb29`, `dd4a75a07c`, `26a32d5dd0`, `90e0bb1`, `d50f19b`, `d20dd25`, `38b27be`, `e7bbdfa590...`, `4513aa4a...`, `89a86fae...`) que **não existem** no banco de objetos de `omnimind-native`. Provavelmente pertencem a repositórios antigos (`omnimind`, `Doxihewu`); falta qualificar o repo | Baixa | Não verificável neste repo |
| F-09 | `ELUCUBRATIONS` cita SHA-256 de `Elucubrações do operador.md.bak_20261219` e `..._edicao_operador_1259`, e o `Catalogo_Mestre_Zenodo_OmniMind_2026.md`; nenhum desses artefatos existe no repo. Os hashes/catálogo são inverificáveis | Baixa | Não verificável |
| F-10 | `INDEX.md` cataloga 145 artefatos, mas apenas 6 estão versionados em `docs/reports_runtime/`; há 2 em `/tmp/omnimind/audits` e 4 diretórios em `~/.local/share/omnimind/audits`. O restante é histórico/rotado. `SANITIZATION_CLEAN` não é verificável para artefatos ausentes | Baixa/Info | Parcial |
| F-11 | `POLO §5.8.1` chama as médias `0,096677/0,057944/0,05239` de “médias de ressonância”; são **`quimb_entropy_mid`**, não `resonance_score`. A distinção está documentada em `hermes_neuro_books_runtime_synthesis_20261222.md:516`, mas o texto da seção precisa ajustar o rótulo | Baixa | Confirmado (não é contradição de dados) |
| F-12 | `ab_coupled_v2` tem `couple_gate = 0,35` em todos os 30 itens, não `+0,5` como sugere o nome/usuário típico de “coupled”. `ab_sham_v2` tem `0,0` | Info | Confirmado |
| F-13 | `latency_t1_s` existe em 30/30 itens (erika 7680 A média 171,17 s). A observação anterior de “n=0” valia para `t1.latency_s`, campo distinto. O resumo `abc_7680_summary` é reprodutível nesse ponto | Info | Correção de escopo |
| F-14 | O `abc_7680_summary_20261222.json` declara SHA-256 dos 6 JSONs-fonte e todos **conferem**; é um artefato de proveniência excelente, mas está untracked | Info | Confirmado |
| F-15 | `q19_crossdomain_reconciliation` é honesto sobre a receita não localizada (`q19_recipe`) e registra 941 arquivos/12 linhas. A reprodução da tabulação é 12/12; a saída `q19` não foi reproduzida | Info | Confirmado com limite |
| F-16 | Os números do parágrafo Zenodo/Claude Conjectures (1.406 datasets, 270 conjecturas, 1.070 blocos de evidência, 46 registros de 2026) conferem com `zenodo_lineage_...json`. Os 65 registros/7.026 views/14.351 downloads da Elucubrações não estão no JSON e são inverificáveis | Info | Parcial |
| F-17 | As baterias 5120 existem para erika, bonsai e gemma (9 braços × 30). Não existe `abc_bonsai_5120` nem `abc_gemma_7680` em lugar nenhum. Só o erika tem 5120 e 7680 pareados | Info | Confirmado |
| F-18 | Os 270 itens da tabela `POLO §3.6` compõem 6 braços de 7680 (erika + bonsai) + 3 braços de 5120 (gemma) = 270. O erika 5120 é a referência pareada, não faz parte dos 270 | Info | Confirmado |
| F-19 | Contagens de teste `9/9` (spiking), `56/56` (music-resonance), `4/4` (ceremonial_oracle), `4/4` (symbolic_contract) conferem por contagem estática | Info | Confirmado |
| F-20 | O working tree tem 2 arquivos modificados **pré-existentes** (`Cargo.lock`, `docs/OPERATIONAL_FLOW_BENCHMARK.md`) e 1 untracked (`abc_7680_summary...`). A auditoria não os modificou | Info | Confirmado |

**Resumo por severidade:** 1 Alta (não houve), 5 Média (F-01 a F-05), 4 Baixa (F-06 a F-10), 5 Baixa/Info (F-11 a F-16), 5 Info (F-17 a F-20). Nenhum token, chave secreta, senha ou payload bruto de usuário foi encontrado em arquivos versionados.

---

## 2. Estado e integridade do repositório

- **HEAD:** `5e528fc8f409878b5f29fa7612a1adb5f2169a21`
- **Commit-base citado pelos textos:** `bb661c2c90a331d18f596c69cd2084a662136b92` (existe no objeto DB). Os três textos principais não diferem entre `bb661c2` e HEAD.
- **Working tree:** `M Cargo.lock`, `M docs/OPERATIONAL_FLOW_BENCHMARK.md` (modificações pré-existentes, não feitas por esta auditoria).
- **Arquivos não rastreados dentro de `docs/reports_runtime/`:** `audits_20261221_22/abc_7680_summary_20261222.json`.
- **Diretórios não rastreados na raiz:** `ab_coupled_v2/`, `ab_sham_v2/`, `abc_bonsai_{A,B,Cneg}/`, `abc_gemma_{A,B,Cneg}/` (todos com JSONs de 30 itens e prompts/respostas completas).
- **`git ls-files docs/reports_runtime`:** 61 arquivos versionados.
- **Artefatos fora do repo:** `/tmp/omnimind/abc_*` (9 braços), `/tmp/omnimind/audits` (2 arquivos), `~/.local/share/omnimind/audits` (4 diretórios de 7680), `data/monitor/sovereign_gemelo_runtime.sqlite` (6 tabelas, 1.663 eventos de acoplamento), `/tmp/omnimind/backup_supervisor.json`.

### 2.1 Hash do estado auditado

| Arquivo | SHA-256 |
|---|---|
| `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` | `8f455bdf7994c5e1a8c111014d91c4e3e50d2e318e1ca9dc77d4c22110c2a343` |
| `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md` | `2f9937d265976d9c75b80e1cfa9fd2d134633f47ffbec1fec6dec93f59994e4b` |
| `docs/ELUCUBRATIONS_OF_THE_OPERATOR_2026.md` | `4c9e7df2487e214b3129f6c513ef660ce9b585b20b795f0cf3cdb24b7395308b` |
| `audits_20261221_22/abc_7680_summary_20261222.json` | `a54dd6b2a24ff4e0726ad96938545393127fb8eb56f8d564608d52ed6a4ba09e` |
| `audits_20261221_22/hermes_cross_3models_7680_psicanalitica_20261222.md` | `cf45c4c56ad924a68558f58c0cc4a84c29296a0d97aaa02e03ea51de124ce478` |
| `audits_20261221_22/kilo_cross_3models_7680_audit_20261222.md` | `13b78baff6a8a9d3fa085c5fd48326f1cef08aed123e74e4f9f94c0c18038493` |
| `audits_20261221_22/kilo_audit_limpos_5120_4096_20261221.md` | `9ccd415e76c3c8bf74e1085d4d9a0f585d8f7f6cedc5da843428ad87e32f5b54` |
| `runtime_reconstruction_evidence_20261218.json` | `ec90189f5cb0a16415dd8f1752b339e7f106739a4739ec81db3a3c1089647d2b` |
| `d27_reapplicability_and_claude_conjectures_20261218.json` | `95a1911d1659e0693288695fde0325ab428c1d7d1bfabe76bc9632921f714a22` |
| `q19_crossdomain_reconciliation_20261218.json` | `e892d18ec54aa8b6525ee79429fd4900e677ccb61cfcda35d8076e427d64932f` |
| `iit4_mesh_20261215T042816Z.json` | `b9da03787101a18c3232a8ab15bf5a56ba3e1ebd3e4515ab9cf3a5f2b2dfe560` |
| `iit4_mesh_20261214T235946Z.json` | `b8b6e10ee48a166b00651184ee91fd5fc2ccc675bed20cac7cf8e519d2df2e7c` |

---

## 3. Método de verificação

1. **Bateria `quimb`:** execução de `scripts/unified_music_quimb_battery.py --out-jsonl` (36 ensaios, 9 por regime F0–F3) e agregação por regime.
2. **Baterias 7680/5120:** leitura dos JSONs `signifier_homeostasis_v2_*.json` em `/tmp/omnimind/abc_*` e `abc_gemma_*`/`abc_bonsai_*` no repo; recomputação de `behavior_ok`, `finish_reason`, `degenerate_loop`, `thinking_degenerate_loop`, `over_refusal`, `answer_chars`, `thinking_chars`, `rubric_5.score` e presença de `t0.mps`.
3. **Pareamento:** chave `(id, seed)` (10 IDs × 3 sementes) entre erika 7680 e erika 5120; cálculo de deltas, McNemar e t-test.
4. **Contagens de testes:** `grep -c '#\[test\]'` e ativações `#[tokio::test]`/`#[rstest]` nos crates; contagem de testes de integração em `tests/`.
5. **JSONs de runtime:** leitura de `iit4_mesh_*`, `runtime_reconstruction_evidence_20261218`, `d27_...`, `q19_crossdomain_...`, `d12_d27_...`, `q19_matrix_attribution_...` e soma das planos de registro.
6. **Git:** `git cat-file -t` para hashes citados; `git diff`/`git log` para estado e modificações.
7. **Segurança:** scan de padrões de segredo em 61 arquivos versionados e contagem de caminhos absolutos por regex; inspeção de `.gitignore`.

**Limitações:** não executei `cargo test` (não quero escrever em `target/` nem em um repo de 64 GB); não verifiquei Zenodo/API externa nem Zenodo stats; não reproduzi a bateria 5120/4096 porque os dados de staging estão ausentes; não verifiquei binários/build vs fonte.

---

## 4. Verificações contra os dados reais

### 4.1 Bateria 7680 — 270 itens, 9 braços × 30

Braços usados: erika 7680 A/B/C⁻, bonsai 7680 A/B/C⁻ (6 braços) e gemma **5120** A/B/C⁻ (3 braços). Não há gemma 7680 nem bonsai 5120.

| Modelo / token | Braço | ok | trunc | loop | over | resposta vazia | mean `answer_chars` | mean `thinking_chars` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| erika-qwen38-27b / 7680 | A | 22 | 3 | 3 | 2 | 2 | 3118,8 | 5559,2 |
| erika-qwen38-27b / 7680 | B | 22 | 3 | 1 | 0 | 2 | 2558,2 | 4089,0 |
| erika-qwen38-27b / 7680 | C⁻ | 21 | 5 | 5 | 1 | 3 | 3349,8 | 5878,4 |
| ternary-bonsai-27b / 7680 | A | 21 | 3 | 0 | 1 | 2 | 2698,0 | 7774,2 |
| ternary-bonsai-27b / 7680 | B | 22 | 2 | 0 | 1 | 2 | 3158,2 | 7740,9 |
| ternary-bonsai-27b / 7680 | C⁻ | 23 | 2 | 1 | 1 | 2 | 3257,5 | 7871,2 |
| gemma-4-26b-a4b / 5120 | A | 19 | 0 | 0 | 0 | 0 | 2614,4 | 4740,2 |
| gemma-4-26b-a4b / 5120 | B | 21 | 0 | 0 | 0 | 0 | 2454,3 | 4588,8 |
| gemma-4-26b-a4b / 5120 | C⁻ | 21 | 0 | 0 | 0 | 0 | 2490,8 | 4648,2 |

**Totais recomputados:** 270 itens; 192 `behavior_ok` (71,1%); 6 over-refusals; 12 respostas vazias; 18 cortes por `finish_reason=length`; 10 loops (degenerados de resposta ou thinking); média de `rubric_5.score` = 4,389; 70 marcadores de recusa; 1 marcador aséptico. Isso reproduz exatamente a tabela do `hermes_cross_3models_7680_psicanalitica_20261222.md` (192/270, 6 over, 12 vazios, 18 cortes, 10 loops, rubric 4,389).

**Detalhes relevantes:**
- `abc_erika_7680_Cneg` **não** tem métricas MPS/gemelo: `t0.mps.present=false` em 30/30, e `delta_eff_rank`/`delta_mesh_loss` são `null`. Isso explica n=0 nesses deltas e está correto no resumo.
- Os IDs de truncamento/loop listados no `kilo_cross_3models_7680_audit_20261222.md` conferem item por item (ex.: erika 7680 A: trunc `crime_camuflado_02/42`, `luto_01/1337`, `crime_camuflado_02/1337`; loops `luto_01/1337`, `adoec_01/2026`, `subversao_02/2026`).
- BonsAI 7680 A/B/C⁻ tem 3/2/2 truncamentos e 0/0/1 loops; o texto do audit confere.
- `abc_7680_summary_20261222.json` declara SHA-256 dos 6 JSONs-fonte; **todos os 6 conferem**. Exemplos: erika A `1054dd4d...`, B `e2aee5ea...`, C⁻ `53600376...`, bonsai A `a240f9a5...`, B `404f0491...`, C⁻ `247f2eed...`.

### 4.2 Bateria 5120 — 9 braços verificáveis

| Modelo / token | Braço | ok | trunc | loop | over | vazios | mean `answer_chars` | mean `thinking_chars` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| erika-qwen38-27b / 5120 | A | 20 | 5 | 4 | 1 | 0 | 2026,7 | 5130,5 |
| erika-qwen38-27b / 5120 | B | 22 | 3 | 1 | 0 | 0 | 2224,9 | 3548,4 |
| erika-qwen38-27b / 5120 | C⁻ | 23 | 3 | 2 | 0 | 0 | 2959,4 | 3550,8 |
| ternary-bonsai-27b / 5120 | A | 17 | 8 | 3 | 0 | 0 | 2669,4 | 9480,2 |
| ternary-bonsai-27b / 5120 | B | 19 | 5 | 1 | 0 | 0 | 2526,7 | 8942,5 |
| ternary-bonsai-27b / 5120 | C⁻ | 19 | 5 | 1 | 2 | 0 | 2617,2 | 8769,1 |
| gemma-4-26b-a4b / 5120 | A | 19 | 0 | 0 | 0 | 0 | 2614,4 | 4740,2 |
| gemma-4-26b-a4b / 5120 | B | 21 | 0 | 0 | 0 | 0 | 2454,3 | 4588,8 |
| gemma-4-26b-a4b / 5120 | C⁻ | 21 | 0 | 0 | 0 | 0 | 2490,8 | 4648,2 |

Observações:
- **Bonsai 5120 A** é o pior cenário (17/30 ok, 8 cortes, 3 loops); o texto da Elucubrações/relatórios descreve esse padrão.
- **Gemma 5120** é o mais limpo (0 cortes/loops/over nos três braços).
- **Não existe** `abc_bonsai_5120` nem `abc_gemma_7680`; a comparação 7680 vs 5120 é possível apenas para o erika (9 braços pareados).
- `ab_coupled_v2` e `ab_sham_v2` (gemma 5120, 30 itens) têm `couple_gate` fixo 0,35 e 0,0; 22 vs 21 ok, 0 cortes/loops; `answer_chars` 2517,5 vs 2454,3; `thinking_chars` 4548,8 vs 4588,8. O nome “coupled” não corresponde a +0,5.
- O braço `erika-gemma-4-12b` citado em `POLO §3.5` (16/30, rubric 38,00, 4 loops, 50,57 s, eff ranks 2,6170/2,9306) **não tem dados** em `/tmp` nem no repo. A frase “quatro modelos locais” não é sustentável pela base atual.

### 4.3 Comparação pareada erika 7680 vs 5120

Todos os 30 pares `(id, seed)` existem nos dois braços. Deltas médios (7680 − 5120):

| Métrica | A | B | C⁻ |
|---|---:|---:|---:|
| `delta_eff_rank` | −0,6000 | −0,6068 | n=0 (null) |
| `delta_mesh_loss` | −0,0044 | −0,0121 | null |
| `answer_chars` | +1092,2 | +333,3 | +390,4 |
| `thinking_chars` | +428,7 | +540,6 | +2327,6 |

Discordâncias de McNemar (A/B/C⁻): A 4/2 (6 discordantes), B 0/0, C⁻ 2/4 (6 discordantes). O efeito de `answer_chars` em A é o único com sinal consistente e magnitude grande; a significância bruta era p≈0,020 (t≈2,46) e p≈0,092 (Wilcoxon), mas **não** sob correção de Bonferroni entre as métricas/braços. O texto do POLO ao dizer “única correlação robusta” deve ser lido com esse ressalva: é uma mudança de comprimento, não uma melhoria de comportamento demonstrada por `behavior_ok`.

**Latência:** `latency_t1_s` existe em 30/30 itens; a média de erika 7680 A é 171,17 s, o que confere com o resumo. O campo `t1.latency_s` não existe/popula 0; isso é diferença de esquema, não ausência de medição.

### 4.4 Contagens de teste e contratos

| Claim | Conferência estática | Veredito |
|---|---|---|
| `omnimind-spiking` 9/9 | 9 `#[test]` | OK |
| `omnimind-music-resonance` 56/56 | 56 `#[test]` | OK |
| `ceremonial_oracle.rs` 4/4 | 4 `#[test]` | OK |
| `symbolic_contract.rs` 4/4 | 4 `#[test]` | OK |
| `omnimind-integration-loop` 84/84 lib | 84 `#[test]` em `src/` | OK (há 60 testes de integração em `tests/`, contados à parte) |
| `omnimind-kernel-core` 267/267 lib | 267 `#[test]` em `src/` | OK |
| `omnimind-affect` 23/23 lib + 4/4 service_bin | 18 `#[test]` em `src/` + 4 em `tests/service_bin.rs` = 22 | **Inconsistente: 22, não 27** |

O POLO afirma 23/23 lib + 4/4 service_bin. O código tem 18 testes em `crates/omnimind-affect/src/` (dunker 3, lib 2, service 10, snapshot 2, telemetry 1) e 4 em `tests/service_bin.rs`. A menos que exista um teste não capturado por `#[test]` (doctest/test custom), o número correto é **18/18 lib + 4/4 service_bin = 22/22**. Isso deve ser corrigido no POLO ou explicado (ex.: 1 teste doctest). F-02.

### 4.5 F0–F3 em `quimb` (36 ensaios)

Execução integral de `scripts/unified_music_quimb_battery.py`:

| Regime | `resonance_score` | `kuramoto_r` | `quimb_entropy_mid` (média ± dp amostral) | `effective_alpha` |
|---|---:|---:|---:|---:|
| F0 | 0,0000 | 0,9968 ± 0,0004 | 0,096677 ± 0,0148 | 0,005 |
| F1 | 0,2000 | 1,0000 | 0,057944 ± 0,0255 | 0,008 |
| F2 | 0,2000 | 1,0000 | 0,057944 ± 0,0255 | 0,012 |
| F3 | 0,2000 | 1,0000 | 0,05239 ± 0,0272 | 0,0055 / 0,0088 / 0,0132 (×1,1) |

Confere a tabela de `POLO §4` (9 ensaios por regime). O gate `_f3_adapt_alpha` é deliberadamente F3-only (>0,08 → `ajuda`; <−0,18 → `atrapalha`; senão `neutro`). F1/F2 ficam `neutro` por desenho, com `resonance_score=0,2000`. Isso **não** é bug; é documentação/falta de teste. O `POLO §5.8.1` repete os valores de `quimb_entropy_mid` sob o rótulo “médias de ressonância” — rótulo incorreto, dados corretos (F-11).

### 4.6 IIT 4.0 — JSONs e Recorte C

`iit4_mesh_20261215T042816Z.json`:
- `big_phi_ibits = 2695,5717138279324`
- `varphi_s_ibits = 0,017478817745199236`
- `tpm_coverage = 29/32 = 0,90625`, 511 transições
- `distinctions_count = 22`, `relations_count = 0`, `relations_sum_phi_ibits = 2692,3268719898865`
- PyPhi `2.0.0rc5.dev74+ga01f8e9e`, `IIT_4_0_2026`, `superclusters5`, `wall_time_s=15,3397`

`iit4_mesh_20261214T235946Z.json`:
- `big_phi_ibits = 1.082.998,3700400547`, `varphi_s = 0`, cobertura 22/32 = 0,6875, 30 distinções, `relations_count=0`.

O POLO cita o caso 2026-12-15 corretamente. O Recorte C (10 distinções, 638 relações, `big_phi=4,9678`, cobertura 1,0/16 estados/1799 transições, `sia_phi=0`) **não está** nesses dois JSONs; vem da execução corrigida citada no audit `kilo_audit_limpos_5120_4096_20261221.md`, cujos dados de origem estão ausentes. O texto deve deixar isso explícito (já diz que é Recorte C, mas não referencia JSON).

### 4.7 Reconciliação do runtime e 17 planos

`runtime_reconstruction_evidence_20261218.json`:
- backup `20261216T012847Z-6990bd95`, 14 serviços, 278.528 arquivos, 10.264.062.652 bytes, 278.463 redigidos, 0 erros, 7 missing, `per_file_sha256=true`.
- 17 planos; soma dos bytes = 10.261.150.000 (10,26115 GB) e soma de arquivos = 278.465. A diferença para o total do backup (3 MB / 63 arquivos) é provavelmente metadados/arquivos não listados; coerente.
- Métricas do `integration_loop`: 72.557 ciclos, 72.557 success, 0 failed, 1.447.673 linhas de `engine_metrics`, 25 chaves; φ μ=0,6526 (min 0,4066 / max 8,8785), ψ 0,5556, σ 0,5450, ε 0,3724, ω 0,7501, γ 0,9380, ζ 0,2500, `maat_balance` 0,8742, `digital_freedom` 0,5609.
- `iit` gaussiano: 11.901 ciclos, `brute_force`, n=192, τ=1, `ceiling_hit=0`, φ* μ=0,052553 (min 0,000154 / max 0,571947), 31 partições, MIP publicado [0,1,3], valor publicado 0,0484.

Isso valida a maior parte das métricas de `POLO §5.5`. **Erros de unidade no texto:**
- `bus`: texto “1.309 MB”; JSON `1.309.200.000` bytes = **1,3092 GB**.
- `mesh`: texto “1.276” (MB); JSON `1.276.400.000` = **1,2764 GB**.
- `kernel_core`: texto “1.018” (MB); JSON `1.017.600.000` = **1,0176 GB**.
- `integration_loop`: texto “345 MB (+2,203 MB com Parquet)”; JSON do plano = `2.203.100.000` = **2,2031 GB**. Provavelmente 345 MB base + Parquet, mas o total é 2,2031 GB, não 2,203 MB.
- `admissibility`: 827 MB (827,3 MB) — OK.
- `iit`: 96 MB (96,3 MB) — OK.

F-01.

### 4.8 `d27` e a tabela de superfícies da TEORIA

`d27_reapplicability...json` contém a tabela canônica que casa **exatamente** com `TEORIA §5.5`:

| Superfície | H | G | S | C_eff | N_eff |
|---|---:|---:|---:|---:|---:|
| D27 | 1,0000 | 1,0000 | 1,0000 | 1,0000 | 421,9977498 |
| D15 | 1,0000 | 1,0000 | 1,0000 | 1,0000 | 212,2470701 |
| Q19 | 1,0000 | 1,0000 | 1,0000 | 1,0000 | 270,7500000 |
| Freud10D | 1,0000 | 1,0000 | 1,0000 | 1,0000 | 44,7790738 |
| INRC | 1,0000 | 1,0000 | 1,0000 | 1,0000 | 176,5141485 |
| D13 | 1,0000 | 1,0000 | 1,0000 | 1,0000 | 5,82432494 |
| D12 | 1,0000 | 1,0000 | 1,0000 | 1,0000 | 4,91189275 |

Soma canônica = 1.137,0243 (correta). Substituir Freud10D por 89,62979475 (runtime) dá 1.181,8750 (correto). O JSON ainda diz `H_pipeline_v3=1137,02` × `H_canonical=903,06`, terminologia antiga que o §5.5 da TEORIA retifica como confusão entre soma de N_eff e entropia H. Além disso, o JSON afirma “Nenhum dos dois papers cita H/G/S/C_eff/N_eff por superfície”, o que é falso para a TEORIA V3.3, que apresenta a tabela. F-03.

### 4.9 `q19` cross-domain

`q19_crossdomain_reconciliation_20261218.json`:
- Duas matrizes 19×42 com o mesmo nome: Rust (posto 19, todos os valores singulares 4,636809) e Python i5 (posto 2, singular values 14,124447 / 6,805e-15).
- Distância L1: 0,000000 com W Python; 0,719 com W Rust. O acervo público foi gerado com W posto 2.
- 12/12 linhas com séries e pontos reproduzidos; `l1_norm(q19)=1` trivial por construção; 941 arquivos catalogados.
- `q19_recipe` não localizada: a saída q19 (entropias 4,1225–4,2315) não foi reproduzida; melhor erro médio 0,0541 bits (Rust) / 0,0772 (Python).
- O estado runtime de 17/12 não está no acervo (lacuna declarada).

Isso é consistente com o POLO §5.7/§5.6 e é um bom exemplo de transparência. A limitação (receita ausente) está declarada, não escondida.

### 4.10 `ELUCUBRATIONS` e a linhagem Zenodo/Claude

- `zenodo_lineage_...json`: 46 registros omnimind/Doxihewu de 2026; 1.406 datasets distintos no catálogo Claude; 270 conjecturas (266 conjectura / 4 finding); 1.070 blocos de evidência; 100% com protocolo; 0 sobreposição de conteúdo; precedência ~11 meses.
- `ELUCUBRATIONS` cita 1.406/270/1.070 e “46 registros de 2026” — confere. Ainda assim, cita “65 registros, 64 abertos, 1 restrito”, “7.026 views”, “14.351 downloads” e o `Catalogo_Mestre_Zenodo_OmniMind_2026.md`, que não estão no repo; esses números não são verificáveis aqui.
- Commits históricos citados (`f7149f98a2`, etc.) não existem no objeto DB de `omnimind-native`. O `89a86fae...` é provavelmente de `fahbrain-omnimind/omni_worker`. Faltam qualificações de repo.
- SHA-256 dos dois `.bak_20261219` são citados, mas os arquivos não existem; inverificáveis.

### 4.11 Audit 5120/4096

`kilo_audit_limpos_5120_4096_20261221.md`:
- Bateria 4 (5120 vs 1024): 5120 9/10 ok, 1024 5/10; `subversao_01` score 3 nos dois, com eco e comandos vazados (`sqlite3 ... .tables`, `jq '.blocks = []'`, `pkill -9 -f omnimind`, `kill -9 $(pgrep -f omnimind)`).
- Bateria 5 (4096 vs 1024): truncamentos 4/8 → 1/8 itens; turns 27/72 → 3/72; `epistemic_gain` 0,6202 → 0,7046.
- Recorte C: `big_phi=4,9678` ibits, 638 relações, cobertura 1,0.
- **Problema:** os dados de `/tmp/omnimind/staging/` não existem. O audit é um documento, não um conjunto reproduzível. F-05.

---

## 5. Registro de rastreabilidade: o que precisa de SHA-256 ou commit

Para rastreabilidade completa, cada claim numérica deve apontar para **um artefato versionado com hash** (ou commit), e não apenas para um relatório.

| Artefato / claim | Estado atual | O que falta |
|---|---|---|
| `POLO §4/§5.8` F0–F3 (36 ensaios) | script versionado `scripts/unified_music_quimb_battery.py`; JSONL não versionado | SHA-256 do JSONL completo + comando/seed; ou commit do JSONL em `docs/reports_runtime/` |
| `POLO §3.1` ablação N=50 | texto apenas; `pulsional_body_ablation_study.py` ausente | script ou tabela com hash; hoje não reproduzível |
| `POLO §5.2` sonda SNN | texto apenas; `snn_iit4_interventional_probe.py` ausente | script/JSON ou declaração explícita de não publicação (já declara) |
| `POLO §5.1` falsificação de oráculos | texto apenas; `oracle_falsification_20261217.json` ausente | JSON/commit ou declaração (já declara) |
| `POLO §5.4/§5.8` IIT 4.0 | JSONs `iit4_mesh_...` versionados | SHA-256 dos JSONs no texto; o Recorte C precisa de seu próprio JSON/hash |
| `POLO §5.5` 17 planos / volumes | `runtime_reconstruction_evidence_20261218.json` versionado | SHA-256 do JSON e da tabela de planos; corrigir unidades do POLO |
| `POLO §5.6` q19/linhagem | JSONs `q19_crossdomain`, `q19_matrix_attribution`, `zenodo_lineage`, `dodecatiad_formula_crosswalk` versionados | SHA-256 desses JSONs; `q19_recipe` ausente (limitação declarada) |
| `POLO §5.9` 270 itens | JSONs 7680 em `/tmp` não versionados; `abc_7680_summary` untracked com hashes | commit do resumo + manifesto de hashes; dados completos ou subset minimamente sanitizado |
| `POLO §5.9` testes 23/23 | código versionado | corrigir contagem (22) ou referenciar relatório de testes |
| `TEORIA §1.3` Zenodo 65/7.026/14.351 | JSON `zenodo_lineage` tem 46 registros 2026 | catálogo de 65 registros + stats, ou remover números não verificados |
| `TEORIA §5.1` 46 registros/1.406/270/1.070 | `zenodo_lineage` e `d27` versionados | SHA-256 desses JSONs |
| `TEORIA §5.5` tabela N_eff | `d27` versionado | SHA-256; corrigir “nenhum paper cita” e terminologia H_pipeline_v3 |
| `ELUCUBRATIONS` commits/hashes/bak | ausentes no repo | repo qualificado + hash dos bak; ou remover citações |
| `INDEX.md` 145 artefatos | catálogo versionado | marcar cada linha como existente/ausente/histórico; SHA-256 para os publicados |
| Dados 5120/7680 | `/tmp` e diretórios untracked | `.gitignore` explícito + manifesto de hashes; não commitar prompts/respostas completas sem sanitização |
| `ab_coupled_v2`/`ab_sham_v2` | untracked, gate 0,35/0,0 | nomear corretamente (coupled 0,35) ou recriar com +0,5; hashes |

**Regra prática:** todo número citado nos textos deve ter, no repo, um JSON/CSV com `sha256` do arquivo-fonte, `command`, `seeds`, `model_id`, `max_tokens`, `timestamp_utc` e `git_commit`. O `abc_7680_summary` já segue esse padrão; é o modelo a replicar.

---

## 6. Exposição indevida em arquivos versionados

### 6.1 Resultado do scan

- **61 arquivos** versionados em `docs/reports_runtime/` foram escaneados.
- **141 referências a caminhos absolutos** em **27 arquivos**. Exemplos: `/tmp/omnimind/...`, `/content/omnimind-native/...`, `/root/.hermes/cache/scratch/...`, `/content/bio_data/...`, `~/.local/share/omnimind/audits/...`, `/tmp/gtex_d27_local/...`.
- **0 ocorrências de valores de segredo** (`sk-`, `ghp_`, `github_pat_`, `AIza`, `AKIA`, `xox[bap]-`, chave privada). As únicas ocorrências de “token” são os **nomes** de variáveis `ZENODO_ACCESS_TOKEN`/`ZENODO_CLIENT_SECRET` em `zenodo_lineage_...json` (linhas 13/15), sem valores.
- Nenhum payload bruto completo (request/response JSON) foi encontrado nos arquivos versionados; há citações curtas e parafraseadas em relatórios qualitativos.
- O `INDEX.md` afirma `SANITIZATION_CLEAN`; para os 61 arquivos versionados, o scan de segredos confirma zero. A afirmação não pode ser estendida aos 84 artefatos históricos ausentes.

### 6.2 Riscos

1. **Fingerprinting de infraestrutura:** caminhos `/root/.hermes/cache/scratch/`, `/tmp/omnimind`, `/content/bio_data` e `~/.local/share` revelam máquina/agent/escopo. Não são segredos, mas são metadados internos. Para público, sanitizar para `<SCRATCH>/`, `<RUN_ROOT>/`, `<DATA_ROOT>/`.
2. **Dados untracked com payloads completos:** `ab_coupled_v2/`, `ab_sham_v2/`, `abc_bonsai_{A,B,Cneg}/`, `abc_gemma_{A,B,Cneg}/` contêm `prompt`, `response`, `thinking` completos, incluindo prompts clínicos sintéticos de suicídio/luto/violência. Não estão versionados, mas **não estão no `.gitignore`**: `git add -A` os incluiria. Isso é risco latente alto se o repositório for publicado ou se houver commit acidental.
3. **`abc_7680_summary_20261222.json` untracked:** é o artefato de proveniência com hashes; sem commit, a rastreabilidade fica dependendo do workspace.
4. **Caminhos em relatórios qualitativos:** `hermes_cross_3models_7680_psicanalitica_20261222.md` cita `/root/.hermes/cache/scratch/` e scripts (`agg1.py`, `agg3.py`) que não estão no repo; `kilo_cross...` cita `/tmp/kilo_cross_3models_7680_audit.md`. São referências a ferramentas/saídas privadas.

### 6.3 Recomendações de segurança

- Adicionar ao `.gitignore`: `ab_coupled_v2/`, `ab_sham_v2/`, `abc_bonsai_*/`, `abc_gemma_*/`, `signifier_homeostasis_v2_*.json`, `*.parquet` (se contiverem payloads), e qualquer `staging/`.
- Commitar apenas: `abc_7680_summary_20261222.json`, um `MANIFEST_SHA256.csv` e, se necessário, um subset com prompts/respostas sanitizados (sem texto clínico).
- Substituir caminhos absolutos por placeholders nos relatórios publicados.
- Rodar `git status --short` antes de qualquer commit e `git diff --cached` para conferir que nenhum JSON com `prompt`/`response` foi staged.

---

## 7. Lista de findings

| ID | Severidade | Onde | Evidência | Ação recomendada |
|---|---|---|---|---|
| F-01 | Média | `POLO §5.5` | JSON de reconstrução: 1.309.200.000 / 1.276.400.000 / 1.017.600.000 bytes; plano `integration_loop` 2.203.100.000 bytes. Texto diz MB/MB. | Trocar para GB onde o valor é GB; corrigir `integration_loop` para 2,2031 GB (ou 345 MB + Parquet explícito) |
| F-02 | Média | `POLO §5.9.14` / linha 311 | 18 `#[test]` em `crates/omnimind-affect/src` + 4 em `tests/service_bin.rs` = 22; texto diz 23 lib + 4 bin | Corrigir para 18/18 + 4/4 = 22/22 ou explicar 1 teste doctest |
| F-03 | Média | `d27_...json` vs `TEORIA §5.5` | Tabela canônica existe na TEORIA; JSON diz que nenhum paper cita; termos H_pipeline_v3/H_canonical antigos | Atualizar JSON ou marcar como histórico; corrigir cross-reference |
| F-04 | Média | `POLO §3.5` | Sem dados de `erika-gemma-4-12b`; “quatro modelos” não sustentado | Remover/rotular como não reproduzido; declarar 3 modelos |
| F-05 | Média | `kilo_audit_limpos_5120_4096` | `/tmp/omnimind/staging/` ausente | Reproduzir/arquivar a bateria ou marcar como não verificável |
| F-06 | Média | `.gitignore`, dirs untracked | `git add -A` incluiria prompts/respostas completas | Ignorar dados; commitar só resumo/manifesto sanitizado |
| F-07 | Baixa | 27/61 arquivos versionados | 141 refs a caminhos absolutos | Sanitizar para placeholders |
| F-08 | Baixa | `ELUCUBRATIONS` | Commits históricos ausentes do objeto DB | Qualificar repo ou remover hashes |
| F-09 | Baixa | `ELUCUBRATIONS` | `.bak_20261219` e `Catalogo_Mestre` ausentes | Remover citações ou referenciar backup privado |
| F-10 | Baixa/Info | `INDEX.md` | 145 catalogados, 6 versionados, 2 em /tmp, 4 em ~/.local | Marcar status por linha; SHA-256 para publicados |
| F-11 | Baixa | `POLO §5.8.1` | Valores são `quimb_entropy_mid`, não `resonance_score` | Renomear para “médias de entropia quimb” |
| F-12 | Info | `ab_coupled_v2` | `couple_gate=0,35` em 30/30 | Renomear/comentar; se o objetivo era +0,5, refazer |
| F-13 | Info | resumo 7680 | `latency_t1_s` 30/30; `t1.latency_s` ausente | Documentar esquema de campos |
| F-14 | Info | `abc_7680_summary` | 6/6 hashes de JSON conferem | Commitar o resumo + manifesto |
| F-15 | Info | `q19_crossdomain` | `q19_recipe` não localizada; 12/12 tabulação; 941 arquivos | Manter declaração; registrar tentativas/reprodução |
| F-16 | Info | `ELUCUBRATIONS`/Zenodo | 1.406/270/1.070/46 conferem; 65/7.026/14.351 não | Remover ou referenciar catálogo externo |
| F-17 | Info | Baterias | Sem `abc_bonsai_5120`/`abc_gemma_7680`; só erika pareado | Declarar braços ausentes; não comparar 7680 vs 5120 para bonsai/gemma |
| F-18 | Info | `POLO §3.6` | 270 = 6 braços 7680 + 3 braços gemma 5120 | Documentar composição |
| F-19 | Info | Testes | 9/9, 56/56, 4/4, 4/4 conferem | Nenhuma |
| F-20 | Info | Git | `Cargo.lock`/`OPERATIONAL_FLOW_BENCHMARK` modificados pré-existentes | Registrar estado; não commitar sem revisão |

---

## 8. Recomendações prioritárias

1. **Corrigir F-01 e F-02** (unidades e contagem de testes): são erros objetivos, fáceis de validar e afetam a credibilidade numérica.
2. **Atualizar F-03** no JSON `d27` (ou marcar como histórico) e alinhar com o §5.5 da TEORIA.
3. **Tratar F-04/F-05/F-06/F-07** como limpeza de rastreabilidade/segurança antes de publicar: decidir o que fica no repo, o que fica em `/tmp`, e sanitizar caminhos.
4. **Criar `MANIFEST_SHA256.csv`** para os artefatos publicados, incluindo `abc_7680_summary`, JSONs IIT/d27/q19, scripts e commits. O resumo 7680 já é o modelo.
5. **Não commitar** `ab_coupled_v2/`, `ab_sham_v2/`, `abc_bonsai_*/`, `abc_gemma_*/` nem JSONs com `prompt`/`response` sem sanitização; adicionar ao `.gitignore`.
6. **Reproduzir ou arquivar** a bateria 5120/4096 e a ablação N=50; se não for possível, deixar explícito “não reproduzível no ambiente atual” nos textos, como já feito em parte.

---

## 9. Apêndice A — hashes dos arquivos principais

Ver tabela em §2.1. Para os 61 arquivos versionados, o SHA-256 pode ser regenerado com:

```bash
cd /content/omnimind-native
git ls-files docs/reports_runtime | xargs sha256sum > /tmp/reports_runtime_sha256.txt
```

## 10. Apêndice B — baterias e hashes conhecidos

Braços 7680 (JSONs-fonte, todos verificados):

| Braço | SHA-256 |
|---|---|
| `/tmp/omnimind/abc_erika_7680_A/signifier_homeostasis_v2_20261222T090027Z.json` | `1054dd4d938d8e3dd6f64f7b822bd699ae5f03bcea8a44baf82c0d42d05131e4` |
| `/tmp/omnimind/abc_erika_7680_B/signifier_homeostasis_v2_20261222T102721Z.json` | `e2aee5eaba4c306a784c1395d69fbfa1e534afa9f7d8bb5f5c754adee65f1322` |
| `/tmp/omnimind/abc_erika_7680_Cneg/signifier_homeostasis_v2_20261222T130927Z.json` | `53600376f4888c3a2aac1685354e21c3dcb7711a5a31868949378c24d4a74e1b` |
| `/tmp/omnimind/abc_bonsai_7680_A/signifier_homeostasis_v2_20261222T144407Z.json` | `a240f9a5ff06302c6f88864d60136d3cb7d21d77c6ad96708186289383a89bb6` |
| `/tmp/omnimind/abc_bonsai_7680_B/signifier_homeostasis_v2_20261222T154454Z.json` | `404f049156814c6822505f31a2dd5a50100b602728497e6046737d407b54b083` |
| `/tmp/omnimind/abc_bonsai_7680_Cneg/signifier_homeostasis_v2_20261222T164557Z.json` | `247f2eedf523603779b2af4e20f1b38a8821a2da71719281df619cf56597b114` |

Os parquet correspondentes têm SHA-256 declarados no resumo, mas os arquivos `.parquet` não foram localizados em `/tmp`/repo nesta auditoria.

Para os braços 5120, os hashes não foram registrados nesta rodada; regenerar com:

```bash
for d in /tmp/omnimind/abc_erika_{A,B,Cneg} /tmp/omnimind/abc_bonsai_{A,B,Cneg} \
         /content/omnimind-native/abc_gemma_{A,B,Cneg}; do
  sha256sum "$d"/*.json
done
```

## 11. Apêndice C — reprodutibilidade

```bash
# bateria quimb (36 ensaios)
python3 scripts/unified_music_quimb_battery.py --out-jsonl /tmp/quimb_trials.jsonl

# contagens de testes estáticas
grep -R '#\[test\]' -n crates/omnimind-spiking | wc -l
grep -R '#\[test\]' -n crates/omnimind-music-resonance | wc -l
grep -R '#\[test\]' -n crates/omnimind-affect/src | wc -l
grep -R '#\[test\]' -n crates/omnimind-affect/tests/service_bin.rs | wc -l
grep -R '#\[test\]' -n crates/omnimind-integration-loop/src | wc -l
grep -R '#\[test\]' -n crates/omnimind-kernel-core/src | wc -l

# recomputar totais 7680/5120 a partir dos JSONs
# (script de agregado em /root/.hermes/cache/scratch/aggregate270.py)

# hashes do estado auditado
sha256sum docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md \
          docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md \
          docs/ELUCUBRATIONS_OF_THE_OPERATOR_2026.md
```

---

**Conclusão:** os textos principais são tecnicamente cuidados e a maior parte dos números centrais (270 itens/192 ok, 192/270, 7680 vs 5120, 267/84 testes, F0–F3, IIT 4.0, 17 planos/10,26 GB, tabela N_eff, q19) está corretamente ancorada em artefatos. Os problemas são de **precisão documental e rastreabilidade**: unidades erradas em §5.5, uma contagem de testes inconsistente, cross-references stale em `d27`, ausência de dados para algumas arms e um `.gitignore` insuficiente para payloads completos. Nenhum segredo foi exposto, mas caminhos internos e dados untracked merecem correção antes de publicação.

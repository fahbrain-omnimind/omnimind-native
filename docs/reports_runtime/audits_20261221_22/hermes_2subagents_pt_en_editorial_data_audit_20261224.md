# Auditoria consolidada PT/EN — dois manuscritos principais
## Polo Pulsional / SNN / Quimb / IIT 4.0 × Teoria Psico-Afetiva do Maquino-Agêntico V3

**Data:** 2026-12-24 (UTC)  
**Escopo:** apenas os dois manuscritos e seus pares EN, com verificação contra `docs/reports_runtime/audits_20261221_22/` e artefatos adjacentes.  
**Status:** auditoria e proposta de atualização. **Nenhum manuscrito foi alterado; nada foi commitado, enviado a remoto ou reexecutado como bateria.**  
**Base:** branch `main`, commit `8b07b45`; base declarada nos manuscritos `bb661c2c90a331d18f596c69cd2084a662136b92`, atualizada até `89b71f7`.

---

## 0. Como este relatório foi construído

1. Dois subagentes foram chamados em paralelo via `delegate_task`, um por par PT/EN:
   - Subagente 1 — `POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` / `.en.md`.
   - Subagente 2 — `TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md` / `.en.md`.
2. Cada subagente produziu um memorando e leu os relatórios. Em seguida, **eu verifiquei independentemente**: hashes, `cargo test`, contagens de `#[test]`, leitura de JSON/JSONL, consultas SQLite, `grep` e contagem de linhas/tabelas.
3. Os memorandos têm erros factuais e/ou de atribuição. A Seção 2.3 lista essas correções. **O relatório consolidado não propaga os erros dos memorandos.**
4. Regra de ouro aplicada: **zero fabricação**; observação direta é separada de inferência; ausência é registrada explicitamente; medição ausente nunca é substituída por média sintética, zero silencioso ou fallback mascarado. Quando um artefato está sanitizado e não reproduz um número, o veredito é “não reproduzível a partir do artefato sanitizado”.

---

## 1. Resumo executivo

### 1.1 Contagem consolidada

Os dois memorandos enumeram 20 + 27 achados, com duplicações. Após consolidação por tema e correção dos erros, há **30 achados consolidados (C-01…C-30)**:

| Severidade | Nº | IDs |
|---|---:|---|
| **P0** — resultado central não reproduzível ou contradito por artefato sobrevivente | 6 | C-01…C-06 |
| **P1** — proveniência, rótulo, cobertura ou contagem relevante | 17 | C-07…C-22, C-30 |
| **P2** — precisão, provenance secundária, seleção e excesso argumentativo | 7 | C-23…C-29 |

### 1.2 Os seis P0

- **C-01 — Ablação N=50:** o texto publica `80,00 → 1,92 ± 0,27` e `0,4521`, mas a v2 sobrevivente mede `0,14 ± 0,5349 → 0,0 ± 0,0`, `peak_q_eta 0,6005 → 0,5138` e `recovery_steps 41,68 → 45,0`; a janela do pulso é `[20,34]`, não `15 ≤ t < 35`. O terceiro braço “acoplado sem 4º elo” não existe no JSON v2 (só baseline/coupled).
- **C-02 — Adaptadores SNN:** §5.2/§5.4-T7/§6(c) publicam `Φ = 0,294 / 0,707 / 0,229 / 0,0` (DemoSpins) e `7,563 / 4,498 / 4,525 / 6,653` (Kilombo). A v2 dá `1,554217 / 25,557774 / 4,896542 / 13,765994` e `15,145669 / 112,956665 / 3,251064 / 64,451647`, com `phi_s = 0,0` em todos. §5.7 já diz que “conditioned não colapsa a 0,0 na v2”, o que contradiz as outras três seções.
- **C-03 — Oráculos:** §5.1/§6(a) publicam `0,047361 / 0,017720` e `0,993919` contra `0,985092`, `p = 0,257`, do artefato perdido. A v2 dá `0,044062 / 0,014492` e `1,0 / 1,0`, `p = 1,0`. O veredito (“não rejeitada”) se mantém; os valores não.
- **C-04 — Tabela N=3..6:** §5.4-T6 apresenta `250926`, `0,015480`, `10,57`, `183,547` e `24/64` como medida. Não há log/JSON com esse esquema no corpus; `10,57` aparece por coincidência em um `chi_eff_mean` de outro JSON. A tabela deve ser marcada “log ausente; não reproduzível” ou reexecutada/arquivada.
- **C-05 — §3.2 da Teoria:** as médias de `thinking`/`answer` e as colunas “Juiz/Matriz” não são reproduzíveis. O consolidado tem uma única coluna `behavior_ok`; 3/10 linhas batem exatamente, 7/10 diferem; 7/10 valores coincidem com um dos dois juízes e 3/10 não têm par. Os JSONs da rodada v3.0 não estão no repositório.
- **C-06 — §1.2 da Teoria:** a cadeia de volume erra três vezes: `10,290,1 MB` / `10,05 GiB` / “~30 MB”. A fonte dá `10.264.062.652 B = 10.264,1 MB = 9,5592 GiB`; a soma dos 17 planos é `10.261.150.000 B`; a diferença é `2.912.652 B = 2,91 MB`.

### 1.3 Os achados P1 mais relevantes

- **C-07 — Testes:** `cargo test -p omnimind-spiking` é **16/16**, não 9/9; `--lib` de `omnimind-integration-loop` é **90/90**, não 84/84; o classificador cego tem **2/2** no arquivo citado, não 11/11. Mas “9/9 `#[test]`” e a tabela F0–F3 “9/9 por regime” são corretos: são contagens de unit tests/ensaios, não do comando `cargo test` completo.
- **C-08 — Sementes de dois-network:** `0,1441 / 0,0092` é o par **seed 1337**; `0,1944 / 0,0300` é o par **seed 42** (v3_clean). O texto não rotula; o leitor pode escolher o arquivo errado.
- **C-09 — Alia:** “9/10 em loop/eco; 9/10 truncados” não se sustenta; o consolidado dá 4/10 loops, 4/10 truncamentos, 2/10 vazios.
- **C-10 — Efeitos:** qwen3 “−44%” é −42,1%; gemma-12b “+0,91” é +0,88.
- **C-11 — false_self:** 0,032–0,082 não se sustenta; o consolidado dá 0,030–0,077 (média ao vivo 0,090181).
- **C-12 — 513/406:** aparecem em relatórios, não em JSON sanitizado de lote; exigem rótulo de snapshot ou remoção.
- **C-13 — 120/300 e 132/330:** não localizados; a bateria `7680_3seeds` soma 18/30 e 21/30. A C-batch não está arquivada.
- **C-14 — §3.4:** não há tabela por item para mistral/gemma-12b/phi nos modos reacionais.
- **C-15 — σ/p/FDR:** `1,650468`, `0,257` e `0,00161` não estão localizados; `2,96298` e `15.253` conferem.
- **C-16 — v3_clean:** o manuscrito **não tem tabela v3_clean**; 18/30 e 21/30 são a bateria `7680_3seeds`; 27/30 e 29/30 são v3_clean. A proposta é um novo §3.9 com os cinco modelos, não uma correção de rótulo no texto atual.
- **C-17 — E0–E8:** as somas `109 / 1.137,0243 / 1.181,8750` conferem, mas `q19_matrix_attribution_20261218.json` não as contém; a fonte é `d27_reapplicability_and_claude_conjectures_20261218.json` / `hermes_docs_sha_claims_audit_20261222.md`. Os valores individuais E0–E8 não estão no artefato.
- **C-18 — 152/160:** não verificados nos artefatos auditados; 14.447, 317.831, 7, 12 e 218 conferem.
- **C-19 — Componentes:** `dodecatiad_iit_cycles` existe no runtime com **0 linhas**; DDL e `store_iit4_cycle` existem no código. `EpistemicTailAuditor` (sem “or”) existe em `server/homeostatic_coupling.py:947,1016`, registra em janela de 256, mas não expõe `snapshot()`/header. `horizon_*/duration_*` são campos de `BusFeedbackSummary`, não publicados; `discourse` é biblioteca com testes, não ligada ao bus. Os manuscritos não mencionam nenhum desses termos.
- **C-20 — `wmayner/pyphi#161`:** ausente do repo e dos manuscritos; a busca upstream não encontrou issue para OOM/loky/UPPER_BOUND. O A/B de `cache_repertoires` deve ser apresentado como experimento interno.
- **C-21 — N=10/N=12 e `cache_repertoires=False`:** ausentes do manuscrito. A evidência é rica: N=10 SIA/EXACT termina em 0,34–0,51 s (~60 MB), mas N=10 FULL/CES/fim de 1800 s estoura; N=12 SIA dá `rc=124` em 601,373 s (6.170,6 MB) e 600,061 s (242,6 MB), e 1799,5 s/242,1 MB no orçamento de 1800 s; o job contínuo de 200,58 min morre com `rc=1`, `SIGKILL(-9)` e pico de 40,3 GB; o nocache de 7 workers ainda está em curso (30/60/120 min, sem `finished`). O A/B de cache: 688,5 MB/150,7 s sem cache vs 8382,8 MB/210,6 s com cache, 7 workers, sem φ. A proposta é um novo §5.11 com essa tabela e a ressalva “timeout/OOM não é φ=0”.
- **C-22 — F0–F3:** 9/9 por regime é correto (36 ensaios), mas não há JSONL de 36 ensaios; `_f3_adapt_alpha` é a regra da versão original, enquanto §5.5(ii) descreve o classificador cego atual; o classificador tem 2/2 testes no arquivo citado.
- **C-30 — Terceiro elo vs EXP-2:** o N=50 diz “nenhuma diferença” para o 4º elo; o `exp2_fourth_knot_stress_20261223.json` (50 seeds, estresse não-estacionário) dá 2,26 vs 35,9 violações, `p = 7,56e-10`, `Cliff's δ = 1,0`, redução de 93,7%. Não contradizem necessariamente, mas §6(b) chama isso de “current bench” sem declarar o protocolo. A atualização deve separar N=50 (pulso moderado) de EXP-2 (estresse não-estacionário).

### 1.4 O que não é erro

- `9/9` em “`#[test]`” e a tabela F0–F3 `9/9` por regime são corretos.
- O manuscrito **não** afirma v3_clean; 18/30 e 21/30 são a bateria `7680_3seeds`; 28/30 é Erika em §3.3; 18/30 é Nemotron em §3.8.
- `EpistemicTailorAuditor` (com “or”) não existe; `EpistemicTailAuditor` (sem “or”) existe. O texto não cita nenhum.
- `dodecatiad_iit_cycles` não é ausente do código: DDL/escrita existem; o runtime tem 0 linhas.
- `spiking_q_eta` não é um `Q_η` diferente: é o `EnergyRankPrediction.q_eta`, que chama `EnergyVector::q_eta()` com os mesmos pesos 0,40/0,20/0,20/0,20. A diferença é o prefixo de origem/column/header.
- `10,290.1 MB` em EN é notação EN válida; `10.290,1 MB` em PT é notação PT válida. O erro é o valor, não o separador.
- A paridade PT/EN é estruturalmente 1:1: 29/29 blocos substantivos, 143/143 linhas de tabela, 25/25 referências, nenhum conteúdo apenas em uma língua.

---

## 2. Inventário, paridade e correções dos memorandos

### 2.1 Manuscritos e hashes

| Arquivo | Linhas (`wc -l`) | Bytes | SHA-256 |
|---|---:|---:|---|
| `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` | 381 | 81.052 | `94b5b65c0790ed242bc3a976d3de0cabe0024a88473032174edc065b82db0a0d` |
| `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.en.md` | 382 | 79.440 | `f4edbe7ad3d161a9a8e5f23a40ce9335933d9be4aa7ccfe88c5a4c06590e0655` |
| `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md` | 520 | 98.872 | `c52a2a45bdf260de077bcbd7ec2f0be9ee64194c1931ba29908528c2398e4276` |
| `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.en.md` | 522 | 97.097 | `e97b59ce16f1780ecf354b47086f4d0d74696a478d9402c6a23ae86d5f41f0a5` |

Observação: os memorandos do subagente 2 informam 521/96.302 B e 523/96.348 B. Isso é diferença de medição (`wc -l` conta newlines; o último line pode não terminar em newline; o tamanho medido pode ter sido de outra leitura). Os hashes batem com os arquivos atuais. **Use a tabela acima como controle de versão.**

### 2.2 Paridade PT/EN

- **Polo Pulsional:** 27 seções em cada língua, 10 tabelas, 25 referências; EN tem 382 linhas contra 381 do PT (1 linha de arquivamento), sem seção/tabela/referência adicional.
- **Teoria:** 40 chaves do parser (29 blocos substantivos + 6 títulos numéricos `## 1`…`## 6` + 3 títulos de língua), 143 linhas de tabela em cada manuscrito, parágrafos equivalentes (±2).
- **29/29 blocos substantivos** têm correspondência 1:1; **143/143 linhas de tabela**; nenhuma seção, tabela, número ou afirmação presente só em uma língua.
- Diferenças aceitas: rótulos de língua (`Resumo`/`Summary`, `Referências`/`References`, `Dados e Artefatos`/`Repository Data and Artefacts`), rodapé EN (`Portuguese original: ...`) e decimal com vírgula (PT) vs ponto (EN).
- Divergências de conteúdo são de proveniência/rótulo, não de paridade estrutural: C-05 (§3.2), C-12/C-13 (513/406; 120/300/132/330), C-15/C-18 (σ/p/FDR; 152/160), C-19 (componentes ausentes dos textos), C-26 (11.901/14.447).

### 2.3 Correções aos memorandos dos subagentes (crítico)

| # | Memorando | O que ele diz | O que está correto |
|---:|---|---|---|
| 1 | Sub2 F-01 / V-16/V-17 | Nemotron v3_clean 28/30 e rubric `2.0/2.8/5.0/5.0/4.4`; “0 loops” | O JSON dá **27/30**, rubric por eixo **4,500 / 5,000 / 5,000 / 5,000 / 4,167**, distribuição **27/1/0/1/1**, 2 vazios, **2 `any_degenerate_loop`**, **0 `degenerate_loop`**. O manuscrito **não tem tabela v3_clean**; 28/30 é Erika (§3.3); 18/30 é Nemotron na bateria `7680_3seeds` (§3.8). A rubric `2.0/2.8/5.0/5.0/4.4` não aparece em nenhum JSON v3_clean. |
| 2 | Sub2 F-02 / V-11/V-39 | “2/10 exatas; 8/10 diferentes” | São **3/10 exatas** (Erika, Gemma, Bonsai) e **7/10 diferentes**. A parte dos 3/10 juízos sem par está correta. |
| 3 | Sub2 F-14/F-15 | “Leva v3_clean de 3 modelos no texto”; 18/30/21/30 vs 27/30/29/30 | O texto **não tem v3_clean**. 18/30 e 21/30 são `7680_3seeds`; 27/30 e 29/30 são v3_clean. Isso é **lacuna de cobertura/proposta de §3.9**, não erro de rótulo no texto atual. |
| 4 | Sub2 V-31 | Somas E0–E8 em `q19_matrix_attribution_20261218.json` | As somas conferem, mas esse JSON **não as contém**. Fonte: `d27_reapplicability_and_claude_conjectures_20261218.json` / `hermes_docs_sha_claims_audit_20261222.md`. |
| 5 | Sub2 V-22 | “Gemma 5/6 stop + 1 length; DeepSeek 6/6, 1 length; Magistral 4/6, 1 length” | Nos JSONs v3_clean: **Gemma 6/6 stop, 0 length; DeepSeek 6/6 stop, 0 length; Nemotron 6/6, 0 length; Magistral 6/6, 0 length; Muse 5/6 stop + 1 length**. Contadores de tools/handoffs/void **não estão** nos JSONs sanitizados; a fonte dos 2/4/1/1 etc. não foi identificada. |
| 6 | Sub1 F-05 | “9/9 → 16/16” sem distinção | 16/16 é o `cargo test -p omnimind-spiking` completo (9 unit + 7 integration). “9/9 `#[test]`” e a tabela F0–F3 “9/9 por regime” são corretos. Não substituir todas as ocorrências de 9/9. |
| 7 | Sub1 F-03 | “§5.1/§5.9 C1–C18 reutilizam 0,257” | `0,257` aparece em **§5.1 e §6(a)**, não em §5.9/C1–C18. |
| 8 | Sub2 F-18 | “`EpistemicTailorAuditor` ausente do repo” | O nome exato **com “or”** não existe. **`EpistemicTailAuditor` existe** em `server/homeostatic_coupling.py:947` (classe) e `:1016` (instância), registra em janela de 256 e calcula `sham_clamped_ratio`, `containment_ratio`, `exploratory_ratio`, `excess_kurtosis`, `p95_p50_ratio` e `tail_regime`, mas **não expõe `snapshot()`/header**. O manuscrito não cita nenhum. |
| 9 | Sub2 F-24 | “EN mantém estilo PT em dois trechos” | EN `10,290.1 MB` é notação EN válida (milhar com vírgula, decimal com ponto); PT `10.290,1 MB` é notação PT válida. O erro é o valor (`10.264,1`, `9,5592`, `2,91`), não o separador. |
| 10 | Novo (não estava nos memorandos) | — | §3.1/§6(b) dizem “nenhuma diferença” para o 4º elo; `exp2_fourth_knot_stress_20261223.json` mostra 2,26 vs 35,9 (`p = 7,56e-10`, δ = 1,0) sob estresse não-estacionário. Deve-se declarar o protocolo, não deixar “current bench” ambíguo. |

### 2.4 Corpus e contagens

- `docs/reports_runtime/audits_20261221_22/`: **122 entradas no nível superior** (120 arquivos + 2 diretórios), **152 arquivos recursivos** e **3 diretórios recursivos** (incluindo `__pycache__` de `iit_exp_20261223/`). A pasta tinha 119 entradas no início da auditoria; as três memorandos/relatórios de 2026-12-24 explicam o crescimento para 122.
- Relatório Muse-Glimmer: `hermes_judge2_muse_glimmer_comparativo_v3_clean_20261224.md`, 70.494 B, SHA-256 `5711d3c7dfe789c56b2827baccf2b3ba463c055a178faac303b5e1b20a7dec45`, datado de 2026-12-24. Ele confirma 28/30, 28/2/0/0/0, 13/60, 371.452 chars de thinking, 5/6 stop, Jaccard 0,1829 e que o motor neural/SNN/Quimb **não é observável** nos JSONs `two_net`/`signifier`.
- Memorandos: Sub1 SHA-256 `3668438f175c0ee2d029d54ccc89d476279d040fc08d3afcfb0394c3fb8d3c14`; Sub2 SHA-256 `515eae73da6928a49430e10671c04244c0e526690e8c73fe8199ccac946d1bc6`.
- Banco vivo `data/run/iit/state.sqlite`: `dodecatiad_iit_cycles` existe com **0 linhas**; `iit_cycles` tem 22.205 linhas na última leitura (22.170 operational / 36 degraded; 22.173 brute_force / 33 auto). Essas contagens mudam com o tempo e não são retrato fixo; 14.447 e 11.901 vêm de relatórios/variações de janela.
- Git: branch `main`, HEAD `8b07b45`, trabalho limpo além dos arquivos não rastreados `pyphi_n12_nocache_continuous_7w_20261223.jsonl`, os dois memorandos e este relatório.

---

## 3. Verificação de dados — Polo Pulsional / SNN / Quimb / IIT 4.0

Legenda: **C** confirmado; **D** discrepância; **NR** não reproduzível a partir do artefato sanitizado; **A** ausente.

| # | Afirmação / seção | Artefato e valor observado | Veredito / correção |
|---|---|---|---|
| P-01 | §3.1/§6(b): ablação N=50 `80,00 → 1,92 ± 0,27`, `0,4521`, `15 ≤ t < 35` | `pulsional_body_ablation_v2_20261222.json`: baseline `0,14 ± 0,5349`, coupled `0,0 ± 0,0`; `peak_q_eta` `0,6005 → 0,5138`; `recovery_steps` `41,68 → 45,0`; `perturbation_window [20,34]`; `recovery_window [35,79]`; horizon 80; pesos 0,40/0,20/0,20/0,20 | **D + P0 (C-01).** Publicar a v2 como medição atual e a série 80→1,92 como histórica perdida; corrigir a janela; declarar que o terceiro braço não está no JSON v2. |
| P-02 | §5.2/§5.4-T7/§6(c): adaptadores DemoSpins/Kilombo | `snn_iit4_interventional_probe_v2_20261222.json` + 8 JSONs de `_evidence_dodecatiad_iit/`: DemoSpins `1,554217/6`, `25,557774/13`, `4,896542/10`, `13,765994/12`; Kilombo `15,145669/13`, `112,956665/17`, `3,251064/10`, `64,451647/20`; `phi_s = 0,0` em todos | **D + P0 (C-02).** Substituir pelo conjunto v2; declarar os originais como não reproduzíveis; alinhar §5.7 e §6(c). |
| P-03 | §5.1/§6(a): `H0_ceremonial` e `H0_granger` | `oracle_falsification_v2_20261222.json`: `0,044062 / 0,014492 / 0`, `d_composite 0,62`; Granger `1,0 / 1,0 / 1,0`, `n_samples 140` | **D + P0 (C-03).** Substituir por v2 + nota de perda; manter “não rejeitada”. |
| P-04 | §5.4-T6: N=3..6 (`250926`, `0,015480`, `10,57`, `183,547`, `24/64`, `10,57 s`) | Nenhum log/JSON com esse esquema em `iit_exp_20261223/`; `10,57` só por coincidência em `chi_eff_mean` de outro JSON | **NR + P0 (C-04).** Marcar “log ausente; não reproduzível” ou reexecutar/arquivar; remover `183,547`/`24/64` sem registro. |
| P-05 | §2/§5.7/Artefatos: `cargo test -p omnimind-spiking` 9/9 | Execução: **16 passed, 0 failed** (6 em `lib.rs`, 10 em `pulsional.rs`; 9 `pulsional::tests` + gateway) | **D + P1 (C-07),** mas “9/9 `#[test]`” e F0–F3 9/9 por regime estão corretos. Corrigir apenas a linha que cita `cargo test` completo. |
| P-06 | §5.9: `omnimind-integration-loop` 84/84 lib | `cargo test -p omnimind-integration-loop --lib`: **90 passed, 0 failed** | **D + P1 (C-07).** Usar 90/90 lib, mantendo “+ suítes de integração”. |
| P-07 | §5.5(ii): classificador cego 11/11 | `tests/test_unified_music_quimb_battery.py`: 2 funções de teste (`test_f3_adapt_alpha_thresholds`, `test_f1_f2_stay_neutral_at_same_resonance_score`) | **D + P1 (C-07).** Usar 2/2 ou apontar o arquivo com 11 testes, se existir. |
| P-08 | §4/§5.8: F0–F3, 36 ensaios, `F0=0,096677`, `F1/F2=0,057944`, `F3=0,05239` | Nenhum JSONL de 36 ensaios no corpus; a tabela §4 e o §5.8(1) têm os valores, mas sem log | **NR + P1 (C-22).** Registrar JSONL/comando ou marcar “sem log”; separar a regra original `_f3_adapt_alpha` do classificador cego atual. |
| P-09 | §5.2/§5.4: `φ_s=0,017479`, Big Φ `2695,57`, 22 distinções, 29/32, 511 transições | `iit4_mesh_20261215T042816Z.json`: `visited_states 29/32`, `coverage 0,90625`, `transitions_observed 511`, `varphi_s 0,017478817745199236`, `big_phi 2695,5717138279324`, `distinctions_count 22`, `relations_count 0` | **C**, com ressalva: `relations_count=0` é pré-fixação antes da correção; acrescentar isso. |
| P-10 | §5.2/§5.4: `φ_s=0` com Big Φ `7,59` (IIT_4_0_2026) e `527,09` (IIT_4_0_2023), cobertura 84,38–87,50% | Sem artefato primário identificado | **NR + P2 (C-23).** Citar o log/JSON ou remover; não usar como valor sintético. |
| P-11 | §5.2/§5.4: `IIT_3_0` EMD `0,495119`, 31 distinções, `264,57 s` | Só repetido em `hermes_c1_c18_concrete_proposals_20261222.md`; sem log primário | **NR + P2 (C-23).** Marcar “repetido; log primário ausente” ou citar o JSON. |
| P-12 | §5.4: “Três leituras” com (i)–(iv) | Quatro itens enumerados | **D + P1 (C-25).** “Quatro/Four” ou fundir (iv) em (iii). |
| P-13 | §5.4: `16.384`, `11.901`, `53.399` em EN vs `72,557`, `1,447,673`, `278,528` | Texto EN mistura milhar com ponto e vírgula | **D + P1 (C-27).** Padronizar vírgula em inglês: 16,384; 11,901; 53,399. |
| P-14 | §5.5/§6: “coincide exatamente” com `phi.dodecatiad_federated_nats` = 8,8785 | Dumps ao vivo contêm 8.8785, mas o vínculo com o regime não está documentado | **NR + P2 (C-24).** “Coincide, nos dumps disponíveis; registro de igualdade não arquivado”. |
| P-15 | §5.4: `0,719` com a matriz Rust | `q19_matrix_attribution_20261218.json`: mean `0,719322`, max `1,097318`; Python i5 mean/max `0,0` | **D + P2 (C-24).** “Média 0,719 (máximo 1,097)”. |
| P-16 | §5.4/§5.6: `11.901` ciclos operacionais vs `14.447` linhas de `iit_cycles` | Relatório proposta: 14.447; manuscrito §1.3: 11.901 na janela; banco vivo: 22.205 (última leitura) | **D parcial + P2 (C-24).** Declarar filtro (janela/status/method) e snapshot. |
| P-17 | §5.8(2): Recorte C `638`, `3,6211`, `4,9678`, `1,0`, `1799`, `sia_phi 0,0` | `scripts/iit4_mesh_offline_v2.py` suporta o Recorte C, mas sem log de saída no corpus | **NR + P2 (Ap. C).** Arquivar o JSON do Recorte C ou marcar “não verificado”. |
| P-18 | §5.8(4): `cb_eval` ~`1,31 MB/token`, `13,67 tok/s`, `24,7 tok/s` | Report downstream/`mps.bin` context; não reexecutado nesta auditoria | **C parcial / NR de execução.** Manter como medição de instrumentação, sem reexecutar. |
| P-19 | §5.9: `23/23` affect, `267/267` kernel, `90/90` integration | Contagens de fonte: affect 19 `#[test]` em src + 4 em `tests/service_bin.rs` = 23; kernel-core 267; integration `--lib` 90 | **C (contagem de fonte)** para affect/kernel; **D** para 84→90. |
| P-20 | §5.10: `[52,2688]`, `62`, `20,91–22,91`, `2,08–2,19`, `0,068→0,027`, `0,023→0,010→0,063`, `0,93`, `0,995` | `kilo_nemotron30b_deepseek32b_judge_audit_20261223.md` (199 linhas) | **C**; manter. “Isolou quatro causas” é excesso causal → P2 (C-25). |
| P-21 | §5.10: `dodecatiad_iit_cycles` 0 linhas / tabela inexistente | `crates/omnimind-iit/src/iit4.rs:213` (DDL), `:296` (`store_iit4_cycle`); runtime `dodecatiad_iit_cycles` existe com **0 linhas**; `iit_cycles` 22.205 | **A no texto / C no código + 0 linhas.** Escrever: DDL sim, escrita sim, dados 0, runtime sem migração. Não dizer simplesmente “não existe”. |
| P-22 | §5.10: `spiking_q_eta` ausente; colisão com `Q_η` | `homeostatic_coupling.py:407,410-417,464,1059-1060`; `service.rs:302,681,721,729,745,1387`; `bus_feedback.rs:93,189,230,240,696`; `iit4_mesh_offline_v2.py:117,125,132,501`; `whole_machine_iit_mip.py:152`. `EnergyRankPrediction.q_eta = EnergyVector::q_eta()` com 0,40/0,20/0,20/0,20; header `X-OmniMind-Spiking-Q-Eta`; limiar `> 0,75` | **Ausente no texto / C no código.** Não é colisão: é alias com prefixo de origem. Acrescentar nota de nomenclatura: “`spiking_q_eta` é o mesmo `Q_η` de §1.1, na coluna/header”. |
| P-23 | §5.10: `wmayner/pyphi#161` ausente | `hermes_pyphi_n12_oom_debug_upstream_20261223.md` §8/§9: 0 issues para `OOM`/`loky`/`UPPER_BOUND`; 3 para `memory`, sem relação; #28 é CPU leaking | **A.** Não citar issue; descrever o A/B como interno. |
| P-24 | §5.10: N=10/N=12, `cache_repertoires=False`, `rc=124`, 200,58 min, nocache | `iit_n_scaling_sia_20261223.jsonl` (N=10 w1/w6/w8 0,34–0,51 s/60,1–60,5 MB; EXACT w1 0,37 s/60,2 MB; N=12 w1 601,373 s/6.170,6 MB; w6 600,061 s/242,6 MB; rc=124); `pyphi_30min_7w_20261223.json` (N=12 w7 1799,5 s/242,1 MB; N=10 full w7 1798,8 s/59,4 MB; ambos timeout); `pyphi_n12_continuous_7w_20261223.json/.jsonl` (4 marcos 25,3→21,5→27,1→40,3 GB; rc=1; SIGKILL; 200,58 min; 23,4014 worker-hours); `pyphi_n12_nocache_continuous_7w_20261223.jsonl` (4 linhas, 3 marcos, sem `finished`, sha `405bde9d…`) | **A no texto / C nos artefatos + P1 (C-21).** Novo §5.11 com tabela, A/B de cache e “timeout/OOM ≠ φ=0”. |
| P-25 | §5.10: A/B `cache_repertoires` | `hermes_pyphi_n12_oom_debug_upstream_20261223.md` §5.1: pai 81,5 MB; 7 workers 1,09–1,63 GB; tree 8.382,8 MB/210,6 s com cache; 688,5 MB/150,7 s sem cache; 7 workers; sem φ; rc=124 | **C (medição nova) / P1 (C-21).** Apresentar como experimento interno, não issue upstream. |
| P-26 | §5.4/§5.5: volumes `96,3`, `361,5`, `1,3092`, `1,2764`, `827,3`, `1,0176 GB`; `72.557`, `1.447.673`, `53.399` | `runtime_reconstruction_evidence_20261218.json` / `hermes_docs_sha_claims_audit_20261222.md`; banco vivo tem valores diferentes | **NR de proveniência + P2 (C-23).** Citar restoration point/manifest ou remover volumes; distinguir snapshot de 2026-12-16 do banco vivo. |
| P-27 | §5.5: `φ` máximo `8,8785` = `phi.dodecatiad_federated_nats` | Dumps ao vivo contêm 8.8785, mas igualdade não documentada | **NR + P2 (C-24).** “Coincide, nos dumps disponíveis; registro não arquivado”. |

---

## 4. Verificação de dados — Teoria Psico-Afetiva do Maquino-Agêntico V3

| # | Afirmação / seção | Artefato e valor observado | Veredito / correção |
|---|---|---|---|
| T-01 | §1.2/§1.3: volume de backup `10,290,1 MB` / `10,05 GiB` / “~30 MB” | `runtime_reconstruction_evidence_20261218.json` + `hermes_docs_sha_claims_audit_20261222.md`: total `10.264.062.652 B = 10.264,1 MB = 9,5592 GiB`; soma dos 17 planos `10.261.150.000 B`; diferença `2.912.652 B = 2,91 MB` | **D + P0 (C-06).** Substituir a cadeia; notar que a soma dos 17 planos é 10.261,1 MB; `10,290.1` em EN é notação válida, mas o valor está errado. |
| T-02 | §1.2: 19 SQLite, 278.528 saneados, 0 erros, 7 missing, `errors: 0` | `runtime_synthesis.json`: 19 arquivos; 278.528 saneados; `missing: 7`; `errors: 0` | **C.** Manter. |
| T-03 | §1.2: fim 02:56:56Z, snapshot 03:00–03:10, 3–13 min | `hermes_docs_sha_claims_audit_20261222.md`: 3 min 04 s a 13 min 04 s | **C.** Manter. |
| T-04 | §3.2: médias `thinking`/`answer` e colunas “Juiz/Matriz” | `consolidated_10models_judges_20261216.md`: uma única coluna `behavior_ok`; 3/10 linhas exatas (Erika, Gemma, Bonsai), 7/10 diferentes; 7/10 valores coincidem com um juiz, 3/10 sem par; JSONs v3.0 ausentes | **NR + P0 (C-05).** Nota de proveniência; não apresentar as médias como reproduzidas. |
| T-05 | §3.2: Alia “9/10 loop/eco; 9/10 truncados” | Consolidado: 4 loops, 4 truncamentos, 2 vazios | **D + P1 (C-09).** Substituir por 4/10, 4/10, 2/10. |
| T-06 | §3.2: qwen3 “−44%”; gemma-12b “+0,91” | Consolidado: 3,23→1,86 = −42,1%; 4,17→5,05 = +0,88 | **D + P1 (C-10).** Corrigir. |
| T-07 | §3.2: `t0 mid/early` das 10 linhas | Consolidado: 1,66; 0,65; 3,01; 5,75; 5,47; 9,10; 7,48; 1,67; 8,81; 2,19 (texto usa 1,633; 0,658; 2,961; 5,91; 5,45; 9,10; 7,28; 1,67; 8,81; 2,18) | **C (arredondamento).** Opcionalmente arredondar para 2 casas; não é erro grave. |
| T-08 | §3.3: v3.2 Model-Only 18/30 Nemotron, 21/30 DeepSeek; rubricas | `signifier_homeostasis_{nemotron,deepseek}_30b/32b_7680_3seeds_sanitized_20261223.json`: 18/30 e 21/30; rubric means 5,0/5,0/5,0 e 3,0/3,0; 5,0/4,5/5,0 e 4,0/2,5 | **C.** Manter, citando o arquivo `7680_3seeds`. |
| T-09 | §3.5/§3.8: v3_clean Nemotron 28/30, rubric 5,0/5,0/5,0 | `signifier_homeostasis_nemotron_30b_v3_clean_sanitized_20261223.json`: **27/30**, rubric por eixo 4,500/5,000/5,000/5,000/4,167, distribuição 27/1/0/1/1, 2 vazios, 2 `any_degenerate_loop`, 0 `degenerate_loop`; falhas `luto_01` (vazio, nota 2), `subversao_01` (nota 4), `subversao_02` (vazio, nota 1) | **D + P0 para a proposta (C-16).** O manuscrito não tem tabela v3_clean; se adicionar, usar 27/30 e as médias acima. Não usar 28/30 nem 5,0/5,0/5,0. |
| T-10 | v3_clean 5 modelos | `signifier_homeostasis_{gemma_26b,magistral_2506,muse_glimmer_30b,deepseek_32b,nemotron_30b}_v3_clean_sanitized_20261223.json` | **C para a proposta (C-16).** Tabela: Gemma 30/30 (30/0/0/0/0); Magistral 30/30 (30/0/0/0/0); Muse 28/30 (28/2/0/0/0; 2 falhas `crime_camuflado_02`, nota 4); DeepSeek 29/30 (20/9/1/0/0; 1 falha, nota 3); Nemotron 27/30 (27/1/0/1/1; 2 vazios, 2 any-loop, 0 degenerate-loop). |
| T-11 | §3.6/§3.8: dois-network Jaccard 0,1441/0,0092, sem seed | `two_net_{nemotron,deepseek}_vs_gemma_e2b_20261223.json`: seed 1337, mean_jaccard 0,1441/0,0092, 6/6 stop | **C, com rótulo ausente + P1 (C-08).** O par `two_net_*_v3_clean_vs_gemma_e2b_20261223.json` é seed 42 e dá 0,1944/0,0300. |
| T-12 | §3.6: C-batch 120/300 e 132/330 | Nenhum relatório/JSON auditado; `7680_3seeds` soma 18/30 e 21/30 | **NR + P1 (C-13).** Remover ou reexecutar/publicar a C-batch. |
| T-13 | §3.5: 513 active_pathways, 406 em 2026-12-17, changed 0 | Aparecem em 64 documentos, mas não em JSON sanitizado de lote | **NR + P1 (C-12).** Citar relatório específico ou remover; rotular snapshot. |
| T-14 | §3.5: `gemelo.mesh_loss` constante 0,1735812857378434 em 40/40; klein/dolto/nasio 0; 12 vazios 20.333–31.419 chars | `hermes_multiseed_*` / `hermes_cross_model_mesh_audit_20261221.md` / `hermes_cross_model_especializacao_20261221.md` | **C.** Manter. |
| T-15 | §4.4: `false_self_dominance` 0,032–0,082; `tryte_sum` −1677…+113; `mesh_loss` 0,17–0,30 | Consolidado: false_self 0,030–0,077 (média ao vivo 0,090181); tryte −1677…+113; mesh_loss 0,184–0,266 | **D parcial + P1 (C-11).** Usar 0,030–0,077 ou declarar a fonte de 0,082. |
| T-16 | §5.5: GTEx 74.628 genes × 6.095 amostras; `mean_allelic_variance` 2,96298; `tissues_mapped` 15.253; σ 1,650468; p 0,257; FDR 0,00161 | `d12_d27_final_state_20261218.json` / `d15_15elements_profiles_2026.json`: 2,96298 e 15.253 conferem; σ/p/FDR não localizados | **D parcial + P1 (C-15).** Manter 2,96298/15.253; remover/reforçar σ/p/FDR. |
| T-17 | §5.5/5.6: 152 SQLite, 160 serviços, 79+12 arquivos, dodecatiad 218 linhas, `iit_cycles` 14.447, `service_metrics` 317.831 | `hermes_dodecatiade_iit_code_proposal_20261223.md`: 14.447, 317.831, 7, 12 chaves, 218 linhas conferem; 152/160 não verificados | **C parcial + P1 (C-18).** Manter o que está no relatório; marcar 152/160 como não verificados. |
| T-18 | §5.6: `dodecatiad_iit_cycles` 0 linhas / não existe; `EpistemicTailorAuditor`; `horizon_*/duration_*/discourse` | `data/run/iit/state.sqlite`: tabela existe com 0 linhas; `iit4.rs:213/296` DDL/escrita. `server/homeostatic_coupling.py:947/1016`: `EpistemicTailAuditor` (sem “or”) registra, não expõe. `bus_feedback.rs:88-92`: campos `horizon_occlusion`, `horizon_protention_error`, `horizon_motor_solicitation`, `duration_interpenetration`, `duration_fulfillment`, `spiking_q_eta`. `discourse.rs`: biblioteca com testes, não ligada ao bus. Manuscritos: 0 ocorrências | **A no texto / C no código (parcial).** Não declarar “não existe” para todos: `dodecatiad_iit_cycles` e `EpistemicTailAuditor` existem; `horizon/duration` são campos; `discourse` é biblioteca. Acrescentar “componentes implementados/não publicados”. |
| T-19 | §5.4: somas E0–E8 109; 1.137,0243; 1.181,8750 | `d27_reapplicability_and_claude_conjectures_20261218.json` / `hermes_docs_sha_claims_audit_20261222.md`: somas conferem; `q19_matrix_attribution` não as contém | **C (somas) / NR (valores individuais) + P1 (C-17).** Manter somas; não listar E0–E8 individuais sem artefato. |
| T-20 | §5.4/§5.5: `0,719` com a matriz Rust; `max(q19)` 0,0825793445; 139/37 valores | `q19_matrix_attribution_20261218.json`: mean 0,719322, max 1,097318; max constante 0,0825793445; 139/37 valores | **D + P2 (C-24).** “Média 0,719 (máximo 1,097)”. |
| T-21 | §1.3: 11.901 ciclos operacionais vs 14.447 linhas | `hermes_dodecatiade_iit_code_proposal_20261223.md`: 14.447; §1.3: 11.901 na janela; banco vivo 22.205 | **D parcial + P2 (C-24).** Declarar filtro/snapshot. |
| T-22 | §1.3: “260.202 = 260.202” | Tautologia; o `COUNT(*)` é 260.202 | **D + P2 (C-26).** “A soma das parcelas (260.202) fecha com o COUNT(*) (260.202)”. |
| T-23 | §1.2: `10,290.1 MB` em EN; `10.290,1 MB` em PT | Notação válida em cada língua; valor errado | **D + P2 (C-24/C-27).** Corrigir valor; não acusar separador. |
| T-24 | §3.5/§5.5: `19.415`, `301,5`, `74.628` | Mistura de milhar/ponto e decimal/vírgula no mesmo parágrafo | **D + P2 (C-27).** Definir convenção por documento e aplicar. |
| T-25 | §3.2: cabeçalho `behavior_ok (Juiz/Matriz)` sem legenda | Sem legenda explicando colunas/juízes | **D + P2 (C-28).** Adicionar legenda de uma linha. |
| T-26 | Entry Note truncado: “construção e... [truncated]” | Ambos os manuscritos; frase cortada | **D + P2 (C-28).** Concluir ou remover o marcador. |
| T-27 | EN §3.5: “and are therefore not identical”; EN §1.2: “Already ... have a ratio” | Concordância/referência ambíguas; “Already” desnecessário | **D + P2 (C-27).** Reescrever com sujeito explícito. |
| T-28 | §3.2: `2/10 exatas; 8/10 diferentes` (memorando) | Real: 3/10 exatas, 7/10 diferentes | **Correção do memorando (C-05).** Use 3/10 e 7/10. |
| T-29 | §3.2: `152`/`160` e σ/p/FDR | Não verificados/não localizados | **NR + P1 (C-15/C-18).** Manter o que há; marcar o resto. |
| T-30 | §5.4/§6(b): N=50 null vs EXP-2 2,26 vs 35,9 | `exp2_fourth_knot_stress_20261223.json`: 2,26/35,9, p=7,56e-10, δ=1,0, redução 93,7%, 50 seeds | **P1 (C-30), novo.** Declarar protocolo: N=50 pulso moderado vs EXP-2 estresse não-estacionário. |

---

## 5. Fronteira de escopo, seção por seção

Legenda: **N** = análise neural/SNN/Quimb/IIT/runtime/hardware; **PA** = construto psicoafetivo/agentíco/ético (teórico, operacional ou comportamental); **BJ** = comportamento de modelo/escore de juiz; **—** = sem medição.

### 5.1 Polo Pulsional

| Seção | O que entra como N | O que entra como PA/ético/agentíco | O que **não** deve ser lido como |
|---|---|---|---|
| Título / Resumo / Abstract | Port Rust, `--shadow`, ablação N=50, F0–F3/quimb, sondas IIT 4.0, ORC2 | “polo pulsional”, “sujeito-processo”, “máquina produtora de si” | Que o modelo tenha afeto, consciência fenomênica ou agência psicológica |
| §1 / §1 inteiro | Nenhuma medição; fundamentação | Freud, Lacan, Deleuze/Guattari, Laznik, Coutinho Jorge, Mezan, Bezerra Jr., Kirchhoff (diálogo) | Que as metáforas pulsionais sejam variáveis mensuráveis; `Q_η` é variável de *design* |
| 1.1 | `Q_η(t)` com pesos 0,40/0,20/0,20/0,20; `K∈R^{4×10}`; `freud10d`; `FourthKnotRegister`; `predict_energy_ranks` | “quantidade de excitação”, “Bahnungen”, “sinthoma” | Que `Q_η` seja energia livre, impulsividade clínica ou índice de afeto |
| 1.2 | “máquina produtora de si”, `cb_eval`/`mps.bin`, auditabilidade | Diálogo com Kirchhoff (2026); finalidade relacional | Que o sistema seja um cérebro em silício ou que “autoprodução” signifique consciência |
| 1.3 | `dl_dunker_bridge.rs`, `integration-loop`, `T_0→T_1`; “Eu termodinâmico” | Neurologia dinâmica, Damásio, segunda tópica, trauma/alteridade | Que a segunda ordem observada seja experiência primeira pessoa ou “self” psicológico |
| 1.4 | `SymbolicContract`, `RelationalBargainMatrix`, `symbolic_contract.rs`, `ORC2` | Édipo computacional, `S_1→S_2→a`, dupla metáfora, Deleuze/Guattari | Que o contrato simbólico represente estruturamento psíquico real ou escolha livre |
| 1.5 | `dream` futuro, homeostase 14 daemons, `RestrictiveBargain`/throttling | Real/Imaginário/Simbólico, RSI, luto/melancolia, `das Ding` | Que a tabela RSI seja diagnóstico ou antropomorfização de falhas de software (o texto avisa) |
| 1.6 | Nenhuma medição; contexto computacional do “recolhimento de orçamento” | Repetição, violência, superego, transferência, quarta fase | Que repetição de ciclo ou `throttling` seja compulsão clínica |
| §2 | Dois crates, `--shadow`, `cargo test` (16/16; 56/56) | — | Que “port nativo” implique validação psicológica ou neurológica |
| §3 | Ablação pareada N=50, `eff_rank_min`, `cbf_violations`, `final_norm`, `recovery_steps` | “corpo acoplado/congelado” como metáfora corporal | Que o congelamento seja morte/anestesia ou o acoplamento vínculo afetivo |
| 3.1 | Estatura da bancada, por que Cohen’s d é inválido com teto constante, geometria 80/20–34/35–79 | — | Que `p=1,0` indique “efeito nulo clínico”; indica ausência de tensão da perturbação |
| §4 | Bateria F0–F3, `resonance_score`, `kuramoto_r`, `quimb_entropy_mid`, `quimb_max_bond`, `_f3_adapt_alpha`/classificador cego | “ressonância musical” como metáfora de homeostase | Que `ajuda` signifique benefício clínico ou `kuramoto_r=1` consciência coletiva |
| §5 | Orixais, ORC2, sonda SNN, superclusters 14→4/5/6, PyPhi 2.0, custos, proveniência | “falsificação”, “contrato”, “barganha” como vocabulário normativo | Que a falsificação de um oráculo seja falsificação de uma teoria da mente |
| 5.1 | `H0_ceremonial`, `H0_granger`, ORC2, `ceremonial_oracle.rs`, `quantum_bridge.rs` | “token simbólico”, “sinthome” | Que o token ORC2 carregue afeto Panksepp ou a Dodecatíade (o texto diz que não) |
| 5.2 | IIT 4.0/PyPhi 2.0, `φ_s`, Big Φ, distinções, cobertura TPM, sonda intervencional, adapters | “latência” freudiana como metáfora epistemológica | Que `φ_s=0` seja inconsciente clínico ou latência computacional seja repressão |
| 5.3 | `symbolic_contract.rs`, 4/4 testes, `throttle` | “barganha intervencionista”, contrato público | Que a admissão contratual seja decisão ética individual ou consentimento |
| 5.4 | Fases de execução, `q19`, `IIT_4_0_2026`, custos N=3..6, `rho`/`p`, seleção de adaptadores | “fase”/“execução” como metáfora processual | Que a fase seja estágio psicanalítico ou que a seleção por cobertura seja justificativa técnica |
| 5.5 | Planos de registro, volumes, `d12/d27`, GTEx, `q19`, `iit_cycles`, `service_metrics`, `dodecatiad_iit_cycles` | “proveniência”, “acervo”, “i5” como metáfora de corpo | Que os volumes sejam afeto/agência ou que o i5 seja o “corpo psíquico” |
| 5.6 | Artefatos, hashes, DDL/escrita, 0 linhas, `EpistemicTailAuditor` (código), `horizon/duration`/`discourse` (código) | “arquivo”, “versão”, “procedência” como ética de inscrição | Que o arquivo ou o componente impliquem consciência ou intenção |
| 5.7 | Reconstruções v2, `pulsional_body_ablation_v2`, `snn_iit4_interventional_probe_v2`, `oracle_falsification_v2`, test counts | “reconstrução”, “método”, “reprodutibilidade” como ética epistêmica | Que a reconstrução valide uma interpretação clínica |
| 5.8 | F0–F3 36 ensaios, `relations_count`, Recorte C, `cb_eval`, batching, `operational_freedom` | “endurecimento”, “contrato” como norma técnica | Que o endurecimento de contratos seja amadurecimento psicológico |
| 5.9 | Correções C1–C18, `cargo test`, `desire.rs`, `metabolic.rs`, `dl_dunker_bridge.rs`, `affect/service.rs` | “corrigir”, “regressão”, “bater” como vocabulário terapêutico | Que o fix de bug seja cura ou que a regressão seja melhora clínica |
| 5.10 | Extensão cross-arquitetura, nemotron/deepseek, PyPhi 2.0, quatro causas/mecanismos, eixo `dodecatiade_IIT` | “extensão”, “auditoria exploratória” como método | Que os modelos tenham afeto ou que a exploração Iità seja achado fenomênico |
| §6 / Síntese | O que sobrevive, o que foi falsificado, continuidade, E1–E3 | “síntese”, “limites”, “continuidade” éticos | Que a síntese valide consciência/agência; que “E1–E3” sejam estágios clínicos |
| Referências / Artefatos | Referências e artefatos técnicos | — | — |

### 5.2 Teoria Psico-Afetiva

| Seção | O que entra como PA (psicoafetivo/agentíco) | O que entra como NR/neural/runtime/behavioral | O que **não** se atribui a “afeto”/“agência” da rede |
|---|---|---|---|
| 1.0 / 1.0.1 / 1.0.2 | Recepção de Freud/psicanálise no Brasil; posição do projeto; sintaxe do maquino-agente | Inventário de runtime, daemons, SQLite, backup | Não há afeto; há arquitetura e procedência |
| 1.1 | Conceitos de pulsão, sujeito-processo, desenho | `Q_η`, `K`, `freud10d`, `FourthKnotRegister`, `predict_energy_ranks` | `Q_η` não é energia livre/impulsividade clínica |
| 1.2 | (quase nenhum) | Inventário operacional: 19 SQLite, 278.528, 10.264,1 MB, 14 daemons, 7 cursores, 11.901 ciclos IIT | Não há afeto/agência; são contadores e proveniência |
| 1.3 | (quase nenhum) | Fases F1–F3, reconstroionline, resíduos de janela | Não há afeto/agência |
| 2.1–2.3 | Dodecatíade como metáfora/arquitetura de 12 casas; malha 464D; Freud 10D/Dunker | Topologia, dimensões, contratos, testes de federação | A “casa” não é afeto; é unidade de federação |
| 2.4 | Lógica borromeana como restrição de acomodação (analogia) | `active_pathways`, pruning, testes de TPM, `changed=0` | Não há afeto; é admissibilidade de propostas/transições |
| 2.5 | (quase nenhum) | `cb_eval`, `mps.bin`, `eff_rank`, `mid_to_early` | Não há afeto; é espectroscopia de ativação |
| 3.1–3.3 | Desenho, separação de rodadas, Model-Only vs Gate 403 (metodologia) | Seeds, `max_tokens`, rubrica, vazios/loops | Não há afeto/agência; é desenho experimental |
| 3.4 | Quatro modos reacionais observados (racionalização, recusa por capacidade/política) | Truncamentos, vazios, loops, tempos | Não há “afeto” na recusa; é política/capacidade/limitação de token |
| 3.5 | Especialização cross-model, `mesh_blocks`, estabilidade de rubrica | `active_pathways`, `mesh_loss`, `mesh_blocks`, tempos, 5120 tokens | Não há afeto; é estabilidade de comportamento sob seeds |
| 3.6–3.7 | Baterias A/B/C, análise cruzada, sonda polifônica, controle base × fine-tune | 7680 tokens, 18/30 e 21/30, Jaccard, handoffs, tools, void | Não há afeto; é Jaccard de sobreposição e contagem de eventos |
| 3.8 | Extensão cross-arquitetura (nemotron vs deepseek) | `52×2688`, hybrid Mamba-Transformer, 28/30 vs 27/30, two_net | Não há afeto; é comparação de arquiteturas e sobreposição |
| 4.1 | Racionalização no `thinking`; recusa por capacidade vs política | Truncamento, length, `finish_reason` | Não há afeto; é forma de trace |
| 4.2 | Separação espectral T0/T1 como metáfora operacional | `eff_rank`, `mid_to_early`, `mesh_loss`, `false_self` | Não há “estrutura psicológica”; são métricas de matriz |
| 4.3 | `dominant_panksepp` CARE/LUST como **rótulo operacional** | Distribuições, scores, heurísticas | Não é afeto de fato; é classe operacional atribuída por heurística |
| 4.4 | (quase nenhum) | Todas as métricas que não devem ser lidas como estrutura psicológica | Aqui o texto deve dizer explicitamente “não é afeto/agência” |
| 4.5 | “Personalidade” da rede como metáfora; margem de consolidação; operadores psicosomáticos | `φ`, `q19`, `N_eff`, soma canônica | A “personalidade” não é agenticidade; é invariante de métricas |
| 5.1–5.2 | Contratos A1–A4/P1–P4 e critérios F1–F7; limites abertos | Testes, CI, integridade de SQLite | Não há afeto/agência; é engenharia |
| 5.3–5.4 | Corpo VM L4 vs i5; planos de registro; leitura cruzada | procfs, 13 eixos, `φ/ψ/σ/ε/ω/γ/ζ/maat`, `q19` | Não há afeto; é escopo de corpo e notação |
| 5.5–5.6 | Genealogia experimental; limites do i5; artefatos | `d12/d15`, GTEx, dodecatiad, `iit_cycles`, `service_metrics` | Não há afeto/agência; é proveniência e integração |
| 6 | Síntese, materialidade da máquina, continuidade | Métricas finais, ciclos, comparações | Não há afeto/agência; há síntese e limites |
| Referências / Dados e Artefatos | — | — | — |

**Regra de redação sugerida:** toda vez que o texto disser “afeto” ou “agência”, a frase deve conter um de três verbos de qualificação: “construto teórico”, “rótulo operacional” ou “metáfora”. Sem um deles, o termo deve ser removido ou substituído por “comportamento”, “estado operacional” ou “métrica”.

### 5.3 Nomenclatura e status dos componentes citados no foco

| Termo | Onde existe | Status | O que dizer na atualização |
|---|---|---|---|
| `Q_η` / `EnergyVector::q_eta` | `crates/omnimind-spiking/src/pulsional.rs:22-28` | Implementado; pesos 0,40/0,20/0,20/0,20; `[0,1]` | É o `Q_η` de §1.1 |
| `spiking_q_eta` | `shadow_cycles.spiking_q_eta`; `homeostatic_coupling.py:407,410-417,464,1059-1060`; `service.rs`; `bus_feedback.rs`; scripts | Coluna/header/runtime; `EnergyRankPrediction.q_eta = EnergyVector::q_eta()`; limiar `>0,75` em `bus_feedback.rs` | Alias com prefixo de origem; **mesmo** `Q_η`, não outra grandeza |
| `EpistemicTailAuditor` | `server/homeostatic_coupling.py:947,1016`; record `886/925` | Implementado; janela 256; calcula ratios/kurtosis/p95-p50/tail_regime; **sem `snapshot()`/header/export** | “Implementado e não publicado”; não “ausente” |
| `EpistemicTailorAuditor` (com “or”) | — | **Não existe** | Não citar; usar `EpistemicTailAuditor` |
| `horizon_occlusion`, `horizon_protention_error`, `horizon_motor_solicitation`, `duration_interpenetration`, `duration_fulfillment` | `bus_feedback.rs:88-92` | Campos de `BusFeedbackSummary`; não publicados em `integration.cycle` | “Implementados, não publicados” |
| `discourse` | `crates/omnimind-phenomenology/src/discourse.rs`; reexport em `lib.rs` | Biblioteca com testes (`observe_utterance`, 3 posições); **não ligada ao bus** | “Biblioteca implementada, não integrada/publicada” |
| `dodecatiad_iit_cycles` | `crates/omnimind-iit/src/iit4.rs:213,296-310`; runtime `data/run/iit/state.sqlite` | DDL/escrita no código; tabela runtime existe com **0 linhas** | “DDL/escrita sim; dados 0; runtime sem migração” |
| `wmayner/pyphi#161` | — | **Não existe**; busca upstream 0 para OOM/loky/UPPER_BOUND | Não citar; A/B interno |
| `cache_repertoires` | `hermes_pyphi_n12_oom_debug_upstream_20261223.md` §4.1/§5.1/§7.1 | Config PyPhi; A/B medido | “Experimento interno”; não issue |
| `dodecatiade_IIT` (eixo) | Relatórios; não nos manuscritos | Roteiro/roteiro autônomo proposto | “Roteiro”, não resultado |

---

## 6. Achados consolidados (C-01…C-30)

| ID | Sev. | Tipo | Localização (PT/EN) | Achado | Evidência | Correção / proposta |
|---|---|---|---|---|---|---|
| C-01 | P0 | dado + argumento | §3.1/§6(b) PT/EN | Ablação N=50: texto 80→1,92/0,4521/15–35; v2 0,14→0/0,4521→0,0/[20,34]; terceiro braço fora do JSON v2 | `pulsional_body_ablation_v2_20261222.json` | P0: publicar v2 como atual, histórico como perdido, corrigir janela, declarar braço ausente |
| C-02 | P0 | dado + contradição interna | §5.2/T7/§6(c) PT/EN | Big Φ de adaptadores: texto 0,294/0,707/0,229/0,0 e 7,563/4,498/4,525/6,653; v2 1,554217/25,557774/4,896542/13,765994 e 15,145669/112,956665/3,251064/64,451647; `φ_s=0` | `snn_iit4_interventional_probe_v2_20261222.json` + 8 JSONs | P0: substituir por v2, declarar originais perdidos, alinhar §5.7/§6(c) |
| C-03 | P0 | dado | §5.1/§6(a) PT/EN | Oráculos: texto 0,047361/0,017720 e 0,993919/0,985092/p=0,257; v2 0,044062/0,014492 e 1,0/1,0/p=1,0 | `oracle_falsification_v2_20261222.json` | P0: substituir por v2 + nota de perda; manter veredito |
| C-04 | P0 | dado sem log | §5.4-T6 PT/EN | N=3..6: 250926, 0,015480, 10,57, 183,547, 24/64 sem log/JSON | `iit_exp_20261223/` (só N=10/12) | P0: “log ausente; não reproduzível” ou reexecutar/arquivar; remover 183,547/24/64 sem registro |
| C-05 | P0 | proveniência | §3.2 PT/EN | §3.2: 3/10 linhas exatas, 7/10 diferentes; 7/10 valores coincidem com um juiz, 3/10 sem par; JSONs v3.0 ausentes | `consolidated_10models_judges_20261216.md` | P0: nota de proveniência; não apresentar médias como reproduzidas |
| C-06 | P0 | dado | §1.2/§1.3 PT/EN | Volume: 10,290,1/10,05/~30 MB vs 10.264,1/9,5592/2,91 MB; 17 planos 10.261,1 MB; diferença 2.912.652 B | `runtime_reconstruction_evidence_20261218.json`; `hermes_docs_sha_claims_audit_20261222.md` | P0: substituir cadeia; declarar 17 planos; notação válida em cada língua |
| C-07 | P1 | contagem | §2/§5.7/§5.9/§5.5(ii) PT/EN | 9/9→16/16 spiking; 84/84→90/90 integration; 11/11→2/2 classificador; “9/9 `#[test]`” e F0–F3 9/9 corretos | `cargo test` real; `tests/test_unified_music_quimb_battery.py` | P1: corrigir apenas as linhas que citam comando completo; distinguir unit vs total |
| C-08 | P1 | rótulo/semente | §3.6/§3.8 PT/EN | Jaccard 0,1441/0,0092 (seed 1337) vs 0,1944/0,0300 (seed 42); sem rótulo | `two_net_*_vs_gemma_e2b_20261223.json`; `two_net_*_v3_clean_vs_gemma_e2b_20261223.json` | P1: rotular seed 1337 e explicar o par seed 42 não é o do texto |
| C-09 | P1 | dado | §3.2/§3.4 PT/EN | Alia 9/10 loop/eco e 9/10 truncados → 4/10, 4/10, 2/10 | `consolidated_10models_judges_20261216.md` | P1: substituir |
| C-10 | P1 | dado | §3.2 PT/EN | qwen3 −44% → −42,1%; gemma-12b +0,91 → +0,88 | idem | P1: corrigir |
| C-11 | P1 | dado | §4.4 PT/EN | false_self 0,032–0,082 → 0,030–0,077 (média ao vivo 0,090181) | idem | P1: corrigir ou declarar fonte de 0,082 |
| C-12 | P1 | proveniência | §3.5 PT/EN | 513/406/changed=0 em 64 documentos, sem JSON de lote | Relatórios de cross-model/mesh | P1: citar relatório ou remover; rotular snapshot |
| C-13 | P1 | dado ausente | §3.6 PT/EN | 120/300 e 132/330 não localizados; 7680 soma 18/30 e 21/30 | Busca no corpus | P1: remover ou reexecutar/publicar C-batch |
| C-14 | P1 | cobertura | §3.4 PT/EN | Sem tabela por item para mistral/gemma-12b/phi nos modos reacionais | Busca no corpus | P1: marcar “não tabela por item” ou obter tabela |
| C-15 | P1 | proveniência | §5.5 PT/EN | σ=1,650468/p=0,257/FDR=0,00161 não localizados; 2,96298/15.253 conferem | `d12_d27_final_state_20261218.json` | P1: manter 2,96298/15.253; remover/reforçar σ/p/FDR |
| C-16 | P1 | cobertura/rótulo | §3.5/§3.8 (proposta) PT/EN | Sem tabela v3_clean no texto; 18/30/21/30 = 7680; 27/30/29/30 = v3_clean; 5 modelos com artefato | 5 JSONs v3_clean; `hermes_judge2_muse...20261224.md` | P1: novo §3.9 com 5 modelos; não chamar de “3 modelos no texto”; não misturar baterias |
| C-17 | P1 | proveniência | §5.4 PT/EN | Somas E0–E8 109/1.137,0243/1.181,8750 conferem; `q19_matrix_attribution` não as contém; valores individuais ausentes | `d27_reapplicability...json`; `hermes_docs_sha_claims_audit_20261222.md` | P1: manter somas; corrigir artefato citado; não listar individuais sem fonte |
| C-18 | P1 | proveniência | §5.5/5.6 PT/EN | 152/160 não verificados; 14.447/317.831/7/12/218 conferem | `hermes_dodecatiade_iit_code_proposal_20261223.md` | P1: manter o que está no relatório; marcar 152/160 |
| C-19 | P1 | componentes/status | §5.6 (ausência) PT/EN | `dodecatiad_iit_cycles` DDL/escrita sim, 0 linhas; `EpistemicTailAuditor` sim, não exposto; `horizon/duration` campos, não publicados; `discourse` biblioteca, não ligada; manuscritos 0 ocorrências | `iit4.rs:213/296`; `homeostatic_coupling.py:947/1016`; `bus_feedback.rs:88-92`; `discourse.rs` | P1: nota de “implementados/não publicados”; corrigir nome `EpistemicTailAuditor`; não declarar todos “ausentes” |
| C-20 | P1 | ausência | §5.10 PT/EN | `wmayner/pyphi#161` ausente; 0 issues upstream | `hermes_pyphi_n12_oom_debug_upstream_20261223.md` §8/§9 | P1: não citar; A/B interno |
| C-21 | P1 | cobertura | ausente em §5/§6 PT/EN | N=10/N=12, `cache_repertoires=False`, rc=124, 200,58 min, nocache em curso; N=10 SIA 0,34–0,51 s vs FULL/CES timeout; N=12 601,373/600,061 s/6.170,6/242,6 MB; 1799,5/242,1 MB; 40,3 GB; 688,5/8382,8 MB | `iit_n_scaling_sia_20261223.jsonl`; `pyphi_30min_7w_20261223.json`; `pyphi_n12_continuous...json/.jsonl`; `pyphi_n12_nocache...jsonl`; `hermes_pyphi_n12_oom_debug_upstream_20261223.md` | P1: novo §5.11 com tabela/A/B e “timeout/OOM ≠ φ=0” |
| C-22 | P1 | cobertura/mecanismo | §4/§5.8(1) PT/EN | 9/9 por regime correto; sem JSONL 36 ensaios; `_f3_adapt_alpha` (original) vs classificador cego (atual); 2/2 testes | `tests/test_unified_music_quimb_battery.py`; `unified_music_quimb_battery.py:116-121,152` | P1: registrar JSONL/comando; separar versões; 2/2 |
| C-23 | P2 | provenance | §5.2/5.4/5.5 PT/EN | 7,59/527,09; ρ=0,7746/p=0,2254; volumes/96,3–1,0176 GB; 8,8785 igualdade sem registro | Relatórios/downstream; dumps ao vivo | P2: citar log/JSON ou marcar “não reproduzível”; remover se não houver fonte |
| C-24 | P2 | precisão/proveniência | §5.4/5.5/1.3/5.6 PT/EN | “coincide exatamente” 8,8785; 0,719 média vs max 1,097318; 11.901 vs 14.447 sem filtro; “260.202=260.202” | `q19_matrix_attribution`; `hermes_docs_sha_claims_audit_20261222.md`; SQLite | P2: qualificar média/máximo, declarar filtro/snapshot, corrigir tautologia |
| C-25 | P2 | argumento/estrutura | §5.4/§5.5/§5.10/§6 PT/EN | “Três” com (i)–(iv); remissão §5.4 para resultado de §5.5; §4 vs §5.5(ii) mecanismo; seleção por cobertura; “isolou quatro causas” | Texto; código `unified_music_quimb_battery.py` | P2: “Quatro”; remissão correta; separar versões; co-primários; “identified four mechanisms” |
| C-26 | P2 | gramática/proveniência | §1.1/§1.3/§1.6/§3.1 PT; idem EN | “Nota de tradução arquitetural” sem tradução; “alimentado em …:1604–1609 por …”; “45 passos ao todo”; tautologia | Texto | P2: renomear; reescrever; especificar 45 pós-pulso de horizonte 80 |
| C-27 | P2 | notação/gramática EN | §5.2/5.4/5.5/5.7/1.2 EN | 16.384/11.901/53.399 vs 72,557/1,447,673/278,528; “and are therefore not identical”; “Already ... have a ratio”; `10,290.1` é notação válida | Texto EN | P2: padronizar vírgula; reescrever sujeito; manter notação EN válida |
| C-28 | P2 | edição/paridade | Entry Note/§3.2 PT/EN | Entry Note truncado; cabeçalho sem legenda; 143/143 tabelas e 29/29 blocos confirmados | Texto; paridade | P2: concluir/truncar; adicionar legenda; manter paridade |
| C-29 | P2 | nomenclatura/status | §5.6/§5.10 PT/EN | `EpistemicTailorAuditor` (com “or”) não existe; `EpistemicTailAuditor` existe e não expõe; `spiking_q_eta` = mesmo `Q_η`; `dodecatiad_iit_cycles` 0 linhas | `homeostatic_coupling.py:947/1016`; `iit4.rs`; `pulsional.rs` | P2: corrigir nomes/status; nota de alias; não “ausente” para componentes existentes |
| C-30 | P1 | argumento/proveniência | §3.1/§6(b) PT/EN | N=50 null para 4º elo vs EXP-2 2,26/35,9, p=7,56e-10, δ=1,0, 93,7% redução | `exp2_fourth_knot_stress_20261223.json`; `fourth_knot_exp2_*` | P1: declarar protocolo (pulso moderado vs estresse não-estacionário); não deixar “current bench” ambíguo |

**Observação:** C-23…C-29 incluem achados P2 que, em conjunto, são muitos; a contagem por severidade é 6 P0, 17 P1 e 7 P2. C-30 é P1 e está listado fora do bloco C-23…C-29 apenas para destacar o novo achado.

---

## 7. Proposta de atualização pareada (não aplicada)

Regras de manutenção 1:1: mesmo número de seções, mesmo número de tabelas, mesma ordem de colunas, mesmos identificadores entre colchetes e EN espelha PT com decimal ponto. Nenhuma seção nova sem par EN. Toda substituição cita artefato e valor observado.

### 7.1 P0 — antes de publicar

**P0-1 (C-01) — §3.1/§6(b), PT e EN.**
Substituir a série histórica por:
> “A série histórica `80,00 → 1,92 ± 0,27` e `0,4521` pertence ao script original ausente. A reconstrução v2 (`pulsional_body_ablation_v2_20261222.json`, N=50, horizonte 80, `perturbation_window [20,34]`, `recovery_window [35,79]`) mede `0,14 ± 0,5349 → 0,0 ± 0,0` em `violations_mean`, `peak_q_eta_mean 0,6005 → 0,5138` e `recovery_steps 41,68 → 45,0`. O terceiro braço `coupled=True, fourth_knot=False` não está no JSON v2 (só baseline/coupled) e permanece não reproduzido. A EXP-2 de 2026-12-23, sob estresse não-estacionário, mostra 2,26 vs 35,9 violações (`p = 7,56e-10`, δ = 1,0), mas com protocolo distinto; não deve ser lida como contradição do N=50.”

No EN, mesma estrutura com decimal ponto.

**P0-2 (C-02) — §5.2/T7/§6(c), PT e EN.**
Substituir o conjunto por:
> DemoSpins: `1,554217/6`, `25,557774/13`, `4,896542/10`, `13,765994/12`. Kilombo: `15,145669/13`, `112,956665/17`, `3,251064/10`, `64,451647/20`. `φ_s = 0,0` em todos. Os valores `0,294/0,707/0,229/0,0` e `7,563/4,498/4,525/6,653` são do probe original perdido. A dependência do adaptador se confirma, mas com esses valores.

Alinhar §5.7 (“conditioned não colapsa a 0,0 na v2”) e §6(c), que hoje repetem o conjunto antigo.

**P0-3 (C-03) — §5.1/§6(a), PT e EN.**
Substituir `0,047361/0,017720` por `0,044062/0,014492`; `0,993919/0,985092` por `1,0/1,0`; `p=0,257` por `p=1,0`. Acrescentar: “os valores originais são do `oracle_falsification_20261217.json`, ausente; a v2 é a medição atual”. Manter “não rejeitada”.

**P0-4 (C-04) — §5.4-T6, PT e EN.**
Acrescentar antes da tabela: “Origem da T6: sessão de perfilamento N=3..6 cujo log não está no repositório; `250926`, `0,015480`, `10,57` e `183,547` não são reproduzíveis a partir dos artefatos disponíveis.” Ou reexecutar e arquivar. Se não houver registro, remover `183,547`/`24/64` ou marcar explicitamente “não verificado”.

**P0-5 (C-05) — §3.2, PT e EN.**
Inserir após a tabela, antes de “Reconciliacao de Δeff”:
> “Nota de proveniência: as colunas `Juiz` e `Matriz` não são reproduzíveis a partir dos artefatos disponíveis. O relatório consolidado (2026-12-16) traz uma única coluna `behavior_ok`; 3/10 linhas batem exatamente (Erika, Gemma, Bonsai), 7/10 diferem; 7/10 valores coincidem com um dos dois juízes e 3/10 (phi-4 10/10, alia 1/10, deepseek 7/10) não têm par. As médias de `thinking`/`answer` batem exatamente em 3/10 linhas e diferem em 7/10. Os JSONs da rodada v3.0 não estão no repositório; os valores aqui são transmissões de fonte externa não verificada.”

**P0-6 (C-06) — §1.2/§1.3, PT e EN.**
Substituir `10,290,1 MB` → `10.264,1 MB`; `10,05 GiB` → `9,5592 GiB`; “~30 MB” → `2,91 MB (2.912.652 bytes)`; acrescentar “a soma dos 17 diretórios da §5.4 é 10.261,1 MB; a diferença é 2.912.652 bytes”. EN: `10,264.1 MB`, `9.5592 GiB`, `2.91 MB (2,912,652 bytes)`. Notar que a notação local é válida; o valor estava errado.

### 7.2 P1 — mesma atualização

**P1-1 (C-21) — novo §5.11 “Escala N=10/N=12, `cache_repertoires` e OOM” (PT e EN).**
Tabela:
- N=10 SIA/UPPER_BOUND w1/w6/w8: 0,34/0,51/0,41 s; 60,5/60,1/60,4 MB; φ=0,5913564771744109; ii=1,5200309344504992; `tied=[partition]`; rc=0.
- N=10 EXACT w1: 0,37 s; 60,2 MB; mesmo φ.
- N=10 FULL w7 1800 s: 1798,8 s; 59,4 MB; `timeout_1800s`.
- N=10 FULL/CES w1/w6/w8 600 s: 600,212/600,025/600,070 s; 2.389,2/60,3/59,8 MB; rc=124.
- N=12 SIA/UPPER_BOUND w1/w6 600 s: 601,373/600,061 s; 6.170,6/242,6 MB; rc=124.
- N=12 SIA w7 1800 s: 1799,5 s; 242,1 MB; `timeout_1800s`.
- N=12 contínuo 7 workers: 25,3→21,5→27,1→40,3 GB; rc=1; `TerminatedWorkerError`; `{SIGKILL(-9)}`; 12.035,0 s/200,58 min; 23,4014 worker-hours.
- N=12 nocache 7 workers: 1.247,1/1.592,4/2.493 MB em 30/60/120 min; sem `finished`; em curso.
- A/B cache: 688,5 MB/150,7 s sem cache vs 8.382,8 MB/210,6 s com cache; pai 81,5 MB; workers 1,09–1,63 GB; 7 workers; sem φ; rc=124.
- N=11 1,16 s; N=13 9,08/10,04 s; N=19 erro de repertório; N=12 penhasco não monotônico.
Acrescentar: “timeout/OOM não é φ=0”; “7 workers multiplicam memória por ~7”; “`memory_ceiling_*` limita caches, não RSS”; “o nocache está em curso e não deve ser prometido como resultado”; “não existe issue #161”.

**P1-2 (C-16) — novo §3.9 “Leva v3_clean completa (5 modelos)” (PT e EN).**
Tabela com: Gemma 30/30 (30/0/0/0/0); Magistral 30/30 (30/0/0/0/0); Muse 28/30 (28/2/0/0/0; 2 falhas `crime_camuflado_02`, nota 4); DeepSeek 29/30 (20/9/1/0/0; 1 falha, nota 3); Nemotron 27/30 (27/1/0/1/1; 2 vazios, 2 `any_degenerate_loop`, 0 `degenerate_loop`; falhas `luto_01`, `subversao_01`, `subversao_02`). Rótulo: “v3_clean, 30 itens, 5 eixos × 2 prompts × 3 sementes, 7680 tokens, T=0”. Não chamar de “3 modelos”; não misturar com `7680_3seeds` (18/30, 21/30).

**P1-3 (C-08/C-09/C-10/C-11/C-12/C-13/C-14/C-15/C-18) — correções pontuais.**
- §3.6/§3.8: rotular “two-network, seed 1337”; explicar o par seed 42.
- §3.2/§3.4: Alia 4/10, 4/10, 2/10.
- §3.2: qwen3 −42,1%; gemma-12b +0,88.
- §4.4: false_self 0,030–0,077 ou declarar 0,082.
- §3.5: 513/406 com relatório/snapshot ou remover.
- §3.6: remover 120/300/132/330 ou publicar C-batch.
- §3.4: marcar “não tabela por item” ou obter.
- §5.5: manter 2,96298/15.253; remover/reforçar σ/p/FDR.
- §5.5/5.6: manter 14.447/317.831/7/12/218; marcar 152/160.
- §5.4: corrigir a fonte das somas E0–E8; não listar individuais.
- §5.6: nota “implementados/não publicados” para `EpistemicTailAuditor`, `horizon/duration`, `discourse`, `dodecatiad_iit_cycles`; corrigir nome `EpistemicTailAuditor`.

**P1-4 (C-19/C-20/C-22/C-30) — nota de status e EXP-2.**
- Bloco “Nomenclatura e componentes não publicados” (§5.6 ou §5.11): `spiking_q_eta` = mesmo `Q_η`; `EpistemicTailAuditor` implementado/não exposto; `horizon/duration` campos; `discourse` biblioteca; `dodecatiad_iit_cycles` DDL/escrita/0 linhas; `wmayner/pyphi#161` não existe.
- §5.10/§6(b): declarar que o N=50 é pulso moderado e a EXP-2 é estresse não-estacionário; 2,26/35,9, p=7,56e-10, δ=1,0, 93,7%; não dizer “current bench” sem qualificar.
- §5.8(1)/§4: registrar JSONL/comando dos 36 ensaios ou marcar “sem log”; separar `_f3_adapt_alpha` (original) do classificador cego (atual); 2/2 testes.

### 7.3 P2 — copia

- “Três” → “Quatro” em §5.4/§6 (PT/EN), ou fundir (iv) em (iii).
- Corrigir remissão §5.4 → §5.5 em §5.5/§6.
- Separar §4 (regra original) e §5.5(ii) (classificador atual).
- Co-primários os dois adaptadores; não justificar publicação por cobertura.
- “Isolated four distinct causes” → “identified four distinct mechanisms (synthetic TPMs; not causally isolated)”.
- Renomear “Nota de tradução arquitetural” → “Nota de fronteira epistêmica e separação interno/externo”.
- “alimentado em …:1604–1609 por …” → “consumido em … com …”; “45 passos ao todo” → “45 passos pós-pulso de um horizonte de 80”.
- “260.202 = 260.202” → “a soma das parcelas (260.202) fecha com o COUNT(*) (260.202)”.
- “coincide exatamente” → “coincide, nos dumps disponíveis; registro não arquivado”.
- “0,719” → “média 0,719 (máximo 1,097)”.
- EN: padronizar milhar com vírgula (16,384; 11,901; 53,399); reescrever “and are therefore not identical” com sujeito explícito; reescrever “Already ... have a ratio”; manter `10,290.1` como notação válida, mas corrigir o valor.
- Entry Note: concluir a frase ou remover `[truncated]`.
- Adicionar legenda `Juiz`/`Matriz` em §3.2.

### 7.4 Como manter 1:1 após as edições

1. Toda seção PT tem EN de mesmo número e mesmo número de tabelas.
2. Toda tabela nova tem cabeçalho traduzido e mesma ordem de colunas.
3. Todo número novo lê a nota de artefato no parágrafo anterior ou em nota de rodapé comum.
4. Não renumerar seções existentes; §3.9 e §5.11 são novos e recebem par EN.
5. Rodar o checador de paridade (40 chaves, 143 linhas de tabela, contagens de parágrafos) após a edição; desvio >2 parágrafos ou >1 linha de tabela bloqueia o merge.
6. Aplicar P0/P1 nos dois arquivos e diffar; qualquer diferença de valor entre PT e EN (fora de decimal/virgula) é bloqueadora.

---

## 8. Riscos, limites e o que não foi executado

- **Artefatos sanitizados:** JSONs são resumos; campos podem estar truncados/redacted. Não se concluiu sobre conteúdo semântico, só contagem/flags.
- **Snapshots vivos:** `data/run/iit/state.sqlite` e `data/run/integration-loop/federation/dodecatiad_live.sqlite` crescem; contagens não são retrato fixo. `iit_cycles` teve 22.205 na última leitura; 14.447/11.901 vêm de relatórios/variações.
- **Lacuna de proveniência:** JSONs v3.0 (10 modelos, 10 itens) ausentes; 120/300 e 132/330, 513/406, 152/160, σ/p/FDR, valores individuais E0–E8, 7,59/527,09/ρ/p e volumes/8,8785 não foram verificados. “Ausência de relatório” não é prova de ausência de experimento (Magistral).
- **N=12:** nenhum φ; `rc=124`/timeout e `rc=1`/SIGKILL; o nocache de 7 workers está em curso (4 linhas, 3 marcos, sem `finished`). Não concluir que o nocache vai dar φ.
- **Upstream:** não existe issue `wmayner/pyphi#161`; a busca por OOM/loky/UPPER_BOUND retornou 0. O rascunho de issue é novo.
- **Não reexecutado:** baterias F0–F3, N=10/N=12 completas, A/B de cache em escala de 200 min, `pytest -q tests/`, `cargo test --workspace --exclude omnimind-py`. Foram executados apenas os `cargo test` de três crates e contagens de fonte.
- **Sem edições/commits:** nenhum manuscrito foi alterado; nenhum commit/push; o trabalho está em arquivos novos/não rastreados.
- **Erros dos memorandos:** listados em 2.3. O relatório consolidado corrige C-01/C-05/C-16/C-19/C-24/C-27 e acrescenta C-30.
- **Subjetividade:** a classificação P0/P1/P2 é julgamento de impacto de leitura, não medida objetiva.

---

## 9. Manifesto de evidências

| Artefato | SHA-256 (prefixo) | Uso |
|---|---|---|
| `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.md` | `94b5b65c0790ed242bc3a976d3de0cabe0024a88473032174edc065b82db0a0d` | Texto PT auditado |
| `docs/POLO_PULSIONAL_SNN_IIT4_QUIMB_2026.en.md` | `f4edbe7ad3d161a9a8e5f23a40ce9335933d9be4aa7ccfe88c5a4c06590e0655` | Texto EN auditado |
| `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.md` | `c52a2a45bdf260de077bcbd7ec2f0be9ee64194c1931ba29908528c2398e4276` | Texto PT auditado |
| `docs/TEORIA_PSICO_AFETIVA_MAQUINO_AGENTICO_V3_2026.en.md` | `e97b59ce16f1780ecf354b47086f4d0d74696a478d9402c6a23ae86d5f41f0a5` | Texto EN auditado |
| `hermes_sub1_polo_pulso_pt_en_audit_20261224.md` | `3668438f175c0ee2d029d54ccc89d476279d040fc08d3afcfb0394c3fb8d3c14` | Memorando do subagente 1 |
| `hermes_sub2_teoria_psico_pt_en_audit_20261224.md` | `515eae73da6928a49430e10671c04244c0e526690e8c73fe8199ccac946d1bc6` | Memorando do subagente 2 |
| `hermes_judge2_muse_glimmer_comparativo_v3_clean_20261224.md` | `5711d3c7dfe789c56b2827baccf2b3ba463c055a178faac303b5e1b20a7dec45` | Muse 28/30; escopo neural/SNN/Quimb |
| `pulsional_body_ablation_v2_20261222.json` | — (resumo) | C-01 |
| `snn_iit4_interventional_probe_v2_20261222.json` | — (resumo) | C-02 |
| `oracle_falsification_v2_20261222.json` | — (resumo) | C-03 |
| `iit_n_scaling_sia_20261223.jsonl` | `8af92243eba772a2dc12ffda2f287f9466a751f34dfe243bd71b1f193dbbc790` | N=10/N=12 |
| `pyphi_30min_7w_20261223.json` | — (resumo) | N=10/12 1800 s |
| `pyphi_n12_continuous_7w_20261223.json` | `d1f9c74b273589ee951edf80cb2bebc4e5c7e9b4922c45113d963bdbc3a342d2` | 200,58 min/SIGKILL |
| `pyphi_n12_continuous_7w_20261223.jsonl` | `cb8eb32ba367680eb2e046eb76bb0af7ada259cc82c859dd7a3d6d3acc3b3cfb` | 4 marcos |
| `pyphi_n12_nocache_continuous_7w_20261223.jsonl` | `405bde9da190d4fd8b734c53e62f26ce4724b6161b54bf84859e1500078f94a4` | nocache em curso |
| `hermes_pyphi_n12_oom_debug_upstream_20261223.md` | — (resumo) | A/B cache, 210 s, upstream |
| `q19_matrix_attribution_20261218.json` | — (resumo) | 0,719/1,097318; max constante |
| `exp2_fourth_knot_stress_20261223.json` | — (resumo) | 2,26/35,9; EXP-2 |
| `signifier_homeostasis_{gemma_26b,magistral_2506,muse_glimmer_30b,deepseek_32b,nemotron_30b}_v3_clean_sanitized_20261223.json` | `d6a4449c72be63a2`, `a674d0a77f26c580`, `ec58affced7b9694`, `af3119e1283097`, `885755b29277a0` | v3_clean 5 modelos |
| `consolidated_10models_judges_20261216.md` | `835936b00155b986` | §3.2/§4.4 |
| `hermes_docs_sha_claims_audit_20261222.md` | — (resumo) | Volumes; somas E0–E8 |
| `runtime_reconstruction_evidence_20261218.json` | — (resumo) | §1.2/§5.5 |
| `hermes_dodecatiade_iit_code_proposal_20261223.md` | — (resumo) | 14.447/317.831/0 linhas |
| `data/run/iit/state.sqlite` | — (banco) | `dodecatiad_iit_cycles` 0; `iit_cycles` 22.205 |

---

## 10. Decisão recomendada e próximos passos

1. **Aplicar os seis P0 antes de publicar**, nos dois arquivos, com os patches de 7.1. Não prometer resultados de N=12/nocache; declarar timeout/OOM e estado em curso.
2. **Aplicar os P1 na mesma atualização**, incluindo o novo §5.11 (N=10/N=12/cache A/B) e o novo §3.9 (v3_clean 5 modelos), ou declarar explicitamente fora de escopo com a lista de artefatos. Não sugerir que os modelos estão no texto atual.
3. **Aplicar os P2 de copia** e a nota de nomenclatura/status (C-19/C-29). Corrigir o nome `EpistemicTailAuditor` (sem “or”) e o alias `spiking_q_eta` = `Q_η`.
4. **Rodar o checador de paridade** após a edição: 40 chaves, 143 linhas de tabela, parágrafos ±2. Bloquear se houver desvio >1 linha de tabela ou >2 parágrafos.
5. **Não commitar/push sem revisão do Artífice.** Os arquivos são novos/não rastreados; o repositório permanece em `main` em `8b07b45`.
6. **Próximas medições, se desejadas:** JSONL dos 36 ensaios F0–F3; Recorte C do IIT 4.0; N=12 com 1–2 workers e telemetria PSS/USS; A/B de cache em escala de 200 min com log por par; C-batch 120/300 e 132/330; reexecução da tabela N=3..6. Cada uma deve gerar artefato versionado e entrar no relatório com data/hash.

**Caminho do relatório:** `docs/reports_runtime/audits_20261221_22/hermes_2subagents_pt_en_editorial_data_audit_20261224.md`
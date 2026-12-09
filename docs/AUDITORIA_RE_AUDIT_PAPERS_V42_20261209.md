# Re-auditoria: Papers atualizados (Paper B v3.1b + Paper 3 v4.2) × artefatos — 2026-12-09

Escopo: re-verificação após atualização dos papers (mtime 11:53 e 11:55 UTC) e nova
tentativa de download do dataset Kaggle. Somente leitura; nada foi mutado.

## 0. Estado dos artefatos — CRÍTICO

- O download do Kaggle **retorna o mesmo arquivo da auditoria anterior**:
  22.347.776 B, `creationDate` 2026-12-09 11:20:15, SHA-256
  `de355607711685c447f9bb86d6c0b9dee20562323b8f7275ea8572974414ab94`.
  **Não existe versão nova publicada até 11:57 UTC.**
- O Paper B atualizado (linha 60) cita um **build novo**: 22.265.856 B, SHA-256
  `448aa81ea9d609ea9dffa3578a052b9c6c75aad0fd2da7dcf03dabc8b3d33bd2`, com
  `VACUUM`, `PRAGMA foreign_key_check = OK` e `0` resíduos binários de paths.
  Esse build **não está acessível** (não está no Kaggle nem no filesystem local;
  busca limitada por nome/tamanho em `/content` não o encontrou).
- Consequência: **todos os achados A1–A5 da auditoria anterior continuam válidos
  para o artefato público** (FK quebrada, GHZ `shots=0`, 102 CHSH sem counts,
  `ry_calibration_*` NULL, resíduo `/home/fahbrain`). As correções declaradas no
  paper não podem ser verificadas até a publicação do build `448aa81e`.

## 1. Paper B v3.1b atualizado — o que foi corrigido (verificado ✓)

| Correção declarada | Verificação no artefato atual |
|---|---|
| Septenary: `714` runs, `97,6%` aer (697/714), 6 `WK_C180_2` sem `job_id` | ✅ 714 / 697 / 6 exatos |
| Q.4.1a, Q.7.6, checklist: `74/176` com `counts_json`; `102` iniciais (`93 aer_ideal` + `9` placeholders) com NULL | ✅ 74/102; composição 93 `aer_ideal`, 102 sem `job_id` |
| Tribunal: coorte de 70 summaries com `ry_calibration_factor IS NULL` | ✅ 70/70 NULL (nuance: a coorte contém 3 summaries já calibrados — S=2,689/2,662/2,523; só as colunas estão vazias) |
| Dataset público citado: slug novo + SHA `448aa81e…` | ⚠️ paper correto como intenção; **artefato não publicado** |

## 2. Paper 3 v4.2 — números verificados (todos ✓)

| Declaração | Medido |
|---|---|
| 2.117 runs totais; 317 execuções Tribunal v4 (310 em 2026-09-08 + 7 em 2026-09-11) | ✅ 317 = bell 93 + chsh 98 + hadamard 126; 09-08: 89/95/126 = 310; 09-11: +4 bell +3 chsh = 7 |
| Coorte 310: 1.269.760 shots (~180 s a 0,14 ms/shot) | ✅ 310×4.096 = 1.269.760; 178 s |
| 70 summaries: Latência 21 / Corrupção 17 / Bifurcação 16 / Exaustão 16 | ✅ exato (21 inclui 1 CPUQVM) |
| 13 sessões em hardware real (6+3+3+1), 56 NumPy + 1 CPUQVM | ✅ 12 `wukong_real` + 1 `wukong` = 13; 56 numpy; 1 cpuqvm |
| Vereditos: 13 PASS / 43 PASS_QUANTUM / 14 FAIL | ✅ exato (9/13 PQ, 3/13 FAIL, 1/13 PASS em hardware) |
| `tribunal_v4.db`: 95 runs / 129 quantum / 20 ry_calibration / 6 calibration_runs | ✅ 95/129/20/6 |
| `ry_calibration`: 10 `numpy_ideal` + 10 `WK_C180` (2026-11-20) | ✅ 10+10; ⚠️ numpy_ideal datado 2026-09-08; só o conjunto WK é de 11-20 |
| Fatores de calibração WK (não-estacionariedade Ry) | ✅ 0,4226–0,6356 (10 pontos 0–180°) |
| Latência calibrada: S = 2,689/2,640/2,567/2,557/2,361/2,457 | ✅ presentes no `result_json` do summary calibrado |
| S calibrado ∈ [2,36; 2,69]; S bruto máx 3,832 | ✅ summaries 2,6894/2,6618/2,5225; máx global 3,83198 |
| Corrupção hardware 54% e 56% (27 e 28 de 50) | ✅ `result_json` 0,54 e 0,56 |
| Sinal quântico total: 1.298.432 shots = 317×4.096 | ✅ (o paper cita 1.269.760 para a coorte de 310) |

## 3. Divergências e defeitos encontrados na re-auditoria

**D1 (Crítico p/ publicação) — Build novo não publicado.**
Paper B cita `448aa81e…` (22.265.856 B); Kaggle serve `de355607…` (22.347.776 B),
byte-idêntico ao auditado. Republicar e re-verificar A1–A5.

**D2 (Alto) — Claim de counts CHSH não suportado pelo artefato.**
Paper B (Q.4.1a/Q.7.6/checklist): "os 36 jobs IBM CHSH (608.256 shots) possuem counts
completos em `quantum_counts`". No canônico publicado, `quantum_counts` cobre apenas
**qtask_reprocess** (244 runs, 249.834 counts) e **ghz_sinthome** (2 runs, 8.192);
total 258.026 counts/246 runs; **0** runs com soma 16.896; **0** runs de CHSH.

**D3 (Alto) — Registro de corrupção calibrada internamente inconsistente.**
Summary calibrado: `n_corruptions=50`, `detected=29`, `detection_rate=0,9667`.
29/50 = 58%; 0,9667 = 29/30. O paper (§4.2/§4.7) reproduz o trio inconsistente e
deriva "3,33% de resíduo irredutível" de um n=30 enquanto a tabela declara 50.

**D4 (Médio) — Estatísticas §4.7.1 não reproduzíveis dos artefatos.**
n=13, média 2,731, SD 0,463, min 2,361, máx 3,770. Reconstrução exata só é possível
com 3 valores de bifurcação (≈2,474/2,510/2,546) que **não existem nos bancos
publicados**: no canônico as 3 linhas de bifurcação real têm `chsh_S` NULL; em
`tribunal_v4.db` há apenas passos (2,524–2,574). Idem §4.7.8 (bifurcação
2,510±0,036). Fonte provável: JSON report, fora do dataset.

**D5 (Médio) — Seção 7 do Paper 3 desatualizada.**
"Dados e Disponibilidade" ainda diz: canônico com **1.113 runs** (correto: 2.117),
`tribunal_v4.db` com **10 Ry calibration points** (correto: 20 + 6 calibration runs)
e snapshot de publicação com **723 runs** (correto: 2.117). Contradiz a própria nota
v4.2 no topo.

**D6 (Médio) — Polinômio Ry não rastreável.**
§3.4: θ_eff = 0,2389θ² + 0,0363θ − 0,0316 (4 pontos de 09-08). Os 4 pontos brutos
não estão em `ry_calibration` (que só tem 10 `numpy_ideal` de 09-08 e 10 WK de
11-20). Ajuste pelos 10 pontos WK: a=−0,0335, b=0,5224, c=0,0234; predições do
polinômio do paper a 45°/90°/180° = 8,3°/35,2°/139,8° vs observado 25,0°/42,9°/76,1°.
O polinômio é coerente com os ângulos corrigidos declarados, mas não com os pontos
de calibração armazenados.

**D7 (Baixo) — Escopo de "presentes no canônico".**
`ry_calibration` (20) e `tribunal_v4_calibration_runs` (6) existem em
`tribunal_v4.db` (verificado), **não** no canônico publicado — a frase da nota v3.1b
mistura os dois bancos.

**D8 (Baixo) — Coorte "pré-calibração".**
Os 70 summaries não são uniformemente pré-calibração: 3 carregam S calibrado
(2,689/2,662/2,523). Apenas `ry_calibration_factor` está NULL em todos.

## 4. Recomendações

1. **Publicar o build `448aa81e`** (22.265.856 B) e informar novo SHA; em seguida
   re-rodar o checklist A1–A5 (FK, GHZ `shots=0`, CHSH 102, paths, VACUUM).
2. Corrigir o registro de corrupção (n=30 ou detected/rate coerentes) e o texto
   "3,33%".
3. Persistir os 3 valores de bifurcação real no banco (ou citar a fonte JSON e
   remover a implicação de que vêm do canônico).
4. Atualizar §7 do Paper 3: 2.117 runs, 317 execuções, 20 pontos + 6 calibration
   runs, snapshot 2.117.
5. Refitar o polinômio a partir dos 20 pontos armazenados (ou arquivar os 4 pontos
   de 09-08 e declarar a proveniência).
6. Incluir os counts dos 36 jobs CHSH em `quantum_counts` no build novo, ou corrigir
   a afirmação do Paper B.
7. Clarificar na nota v3.1b que `ry_calibration`/`tribunal_v4_calibration_runs` vivem
   em `tribunal_v4.db`, não no canônico.

## 5. Adendo — papers 12:08 UTC (pós-nota de retificação)

Nova rodada de download às 12:09: **Kaggle continua servindo o build antigo**
(`de355607…`, 22.347.776 B, creationDate 11:20:15) — o build `448aa81e…`
(22.265.856 B) ainda **não está acessível** (3ª tentativa).

Os papers de 12:08 incorporaram anotações de retificação; verificação:

| Anotação nova | Verificação |
|---|---|
| Corrupção calibrada: `id=68` n=50/detected=29/rate=0,9667; `id=80` 14/15=93,33%; `id=93` 47/50=94% | ✅ `tribunal_v4.db` ids 68/80/93 exatos (68 e 80 mantêm `n_corruptions=50` divergente do denominador real) |
| Bifurcação 2,510±0,036 não persistida como `chsh_S` (NULL nos 3 summaries `wukong_real`) | ✅ confirmado nos dois bancos |
| Polinômio 0,2389/0,0363/−0,0316 = ajuste histórico de 4 pontos (09-08); polinômios posteriores em `tribunal_v4_calibration_runs` (11-23, 11-30) | ✅ 6 linhas: WK real em 2026-11-23 (fator 0,4726) e fallback 11-30 (0,5100) |
| Paper 3 §7 atualizada: 2.117 runs; 317 execuções (310+7); snapshot com SHA `448aa81e` | ✅ texto corrigido (D5 resolvido) |
| Paper B: counts dos 36 jobs CHSH agora atribuídos a `quantum_runs.result_payload_json` + `74/176` `counts_json` | ⚠️ parcial: `74/176` ✓, mas no canônico publicado os 164 runs com "chsh" têm `result_payload_json` de 25–659 B e o job de amostra `d9m9fp7bupns73e8f03g` **não existe** — os 16.896 shots/job (608.256) não estão no artefato público; verificar no build novo |

Pendência única de publicação: **subir o build `448aa81e`** e confirmar que o
download passa a retornar esse SHA; em seguida re-executar A1–A6 (FK, GHZ
`shots=0`, CHSH 102, paths, VACUUM, counts CHSH).

# Auditoria do dataset Kaggle `omnimind-paper-b-quantum-canonical` × Paper B v3.1b — 2026-12-09

Escopo: verificar, número a número, o banco canônico regenerado publicado no Kaggle
contra as declarações do Paper B v3.1b (`/content/paper_b_quantum_hardware_experiments.md`)
e contra os defeitos já classificados na auditoria do DB antigo (723 runs).
Somente leitura; nenhuma base local foi mutada.

## 0. Identidade dos artefatos

| Item | Valor |
|---|---|
| Slug Kaggle | `fabriciodasilva/omnimind-paper-b-quantum-canonical` |
| Arquivo | `omnimind_quantum_paper_b_canonical.db` |
| Tamanho | 22.347.776 bytes |
| Criação (Kaggle) | 2026-12-09 11:20:15 UTC |
| SHA-256 (publicado) | `de355607711685c447f9bb86d6c0b9dee20562323b8f7275ea8572974414ab94` |
| Local `/content` (antigo, 723 runs) | 16.711.680 bytes, SHA `67bb76662705b9d1f53527df4ed930827d28f10edd295f9e8983ee445c75d2c6` |
| `PRAGMA quick_check` | `ok` |

Método: download read-only para `/tmp/kilo/kaggle_paperb/`; consultas sqlite3;
VACUUM em cópia para diferenciar linhas vivas de resíduos em slack de página.

## 1. Declarações do paper v3.1b × medição no artefato

| Declaração (nota v3.1b) | Medido | Status |
|---|---|---|
| 723 → **2.117 runs** | 2.117 | ✅ exato |
| 5.013.322 → **8.914.058 shots** | 8.914.058 | ✅ exato |
| 496 → **606 hardware encounters** | 606 | ✅ exato |
| `ibm_fez` 300 | 300 | ✅ |
| `ibm_kingston` 187 | 187 `ibm_real` (+2 `ideal_sim` = 189 linhas totais) | ✅ (paper conta só reais) |
| `ibm_marrakesh` 106, incl. `ibm_hw_train` | 106, incl. 9 `ibm_hw_train` | ✅ |
| `WK_C180` / `WK_C180_2` (série ativa) | 728 / 67 runs | ✅ (paper não fixa totais) |
| simulações: `aer_simulator` 705, `SIMULATED` 22, `local_simulation` 12, `ideal_sim` 2, `origin_simulated` 1 | 705 / 22 / 12 / 2 / 1 (este em backend `WK_C180`; 22 `origin_simulated` usam backend `SIMULATED`); total simulado 742 | ✅ |
| `ghz_ladder_experiments` **231** | 231 | ✅ |
| GHZ: **44** `origin_real` em `WK_C180`, coerência média **0,8474**, paridade média **0,5651** | 44; 0,8474; 0,5651 | ✅ exato |
| `borromean_knot_experiments` **88**; **8** `origin_real`; $C_3$ médio **0,2456** | 88; 8; 0,2456 (min 0,1763, max 0,3356) | ✅ exato |
| `qtda_betti_experiments` **35** | 35 | ✅ |
| `grover_validator_experiments` **22**; **14** `origin_real` `WK_C180` success **0,1739** | 22; 14 `origin_real` com média 0,1739 (a 15ª linha `WK_C180` é `local_simulation`, success=1,0) | ✅ exato |
| `tribunal_v4_attacks` **70**; faixa WK **3,58–3,83** | 70; máximo 3,832; 35 linhas com `chsh_S > 2√2` | ✅ |
| `quantum_phase_campaign_runs` **260**, 100% `aer_simulator` | 260; 1 único backend `aer_simulator` | ✅ |
| `origin_septenary_allocator` **693+** runs, **~99%** aer, **6** `WK_C180_2` sem `job_id` | 714 runs; 697 aer (**97,6%**); 6 `WK_C180_2` sem `job_id` | ⚠️ "~99%" é 97,6% |
| `ibm_job_queue` 375 = 176 CANCELLED + 69 ERROR + 10 QUEUED + 120 DONE/COMPLETED | 375 = 176 + 69 + 10 + (77 DONE + 43 COMPLETED) | ✅ |
| `publication_metadata` (n_runs, total_shots, n_encounters) | 2117 / 8.914.058 / 606 | ✅ |

Continuidade com o DB antigo: dos 723 runs antigos, **717** têm `job_id` e todos
aparecem no publicado; os **6** restantes têm `job_id` NULL no DB antigo (não
rastreáveis por chave). `quantum_counts` cresceu de 21 → **876 linhas / 246 runs**,
com **0 órfãos**; `hardware_encounters` com 0 órfãos.

## 2. Defeitos que persistem no artefato publicado

**A1 (Médio) — FK quebrada propagada.**
`quantum_counts.run_id REFERENCES quantum_runs(id)` referencia coluna inexistente
(PK real é `run_id`); `PRAGMA foreign_key_check` → "foreign key mismatch".
Dados sem órfãos (join explícito = 0). Defeito de DDL idêntico ao do DB antigo.

**A2 (Médio) — GHZ `shots=0` persiste.**
4 linhas (ids 155–158, `ibm_fez`) com `shots=0`, mas `counts_json` presente somando
exatamente 4096 cada. Campo nunca populado; as mesmas 4 linhas do DB antigo.

**A3 (Alto, narrativa×artefato) — CHSH sem counts.**
`chsh_multi_basis_experiments`: 176 linhas, **102 sem `counts_json`** — número
idêntico ao DB antigo. Isso **contradiz** a nota Q.7.6 (atualizada 2026-08-08) do
paper: "os 102 registros de CHSH Multi-Basis previamente sem `counts_json` agora
possuem counts completos". Além disso, os 4 violadores `ibm_real` (ids 167/169/196/198)
carregam apenas resumo `S1/S2`, não counts brutos; id 59 (`aer_ideal`) sem counts.

**A4 (Médio) — Qualificação supra-Tsirelson não codificada no artefato.**
`ry_calibration_factor` e `ry_calibration_poly` estão **100% NULL** nas 70 linhas de
`tribunal_v4_attacks` (35 com `chsh_S > 2√2`, picos 3,832); `result_json` sem menção a
calibração/normalização. A "qualificação obrigatória" da nota v3.1b existe apenas em
prosa — quem baixa o dataset vê os valores crus sem flag.

**A5 (Alto p/ sanitização) — Resíduo de path interno no arquivo publicado.**
1 ocorrência de `/home/fahbrain/projects/omnimind/...` em slack de página (some após
`VACUUM`; 0 em linhas vivas). Contradiz `publication_metadata` ("paths, emails, tokens
redacted") e o "H1 (paths internos) = 0" do paper no nível de bytes do artefato.
Emails e tokens: 0 reais (`@gmail` 0, `sk-or-v1` 0). 47 menções ao **nome**
`QPANDA3_API_KEY` em notas (sem valor de chave — aceitável).

**A6 (Baixo) — Paper "~99% aer_simulator" para `origin_septenary_allocator`:**
medido 97,6% (697/714).

## 3. Recomendações

1. **Republicar com `VACUUM`** (ou `PRAGMA secure_delete=ON` + VACUUM) antes do upload
   e registrar o novo SHA-256; resolve A5.
2. Corrigir a FK em build derivado (`REFERENCES quantum_runs(run_id)`), sem mutar
   históricos (A1).
3. Popular `shots = Σ counts_json` em build derivado, documentando como derivação (A2).
4. Backfill dos counts CHSH **ou** corrigir a nota Q.7.6 do paper para refletir o
   artefato publicado (A3).
5. Popular `ry_calibration_*` nas linhas do tribunal ou adicionar flag explícita de
   qualificação (ex.: coluna `qualification TEXT`) (A4).
6. Atualizar a seção "Dados e Reprodutibilidade" do paper: ela ainda cita
   `fabriciodasilva/omnimind-quantum-ibm-logs` (snapshot 2026-07-15); a v3.1b deve
   citar este dataset (`omnimind-paper-b-quantum-canonical` + SHA acima).
7. Adicionar SHA-256/versão ao `publication_metadata` no próximo build.

## 4. Nota operacional

O `/content/omnimind_quantum_paper_b_canonical.db` local continua sendo o DB antigo
(723 runs, 16,7 MB). O "banco canônico" citado pelo paper v3.1b é o publicado
(2.117 runs). Decidir se a cópia local deve ser substituída pelo build publicado
(ação do curador; esta auditoria não alterou arquivos locais).

# Estudo exploratório — IIT 3.0 vs IIT 4.0 na Dodecatíade (PyPhi 2.0)

**Doc:** `hermes_dodecatiad_iit3_iit4_exploratory_20261223`
**Data:** 2026-12-23 (UTC)
**Autor:** Hermes Agent (runtime autônomo)
**Escopo:** Dodecatíade — `d12`, `d13`, `d15`, `d27`, `q19` — e os dois formalismos
discretos do PyPhi 2.0 (`IIT_3_0`, `IIT_4_0_2023`, `IIT_4_0_2026`).
**Não escopo:** leitura linguística, leitura topológica/altruística, ou transferência
de valores de casa entre corpos de runtime. As cinco escalas são tratadas como
escalas computacionais com cardinalidades próprias, não como sinônimos de
conceitos clínicos ou de topologia.

**Status:** exploratório, com reprodutibilidade via scripts e JSONs anexos.
Nenhuma afirmação de consciência fenomênica é feita ou implicada.

---

## 0. Sumário executivo

1. **O PyPhi 2.0 instalado é `2.0.0rc5.dev74+ga01f8e9e`.** Os três formalismos
   coexistem como presets: `IIT_3_0` (EMD, partições bipartidas direcionadas),
   `IIT_4_0_2023` (`GENERALIZED_INTRINSIC_DIFFERENCE` em sistema e mecanismo,
   sem o teto de ii(s)) e `IIT_4_0_2026` (mesmo algoritmo de MIP, mas com
   `φₛ = min{φ_c, φ_e, ii(s)}`, `ii(s) = min(i_spec, i_diff)` por direção).
   `phi` é φₛ (ibits no 4.0, bits no 3.0); `big_phi` é Φ, a soma de φ sobre
   distinções + relações, e **não existe** no 3.0.

2. **φₛ = 0 com cobertura de TPM = 1.0 e Big Φ > 0 é o caso normal, não uma
   anomalia.** Na sonda intervencional v2, 7 de 8 configurações (adapter ×
   regime) têm φₛ = 0 — 6 delas com cobertura exatamente 1,0 e a sétima
   (DemoSpins `conditioned`) com 0,4375 — com Big Φ entre 3,25 e 15,15; a única
   não nula (`habituated`, DemoSpins, cobertura 0,96875) tem φₛ = 0,011927.
   O diagnóstico exato é: **`signed_phi` do MIP é negativo** (−0,03307 no
   baseline; −0,01823 no Kilombo conditioned) e `partition_score = 0.0`; o
   clamp `|·|⁺` zera φₛ. O `ii(s)` é positivo (0,19–0,73) e as margens de
   estado são positivas, portanto **não é o teto da Eq. 23 nem um tie** que
   produz o zero. O formalismo 2023 dá exatamente o mesmo zero e os mesmos
   valores de Big Φ: a causa é a redutibilidade no nível do sistema (a partição
   MIP isola um nó e corta todas as suas entradas), não a exigência de 2026.

3. **Big Φ = Σφ_d + Σφ_r, enquanto φₛ é um mínimo no nível do sistema.** Nos
   três controles checados, `big_phi` decompõe exatamente (resíduo 0): baseline
   1,554217 = 0,867711 + 0,686506; habituated 25,557774 = 1,167069 + 24,390706;
   Kilombo conditioned 64,451647 = 2,155094 + 62,296553. A estrutura Φ tem
   distinções e relações com φ positivo; o sistema inteiro é redutível. As
   duas grandezas não competem — medem coisas diferentes.

4. **A hipótese de paridade em anéis XOR não se confirma como estipulada.** Em
   TPM determinístico, `ii(s) = 0` para **todos** os N testados (3, 4, 5, 6),
   porque a diferenciação intrínseca é o menor surprisal positivo de um slice
   delta — não há entrada positiva, então vale 0. Com ruído (ε = 0,1), `ii(s) > 0`
   para **todos** os N, mas φₛ pode ser zero ou não conforme o **estado
   especificado** e a **simetria de complemento** do anel. Os casos zero têm
   `signed_phi < 0` em uma partição de 2 partes que isola `n0` e corta todas as
   suas entradas. Acoplamento assimétrico (auto-laço, soma de linha ímpar) ou
   "paridade dos demais" com N par quebra a simetria de complemento e produz
   φₛ > 0 (N=4: 0,608; N=5 auto-laço: 0,760; N=6: 0,912; N=7: 0,811).
   N=13 (primo) também dá φₛ = 0,4311. N=19 é inviável por limite hard de
   repertório (524.288 estados > 262.144).

5. **N=10 é trivial para o PyPhi 2.0 em SIA (0,34 s) e o CES completo estoura
   o orçamento de 600 s em worker único.** N=11 leva 1,16 s; N=12 estoura 600 s
   mesmo com 6 workers (N=12 é um penhasco não-monotônico: N=11 1,16 s,
   N=12 >600 s, N=13 9,08 s). N=13 fecha em 9,08 s (w1) / 10,04 s (w6) com
   φₛ = 0,4311. Paralelizar com 6–8 workers **não** acelera N≤13 no SIA
   (overhead de spawn; N=10 w1 0,34 s vs w6 0,51 s vs w8 0,41 s) e não recupera
   N=12. A conclusão de cadência é: N≤5 online; N=10–13 offline com orçamento
   explícito; N=12 exige tratamento especial ou corte de busca; N≥19 inviável
   na configuração atual.

6. **Auditoria de código:** o probe v2 mede φₛ e Big Φ, mas **não** mede
   `signed_phi`, `ii(s)`, partição, margens ou tied — por isso seus zeros são
   inexplicáveis no próprio artefato. O mesh offline usa TPM **observacional**
   (`estimate_substrate(regime="observational")`), não intervencional, e não
   tem `--workers` nem `--timeout`; `--parallel` é booleano e o número de
   workers vem de `infrastructure.parallel_workers` (default −1). A crate
   `crates/omnimind-iit` implementa apenas **Φ* gaussiano contínuo**
   (`iit.phi_star.gaussian.oizumi_amari_2016`); IIT 3.0 exato e MIP escalável
   estão como "planejados", não implementados. Comparar φ* (nats) com φₛ (ibits)
   é erro de formalismo.

7. **Recomendação para o eixo `dodecatiade_IIT`:** constituí-lo como eixo autônomo somente com um contrato de entrada/saída, critérios C1–C12 e saída **dual** (`varphi_s` + diagnóstico de MIP/ii/empates/capa), não como escalar único. Fase recomendada: modo sombra com gate de adoção; só promover a “verdadeiro” após estabilidade em ≥3 sementes/janelas e com `exact` ou UPPER_BOUND declarado. Critérios detalhados na seção 6.

### 0.1 Atualizações e correções desta rodada (2026-12-23)

Esta rodada acrescentou medições novas e corrigen/limita alguns pontos do texto anterior. Detalhes, comandos e hashes estão no **Anexo 9 — Addendum de medições 2026-12-23**.

- **Paridade ímpar refutada como hipótese contínua.** N=4 e N=6 simétricos determinísticos também dão φₛ=0 (N=4: 2023/2026 φ=0,5; IIT 3.0 `NullResultReason.EMPTY_CAUSE_EFFECT_STRUCTURE`; N=6 não completou o full analyze, mas o comportamento determinístico é o mesmo de ii=0). O que zera é a combinação **determinismo + simetria de complemento + estado**; o cap Eq. 23 com ii(s)=0 é o mecanismo no 2026. N=7 simétrico também dá 0, mas N=7 com ruído simétrico dá 0,0506 (ε=0,01) e 0,2557 (ε=0,05), com ii=φ e `cause_state` empatado.
- **Análise de empates/capa.** N=3 e N=5 assimétricos: o MIP é uma partição fina (3 partes, 5 cortes) com cause/effect φ=2,0/2,0, ii=0, φₛ=0, runner-up 2,0, `partition_margin=0`, `tied_selections=["partition"]`. N=7 simétrico: cause/effect 1,0/2,0, ii=0, φₛ=0, runner-up 1,0, `tied_selections=["partition","cause_state"]`, `partition_score=1/24≈0,041667`, 24 cortes, 2 ties. Isso evidencia a sutileza “cap Eq. 23 depois da seleção do MIP”: o runner-up tem φ>0, mas a seleção/cap escolhe a partição com ii=0. O `shortcircuit_sia=False` não mudou o zero nos casos testados; a re-seleção entre empates após o cap permanece uma pergunta aberta e deve ser disclosed pelo eixo.
- **Mesh com diagnóstico completo.** 4 daemons/janela 512 (snapshot posterior): φₛ=0, big_phi=22,672652, cause/effect φ=0, ii=0,602376, margens 0,585843/1,240903, 3 cortes, 13 distinções, 2181 relações, soma 19,518445. 6 daemons/janela 256: φₛ=0, big_phi=0,584918, cause 0,069360/effect 0, ii=0,010945, margens 0,165690/0,000466, 5 cortes, 2 distinções/1 relação. Há dois mecanismos: (a) 4 daemons = duas direções zero com ii positivo; (b) 6 daemons = efeito zero + ii minúsculo + margem quase nula. A cobertura é 0,75/0,406, não 1,0.
- **N=10 SIA atualizado.** N=10 `self`/ε=0,1/UPPER_BOUND: workers 1/6/8 = 0,354/0,348/0,348 s (não 0,51/0,41 do run anterior); φₛ=0,5913564771744109, ii=1,5200309344504992, margens 2,751060399079259/2,75106039907926, tie de partição, `partition_score=0,011827129543488218`. EXACT/SIA = 0,379/0,343 s, mesmo φ/ii/margins. CES completo N=10 com workers 6/8 estourou 320 s neste teste (o run anterior registrou >600 s); o gargalo é o CES/relações, não o SIA.
- **N=12 no orçamento de 600 s.** SIA/UPPER_BOUND/workers=8: timeout em 590 s (sem resultado); EXACT e modo `sym` também excederam 320 s; workers=1 ainda rodava aos ~5:40 e foi interrompido pelo `timeout 590` sem resultado. N=12 é penhasco/não viável neste orçamento, não φ=0. O run anterior com 6 workers registrou timeout de 600 s.
- **Auditoria de nomenclatura corrigida.** d12/d13/d15/d27/q19 no Rust são vetores/features (12/13/15/27/19), não “42 nós”; `[D15;D27]` tem 42 componentses com D12 duplicado (30 únicos). W(19×42) do VM é full-rank 19 (valores singulares ~4,6368092477); W do i5 tem posto 2; distância L1 i5/VM = 0,7576510989169802; argmax 10 vs 17; top-3 `{10,15,5}` vs `{17,16,0}`. O substrate PyPhi tem 4/6 nós de daemon, não 42. A expressão “42-node mesh” é imprecisa e deve ser substituída por “42-feature input para q19”.
- **Crate `omnimind-iit`.** `cargo test -p omnimind-iit`: 21+1+4+2 passed, 0 failed (6,43/0,42/2,14/0,87 s). O crate publica Φ* Gaussiano contínuo (`iit.phi_star.gaussian.oizumi_amari_2016`), com identidade exata só para força bruta completa e teto por MI; decoupled fixture φ*=0,003761037375521359, coupled >0,05. Não calcula φₛ/Φ discretos nem `tpm_coverage`.
- **Evidência.** Novos artefatos em `docs/reports_runtime/audits_20261221_22/_evidence_dodecatiad_iit/`: 8 JSONs do probe, 4 `mesh_diag_*.out`, `n10_sia_ub.jsonl`, `noisy_n3.out`, `noisy_n5.out`, `noisy_n7_focused.out`, `xor_3_symmetric.json`, `xor_4_symmetric.json`. Hashes e índice no Anexo 9.

---

## 1. Método, ambiente e reprodutibilidade

### 1.1 Ambiente

| Item | Valor |
|---|---|
| Python | `/content/venvs/pyphi/bin/python` (symlink para `/usr/bin/python3`) |
| PyPhi | `2.0.0rc5.dev74+ga01f8e9e` |
| Plataforma | Linux 6.6.159+, 12 vCPU, ~52 GB RAM |
| Repositório | `/content/omnimind-native` (branch `main`) |
| Diretório de saída | `docs/reports_runtime/audits_20261221_22/` |
| Orçamento por probe (N≥10) | 600 s de parede, com captura de timeout parcial |

### 1.2 Comandos principais

```bash
# Sonda intervencional original (v2), 8 configurações
/content/venvs/pyphi/bin/python scripts/snn_iit4_interventional_probe_v2.py \
  --seed 20261222 --trials 16

# Diagnóstico de SIA nos mesmos TPMs (ii(s), signed_phi, partição, margens, tied)
#   -> scripts/…/diag_sia.py (anexo); saída: snn_probe_sia_diagnostics_20261223.jsonl

# Controles completos (Big Φ, distinções, relações, soma das relações)
#   -> full_controls.py; saída: snn_probe_full_controls_20261223.json

# Escala N com SIA-only e orçamento de 600 s
COMPUTE=sia PARTIAL_OUT=/tmp/part.json timeout 600 \
  /content/venvs/pyphi/bin/python bench_n.py N MIP_SEARCH WORKERS MODE

# CES completo (big_phi, distinções, relações) com o mesmo orçamento
COMPUTE=full PARTIAL_OUT=/tmp/part.json timeout 600 \
  /content/venvs/pyphi/bin/python bench_n.py 10 UPPER_BOUND 1 self
```

`bench_n.py` constrói um anel de N nós com transição determinística `next_i =
x_{i-1} XOR x_{i+1} XOR x_i` (modo `self`) e ruído de inversão ε = 0,1, i.e.,
`p = d·(1−ε) + (1−d)·ε`. O estado avaliado é `00…0`, salvo indicação em
contrário. `MIP_SEARCH` é `EXACT` ou `UPPER_BOUND`; `WORKERS` 1 = sequencial,
6/8 = `infrastructure.parallel` com `parallel_workers` correspondente
(override dotted: `infrastructure.parallel`, `infrastructure.parallel_workers`).

### 1.3 Artefatos gerados (auditoria)

| Arquivo | Conteúdo |
|---|---|
| `snn_iit4_interventional_probe_v2_20261222.json` | saída original do probe v2 (8 configs) |
| `snn_probe_sia_diagnostics_20261223.jsonl` | SIA completo dos 8 TPMs (2026/2023) |
| `snn_probe_full_controls_20261223.json` | 3 controles completos (2026/2023) |
| `iit_n_scaling_sia_20261223.jsonl` | N=10/12 SIA, w1/6/8, EXACT/UPPER_BOUND |
| `iit_n_prime_probe_20261223.log` | N=13 w1/w6 e N=19 |
| `bench_full.jsonl` | CES completo N=10 w1/6/8 (orçamento 600 s) |
| `iit_exp_20261223/` | scripts (`bench_n.py`, `diag_sia.py`, `full_controls.py`, `smoke3-5.py`, runners) e logs brutos |

---

## 2. Formalismos, parâmetros, SIA/MIP/ii(s) no PyPhi 2.0

### 2.1 Os três formalismos

Fonte: `pyphi/conf/presets.py`, `pyphi/conf/formalism.py`,
`pyphi/formalism/iit4/formalism.py`, `pyphi/analysis.py`.

| | `IIT_3_0` | `IIT_4_0_2023` | `IIT_4_0_2026` |
|---|---|---|---|
| Versão / referência | Oizumi et al. 2014 | Albantakis et al. 2023 | Mayner, Marshall & Tononi 2026 |
| `mechanism_phi_measure` | `EMD` (preset `iit3`) | `GENERALIZED_INTRINSIC_DIFFERENCE` | idem |
| `system_phi_measure` | `GENERALIZED_INTRINSIC_DIFFERENCE` (não lido pelo 3.0) | `GENERALIZED_INTRINSIC_DIFFERENCE` → `φₛ = min(φ_c, φ_e)` | `INTRINSIC_INFORMATION` → `φₛ = min{φ_c, φ_e, ii(s)}` |
| `specification_measure` | GID | GID | GID (seleção de estado) |
| `ces_measure` | `EMD` (preset 3.0) | `SUM_SMALL_PHI` | `SUM_SMALL_PHI` |
| Partição de mecanismo | `JOINT_PARTITION_ALL` | idem | idem |
| Partição de sistema | `DIRECTED_BIPARTITION` | `DIRECTED_SET_PARTITION` | idem |
| `big_phi` (Φ) | **não definido** (AttributeError) | Σφ sobre distinções + relações | idem |
| `phi` | Φ do CES (bits) | φₛ (ibits) | φₛ (ibits) |
| Relações no CES | não há | sim, `AnalyticalRelations` (contagem analítica) | idem |
| Unidade reportada pelos scripts | `bits` | `ibits` | `ibits` |

Pontos de leitura:

- No 3.0, `analysis.phi` **é** o Φ do sistema (o Φ da estrutura de causa-efeito),
  e `analysis.big_phi` levanta `AttributeError`. O probe v2 nunca roda 3.0, então
  essa assimetria não apareceu; qualquer codegen que use `big_phi` para 3.0
  produziria `null`.
- No 4.0, `phi` é φₛ e `big_phi` é Φ. A docstring de `Analysis` é explícita:
  *“A system can have φₛ = 0 — it is reducible — while its distinctions still sum
  to a nonzero Φ.”* Isso é a assinatura do caso da seção 3.5.
- O 2026 **não muda o MIP**: a seleção da partição mínima usa φ normalizado
  **sem** o teto de ii(s) (Eqs. 21–22 do paper 2026), e o teto é aplicado
  depois, ao SIA escolhido (`_apply_ii_cap`, `_cap_one`). Consequência:
  `partition_score` é o positivo do φ normalizado **antes** do teto, enquanto
  `phi` é depois. Um `partition_score` positivo com `phi = 0` é possível
  (teto ii); um `partition_score = 0` com `signed_phi < 0` é redutibilidade,
  não teto.

### 2.2 SIA, MIP e ii(s)

- **SIA (System Irreducibility Analysis):** o objeto que carrega a partição MIP,
  os estados especificados de causa/efeito, a integração por direção
  (`signed_phi`, `phi`), `ii(s)`, `intrinsic_specification`,
  `intrinsic_differentiation`, margens de estado e o conjunto de ties.
  `pyphi.analyze(..., compute="sia")` retorna o SIA diretamente (não um
  `Analysis`); `compute=None` retorna o bundle com `.sia` e `.ces`.
- **MIP (Minimum Information Partition):** partição de conjuntos direcionada de
  menor integração (esquema `DIRECTED_SET_PARTITION` por padrão; bipartida
  direcionada no 3.0). A busca é `EXACT` (garantia) ou `UPPER_BOUND`
  (heurística com sementes de min-cut e descida coordenada; toda partição
  selecionada é avaliada exata; `partition_margin` é `None` porque não é
  exaustiva).
- **ii(s) (intrinsic information, Eq. 13 do 2026):**
  `ii(s) = min_d min(i_spec_d, i_diff_d)`, com `i_diff` = menor surprisal
  positivo no slice da especificação e `i_spec` = especificação intrínseca do
  estado. `φₛ = min{φ_c, φ_e, ii(s)}`. Se `ii(s) = 0`, o teto zera φₛ mesmo que
  φ_c/φ_e > 0.
- **Margens de estado:** `state_margins[d]` = `intrinsic_specification` do estado
  especificado menos o do melhor adversário (por direção). Margem 0 indica tie de
  seleção de estado, **não** necessariamente especificação zero. Um tie com
  especificação positiva não zera φₛ (ver N=5 simétrico com ruído: margem C 0,
  φₛ 0,754). Já um tie/estado com especificação zero dentro de precisão leva a
  `NO_CAUSE`/`NO_EFFECT` e SIA nula.
- **Causas de SIA nula** (`reasons`): `NO_STRONG_CONNECTIVITY`, mecanismo
  elementar (sem bipartições não triviais), sistema vazio, `NO_CAUSE`/`NO_EFFECT`,
  estado inalcançável (`StateUnreachableForwardsError` é lançado antes do SIA).
- **Ordem de aplicação (importante para auditar zeros):**
  1. escolher o MIP no φ normalizado sem o teto;
  2. calcular `signed_phi = min(φ_c, φ_e)`;
  3. aplicar `ii(s)` (2026) → `signed_phi_capped = min(signed_phi, ii(s))`;
  4. reportar `phi = |·|⁺(signed_phi_capped)`.
  Logo, φₛ = 0 pode vir de (a) `signed_phi < 0`, (b) `ii(s) = 0` ou menor que
  `signed_phi`, ou (c) SIA nula. É indispensável reportar `signed_phi` e `ii(s)`
  para saber qual.

### 2.3 Parâmetros que afetam o resultado (e que os scripts não fixam)

| Parâmetro | Default 4.0 | Efeito |
|---|---|---|
| `formalism.iit.mip_search` | `EXACT` | `UPPER_BOUND` troca busca heurística; `partition_margin` fica `None`; não é exato |
| `formalism.iit.mechanism_partition_scheme` | `JOINT_PARTITION_ALL` | 3.0 usa bipartida; 4.0 permite `WEDGE_TRIPARTITION` |
| `formalism.iit.system_partition_scheme` | `DIRECTED_SET_PARTITION` | esquemas alternativos calculam φₛ para aquele esquema, não o valor dos papers |
| `formalism.iit.distinction_phi_normalization` | `NUM_CONNECTIONS_CUT` | `NONE` é o do 3.0; muda comparações entre versões |
| `formalism.iit.background_conditioning` | `CAUSAL_MARGINALIZATION` | 3.0 exige `CONDITION_CURRENT_STATE` |
| `formalism.iit.relation_computation` | `ANALYTICAL` | contagens em forma fechada; relações individuais não enumeráveis; `len()` pode ser 0 sem ser ausência |
| `formalism.numerics.precision` | 6 | define tie/zero; `tied_selections` usa essa tolerância |
| `infrastructure.parallel` / `parallel_workers` | `False` / `-1` | workers = −1 significa todos os cores; `--parallel` só liga o mestre |

O probe v2 e o mesh offline **não** expõem `mip_search`, `precision`,
`relation_computation` nem workers; o mesh aceita `--parallel` booleano apenas.

---

## 3. Dodecatíade no OmniMind e auditoria de código

### 3.1 As cinco escalas (o que são no código)

Sem interpretar como linguagem ou topologia, as escalas entram no OmniMind como
cardinalidades/conjuntos com pesos próprios:

- **D12** — 12 casas; `BOOST_HOUSES_D12 = [11, 2, 3, 7]`;
  `surfaces["D12"] = 12`, variabilidade 0,175, colisão 0,167 no modelo de
  capacidade dimensional (`server/dodecatiad_v2.py`).
- **D13** — 13 casas (inclui Kether/Malkuth no registro V2);
  `BOOST_HOUSES_D13 = [1, 2]`; `surfaces["D13"] = 13`, V = 0,208, colisão 0,116.
- **D15** — 15 setores; `BOOT_SECTORS_D15 = [1,2,3,4,5]`;
  `surfaces["D15"] = 15`, V = 0,199, colisão 0,267.
- **D27** — 27 itens (escala molecular/isoforma); no modelo de capacidade,
  `surfaces["D27"] = 12` (não 27), V = 0,150, colisão 0,150 — ou seja, a
  cardinalidade de entrada é 27 mas a superfície usada é 12; essa assimetria
  precisa ser declarada ao comparar.
- **Q19** — 19 qubits; `surfaces["Q19"] = 19`, V = 0,200, colisão 0,125.

O modelo de capacidade (`compute_dimensional_capacity`) combina H, G (média
geométrica), S, V e `L_sep = 0,5·collision_ratio` para dar `C_eff` e `N_eff`
por dimensão; não é IIT e não deve ser chamado de φ. As sondas PyPhi medem
substratos discretos separados; a Dodecatíade fornece as escalas/cardinalidades,
não um TPM.

### 3.1b Projeção numérica d12/d13/d15/d27/q19 (Rust e Python)

Esta seção responde “o que calculam” no caminho numérico do OmniMind, separado
da camada conceitual de 3.1.

**Rust — `crates/omnimind-kernel-core/src/crossdomain_ingest.rs` (`assemble_projection`,
`project_q19`, L36–131):**
- `d12: [f64;12]` é a base sensorial; `d13[0..12]=d12` e `d13[12]=boundary`;
  `d15[0..12]=d12`, `d15[12..15]=lateral(3)`; `d27[0..12]=d12`,
  `d27[12..27]=phi15(15)`.
- Logo `d13`, `d15` e `d27` **não são independentes**: compartilham D12 e têm
  1/3/15 componentes exclusivos. O concatenado `[D15;D27]` tem 15+27=42
  componentses, com D12 duplicado (12) e 30 únicos (12+3+15). O “42” é a
  dimensão de entrada de q19, não 42 nós.
- `q19 = norm_L1(|W(19×42)·[D15;D27]|)`, com `W[i,j]=sin(2π(i+1)(j+1)17/43)`
  (kernel senoidal de frequência produto, 43 primo). `W` é full-rank 19 (os
  valores singulares são ~4,636809247747616, todos iguais). `activity=max(q19)`;
  `signal` é Pos se cobertura ≥0,85, Mu se <0,85 e Neg se =0; `mu_reason`
  documenta o corte. `boundary` de D13 **não** entra em q19; `lateral`/`phi15`
  entram.
- Verificação i5 vs VM: `W_i5` é `sin(2π(17i/19 + 19j/42))`, soma de duas
  funções separáveis, posto 2; `W_VM` é o kernel acima, posto 19. A distância
  L1 normalizada é 0,7576510989169802; argmax 10 (i5) vs 17 (VM); top-3
  `{10,15,5}` vs `{17,16,0}`. Portanto q19 é um vetor de 19 dims, não 42; a
  matriz é 19×42 e a entrada é a concatenação de 42 features.

**Python — `scripts/expand_dodecatiad_superindex_cpu.py` (`_spectral_project`,
L55–86, L122–126):**
- `_spectral_project(mat,k)` padroniza colunas, aplica DCT-II ortogonal, agrega
  energia em k setores e normaliza para soma 1 (ou reparte 1/k se energia
  nula). d12/d13/d15/d27/q19 são **distribuições de energia espectral** de
  12/13/15/27/19 setores, derivadas de `mat` numérico (sketch 8192), com
  `spec_ent`, `pr_eff`, `residual_energy_unexplained`, sketch e hashes.
- No Python, as projeções são independentes (mesma `mat`, k diferentes), ao
  contrário do Rust, onde d13/d15/d27 compartilham D12. Não misturar as duas
  convenções: o Rust é uma projeção concatenada; o Python é uma expansão de
  superíndice/topológico offline.

**D15 de 15 elementos — `scripts/compute_d15_15elements_profiles_2026.py` (L33–49):**
- `D15_ELEMENTS = [phi, psi, sigma, epsilon, lambda, axe, cplit, aleph, maat,
  omega, gamma, zeta, isfet, rekh, seshet]`: 12 casas gregas + 3 overlay.
  As fórmulas são explícitas (ex.: isfet=(1-maat)*0,60+epsilon*0,25+cplit*0,15;
  rekh=sigma*0,50+maat*0,30+aleph*0,20; seshet=rekh*0,45+omega*0,35+lambda*0,20).
  É uma camada estatística por objeto/catálogo, não o vetor de 15 dims do Rust.

**Dodecatíade V2/D13 Soberana — `server/dodecatiad_v2.py`:**
- 12 casas V2 calculadas por engines portáteis; a D13 Soberana é um
  registro/versão. O código afirma que a Dodecatíade **não é** uma partição
  sequencial do hidden state em 12 blocos; homonímicas (mu, axiom, etc.) são
  alertadas. Não usar “12 casas = 12 nós do PyPhi”.

**Tabela de colisão e implicação para o eixo:**

| Nome | Rust `crossdomain_ingest.rs` | `expand_dodecatiad_superindex_cpu.py` | `compute_d15_15elements_profiles_2026.py` | `server/dodecatiad_v2.py` |
|---|---|---|---|---|
| d12 | vetor 12 (base sensorial) | espectro 12 setores | casa Phi (1 de 15) | casa Phi |
| d13 | vetor 13 = d12+boundary | espectro 13 setores | D13 Soberana (versão) | D13 Soberana |
| d15 | vetor 15 = d12+lateral(3) | espectro 15 setores | 15 elementos (12+3) | 12 casas+overlays |
| d27 | vetor 27 = d12+phi15(15) | espectro 27 setores | — | — |
| q19 | 19 = norm_L1(\|W(19×42)·[D15;D27]\|), W full-rank 19 | espectro 19 setores | — | Q19 como superfície/projeção (V pode ser 0) |

**Regra para o eixo:** registrar `layer` (features vs nodes), `n_features`
(12/13/15/27/19 ou 42 de entrada) e `n_nodes` (4/6 do substrate); para q19,
`w_version` (i5 posto 2 vs VM posto 19) e `rank_w`. Não comparar q19 i5/VM por
nome de casa; a distância L1 0,757651 e os argmax/top-3 mostram a sensibilidade
à implementação. A expressão “42-node mesh” deve ser substituída por
“42-feature input para q19”.

### 3.2 Auditoria — `scripts/snn_iit4_interventional_probe_v2.py`

O que faz: constrói TPM interventiva `P(X_{t+1} | do(S_t))` com 16 tentativas por
estado (5 nós, 2 adapters, 4 regimes) e roda `pyphi.analyze` com
`formalism="IIT_4_0_2026"`; reporta `tpm_coverage`, `phi_s`, `big_phi`,
`distinctions_count`, `relations_count`.

Achados:

1. **Zero de φₛ é inexplicável no artefato.** As linhas 90–100 só extraem
   `big_phi`, contagem de distinções/relações. Não há `signed_phi`, `ii(s)`,
   partição, margens nem `tied`. Não é possível distinguir, a partir do JSON,
   redutibilidade (`signed<0`), teto ii (=0), tie/estado nulo, ou TPM degenerado.
   Isso é o defeito principal: a sonda produz o sintoma sem o diagnóstico.
2. **`formalism` está hardcoded** (linha 81) para `IIT_4_0_2026`; não há flag para
   2023/3.0. A comparação entre versões — que mostra que o zero também existe em
   2023 — exigiu harness separado.
3. **`tpm_coverage` não é cobertura do TPM.** A linha 69 calcula
   `len(visited)/n_states` sobre estados *next* observados nas 16 amostras por
   estado. Com 5 nós e 16 tentativas, 1.0 é o esperado por construção amostral;
   não mede suporte/determinismo do TPM estimado nem cobertura do posterior.
   O mesmo cuidado vale no mesh (`_compute_tpm_coverage`, linhas 328–348).
4. **TPM quantizado e sem incerteza.** `counts/16` (linha 67) passa a ser uma
   frequência empírica com resolução 1/16; não há smoothing, nem intervalo, nem
   `phi_posterior`. Um φₛ zero pode ser artefato de contagem zero em transições
   raras; o harness de diagnóstico precisa reaproveitar os mesmos TPMs, mas o
   probe original não registra a seed por configuração de forma independente
   (a seed é `20261222 + idx*100`, auditável, mas não armazenada por linha no
   JSON — só no `seed` global).
5. **Um único estado** `(1,0,1,1,0)` para todas as configurações. φₛ é
   dependente de estado (demonstrado em N=5 XOR: mesmo TPM, φₛ 0,754 vs 0 para
   `00000` vs `10000`). Uma sonda de estado único não pode caracterizar o sistema.
6. **Nomes:** `varphi_s` mapeado para `analysis.phi` está correto para 4.0, mas o
   script não valida o formalismo ativo nem a unidade; se alguém trocar para 3.0,
   `phi` passaria a ser Φ e `big_phi` não existiria, gerando número com nome
   errado e `null`.
7. **Guarda de saída** (`_safe_out_path`) restringe a `docs/reports_runtime` —
   correto. `progress_bars=False` — correto para lote.

### 3.3 Auditoria — `scripts/iit4_mesh_offline.py`

1. **TPM observacional, não intervencional.** Linha 422:
   `estimate_substrate(bits, regime="observational", prior=0.5)`. Para afirmações
   causais de IIT 4.0, isso estima `P(X'|X)` observacional; o resultado é uma
   inferência sobre associação, não `do()`. O script é explícito quanto ao escopo
   (“observational TPM posterior”), então é honesto no docstring — mas não pode
   ser citado como prova causal da reorganização da plástica.
2. **Estado atual = último estado binarizado** (linha 429), sem checagem de
   alcançabilidade. Se `bits[-1]` não tem predecessor, `pyphi.analyze` levanta
   `StateUnreachableForwardsError` e o script **não** tem try/except: a execução
   falha em vez de registrar “estado inalcançável”. Isso é uma das causas de φₛ
   zero documentadas na literatura interna e deve virar resultado estruturado.
3. **Mesma cegueira do probe.** `_extract_ces_metrics` (452–482) devolve
   distinções/relações/soma, mas não `signed_phi`, `ii(s)`, partição, margens ou
   ties; `varphi_s_ibits` (646) é apenas `analysis.phi`. O JSON consome o sintoma.
4. **`relations_count`:** usa `num_relations()` quando disponível (o bug antigo
   de `__len__` foi contornado), mas `relation_computation="ANALYTICAL"` não
   enumera relações; `len()` pode ser 0 por construção. O campo deve vir com a
   nota “contagem analítica”, senão lê-se “sem relações”.
5. **`big_phi` no 3.0:** `getattr(analysis, "big_phi", None)` retorna `None`,
   enquanto `unit` é `bits`; o JSON fica com `big_phi: null` e `unit: bits`.
   Deveria ser explícito (“não definido no 3.0”).
6. **Sem orçamento/workers:** não há `--timeout` nem `--workers`; `--parallel`
   é booleano (716) e o número de vazões vem de
   `infrastructure.parallel_workers` (default −1 = todos os cores). Para N=10/12
   isso significa, sem controle, arrastar a máquina e sem parada por 600 s.
7. **Custo/N:** avisa só para `n_nodes >= 7` (linha 531), sem estimativa de
   partições ou memória; `n_states = 1<<N` pode chegar a 2^19+ em outros usos.
8. **Cobertura:** mesma distinção do probe — cobertura da matriz binária
   alinhada, não do TPM/posterior; `transitions_observed` é reportado separado,
   o que ajuda, mas `coverage_fraction` sozinho não é indicador de ricosura.

### 3.4 Auditoria — `crates/omnimind-iit`

- `lib.rs` (cabeçalho) declara o roadmap: módulo C implementado = Φ* gaussiano
  contínuo (Oizumi–Amari 2016) com MIP exaustiva/espectral; módulo A (IIT 3.0
  exato) e módulo B (MIP escalável) são **planejados**, não implementados.
- `service.rs:54`: `PHI_METRIC_ID = "iit.phi_star.gaussian.oizumi_amari_2016"`.
  O serviço publica `phi_star`, `phi_normalized`, `mi_full`, `ceiling` e uma
  identidade de métrica explícita.
- Consequência: a crate **não calcula** φₛ/Φ discretos do IIT 4.0 e não pode
  servir de oracle para as sondas PyPhi. Comparar `phi_star` (nats, VAR(1),
  gaussiano) com `varphi_s` (ibits, TPM discreto) é heterogeneidade de escala e
  formalismo; qualquer tabela que junte os dois precisa de coluna de formalismo e
  unidade, e não de soma/média entre eles.
- A crate também não expõe TPM discreto nem `do()`; seu “MIP” é o da formulação
  gaussiana, não o `DIRECTED_SET_PARTITION` do PyPhi.

### 3.5 Por que φₛ zera com cobertura 1.0 e Big Φ > 0 — evidência

#### 3.5.1 A sonda v2 (8 configurações, `IIT_4_0_2026`)

| Adapter | Regime | Cobertura | φₛ | Big Φ | Dist. | Rel. |
|---|---|---|---|---|---|---|
| DemoSpins | baseline | 1,0000 | 0 | 1,554 | 6 | 18 |
| DemoSpins | habituated | 0,96875 | **0,011927** | 25,558 | 13 | 3075 |
| DemoSpins | sensitized_sos | 1,0000 | 0 | 4,897 | 10 | 323 |
| DemoSpins | conditioned | 0,4375 | 0 | 13,766 | 12 | 3075 |
| Kilombo | baseline | 1,0000 | 0 | 15,146 | 13 | 2231 |
| Kilombo | habituated | 1,0000 | 0 | 112,957 | 17 | 10794 |
| Kilombo | sensitized_sos | 1,0000 | 0 | 3,251 | 10 | 259 |
| Kilombo | conditioned | 1,0000 | 0 | 64,452 | 20 | 21480 |

Sete zeros, todos com cobertura 1,0 exceto `conditioned` DemoSpins (0,4375);
a única não nula tem cobertura < 1. Ou seja, **cobertura não determina o zero** —
há um caso com 1,0 e φₛ = 0 e um com 0,96875 e φₛ > 0.

#### 3.5.2 Diagnóstico nos mesmos TPMs (SIA, 2026 e 2023)

| Config | Cobertura | φₛ 2026 | ii(s) | marg. C | marg. E | tied | signed_phi 2026 | partition_score |
|---|---|---|---|---|---|---|---|---|
| DemoSpins baseline | 1,000 | 0 | 0,191802 | 0,018845 | 0,414114 | — | **−0,033067** | 0,0 |
| DemoSpins habituated | 0,96875 | 0,011927 | 0,190327 | 0,297273 | 0,002785 | — | +0,011927 | 0,001988 |
| DemoSpins sensitized | 1,000 | 0 | 0,732987 | 0,146591 | 0,230015 | — | **−0,132778** | 0,0 |
| DemoSpins conditioned | 0,4375 | 0 | 0,304423 | 0,052812 | 0,173058 | — | **−0,011718** | 0,0 |
| Kilombo baseline | 1,000 | 0 | 0,478970 | 0,201595 | 0,087858 | — | **−0,037155** | 0,0 |
| Kilombo habituated | 1,000 | 0 | 0,347235 | 0,191965 | 0,004254 | — | **−0,016792** | 0,0 |
| Kilombo sensitized | 1,000 | 0 | 0,427662 | 0,122328 | 0,173246 | — | **−0,031752** | 0,0 |
| Kilombo conditioned | 1,000 | 0 | 0,623888 | 0,464062 | 0,097888 | — | **−0,018227** | 0,0 |

(`tied` = `[]` em todas; `signed_phi` negativo nos 7 zeros. O 2023 reproduz
os mesmos φₛ, Big Φ, ii(s), `signed_phi` e `partition_score` nos controles
medidos — o zero não é artefato do teto 2026; a partição é a mesma por score
idêntico, embora o objeto de partição não tenha sido serializado no controle
completo).

Partições MIP identificadas:

- DemoSpins baseline: `{n0} | {n1,n2,n3,n4}`, corta `n1→n0, n2→n0, n3→n0,
  n4→n0` (4 conexões). `signed_phi = −0,033067`.
- Kilombo habituated: `{n1} | {n0,n2,n3,n4}`, corta 8 conexões (n1 é hub). 
  `signed_phi = −0,016792`.

Em ambos, a partição isola um nó e remove todas as entradas; a integração desse
corte é negativa, e o clamp `|·|⁺` zera φₛ. O `ii(s)` é positivo e as margens
são positivas: o teto e a seleção de estado **não** são as causas.

#### 3.5.3 Controles completos (Big Φ, distinções, relações)

| Caso | Cobertura | Formalismo | φₛ | Big Φ | Σφ_d | Σφ_r | Dist. | Rel. | ii(s) | signed_phi |
|---|---|---|---|---|---|---|---|---|---|---|
| DemoSpins baseline | 1,000 | 2026 | 0 | 1,554217 | 0,867711 | 0,686506 | 6 | 18 | 0,191802 | −0,033067 |
| DemoSpins baseline | 1,000 | 2023 | 0 | 1,554217 | — | — | — | — | 0,191802 | — |
| DemoSpins habituated | 0,96875 | 2026 | 0,011927 | 25,557774 | 1,167069 | 24,390706 | 13 | 3075 | 0,190327 | +0,011927 |
| DemoSpins habituated | 0,96875 | 2023 | 0,011927 | 25,557774 | — | — | — | — | 0,190327 | — |
| Kilombo conditioned | 1,000 | 2026 | 0 | 64,451647 | 2,155094 | 62,296553 | 20 | 21480 | 0,623888 | −0,018227 |
| Kilombo conditioned | 1,000 | 2023 | 0 | 64,451647 | — | — | — | — | 0,623888 | — |

Verificação exata: `Big Φ = Σφ_d + Σφ_r` nos três casos (resíduo 0,0). Nos dois
zeros, Σφ_d e Σφ_r são positivos; a estrutura é rica e o sistema é redutível.

#### 3.5.4 Taxonomia das causas de φₛ = 0 (evidência desta rodada)

1. **Redutibilidade com `signed_phi < 0` no MIP** (clamp `|·|⁺`; a causa dos
   7 zeros da sonda). Detectável por `signed_phi < 0` e `partition_score = 0`.
2. **Teto ii(s) = 0** — TPM determinístico: `i_diff` é o menor surprisal
   positivo de um slice delta; não há positivo → 0. Aplicado a N=3–7 XOR
   determinístico (φₛ = 0 mesmo com Big Φ > 0). No 2023 não há teto, mas o
   resultado também pode ser 0 por φ_c/φ_e; o 2026 zera por construção.
3. **SIA nula / estado especificado sem especificação positiva** —
   `NO_CAUSE`/`NO_EFFECT`, `NO_STRONG_CONNECTIVITY`, mecanismo elementar,
   estado inalcançável (exceção levantada antes do SIA). Exemplo: anel XOR
   determinístico com estado sem predecessor no modo `parity`/simétrico.
4. **Tie de estado com especificação zero** (margem 0 dentro da precisão e
   `NO_CAUSE`), diferente de tie entre especificações positivas (que não zera φₛ).
5. **Cobertura/amostragem insuficiente** — TPM empírico com poucas transições
   ou contagens zero que criam slices determinísticos/degenerados; não é uma
   causa “intrínseca”, é de medição. A sonda original não reporta incerteza,
   então não distingue isso de (1).

A sonda v2 só consegue causas (1) e (5) por indireção; o diagnóstico de SIA
distingue (1) de (2)/(3)/(4) com `signed_phi`, `ii(s)`, `reasons`, margens e
`tied`.

#### 3.5.5 Implicações para leitura

- φₛ = 0 **não** significa “sem informação” nem “sem estrutura”: Big Φ pode ser
  64,45 com 20 distinções e 21.480 relações. Significa “o sistema inteiro, como
  mecanismo, é redutível no corte MIP”.
- “Cobertura 1.0” não garante φₛ > 0, e “cobertura < 1” não garante φₛ = 0
  (habituated: 0,96875 com φₛ > 0). Cobertura é condição de validade da
  estimativa, não causa da integração.
- Comparar φₛ entre regimes exige o mesmo formalismo, a mesma definição de TPM
  (interventivo vs observacional), a mesma política de estado e o mesmo
  `mip_search`; caso contrário a diferença pode ser de formalismo/amostragem,
  não do sistema. A inversão DemoSpins vs Kilombo na literatura é um exemplo de
  dependência de adapter/cobertura.

---

## 4. Anéis XOR: `ii(s)`/`state_margins` em N ímpar e quebra por assimetria/primos

### 4.1 Método

TPMs determinísticas e com ruído de inversão ε ∈ {0, 0,10}, em quatro modos de
acoplamento:

- `sym`: `next_i = x_{i-1} XOR x_{i+1}` (soma de linha 2, paridade par;
  compatível com complemento: `f(~x) = f(x)`).
- `self`: `next_i = x_{i-1} XOR x_{i+1} XOR x_i` (soma de linha 3, ímpar;
  quebra a simetria de complemento).
- `parity`: `next_i = 1 XOR XOR_{j≠i} x_j` (soma de linha N−1; ímpar para N
  par, par para N ímpar).
- `jump`: `next_i = x_{i-1} XOR x_{i+2}` (referência assimétrica de vizinhança).

Para cada N e modo, testaram-se estados alcançáveis (o PyPhi levanta
`StateUnreachableForwardsError` para estados sem predecessor). O registro
principal é φₛ, `ii(s)`, margens C/E, `tied`, `signed_phi`, `partition_score`.

### 4.2 Determinístico: `ii(s) = 0` para todos os N (não só ímpares)

N=3, 4, 5 e 6 no modo `sym`, estado `00…0` (e outros alcançáveis):

| N | alcançáveis | φₛ | ii(s) | marg. C | marg. E | tied | Big Φ (ex.) | Dist./Rel. (ex.) |
|---|---|---|---|---|---|---|---|---|
| 3 | 4/8 | 0 | **0** | 0 | 2 | partition, cause_state | 9,5 / 7 | 4 / 15–11 |
| 4 | 4/16 | 0 | **0** | 0 | 2 | partition, cause_state | 4 / 3,33 | 2 / 2 |
| 5 | 16/32 | 0 | **0** | 0 | 4 | partition, cause_state | 4135,25 / 3217,34 | 16 / ~28.860 |
| 6 | 16/64 | 0 | **0** | 0 | 4 | partition, cause_state | 19 / 16,5 | 8 / 30–22 |

Mecanismo: com TPM determinístico, o repertório slice é um delta; a função
`intrinsic_differentiation` retorna 0 quando não há entrada de surprisal positivo.
Como `ii(s) = min(i_spec, i_diff)`, o teto é 0 e φₛ = 0 no 2026, independentemente
de N. Isso **refuta** a versão “só N ímpar” da hipótese: N=4 e N=6 também dão 0.

### 4.3 Com ruído ε = 0,1: `ii(s) > 0` para todos os N, mas φₛ depende do estado

Modo `sym`, estado `00…0`:

| N | φₛ | ii(s) | marg. C | marg. E | tied |
|---|---|---|---|---|---|
| 3 | 0 | 0,0691 / 0,0679* | 0 | 1,8727 / 1,3866* | cause_state |
| 4 | 0 | 0,1166 / 0,1213* | 0 | 1,8248 / 1,3866* | cause_state |
| 5 | 0 | 0,1457 / 0,1603* | 0 | 3,5793 / 2,1544* | cause_state |
| 6 | 0 | 0,1603 / 0,1749* | 0 | 2,1544 / 3,4966* | cause_state |
| 7 | 0 | 0,1886 / 0,2040* | 0 | 1,9308 / 5,1413* | cause_state |

(* dois estados alcançáveis testados; valores idênticos por paridade de estado.)

Aqui `ii(s) > 0`, então o teto não zera. O zero vem de `signed_phi < 0` em uma
partição de 2 partes que isola `n0` e corta todas as entradas. Verificação
direta em N=5:

| N=5, modo sym | estado | φₛ | signed_phi | partition_score | marg. C | ii(s) |
|---|---|---|---|---|---|---|
| sym | 00000 | 0,754299 | +0,754299 | 0,062858 | 0 | 0,760015 |
| sym | 10000 | 0 | **−0,061083** | 0,0 | 0 | 0,160321 |
| parity | 00000 | 0 | **−0,226591** | 0,0 | 0 | 0,160321 |
| parity | 10000 | 0,760015 | +0,760015 | 0,094287 | 0 | 0,760015 |
| self | 00000 | 0,760015 | +0,760015 | 0,083456 | 2,4335 | 0,760015 |

Leitura: (i) margem C = 0 pode coexistir com φₛ > 0 (sym/00000) — é tie de
seleção, não especificação zero; (ii) quando φₛ = 0, `signed_phi` é negativo e a
partição é a de 2 partes que isola `n0`; (iii) o mesmo TPM pode dar φₛ 0,754 em
um estado e 0 em outro (sym N=5), então **estado é uma variável de primeiro
ordem**.

### 4.4 Assimetria e primos: quebram a simetria de complemento, não a “paridade de N”

| Config | N | φₛ | ii(s) | marg. C/E | tied |
|---|---|---|---|---|---|
| self (auto-laço) | 5 | 0,760015 | 0,760015 | 2,4335 / 2,4335 | partition |
| self | 7 | 0,811189 | 1,064022 | 2,6922 / 2,6922 | partition |
| parity | 4 | 0,608012 | 0,608012 | 2,2093 / 2,2093 | partition |
| parity | 6 | 0,912019 | 0,912019 | 2,5907 / 2,5907 | partition |
| parity (N ímpar) | 5 | 0 ou 0,760015 conforme estado | 0,160321 / 0,760015 | 0 / 2,1544 | cause_state / partition+cause_state |
| **N=13 primo, self, UPPER_BOUND** | 13 | **0,431099** | 1,976040 | 2,580322 / 2,580322 | partition |

- `self` (soma de linha ímpar) e `parity` com N par (soma de linha N−1 ímpar)
  quebram `f(~x) = f(x)`; a partição de 2 partes que antes isolava `n0` deixa de
  ser o MIP negativo, e φₛ > 0 aparece em N par **e** ímpar.
- N=13 (primo) com `self` e busca UPPER_BOUND dá φₛ = 0,4311 (ii = 1,9760),
  9,08 s em w1 / 10,04 s em w6. Logo “primo” não é um mecanismo separado: o que
  importa é a assimetria/simetria e o estado; N=13 apenas confirma que o efeito
  não é limite de N pequeno.
- N=19 (primo) **não roda**: `ValueError` em
  `_validate_sweep_size` — o repertório de efeito não restrito percorre
  524.288 estados, acima do limite 262.144. É limite hard de implementação, não
  um φ = 0.

**Conclusão da seção:** a variável que zero φₛ nos anéis XOR não é N ímpar, e
sim (a) determinismo (ii(s)=0 por i_diff=0), (b) simetria de complemento com
estado específico que produz `signed_phi < 0` na partição que isola `n0`, e
(c) coerência do estado especificado. Acoplamento assimétrico (auto-laço) ou
paridade com N par quebra (b) e produz φₛ > 0; N=13 também. A hipótese original
deve ser reformulada como “simetria de complemento + estado”, não “N ímpar”.

### 4.5 Estado como variável (N=5, mesmo TPM)

| Modo | 00000 | 10000 |
|---|---|---|
| sym | 0,754299 | 0 |
| parity | 0 | 0,760015 |

Isso invalida qualquer conclusão de “o anel tem φ = X” sem declarar o estado;
é o argumento para exigir múltiplos estados (pelo menos o atual e um simétrico)
no contrato do eixo `dodecatiade_IIT`.

---

## 5. Probes offline N=10 e N=12 (UPPER_BOUND, 600 s, padrão vs 6–8 workers)

### 5.1 Método

Substrato sintético: anel `self` com ε = 0,1, estado `00…0`, `IIT_4_0_2026`.
Matriz: N ∈ {10, 12} (e N=11/13 como ancoragens), `mip_search` ∈
{EXACT, UPPER_BOUND}, workers ∈ {1, 6, 8}, `COMPUTE` ∈ {sia, full}.
Orçamento: 600 s de parede por execução; timeout captura métricas parciais
(RSS, elapsed) e marca `timeout_hit`. `big_phi_upper_bound(N, "GENERAL")` é
reportado como teto teórico (para N=10/13 retornou `inf`, ou seja, não
informativo sob as hipóteses do bound).

### 5.2 Resultados — SIA (compute="sia")

| N | MIP | Workers | φₛ | ii(s) | marg. C/E | tied | pscore | wall (s) | RSS (MB) | status |
|---|---|---|---|---|---|---|---|---|---|---|
| 10 | UPPER_BOUND | 1 | 0,591356 | 1,520031 | 2,75106 / 2,75106 | partition | 0,011827 | 0,354 | 60,1 | ok |
| 10 | UPPER_BOUND | 6 | 0,591356 | 1,520031 | idem | partition | 0,011827 | 0,348 | 60,3 | ok |
| 10 | UPPER_BOUND | 8 | 0,591356 | 1,520031 | idem | partition | 0,011827 | 0,348 | 60,8 | ok |
| 10 | EXACT | 1 | 0,591356 | 1,520031 | idem | partition | 0,011827 | 0,379 | 60,5 | ok |
| 10 | EXACT | 8 | 0,591356 | 1,520031 | idem | partition | 0,011827 | 0,343 | 60,2 | ok |
| 11 | UPPER_BOUND | 1 | 0,532221 | 1,672034 | 2,712497 / 2,712497 | partition | 0,008870 | 1,16 | 97,0 | ok |
| 12 | UPPER_BOUND | 1 | — | — | — | — | — | 590,00 (timeout) | — | **timeout 590 s** |
| 12 | UPPER_BOUND | 6 | — | — | — | — | — | 600,06 (timeout, run anterior) | — | **timeout 600 s** |
| 12 | UPPER_BOUND | 8 | — | — | — | — | — | 590,00 (timeout) | — | **timeout 590 s** |
| 12 | EXACT | 8 | — | — | — | — | — | 320,00 (timeout) | — | **timeout 320 s** |
| 12 | UPPER_BOUND/sym | 8 | — | — | — | — | — | 320,00 (timeout) | — | **timeout 320 s** |
| 13 | UPPER_BOUND | 1 | 0,431099 | 1,976040 | 2,580322 / 2,580322 | partition | 0,005132 | 9,08 | 108,0 | ok |
| 13 | UPPER_BOUND | 6 | 0,431099 | 1,976040 | idem | partition | 0,005132 | 10,04 | 106,5 | ok |
| 19 | UPPER_BOUND | 1/6 | — | — | — | — | — | — | — | **erro hard** (524.288 > 262.144) |

Notas:

- N=10: EXACT e UPPER_BOUND dão φₛ idêntico (0,591356) — o problema não é a
  exatidão da busca nesse tamanho, e a escolha de `mip_search` não muda o
  resultado. Os tempos N=10 desta rodada são 0,354/0,348/0,348 s (w1/6/8);
  o run anterior de 0,51/0,41 s não é reproduzido neste ambiente (carga/
  versão), então a nova medição prevalece. O CES completo N=10 com w6/w8
  estourou 320 s (`rc=124`), sem JSON; o run anterior registrou >600 s.
- N=12: penhasco. Timeout com 1 worker (590 s nesta rodada; 601 s no run
  anterior), 6 workers (600 s), 8 workers (590 s), e EXACT/sym w8 (320 s).
  Testes curtos (150 s) também falharam para EXACT w1, UPPER_BOUND w1/w6 e
  para o estado `100000000000`. No modo `sym`, N=12 UPPER_BOUND w1 atingiu
  155,4 s com 3,9 GB de RSS pico antes do timeout — ou seja, o custo é de
  memória/tempo, não um erro de TPM. A não-monotonia (N=11 1,16 s → N=12
  >600 s → N=13 9,08 s) é um achado, não ruído; a hipótese mais provável é
  explosão de ties/partições no caso par simétrico, mas não foi fechada por
  profile. N=12 com 6–8 workers **não** recuperou o tempo. (O modo `jump` não
  foi conclusivo: o harness de teste não implementava essa fórmula e falhou
  com `UnboundLocalError` antes de PyPhi.)
- N=13: 9–10 s, φₛ > 0, estável entre w1 e w6 (overhead de paralelização).
- N=19: erro de validade de repertório, não latência.
- `big_phi_upper_bound(N,"GENERAL")` retorna `inf` para N=10/13: o teto geral
  não é informativo nessas dimensões; não deve ser usado como “Big Φ esperado”.

### 5.3 Resultados — CES completo (`compute="full"`)

O CES completo (distinções + relações + `big_phi`) é bem mais caro que o SIA.
N=10 com UPPER_BOUND estoura os 600 s em w1, w6 e w8: `rc=124`, ~600,0–600,2 s
de parede, nenhum resultado, com partial de 2,39 GB (w1) e ~60 MB (w6/w8) de RSS
pico do processo pai (os workers podem somar memória; o partial reflete
`ru_maxrss` do processo que recebe o sinal). **CES completo não é operação
padronizada para N=10 com orçamento de 600 s** com 1, 6 ou 8 workers. O SIA é o
que fecha em segundos até N=11/N=13. Se Big Φ é obrigatório, o orçamento deve
crescer ou o recorte deve ser substrato/subset explícito (não um “N=10”
genérico).

### 5.4 Padrão vs 6–8 workers

- N≤13 em SIA: workers 6/8 **não** reduzem wall; N=10 w1 0,354 s vs w6
  0,348 s vs w8 0,348 s (a nova medição; o run anterior 0,34/0,51/0,41 não é
  reproduzido neste ambiente); N=13 w1 9,08 s vs w6 10,04 s. O ganho é
  negativo/nulo por overhead de spawn/IPC nesses tamanhos, consistente com a
  observação prévia de que paralelizar piora para N pequeno.
- CES completo N=10: w1/w6/w8 estouram o orçamento (>600 s no run anterior;
  w6/w8 >320 s nesta rodada, `rc=124`), sem resultado; a paralelização não
  torna o CES factível nesse orçamento.
- N=12: 1/6/8 workers e EXACT/sym w8 não completam em 320–590 s; a
  paralelização não contorna o gargalo.
- N=19: falha antes de paralelizar (limite de repertório).
- Implicação: para N≤13, paralelizar só vale se o gargalo for verificadamente
  paralelo por partição; o default sequencial é defensável e mais previsível.
  Para N grande, o caminho é reduzir N/recorte, não aumentar workers.

### 5.5 Custo e cadência (leitura prática)

| N | SIA (s, w1) | CES completo | Recomendação |
|---|---|---|---|
| ≤5 | <1 s (fit anterior) | viável | online/assíncrono, mas N≤5 para 1 Hz |
| 10 | 0,34 | >600 s (w1) | offline, SIA; CES com orçamento maior/subset |
| 11 | 1,16 | não medido no orçamento | offline |
| 12 | >600 (todos os testes) | não viável no orçamento | tratar à parte; evitar como caso padrão |
| 13 | 9,08 | não medido | offline, UPPER_BOUND |
| 19 | erro hard | — | inviável na configuração atual |

---

## 6. Critérios técnicos para constituir o eixo autônomo `dodecatiade_IIT`

### 6.1 Definição e contrato

`dodecatiade_IIT` é um **eixo de medição**, não um módulo de cálculo único.
Contrato mínimo:

- **Entradas:** escala (`d12|d13|d15|d27|q19`), formalismo (`IIT_3_0`,
  `IIT_4_0_2023`, `IIT_4_0_2026`), regime de TPM (`interventional` com `do()` ou
  `observational` declarado), estado(s) (múltiplos, com o estado atual explícito),
  N/cardinalidade efetiva, `mip_search` (`EXACT|UPPER_BOUND`), workers/orçamento,
  e a provenance dos dados (SQLite/CSV/semente).
- **Saídas:** um registro por (escala, formalismo, regime, estado, config) com
  `phi`, `signed_phi`, `ii`, `i_spec`, `i_diff`, margens, `tied`, partição
  (representação canônica e nº de conexões cortadas), `big_phi` (se computado),
  `sum_phi_distinctions`, `sum_phi_relations`, nº de distinções/relações,
  cobertura (com denominador e definição), tempo/RSS, status (`ok`/`timeout`/
  `error`/`null_sia` com `reasons`).
- **Invariante:** nunca emitir `phi` sem `signed_phi` e `ii(s)`; nunca emitir
  `big_phi` sem dizer se é CES completo ou limite; nunca comparar unidades
  diferentes na mesma tabela/soma.
- **Pacote de diagnóstico:** quando `phi = 0`, emitir `signed_phi`, `ii(s)`,
  `cause_phi_signed`/`effect_phi_signed`, `runner_up_phi`, `tied_selections`,
  `partition_score`, `partition_margin`, `partition` (nº de partes/cortes) e
  `reasons`; quando houver `cause_state`/`effect_state` empatado ou ii=0, o
  registro deve separar “φₛ do MIP” de “φₛ máximo no conjunto de empates”.
- **Separção de camadas:** declarar se a escala é um vetor/features (12/13/15/27/
  19 dims) ou um substrate PyPhi de nós (4/6); nunca tratar 42 features como
  42 nós. Para q19, declarar W (i5 posto 2 vs VM posto 19) e a versão do kernel.

### 6.2 Gate de admissibilidade (todas as checagens devem passar)

1. **Formalismo e versão** registrados; para 3.0, `big_phi` marcado “não
   definido” e `phi` identificado como Φ do CES.
2. **Regime de TPM** declarado: interventivo (`do`) ou observacional. Se
   observacional, o resultado não é usado para afirmação causal.
3. **Cobertura** reportada como `visitadas/total` e `transições`, com a definição
   (matriz binária vs suporte do TPM/posterior); cobertura 0 não é aceita como
   “φ = 0” sem registrar `coverage_fraction`.
4. **Estado(s):** pelo menos o estado atual e um estado de controle (simétrico/
   alternado); φ por estado, não um único número agregado.
5. **Diagnóstico de zero:** se `phi == 0`, o registro deve conter uma das
   categorias — `signed_phi < 0`, `ii == 0`, `null_sia` + `reasons`, ou
   `coverage/degenerate` — e a partição MIP quando aplicável. Se houver
   `tied_selections` ou `partition_margin = 0`, registrar `runner_up_phi`,
   `partition_score` e separar φₛ do MIP de φₛ máximo no conjunto de empates;
   um runner-up positivo não deve ser reportado como “φₛ = 0 sem estrutura”.
6. **MIP search** registrado; `UPPER_BOUND` marca `partition_margin = None`
   e não é apresentado como exato; `shortcircuit_sia` e o conjunto de empates
   são registrados explicitamente (True/False não altera φₛ, mas pode mudar a
   partição/margem).
7. **Unidade:** `bits` (3.0) vs `ibits` (4.0); `phi_star` gaussiano (nats) nunca
   misturado com φₛ/Φ.
8. **Orçamento/status:** cada execução com 600 s (ou orçamento declarado) e
   `timeout_hit`; timeout não é φ = 0.
9. **Reprocessamento:** os mesmos TPMs/sementes regeneram o registro (hash do TPM
   ou semente + parâmetros).
10. **Escala:** a cardinalidade efetiva (inclusive o caso D27 com superfície 12
    vs 27) é declarada; não se transfere φ entre escalas.
11. **Empates/capa:** se `tied_selections` contém `partition`/`cause_state`/`effect_state`
    ou ii=0, o registro deve dizer que o cap Eq. 23 foi aplicado após a seleção
    do MIP e se houve re-seleção; caso contrário, a comparação “runner-up > 0
    mas φₛ = 0” fica incompleta.
12. **Camadas/features:** a entrada deve declarar `layer = features|nodes` e
    `n_features`/`n_nodes`; q19 declara `w_version` e `rank_w`. Não usar
    “42-node” para o vetor `[D15;D27]`.
13. **Cobertura:** a definição de cobertura deve ser uma de `binary_matrix`,
    `tpm_support`, `posterior_support`, com denominador e número de transições;
    cobertura 1.0 nunca é usada como prova de irredutibilidade.

### 6.3 Esquema de dados mínimo (campos)

```json
{
  "scale": "d12|d13|d15|d27|q19",
  "formalism": "IIT_3_0|IIT_4_0_2023|IIT_4_0_2026",
  "tpm_regime": "interventional|observational",
  "n_nodes": 0,
  "state": [0],
  "mip_search": "EXACT|UPPER_BOUND",
  "workers": 1,
  "budget_s": 600,
  "phi": null,
  "signed_phi": null,
  "cause_phi_signed": null,
  "effect_phi_signed": null,
  "ii": null,
  "i_spec": {"CAUSE": null, "EFFECT": null},
  "i_diff": {"CAUSE": null, "EFFECT": null},
  "margins": {"CAUSE": null, "EFFECT": null},
  "runner_up_phi": null,
  "tied": [],
  "partition_score": null,
  "partition_margin": null,
  "partition": {"repr": "", "n_parts": 0, "connections_cut": 0},
  "big_phi": null,
  "sum_phi_distinctions": null,
  "sum_phi_relations": null,
  "n_distinctions": null,
  "n_relations": null,
  "shortcircuit_sia": true,
  "formalism_version": "2.0.0rc5.dev74+ga01f8e9e",
  "layer": "features|nodes",
  "n_features": 0,
  "n_nodes": 0,
  "w_version": null,
  "rank_w": null,
  "coverage": {"visited": 0, "total": 0, "transitions": 0, "definition": "binary_matrix|tpm_support|posterior_support"},
  "status": "ok|timeout|error|null_sia",
  "reasons": [],
  "seconds": 0,
  "peak_rss_mb": 0,
  "tpm_sha256": "..."
}
```

Regras: `phi` é `null` (não 0) quando status ≠ `ok`; `null_sia` carrega
`reasons`; `timeout` carrega elapsed/RSS parciais e `big_phi: null`.

### 6.4 Testes de regressão/CI (casos concretos)

- **T1 — sonda zero com cobertura 1.0:** DemoSpins baseline deve reproduzir
  φₛ = 0, `signed_phi < 0`, `ii > 0`, `partition_score = 0`, Big Φ = 1,554217,
  6 distinções/18 relações. Falha se o JSON não trouxer `signed_phi`/`ii`.
- **T2 — 2023 vs 2026:** nos mesmos TPMs, φₛ/Big Φ/ii devem coincidir nos
  controles (2023 não tem teto; o zero vem de `signed_phi < 0`). Qualquer
  divergência indica mudança de formalismo não declarada.
- **T3 — XOR determinístico N=3/4/5/6/7:** φₛ = 0 e `ii = 0` para todos
  (não apenas ímpares); N=4/6 são controles pares e também zero. Big Φ > 0
  onde o CES roda. Falha se algum N par retornar ii > 0; o N=7 determinístico
  também zero (SIA em ~0,94 s; full CES não completa).
- **T4 — XOR com ruído/self/parity-even:** N=5 self φₛ ≈ 0,760; N=7 self
  ≈ 0,811; N=4/6 parity ≈ 0,608/0,912; N=13 self ≈ 0,4311; N=3/5/7 noisy_sym
  0,0217/0,0362/0,0506 (ε=0,01) e 0,4560/0,7543/0,2557 (ε=0,20/0,05),
  com ii=φ e `cause_state` empatado; noisy_asym/prime_weights têm ii>φ e φ
  pequeno (N=3/5) sem tie para δ>0. Falha se a assimetria/ruído não produzir
  φₛ > 0 ou se N=13 não rodar; N=12 não deve ser usado como caso de referência.
- **T5 — dependência de estado:** N=5 sym `00000` ≠ `10000` (0,754 vs 0); o
  contrato deve exigir múltiplos estados e reprovar registros de estado único.
- **T6 — N=10/13/N=19:** N=10 SIA 0,354/0,348/0,348 s (w1/6/8) e φₛ
  0,5913564771744109; N=13 9–10 s e 0,431099; N=19 deve falhar com erro de
  limite de repertório (não com φ = 0). N=12 deve ser registrado como
  timeout/não viável no orçamento (workers 1/8 e EXACT/sym), não como φ = 0.
- **T7 — workers:** N=10 w1/6/8 devem ter φₛ idêntico e wall 0,354/0,348/
  0,348 s (sem ganho relevante); N=12 w8 não deve completar em 590 s e w6 não
  em 600 s. Qualquer “aceleração mágica” é suspeita de contaminação de
  cache/estado.
- **T8 — unidade/formalismo:** um teste de schema rejeita `big_phi` não nulo em
  3.0 e rejeita `phi_star` (nats) em campo de φₛ (ibits).

### 6.5 Regras de não-mistura

- Não somar/médias entre φₛ (ibits), Φ (ibits) e φ* gaussiano (nats).
- Não comparar φₛ de 3.0 com φₛ de 4.0 sem declarar que a grandeza é diferente
  (Φ do CES vs φₛ do sistema; 3.0 sem relações/Φ).
- Não transferir valores entre escalas D12/D13/D15/D27/Q19 nem entre corpos de
  runtime (i5 vs VM); comparar regimes, não números.
- Não tratar 42 features/q19 como 42 nós; declarar `layer = features|nodes`
  e `w_version/rank_w`; não comparar nomes/posições de casa entre i5/VM.
- Não usar “cobertura 1.0” como prova de integração, nem “φₛ = 0” como prova de
  ausência de estrutura (Big Φ pode ser grande); com empate/capa, reportar
  `runner_up_phi`, `partition_score`, `tied_selections` e a distinção entre φₛ
  do MIP e φₛ máximo no conjunto de empates.
- Não apresentar `UPPER_BOUND` como exato nem `partition_margin = None` como tie.
- Não citar φₛ sem formalismo, TPM regime, estado, cobertura e `mip_search`.

### 6.6 Critérios de aceitação do eixo (definition of done)

O eixo está constituído quando: (a) os casos T1–T8 passam em CI, com N=7
determinístico zero e N=7 noisy_sym positivo; (b) todo registro com φₛ = 0 tem
categoria diagnóstica e, se houver tie/capa, `runner_up_phi`,
`partition_score`, `tied_selections` e a separação φₛ do MIP vs φₛ máximo no
conjunto de empates; (c) todo registro tem estado, cobertura e `layer`
(features/nodes) explícitos; (d) N=10/13 completam no orçamento, N=12/N=19 são
registrados como timeout/erro, não como zero, e N=12 workers=1/8/EXACT/sym
estão documentados; (e) há um relatório por execução com hash de TPM, parâmetros
e semente; (f) a documentação separa escalas (D12/D13/D15/D27/Q19) de
formalismos, unidades e camadas (features vs nós); (g) o eixo publica
`phi_s` e o diagnóstico em formato versionado, com `signed_phi`, `ii`, margins,
ties e reasons, e não substitui o Big Φ por um escalar quando o CES for
necessário. Com isso, `dodecatiade_IIT` deixa de ser um rótulo e passa a ser
um contrato reproduzível e auditável.

---

## 7. Limitações e riscos epistêmicos

1. **TPM empírico vs interventivo:** o mesh usa TPM observacional; o probe usa
   `do()` mas com 16 amostras/estado. Nenhum dos dois substitui um mecanismo
   causal identificado; ambos medem a TPM construída/estimada.
2. **Amostragem:** 16 tentativas/estado dão resolução 1/16 e sem intervalo de
   confiança; zeros podem ser de contagem. O harness de diagnóstico usa os mesmos
   TPMs, mas não recalibra amostragem.
3. **N=12:** o penhasco foi caracterizado por tempo/status, não por profile; a
   hipótese de explosão de ties não é provada. Tratar como “não viável no
   orçamento” sem atribuir causa única.
4. **N=19:** erro de limite de repertório (262.144), não um resultado sobre φ.
5. **Big Φ completo:** N=10 w1 >600 s; resultados w6/w8 dependem do que terminar
   no fechamento. Não generalizar “CES completo é inviável” para todos os N.
6. **Escopo da Dodecatíade:** as escalas são cardinalidades/pesos no OmniMind;
   nenhum TPM “da Dodecatíade” foi instanciado no PyPhi. As sondas usam redes
   sintéticas/anéis, não as casas/setores/qubits como nós. Isso é uma limitação
   explícita, não uma equivalência.
7. **Epistemologia:** φₛ/Φ são medidas de um modelo formal sob uma TPM; não são
   medições de consciência. A literatura interna já trata a crate como reim
   implementação numérica, não evidência empírica.
8. **N=12/N=10 CES:** o penhasco N=12 foi caracterizado por tempo/status, não
   por profile; workers 1/8/EXACT/sym estouraram 320–590 s, e N=10 full CES
   estourou 320–600 s. Não atribuir causa única (ties, memória, overhead,
   carga externa); tratar como “não viável no orçamento”.
9. **Nomenclatura/camadas:** “42-node” é impreciso; 42 são features de
   `[D15;D27]`, e o substrate PyPhi tem 4/6 nós. W do i5 tem posto 2; W do VM
   full-rank 19. `dodecatiad_four_versions_canonical.md` não existe localmente,
   então a definição canônica de q19/D27 não foi auditável; só artefatos
   existentes foram usados.
10. **Versão/carga:** PyPhi 2.0.0rc5.dev74+ga01f8e9e é release dev; a máquina
    tinha load ~10 e serviços concorrentes. Tempos N=10/12 não são benchmarks
    isolados; timeouts podem ser agravados por contenção. Pinar versão e
    reexecutar em isolamento antes de qualquer promessa de estabilidade.
11. **Empates/capa e CES N=12:** a re-seleção entre empates após o cap Eq. 23
    não foi fechada; o CES completo N=12 não foi executado no orçamento (só o
    N=10 full e o N=12 SIA). Esses são limites desta rodada, não resultados.

---

## 8. Anexo — reprodutibilidade e arquivos

- Versão PyPhi: `2.0.0rc5.dev74+ga01f8e9e`.
- Sementes: probe v2 `20261222` (por config `20261222 + idx*100`), trials 16;
  bench sem aleatoriedade (TPM determinístico/ruído fixo ε=0,1).
- Orçamentos: 600 s por execução em N≥10; timeouts com `rc=124` e partial RSS.
- Arquivos: `snn_iit4_interventional_probe_v2_20261222.json`,
  `snn_probe_sia_diagnostics_20261223.jsonl`,
  `snn_probe_full_controls_20261223.json`,
  `iit_n_scaling_sia_20261223.jsonl`,
  `iit_n_prime_probe_20261223.log`, `bench_full.jsonl`.
- Comandos: seção 1.2. O diagnóstico de SIA reutiliza exatamente os TPMs do
  probe (`build_interventional_tpm`), então as tabelas 3.5.1/3.5.2 são
  comparáveis linha a linha.

**Nota final:** o achado mais acionável não é “φₛ zero” em si, e sim que a
sonda original não registra as variáveis que explicam o zero. O eixo
`dodecatiade_IIT` deve adiar qualquer número até que `signed_phi`, `ii(s)`,
partição, estado, cobertura e formalismo viajem juntos.

---

## 9. Addendum — medições 2026-12-23, comandos e evidências

Este anexo registra as medições novas desta rodada, os comandos exatos, o índice
de evidências com hashes e as perguntas abertas. Ele complementa (não substitui)
as seções 0–8. Onde o texto anterior teve números de um run diferente, a
nova medição prevalece e a divergência é explicada.

### 9.1 Medições novas

#### 9.1.1 N=10/SIA (UPPER_BOUND e EXACT), workers 1/6/8

Substrato: anel `self` com `next_i = x_{i-1} XOR x_{i+1} XOR x_i`, ruído de
inversão ε=0,1, estado `00…0`, `IIT_4_0_2026`, `compute="sia"`, `mip_search`
conforme coluna. Resultado idêntico em todos os workers/modal de busca
(φₛ=0,5913564771744109; ii=1,5200309344504992; margens
2,751060399079259/2,75106039907926; tie `partition`;
`partition_score=0,011827129543488218`; sem reasons).

| MIP | Workers | φₛ | ii(s) | marg. C/E | tie | pscore | wall (s) | CPU (s) | RSS pico (MB) |
|---|---|---|---:|---:|---|---:|---:|---:|---:|
| UPPER_BOUND | 1 | 0,5913564771744109 | 1,5200309344504992 | 2,751060399079259 / 2,75106039907926 | partition | 0,011827129543488218 | 0,354 | 0,352 | 60,1 |
| UPPER_BOUND | 6 | idem | idem | idem | partition | idem | 0,348 | 0,346 | 60,3 |
| UPPER_BOUND | 8 | idem | idem | idem | partition | idem | 0,348 | 0,346 | 60,8 |
| EXACT | 1 | 0,5913564771744109 | 1,5200309344504992 | idem | partition | idem | 0,379 | 0,377 | 60,5 |
| EXACT | 8 | idem | idem | idem | partition | idem | 0,343 | 0,341 | 60,2 |

Leitura: em N=10, o SIA é curto e o paralelismo 6/8 não muda o resultado nem
reduz o wall de forma relevante (overhead de spawn/IPC); EXACT e UPPER_BOUND
convergem. O CES completo N=10 (workers 6/8) estourou 320 s neste teste
(`rc=124`, sem JSON); o run anterior registrou >600 s. O gargalo é o
CES/relações, não o SIA.

#### 9.1.2 N=12 e CES completo no orçamento de 600 s

| Caso | MIP/compute | Workers | Resultado | Wall |
|---|---|---|---:|---:|
| N=12 `self`/ε=0,1 | UPPER_BOUND/SIA | 8 | **timeout, sem JSON** | 590 s (`rc=124`) |
| N=12 `self`/ε=0,1 | EXACT/SIA | 8 | timeout, sem JSON | 320 s (`rc=124`) |
| N=12 `sym`/ε=0,1 | UPPER_BOUND/SIA | 8 | timeout, sem JSON | 320 s (`rc=124`) |
| N=12 `self`/ε=0,1 | UPPER_BOUND/SIA | 1 | timeout, sem JSON (job de 590 s) | 590 s (`rc=124`) |
| N=10 `self`/ε=0,1 | UPPER_BOUND/FULL | 6 | timeout, sem JSON | 320 s (`rc=124`) |
| N=10 `self`/ε=0,1 | UPPER_BOUND/FULL | 8 | timeout, sem JSON | 320 s (`rc=124`) |
| N=10 `self`/ε=0,1 | EXACT/SIA | 1/8 | ok (ver 9.1.1) | 0,379/0,343 s |

O job N=12 workers=1 terminou com `EXIT=124` após 590 s, sem JSON
(`/root/.hermes/cache/scratch/n12_sia_w1.out` contém apenas `EXIT=124`). A
não-completude é registrada como timeout, não com φ=0. O run anterior
(`bench_n.py`, N=12) registrou timeout de 600 s com 1 e 6 workers; o N=11
ficou em 1,16 s e o N=13 em 9,08/10,04 s (φₛ=0,431099, ii=1,976040), o que
mostra que o penhasco é específico de N=12 nesta configuração, não uma
monotonicidade simples. N=19 falha por limite de repertório
(524.288 > 262.144), não por φ=0.

#### 9.1.3 Anéis com ruído/assimetria/primos (N=3/5/7, 2026, SIA)

Seleção de linhas com φₛ>0 (o restante do grid está em `noisy_n3.out`,
`noisy_n5.out`, `noisy_n7_focused.out`; `partition_score`/`signed_phi` são
`None` nesses registros SIA, mas `partition_margin`/`runner_up_phi` estão
preenchidos):

| N | modo | ε | φₛ | ii(s) | marg. C/E | runner-up | tied |
|---:|---|---:|---:|---:|---|---:|---|
| 3 | noisy_sym | 0,01 | 0,021695 | 0,021695 | 0 / ~2 | 1,489040 | partition, cause_state |
| 3 | noisy_sym | 0,05 | 0,109578 | 0,109578 | 0 / ~2 | 1,442366 | partition, cause_state |
| 3 | noisy_sym | 0,20 | 0,456009 | 0,456009 | 0 / ~2 | 1,226567 | partition, cause_state |
| 3 | noisy_asym | 0,01 δ=0,0 | 0,094764 | 0,242198 | 0 / ~2 | 0,193452 | partition |
| 3 | noisy_asym | 0,01 δ=0,3 | 0,087390 | 0,241788 | 0 / ~2 | 0,087751 | — |
| 3 | noisy_asym | 0,01 δ=0,7 | 0,076766 | 0,240208 | 0 / ~2 | 0,078183 | — |
| 3 | prime_weights | 0,01 | 0,006674 | 0,006674 | ~0 / ~2 | 0,209042 | — |
| 3 | prime_offsets_prob | 0,01 | 0,021695 | 0,021695 | 0 / ~2 | 0,977951 | partition |
| 5 | noisy_sym | 0,01 | 0,036158 | 0,036158 | 0 / ~4 | 0,992518 | partition, cause_state |
| 5 | noisy_sym | 0,05 | 0,182629 | 0,182629 | 0 / ~4 | 0,957179 | partition, cause_state |
| 5 | noisy_sym | 0,20 | 0,754299 | 0,760015 | 0 / ~4 | 0,754299 | partition, cause_state |
| 5 | noisy_asym | 0,01 δ=0,0 | 0,047382 | 0,100913 | 0 / ~4 | 0,048363 | partition |
| 5 | noisy_asym | 0,01 δ=0,3 | 0,021847 | 0,100817 | 0 / ~4 | 0,021904 | — |
| 5 | noisy_asym | 0,01 δ=0,7 | 0,019192 | 0,100412 | 0 / ~4 | 0,019410 | — |
| 5 | prime_weights | 0,01 | 0,001878 | 0,001878 | ~0 / ~4 | 0,052778 | — |
| 5 | prime_offsets_prob | 0,01 | 0,036158 | 0,036158 | 0 / ~4 | 0,992518 | partition, cause_state |
| 7 | noisy_sym | 0,01 | 0,050621 | 0,050621 | 0 / ~6 | 0,992242 | partition, cause_state |
| 7 | noisy_sym | 0,05 | 0,255681 | 0,255681 | 0 / ~6 | 0,950339 | partition, cause_state |

Notas: `noisy_sym`/`prime_offsets_prob` têm ii=φ (o cap Eq. 23 é o limitante);
`noisy_asym`/`prime_weights` têm ii>φ (o cap não zera, mas o φ é pequeno e a
margem de partição é ~1e-5…1e-2). O `delta` só afeta `noisy_asym`; em
`noisy_sym` é ignorado. N=7 com `noisy_asym`/`prime_weights` não completou a
grade (o job foi terminado por timeout); os N=7 reportados são só `noisy_sym`.
N=3/5 com ε=0,01/0,05/0,2 mostram φₛ crescente com o ruído, mas todos ainda
com `cause_state` empatado em `noisy_sym`/prime_offsets; o `noisy_asym`
quebra o empate de partição e dá φₛ sem tie (para δ>0), com φ menor.

#### 9.1.4 Empates/capa: MIP, cause/effect, ii, runner-up

| N/modo/estado | MIP | cause φ | effect φ | ii(s) | φₛ | runner-up | partition_margin | tied | n_ties | partition_score | cortes |
|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 3/asym_left/101 e 000 | 3 partes, 5 cortes | 2,0 | 2,0 | 0 | 0 | 1,0 | 0 | partition | 1 | 0,4 | 5 |
| 5/asym_left/10101 e 00000 | 3 partes, 5 cortes | 2,0 | 2,0 | 0 | 0 | 2,0 | 0 | partition | 1 | 0,142857 | 5 |
| 7/sym/1010101 e 0000000 | partição fine + tie cause_state | 1,0 | 2,0 | 0 | 0 | 1,0 | 0 | partition, cause_state | 2 | 0,0416667 | 24 |

Leitura: o MIP é uma partição fina com φ_c/φ_e positivos, mas ii(s)=0; o cap
Eq. 23 zera φₛ. O runner-up tem φ>0, mas a seleção/cap escolhe a partição
com ii=0. `partition_margin=0` e `tied_selections` mostram o empate. O
`shortcircuit_sia=False` não mudou φₛ/ii nos casos testados (SNN baseline e
XOR N=3/5 asym_left), então o zero não é early stop; a re-seleção entre
empates após o cap é uma pergunta aberta sobre a implementação do PyPhi 2.0 e
deve ser disclosed por um eixo autônomo. O N=7 simétrico full `analyze`
estourou 150–300 s (`rc=124`); o SIA N=7 completo em ~0,94 s.

#### 9.1.5 Determinísticos N=3/4/5/7 (resumo; detalhes no relatório anterior)

| N/modo | IIT_3_0 φ | 2023 φ / big_phi | 2026 φ / big_phi | ii(s) | cause/effect | marg. C/E |
|---|---|---|---|---:|---:|---:|---:|---|
| 3/sym | 1,875 | 1,5 / 9,5 | 0 / 7,0 | 0 | 1,5 / 3,0 | 0 / 2 |
| 4/sym | 0 (`EMPTY_CAUSE_EFFECT_STRUCTURE`) | 0,5 / 3,3333 | 0,5 / 2,6667 | 0 | 0,5 / 2,0 | 0 / 2 |
| 5/sym | 15,15625 | 1,0 / 3101,68–4135,25 | 0 / 2843,02–4135,25 | 0 | 1,0–2,0 / 2,0–3,0 | 0 / 4 |
| 7/sym (SIA) | não completou full | não completou full | 0 / — | 0 | 1,0 / 2,0 | 0 / 6 |

N=6/sym: full `analyze` não completou (timeout); a classe determinística tem
ii(s)=0 e φₛ=0; N=4 é o controle par de referência. N=7/sym full completou
apenas com SIA (0,94 s), não com CES.

#### 9.1.6 Mesh: diagnóstico completo (IIT_4_0_2026)

| Caso | nós | janela | cobertura | φₛ | big_phi | cause φ | effect φ | ii(s) | marg. C/E | cortes | dist. | rel. | soma φ_rel | wall |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| 4 daemons, script 64 (13:25:59) | 4 | 64 | 10/16=0,625 | 0 | 15,376798 | 0 | 0 | n/a no JSON | — | 3 | 11 | 774 | 13,218626 | 0,90 s |
| 4 daemons, script 512 (13:26:05) | 4 | 512 | 12/16=0,750 | 0 | 8,275274 | 0 | 0 | n/a no JSON | — | 3 | 12 | 805 | 5,552258 | 0,45 s |
| 4 daemons, diag 1 (snapshot posterior) | 4 | 512 | 12/16=0,750 | 0 | 22,672652 | 0 | 0 | 0,602376 | 0,585843 / 1,240903 | 3 | 13 | 2181 | 19,518445 | 0,26 s |
| 6 daemons, diag 4 | 6 | 256 | 26/64=0,406 | 0 | 0,584918 | 0,069360 | 0 | 0,010945 | 0,165690 / 0,000466 | 5 | 2 | 1 | 0,268209 | 5,65 s |

A diferença entre o script 512 (8,275274) e o diag 1 (22,672652) é drift de
dados vivos (janela 512 lida em momentos diferentes; estado 0011 vs 0110).
O mecanismo qualitativo é o mesmo: φₛ=0 com big_phi>0; 4 daemons têm as duas
direções zero e ii positivo; 6 daemons têm efeito zero, ii minúsculo e margem
de efeito quase nula. O `shortcircuit_sia=False` não alterou φₛ nos casos SNN/
XOR testados; no mesh, os zeros são consistentes com direção zero/ii, não com
early stop. Para reprodução, congelar os `state.sqlite` e registrar hashes/
timestamps; o script lê dados vivos.

#### 9.1.7 Controle `shortcircuit_sia` True/False

| Caso | shortcircuit | φₛ | ii(s) | cause/effect φ | margins | runner-up | reasons |
|---|---|---:|---:|---|---:|---:|---|
| SNN DemoSpins baseline (2026) | True | 0 | 0,191802 | 0 / 0,156932 | 0,018845 / 0,414114 | null | [] |
| SNN DemoSpins baseline | False | 0 | 0,191802 | 0 / 0,156932 | idem | null | [] |
| XOR 3/asym_left/101 | True | 0 | 0 | 2 / 2 | 3 / 3 | 1,0 | [] |
| XOR 3/asym_left/101 | False | 0 | 0 | 2 / 2 | 3 / 3 | 1,0 | [] |
| XOR 5/asym_left/10101 | True | 0 | 0 | 2 / 2 | — | 2,0 | [] |
| XOR 5/asym_left/10101 | False | 0 | 0 | 2 / 2 | — | 2,0 | [] |
| XOR 3/sym/101 | True | 0 | 0 | 1,5 / 3,0 | 0 / 2 | 1,0 | [] |
| XOR 3/sym/101 | False | 0 | 0 | 1,5 / 3,0 | 0 / 2 | 1,0 | [] |

Conclusão: o `shortcircuit_sia` não é a causa dos zeros; φₛ/ii estão estáveis.
A partição/margem pode mudar de “testemunha” para exata, mas o valor zera.

#### 9.1.8 Crate `omnimind-iit`, W(19×42) e cargo test

- `cargo test -p omnimind-iit --quiet`: 21 passed (6,43 s) + 1 passed (0,42 s)
  + 4 passed (2,14 s) + 2 passed (0,87 s); 0 failed, 0 ignored.
- Fixture `decoupled_ar1_d2`: φ*=0,003761037375521359, MI=0,8934247375762051,
  partitions_evaluated=7/7, method `brute_force`, bound `exact`.
- Teste `coupled_bidirectional_pair_gives_positive_phi_star`: φ*>0,05.
- `identity_for`: `exact` só se `brute_force` cobre todas as
  `2^(D-1)-1`; senão `upper_bound_mip_subset` ou
  `upper_bound_spectral_bisection`. `ceiling_for` compara φ* com
  `I(X_t;X_{t+1})` e sinaliza violação por regularização/amostragem.
- `project_q19` no VM: W 19×42, `sin(2π(i+1)(j+1)17/43)`, `rank=19`,
  valores singulares ~4,636809247747616 (todos iguais), L1-normaliza.
  W do i5 (`sin(2π(17i/19 + 19j/42))`) tem posto 2; distância L1 i5/VM =
  0,7576510989169802; argmax 10 vs 17; top-3 `{10,15,5}` vs `{17,16,0}`.
- `[D15;D27]` tem 42 componentses (15+27), com D12 duplicado (12) e 30
  únicos (12+3+15). O substrate PyPhi tem 4/6 nós; não é uma malha de 42 nós.

### 9.2 Comandos reproduzíveis

```bash
PY=/content/venvs/pyphi/bin/python
E=/content/omnimind-native/docs/reports_runtime/audits_20261221_22/_evidence_dodecatiad_iit
S=/root/.hermes/cache/scratch

# N=10 SIA, UPPER_BOUND/EXACT, workers 1/6/8
for w in 1 6 8; do $PY $S/n10_12_probe2.py 10 self 0.1 UPPER_BOUND sia $w 0b0; done
for w in 1 8; do $PY $S/n10_12_probe2.py 10 self 0.1 EXACT sia $w 0b0; done

# N=12 (orçamento 600 s; expectativa de timeout)
timeout 590 $PY $S/n10_12_probe2.py 12 self 0.1 UPPER_BOUND sia 8 0b0
timeout 320 $PY $S/n10_12_probe2.py 12 self 0.1 EXACT sia 8 0b0
timeout 320 $PY $S/n10_12_probe2.py 12 sym 0.1 UPPER_BOUND sia 8 0b0

# CES completo N=10 (esperado >600 s; use timeout 320 para teste curto)
timeout 320 $PY $S/n10_12_probe2.py 10 self 0.1 UPPER_BOUND full 6 0b0
timeout 320 $PY $S/n10_12_probe2.py 10 self 0.1 UPPER_BOUND full 8 0b0

# Mesh: diagnóstico completo (4/6 daemons, janela/threshold/métrica)
$PY /root/.hermes/cache/scratch/mesh_diag.py IIT_4_0_2026 daemons 4 512 adaptive auto
$PY /root/.hermes/cache/scratch/mesh_diag.py IIT_4_0_2026 daemons 6 256 adaptive auto

# XOR com ruído/assimetria/primos (N=3/5; N=7 só noisy_sym no foco)
$PY $S/xor_noisy.py 3 IIT_4_0_2026 noisy_sym,noisy_asym,prime_weights,prime_offsets_prob 0.01,0.05,0.2 0.0,0.3,0.7
$PY $S/xor_noisy.py 5 IIT_4_0_2026 noisy_sym,noisy_asym,prime_weights,prime_offsets_prob 0.01,0.05,0.2 0.0,0.3,0.7
timeout 580 $PY $S/xor_noisy.py 7 IIT_4_0_2026 noisy_sym,noisy_asym,prime_weights 0.01,0.05 0.0,0.3,0.7 0b0

# Empates/capa
$PY $S/xor_ties.py 3 asym_left IIT_4_0_2026 0b101,0b0
$PY $S/xor_ties.py 5 asym_left IIT_4_0_2026 0b10101,0b0
$PY $S/xor_ties.py 7 symmetric IIT_4_0_2026 0b1010101,0b0

# Controle shortcircuit_sia
$PY $S/shortcircuit_control.py snn DemoSpinsVagusAdapter baseline 20261222 16 IIT_4_0_2026
$PY $S/shortcircuit_control.py xor 3 asym_left 1,0,1 IIT_4_0_2026
$PY $S/shortcircuit_control.py xor 5 asym_left 1,0,1,0,1 IIT_4_0_2026
$PY $S/shortcircuit_control.py xor 3 symmetric 1,0,1 IIT_4_0_2026

# Crate e posto de W
cd /content/omnimind-native && cargo test -p omnimind-iit --quiet
$PY - <<'PY'
import numpy as np
W = np.array([[np.sin(2*np.pi*(i+1)*(j+1)*17.0/43.0) for j in range(42)] for i in range(19)])
print(W.shape, np.linalg.matrix_rank(W), np.linalg.svd(W, compute_uv=False)[-1])
PY
```

### 9.3 Índice de evidências (staging, não no repositório)

Arquivos em `docs/reports_runtime/audits_20261221_22/_evidence_dodecatiad_iit/`:

| Arquivo | Conteúdo | sha256 (prefixo completo) |
|---|---|---|
| `DemoSpinsVagusAdapter_baseline_2026.json` | probe v2 2026, baseline | `c9053e47b8caf16ae24c9d623331501dd889f97ea8bd415e64836bda55e94d7e` |
| `DemoSpinsVagusAdapter_conditioned_2026.json` | probe v2 2026, conditioned | `978f974e141d3daa18d8d9b89c288ce68509c940bdd47867fc5b61a43e5f8554` |
| `DemoSpinsVagusAdapter_habituated_2026.json` | probe v2 2026, habituated | `1e059797ea0bba351a5edc14cb43ef39bf0c0c9d6116a39b869528220f692593` |
| `DemoSpinsVagusAdapter_sensitized_sos_2026.json` | probe v2 2026, sensitized | `5280b4932d287bfa9cc91233db77dc4acf4ff716991d2ef97583bd5d4a8be349` |
| `KilomboBridgeAdapter_baseline_2026.json` | probe v2 2026, baseline | `c730aefe2173590b8729c3ba99d194ef918abd3dc97ad5a9535252cd5beac109` |
| `KilomboBridgeAdapter_conditioned_2026.json` | probe v2 2026, conditioned | `70756e659775e69be2165e2e4127770f23658ceeb63e47cf4d5fe3eeeb0a792f` |
| `KilomboBridgeAdapter_habituated_2026.json` | probe v2 2026, habituated | `decc02197fc792c05addb6ee0cb1913ae0cce3e15e7eaf6dfffec9c2520a2252` |
| `KilomboBridgeAdapter_sensitized_sos_2026.json` | probe v2 2026, sensitized | `49d46d84a445a27d9483ed0be95a7cf0ef6a0dfea5cd61b82f51a09890583ff1` |
| `mesh_diag_1.out` | 4 daemons/512, SIA completo | `a2d0beb4b1336607f1396050f720b692ea84293d87a0e1f23b1e780ebe80b059` |
| `mesh_diag_2.out` | 4 daemons/512/service_metrics | `d550d8c4049d2e46e6487affac0d7fb89e9838244c6a813e4f9e736e0b1620b1` |
| `mesh_diag_3.out` | 4 daemons/512/fixed | `ff36dd99a2705ec2ce23cb480b4c731f53b83434cf7a45cb8c495918c65a95a1` |
| `mesh_diag_4.out` | 6 daemons/256, SIA completo | `82d415105e089860a1c222bec06296695ef935d944ab86ff491444dd14556046` |
| `n10_sia_ub.jsonl` | N=10 UPPER_BOUND SIA w1/6/8 | `8cda0260dc5123ba1936ec7048533922346d2f1109d4412452a9ac572d112380` |
| `noisy_n3.out` | grid N=3 ruído/assimétrico/primos | `029ff18ebac5899d0f80d60ed52dc105530a50badf6ee65397fb4ccd73ecf4e7` |
| `noisy_n5.out` | grid N=5 ruído/assimétrico/primos | `3fc6ce3c52225b9c10697c0a39ee5a7fc6b75f6ea697a435558f436ebeff2535` |
| `noisy_n7_focused.out` | N=7 noisy_sym foco | `aafed2e749d19666af465899d72dc5a98b77a106dd5e8fbe3ff70ce85e68ab27` |
| `xor_3_symmetric.json` | N=3 simétrico detalhado | `e1917c465b469338ee4c58f3207eb01f3361d16752d5f95ab00cb37f51dd38d9` |
| `xor_4_symmetric.json` | N=4 simétrico detalhado | `3dbe98fb24cfc0cbd454cd5f54d1e4c2fb8fda84020703e9c7e774105c86dda1` |

Arquivos de apoio fora do repositório: `/root/.hermes/cache/scratch/{xor_rings.py,xor_sia.py,xor_ties.py,xor_noisy.py,shortcircuit_control.py,mesh_diag.py,n10_12_probe2.py,noisy_n7_focused.out,ties_n5.out,ties_n7.out}`. O `n12_sia_w1.out` contém apenas `EXIT=124` após o timeout de 590 s; o job N=12 workers=1 não produziu JSON.

### 9.4 Perguntas abertas e correções

1. **Re-seleção após o cap Eq. 23.** O PyPhi aplica o cap ao MIP e aos tied, mas não re-seleciona o máximo capado entre eles nos nossos casos: N=3/5 têm runner-up 1,0/2,0 e φₛ=0. Testar explicitamente a função `sia`/`_apply_ii_cap` com empates forçados e comparar a partição de maior φ capado; se o comportamento confirmar, o eixo deve reportar “φₛ do MIP” e “φₛ máximo no conjunto de empates” separadamente.
2. **N=12.** O penhasco não foi explicado por profile (ties/partições/memória). Tratar como “não viável no orçamento”; não atribuir causa única. Um perfil com `pyphi`/RSS e contagem de partições avaliadas seria o próximo passo.
3. **CES completo N=10/12.** O CES/relações não fecha em 320–600 s nesta máquina; o SIA é a operação de triagem. Se Big Φ é obrigatório, aumentar orçamento ou recortar substrato explicitamente; não usar “N=10” genérico como CES padrão.
4. **Mesh ao vivo.** Os números mudam com os `state.sqlite` vivos. Congelar cópias, registrar hashes/timestamps e, se possível, rodar `--run-root` no snapshot; sem isso, a reprodutibilidade é “mesma janela, mesmo estado do daemon”, não byte-a-byte.
5. **i5 vs VM q19.** Escolher explicitamente W (posto 2 vs 19) e versionar; não comparar nomes/posições de casa entre implementações. A distância L1 0,757651 e os top-3 diferentes mostram a sensibilidade.
6. **Documento canônico ausente.** `dodecatiad_four_versions_canonical.md` não existe localmente; a definição “canônica” de q19/D27 não é auditável. Só artefatos existentes foram auditados.
7. **“42-node mesh”.** Substituir por “42 features para q19” e “4/6 nós PyPhi”; a malha do daemon não é a projeção d12/d13/d15/d27/q19.
8. **Definição de `tpm_coverage`.** Padronizar: suporte de estados futuros amostrados (probe) vs fração de estados visitados na matriz binária alinhada (mesh) vs suporte do TPM/posterior. Reportar denominador e definição; cobertura 1,0 não é irredutibilidade.
9. **Amostragem Monte Carlo.** 16 ensaios/estado dão resolução 1/16 e sem CI; aumentar trials ou usar TPM analítico do modelo do adapter para zerar ruído de amostragem. O φ=0 por contagem zero não deve ser confundido com redutibilidade.
10. **Versão PyPhi.** `2.0.0rc5.dev74+ga01f8e9e` é release dev; pinar versão/commit e reexecutar em release estável antes de qualquer promessa de estabilidade do eixo.

### 9.5 Resumo machine-readable (trecho)

```json
{
  "date": "2026-12-23",
  "pyphi": "2.0.0rc5.dev74+ga01f8e9e",
  "n10_sia_ub": {"phi": 0.5913564771744109, "ii": 1.5200309344504992,
                "margins": [2.751060399079259, 2.75106039907926],
                "tied": ["partition"], "partition_score": 0.011827129543488218,
                "wall_s": {"w1": 0.354, "w6": 0.348, "w8": 0.348}},
  "n12": {"sia_ub_w8": "timeout 590s", "exact_w8": "timeout 320s",
          "full_n10_w6_w8": "timeout 320s", "status": "not_viable_in_budget"},
  "xor_noisy": {"n3_sym_eps0.01": 0.02169470769322755,
                "n5_sym_eps0.2": 0.7542987667986751,
                "n7_sym_eps0.01": 0.05062098461753092,
                "n3_asym_delta0.3": 0.08738997881346619},
  "ties": {"n3_asym_left": {"cause": 2.0, "effect": 2.0, "ii": 0.0,
                           "phi": 0.0, "runner_up": 1.0, "cuts": 5},
           "n5_asym_left": {"cause": 2.0, "effect": 2.0, "ii": 0.0,
                            "phi": 0.0, "runner_up": 2.0, "cuts": 5},
           "n7_sym": {"cause": 1.0, "effect": 2.0, "ii": 0.0,
                      "phi": 0.0, "runner_up": 1.0, "cuts": 24}},
  "mesh_4daemon": {"phi": 0.0, "big_phi": 22.672652478660098,
                   "ii": 0.6023759038757027, "cuts": 3,
                   "distinctions": 13, "relations": 2181},
  "mesh_6daemon": {"phi": 0.0, "big_phi": 0.5849178714526433,
                   "cause": 0.06936049734593909, "effect": 0.0,
                   "ii": 0.010944519172311833, "cuts": 5},
  "crate_tests": "21+1+4+2 passed, 0 failed",
  "q19_W_vm_rank": 19,
  "q19_W_i5_rank": 2,
  "q19_L1_distance_i5_vm": 0.7576510989169802
}
```

**Fechamento do addendum:** a rodada não muda a conclusão de que `varphi_s=0`
com `tpm_coverage=1.0` e `big_phi>0` é compatível e esperado quando uma
direção é zero ou ii(s)=0; ela refina o mecanismo (cap/empate/direção zero),
corrige a nomenclatura “42 nós” para “42 features/q19”, e mostra que N=12 é
limitado por orçamento, não por um φ=0. O eixo `dodecatiade_IIT` deve
entregar o pacote de diagnóstico, não o escalar.
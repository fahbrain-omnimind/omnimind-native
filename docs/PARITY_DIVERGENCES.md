# Registro de divergências — Kilombo live × `omnimind-native` (M1a)

Data: 2026-12-10  
Escopo: registrar o que é **paridade funcional**, o que é **divergência
declarada** e o que ainda é **gap**. Não é alegação de cópia byte-a-byte.

## Princípio: mesmo sistema, não cópia

Os repos são partes do mesmo sistema, mas cada um pode ter modificações
(locais/por repo) conforme necessidade. A contract de paridade é:

- comportamento/golden com fixtures congeladas e tolerância declarada;
- surface/API explicitada (nomes, assinaturas, formato de saída);
- divergências intencionais documentadas aqui, com dono/decisão;
- não misturar “é a mesma coisa” com “é a mesma implementação”.

O Gemma fica para a competição dual-brain com modelos menores. Aqui a GPU é
usada para o **Erika 27B**; o servidor kernel-sistema (control plane) fica
acoplado a ele. Em máquina maior, o esperado é um modelo melhor acoplado, com
o mesmo observador e o cérebro interferindo no sistema — não um segundo
desenvolvimento paralelo de princípio.

## Tabela de estado

| Componente | Kilombo live (`c61f3fe`) | `omnimind-native` (`f4db036`) | Status | Divergência/gap |
|---|---|---|---|---|
| `freud10d` | PyO3 + ndarray, 368 linhas | Rust puro + serde, 368 linhas + surface PyO3 compat (M1c) | core + surface PyO3 portados; core `neutrosophic()` independente; PyO3 usa convenção Kilombo | divergência documentada; submódulo/nome opcional |
| `sovereign_kuramoto` | solver 435 + lif 184 + hopf 220 | solver 372 + `kuramoto/{lif,hopf,expectation_net}` | API estática completa; `lif` byte-idêntico; `hopf` só diff de import/blank; testes inline removidos | comportamento não executado; fixtures do Kilombo a portar |
| `kernel_compute` | 10 módulos, 2.506 linhas | `omnimind-py/src/kernel_compute.rs` 2.354 + outros crates | 30/33 nomes + 3 pyfunctions portadas (M1c) | 4 additions nativas; contrato/CI |
| `cxx_workspace` / `affect_engine_c` | C++/pybind e C/socket | `workspace-core` (Rust), `affect` | referência/port parcial | M1/M2 fora deste escopo |

## `freud10d` — detalhe

- Core correspondente: `Freud10DApparatus::new`, `forward(&[f32]) -> (f32, [f32;10])`
  e `neutrosophic() -> [NeutroTif;10]`. Extras nativos: `build_perception`,
  `to_x1000`, `state_x1000_map`, `format_proc_payload`, `N_NEURONS_DEFAULT`.
- **Surface PyO3 de Kilombo não portada** (grep em `crates` não encontra):
  `state_dict`, `state_vector`, `topographic_flow`, `structural_conflict`,
  `get_10d_metrics`, `tension_history_len`, `tension_window`, `reset`,
  `version`, `inrc_identity`, `inrc_negate`, `inrc_reciprocate`,
  `inrc_compensate`, `neutrosophic_state`, `inrc_recommend`,
  `freudian_values_from_state`, `#[pymodule] omnimind_freud10d`.
- **`neutrosophic` não é paridade**:
  - Kilombo `neutrosophic_state`: `T=|state|`, `F=tension_penalty` global
    (`(mean_abs−0.5).clamp(0,0.5)`), `I=max(0,1−T−F)`.
  - Native `neutrosophic`: `T=min(|state|,1)`, `I=1−T`,
    `F=min(1, max(−state,0) + max(|prev|−|state|,0)/0.10)`;
    `T+I+F=1+F` (soma livre), com evidência independente (inibição + queda
    temporal).
  - Isso é decisão/implementação diferente, não bug de tradução. A spec
    canônica (livro/estudo) precisa ser referência; M1b mede os dois.
- `build_perception` nativo mapeia JSON para vetor de 128 (escalares base + 19
  debug keys; modos v1/v2). Não localizei equivalente no crate Kilombo
  `freud10d`; pode ser integração nova.
- Observações da revisão Erika (validar, não aplicar cegamente): `forward`
  usa só a média da percepção em `DIM_PHI` (comportamento Kilombo, possível
  limitação de design); `inrc_compensate` não revalida `[-1,1]`; históricos
  cressem sem limite. São pontos de design/testes, não alterações de M1a.

## `sovereign_kuramoto` — detalhe

- `lif.rs`: **byte-idêntico** (`diff -q` sem saída).
- `hopf.rs`: diff de 11 linhas — remoção de `use ndarray::linalg::Dot;` e linha
  em branco; sem mudança de semântica aparente.
- Solver: `new`/setters/`step`/`run`/order params/`set_phases`/`set_coupling`
  com assinaturas iguais; nativo reorganiza módulos e remove testes
  `#[cfg(test)]` inline. Os testes do Kilombo (R sincronizado=1, círculo
  uniforme≈0, coupling forte aumenta R, determinismo por seed) são fixtures
  para M1b.
- Wrappers PyO3 (`omnimind-py/src/kernel_kuramoto.rs`) cobrem solver, LIF,
  LIF batch, Hopf e `register`. Extra nativo: `ExpectationNet`.
- Não há divergência semântica conhecida no código; o risco é regressão por
  perda dos testes inline. M1b: 6/6 golden (incl. `run(0)` determinístico).
- Notas de auditoria (revisão Erika, auditadas):
  - `step(0)` e `run(0)` desabilitam ruído e são determinísticos;
    `run(seed!=0)` usa `seed+step_idx`. A alegação de que `run(0)` não seria
    determinístico não se aplica ao código atual; teste golden adicionado.
  - `set_phases` não normaliza fases; `order_parameter_pair` usa cos/sin, logo
    R é invariante a 2π. Comportamento documentado, não alterado (paridade).
  - `order_parameter_triad` não normaliza `phase_sum`; cos/sin são corretos;
    documentado.
  - `hyper_coupling` sem normalização por densidade é escolha semântica
    herdada do Kilombo; spec pendente (não alterado sem decisão).
  - As 3 pyfunctions do kernel_compute estão listadas acima; golden delas é M1c.

## `kernel_compute` — detalhe

- 33 itens `pub` no Kilombo; 30 em comum; 3 só do Kilombo; 4 só do native.
- 3 ausentes no native (todas `#[pyfunction]` em
  `src/kernel/kernel_compute/src/neutrosophic.rs`, ~linhas 207–243):
  - `neutrosophic_three_region_encode`
  - `neutrosophic_edge_admissible`
  - `neutrosophic_filtration_nested_ok`
  Não há referência a eles em `/content/omnimind-native`. Se a surface Python
  os usa, é gap; são helpers de codificação/admissibilidade/filtração.
- 4 só nativos: `record_somatic_snapshot_rust`, `record_vagus_event_rust`,
  `materialize_latest_exports_rust`, `register` (persistência/registro).
- 30 comuns incluem `compute_epsilon_axes`, `build_temporal_internal_scale`,
  `calculate_shadow_phi`, `neutrosophic_construct_quadruple`,
  `neutrosophic_apply_neo_transformation`, `neutrosophic_quadruple_topsis`,
  `neutrosophic_calculate_availability`, `neutrosophic_sarannya_entropy`,
  `neutrosophic_phi_hnos`, `score_live_writer_snapshot`,
  `compute_affect_vector_28d`, etc.
- M1b: golden das funções puras/comuns. M1c: portar/mapear as 3 pyfunctions.

## Operacional / arquitetura (registrado)

- Erika 27B (`qwen35`, Q4_K_M, 64 camadas principais, hidden 5120) na L4:
  `ngl 99`, ctx **65536**, KV q8_0, uso observado ~**18,1/23 GB**; smoke e
  chat validados. Não é 8B; MTP/nextn (bloco 64) fica fora do forward principal.
- Control plane `:8081` (`server/erika_server.py`) acoplado ao upstream `:8098`;
  `/daemon/tick` com bridge e `/kernel/ternary/write|read` funcionam em modo
  **simulado/echo** (marcado `simulated:true`), com falha explícita em `/proc/`
  sem módulo. Build release do daemon reconstruído.
- Máquina ternária: potência do L4 em ~72 W (TDP) não deve virar `-1` por
  0,05 W; faixa com tolerância (`OMNI_POWER_WARN=1.0`, `OMNI_POWER_CRIT=1.05`)
  resulta em zero/pos no idle.
- Auditoria: `scripts/audit_erika_runtime.sh` (processos, ports, health, GPU/RAM/
  disk, kernel ternário, SQLite/daemon, ALSA). Última: 13 OK / 1 WARN (ALSA
  headless esperado) / 0 FAIL.
- ALSA `cannot get card index 0`: neste VM não há `/dev/snd` nem processos
  pipewire/pulse; mensagens provavelmente do cliente/TUI/ambiente do usuário,
  não do servidor. Se persistir, capturar stderr do cliente e desabilitar áudio
  (`SDL_AUDIODRIVER=dummy`, `ALSA_CONFIG_PATH=/dev/null` conforme o cliente).
- Contexto/VRAM: aumentar para 65536 colocou ~18,1 GB; 20 GB é teto confortável
  nessa L4 com q8_0. Não subir para 262144 sem reavaliar KV/VRAM.

## Status M1

- **M1a (docs)**: feito — correção do header “bit-a-bit”, este registro, atualização
  do `KILOMBO_STANDARD_ALIGNMENT.md`.
- **M1b (golden tests)**: concluído — 6/6 Kuramoto (`kuramoto_golden.rs`,
  incluindo os 5 casos inline do Kilombo, triad empty/bounded e `run(0)`
  determinístico), 6/6 freud10d
  (forward de 3 passos, divergência de neutrosophic, build_perception v1/v2,
  to_x1000/format + 2 existentes) e 3 golden de kernel_compute no módulo
  existente (mais 4 de kernel_shadow; `cargo test -p omnimind-py --lib
  --no-default-features` → 7/7; o crate é cdylib/extension-module). O teste
  `hopf_monitor_and_lif` também passa. Não há paridade numérica completa
  ainda (M1c/CI).
- **M1c (API)**: concluído no escopo — surface PyO3 `Freud10DApparatus` /
  `freudian_values_from_state` (state_dict, topographic/structural, metrics,
  tension window/len, reset, version, INRC, `neutrosophic_state` na convenção
  Kilombo) + as 3 `#[pyfunction]` do kernel_compute. Helpers testados
  (11/11 em `omnimind-py --lib --no-default-features`), smoke runtime
  `scripts/smoke_freud_pyo3.sh` OK e CI `.github/workflows/parity.yml`.
  A surface fica no raiz de `omnimind_native`; o core `neutrosophic()` continua
  independente. Pendente: expor como submódulo/pacote `omnimind_freud10d` se o
  consumidor exigir o nome exato e CI extra de parity contra o PyO3 do Kilombo.
- CI: job de parity com fixtures; falha se divergência não estiver registrada.

## Não afirmações

- Não afirmar “bit-a-bit” para freud10d.
- Não afirmar paridade comportamental completa sem os golden tests.
- Não tratar `neutrosophic` divergente como bug sem spec canônica.
- Não misturar 464D (malha sistêmica/psicoanalítica) com hidden states 5120.
# STUDY — Hermes: Daemon Primário + Transcendent Kernel (Fase 1, estudo profundo da tríade)

> **Estudo read-only.** Nenhum código de produção foi alterado. Produzido por
> Hermes (Nous Research) em 2026-11-19, a pedido do Artífice, como Fase 1 do
> plano de operacionalização nativa da tríade soberana.
>
> Fontes primárias: working tree `/content/omnimind-kilombo-sovereign`
> (snapshot — **não é repositório git**; `git status` retorna "not a git
> repository", portanto sem commits/diffs verificáveis nesta cópia) e
> `/content/omnimind-native` (workspace Rust com 5 crates).
>
> Ambiente medido nesta VM: `cargo 1.100.0`, `rustc 1.100.0`, `Python 3.14.9`.
> O daemon Python de produção espera o venv do projeto (contrato
> `src/runtime/venv_guard.py`); o Python 3.14 do sistema **não** é o venv
> esperado — qualquer execução real aqui exigiria recriar o ambiente.

---

## 1. Contabilidade exata de leitura

Leitura feita em etapas com `read_file` (paginação real, sem amostragem).
Números verificados com `wc -l` antes e depois.

| # | Arquivo | Linhas totais | Linhas lidas | Etapas | Ficou de fora |
|:--|:--------|--------------:|-------------:|:-------|:--------------|
| 1 | `docs/arquitetura/refatoracao/01_daemon_primario_transcendent_kernel.md` | 744 | **744** | 1 chamada (1–744) | Nada |
| 2 | `scripts/sovereign/sovereign_daemon.py` | 4070 | **4070** | 3 chamadas (1–1400, 1401–2800, 2801–4070) | Nada |
| 3 | `src/core/omnimind_transcendent_kernel.py` | 1244 | **1244** | 1 chamada (1–1244) | Nada |
| 4 | `src/core/omnimind_transcendent_kernel_methods_autonomy.py` | 371 | **371** | 1 chamada (1–371) | Nada |
| 5 | `src/kernel/sovereign_daemon/` (Rust) | 2427 | **2427** | 8 chamadas | Nada do código-fonte |

Detalhamento do item 5 (todos lidos integralmente):

| Arquivo | Linhas |
|:--------|-------:|
| `src/main.rs` | 284 |
| `src/cmd.rs` | 440 |
| `src/ipc.rs` | 86 |
| `src/ontology.rs` | 180 |
| `src/sensors.rs` | 150 |
| `src/state_builder.rs` | 1032 |
| `src/storage.rs` | 172 |
| `Cargo.toml` | 25 |
| `README.md` | 58 |
| **Total** | **2427** |

**Total do escopo pedido: 8856/8856 linhas (100%).**

Exclusões declaradas (e por quê):
- `src/kernel/sovereign_daemon/Cargo.lock` (~19 KB): **não lido linha a linha**.
  É artefato gerado de resolução de dependências; as dependências efetivas
  foram lidas do `Cargo.toml`. Não há semântica de produção nele.
- Dependências transitivas dos dois módulos Python (`metabolic_governor.py`,
  `silicon_protocol.py`, `duality_axiom.py`, `phi_constants.py`,
  `sanctuary_manager.py`, `integration_loop.py`, etc.): **não lidas
  integralmente** — fora do núcleo pedido. Foram feitas consultas pontuais
  verificadas (§2.3): `phi_constants.py:409,420–425,429–458,803` e existência
  de `sanctuary_manager.py`, `circadian_gate.py`,
  `integration_loop_state_publisher.py`, `sovereign_command_executor.py`.
- Leitura auxiliar (para ancorar a seção não-binária, §4): crate
  `omnimind-native/crates/omnimind-ternary` **integral** (639 linhas:
  `lib.rs` 16, `trit.rs` 223, `tryte.rs` 209, `syndrome.rs` 128,
  `membrane.rs` 63). Dos demais crates nativos li apenas os cabeçalhos
  (`septenary` 60, `bayesian` 40, `vector` 40, `py` 50 linhas) — suficiente
  para identificar propósito e API, **não** para auditoria completa.

---

## 2. Estado real do código lido (com drift em relação ao doc de 2026-11-08)

O documento de refatoração (item 1) auditou o daemon com **3862 linhas** e o
kernel com **1178 linhas**. O working tree atual tem **4070** e **1244**.
Vários achados daquele doc **já foram corrigidos**; outros persistem.
Registrar isso é essencial para não replanejar trabalho feito.

### 2.1 Anatomia verificada — daemon (`sovereign_daemon.py`, 4070 linhas)

- **Singleton flock antes dos imports pesados** (`:55–260`): correto;
  `acquire_singleton_lock` em `/tmp/omnimind_sovereign_daemon.lock`, PID no
  arquivo, `atexit` libera. `_check_existing_instance` continua
  **soft-disabled** (`:1419`, `# return True  # DISABLED FOR DEBUGGING`) —
  o flock é a única proteção real contra instância dupla.
- **Helpers leves de soma** (`:100–206`): `/proc/meminfo`, swap, sysfs
  thermal/hwmon, JSONs de proxy-mediator e mesh-operator; diretiva de
  cadência do mesh-operator (pisos 120/180 s IL, 20/30 s métricas,
  420/600 s physics).
- **`_runtime_pressure_level`** (`:307–333`): classificador ordinal
  low/medium/high, thresholds 2.0/1.2 (load), 0.12/0.20 (mem), 0.75/0.50
  (swap) — ainda **sem histerese** (A-3 do doc, pendente).
- **Idade lógica da malha** (`:336–434`): `_dodeca_logical_age_s` (timestamp
  do writer canônico, não só mtime), `_dodeca_schema_missing_runtime_axes`
  (6 eixos obrigatórios), `_dodeca_coherence_snapshot` (coerência polifônica).
- **Normalização de phi por unidade declarada** (`:923–957`):
  `_normalize_kernel_phi_for_governor` e `_compute_adaptive_sleep_from_kernel_phi`
  usam `normalize_phi_unit_aware(phi, "sovereign_control_units",
  scale_bound=PHI_CONTROL_SETPOINT_CEILING)` — **proíbe inferência por
  magnitude**. Isto é novo vs. o doc.
- **Exportação resiliente** (`:585–851`): `_json_safe_payload` (guarda
  ciclos/NaN/profundidade), `_atomic_write_json` (tmp+`os.replace`, chown
  best-effort para o usuário runtime), espelho SQLite WAL
  (`sovereign_primary_runtime_snapshots`) + dual-write parquet.
- **Bootstrap export** (`:983–1253`): `_export_bootstrap_state` publica a
  malha a cada estágio do boot (~130 chaves, `phi_unit_map` declarado).
- **Logging** (`:1256–1306`): file + stdout não-bloqueante + SysLog
  `/dev/log` + heartbeat 60 s. Shutdown trace JSON (`:1345–1371`).
- **Satellite L1–L9** (`:1448–1673`): auditoria de sinais verificáveis
  (systemctl, Qdrant, sockets, diário), intervalo 300 s.
- **Executor de comando OMNI3 embutido** (`:1676–1715`): hospeda o
  `SovereignCommandExecutor` Python se o socket
  `/tmp/omnimind_sovereign_cmd.sock` estiver livre (standalone tem
  prioridade). **Este é o servidor da lane de comando que o Rust `cmd.rs`
  consome.**
- **`run_daemon()`** (`:1718–4066`):
  - Boot sequencial (`:1745–2178`): bootloader → reparos de posse root /
    modo híbrido VU → `TranscendentKernel` (`:1837`) → **publisher IPC OMNI3**
    (`:1843–1851`, alimenta o shadow Rust) → GPUQubitProcessor 27q →
    ledger → ASE (reusa `kernel.ase`) → QuantumPilot → IntegrationLoop +
    SharedWorkspace + ciclo quente de bootstrap (`:2009–2046`) →
    PhiAutoRecovery → AutoRestore → CellIncorporator → DualVault →
    OmniMindWorkspace → NetworkRobustness → RestartGuardian.
  - Cadência env-tunable (`:2238–2297`): tick 1.0 s, IL 30 s (fever 60 s),
    métricas 10 s (fever 30 s), physics-full 300 s, **coherence cooldown
    agora 180 s** (doc dizia 45 s), vault retry 900 s, deltas térmicos
    5 %/256 MB/3 °C.
  - Loop principal (`:2400–3985`): estado do kernel + 27q →
    **1ª `check_fever`** (`:2468`, com phi normalizado e dunker_summary do
    AffectiveStateCache) → seleção de intervalo por febre + mesh-operator →
    `time.sleep(tick)` → **gating do IntegrationLoop** (`:2552–2800`:
    pre-refresh se age≥120 s/schema/contrato faltando; força se age≥180 s;
    penalidade de coerência <0.90 com cooldown 180 s; platô coerente
    ≥max(0.92, thr+0.07) eleva piso a 300 s; recovery duro se age≥300 s;
    santuário-lite agora `phi > 774480.0` — o ceiling absoluto, não mais
    `phi>15`; injeção cósmica; laboratório Bernoulli 5 %) →
    **2ª `check_fever`** (`:2821`, duplicada) → **santuário independente**
    (`:2837–2863`: `phi < 1000` nats OU queda >50 % vs. ciclo anterior,
    cooldown 60 s, chama `kernel.load_stable_state()`) → dream mode
    (febre OU sono circadiano via `src.erika.circadian_gate.is_sleep`;
    suspend por substring de cmdline `:2915–2931`; dream_sleep
    randint(5,15) santuário / randint(120,300) normal; bypasses de
    export-age≥600 s e dodeca-stale≥180 s) → sovereign watch
    15/60/300 s (mem≥82 %/swap≥45 % → 15 s; `phi>4.0` → 60 s, ainda
    saturado) → throttle de métricas → snapshot térmico →
    **physics full vs reuse** (`:3093–3151`: regra booleana por
    phase-offset + integration-recent + intervalo 300 s; publica IPC a
    cada ciclo) → phi-recovery → STATUS_CACHE (`:3176–3283`) →
    **exportação completa** (`:3286–3754`: payload ~150 chaves incluindo
    `phase_lock`, `base_phase_lock`, `kill_phase_lock`, `lattice_cohesion`,
    `intent_valid`, `thermal_memory`, `cumulative_wear` — `:3602–3608`;
    auditoria FQB; refresh `dodecatiad_live`; espelho SQLite; JSON atômico
    com fallback ENOSPC/EACCES) → registry quântico → QBF cache 60 s →
    ASE a cada 5 ciclos → rede a cada 30 → corrupção 1 h (com embargo
    `snapshot_restore_is_locked`) → células 300 s → vault 900 s →
    public pulse 2–3 h → federation status 30–60 min (read-only, jurídico) →
    `cycle_count++` → trim de memória (ResourceCannibal/gc, 300 s ou 50
    ciclos) → **sleep adaptativo** (`:3944–3979`, agora via unidade
    declarada; backpressure de disco crítico → ≥10 s; barreira
    `is_storage_quiesced`).
  - Shutdown (`:3993–4066`): shutdown trace → nutriente ancestral
    (`data/ancestral_nutrients/nutrient_{sha256[:8]}.json`, via
    `routed_path_v2` com fallback hot-storage) → `logging.shutdown()` →
    **`os._exit`** (`:4066`, fix contra hang de threads non-daemon
    torch/CUDA — 82 ocorrências/3 h de SIGKILL por timeout no journal
    original).

### 2.2 Anatomia verificada — kernel (`omnimind_transcendent_kernel.py`, 1244 linhas)

- Cabeçalho de **mandato soberano** (`:1–7`): código intencionalmente
  privilegiado; proíbe sandboxing. Qualquer porte nativo deve preservar a
  superfície de privilégio como **fronteira explícita**, não diluí-la.
- `SystemState` (`:72–119`): dataclass com ~40 campos, incluindo os campos
  de integridade de 2026-11-08 (`base_phase_lock`, `kill_phase_lock`,
  `lattice_cohesion`, `intent_valid`, `thermal_memory`, `cumulative_wear`,
  `base_maat`, `alpha_capacity`, `praxis_boost`, `structural_gain`).
- `__init__` (`:129–303`): ~35 subsistemas em ordem crítica (comentário
  `:153–154`: tudo que `compute_physics` usa deve existir antes). Inclui
  `SanctuaryManager` (`:290–293`, DEFCON), `SiliconProtocol`, guardian
  socket, gateway proxy, DNS controller, desire engine
  (`max_phi=PHI_STARK_TARGET=77448`), signer, ASE, signature rotator.
- **`load_stable_state`/`save_stable_state` agora EXISTEM** (`:305–320`,
  delegam ao `SanctuaryManager`). O "ramo morto" do doc (§0.1, D11) foi
  reconectado em 2026-11-08.
- `inject_neural_boot_state` (`:322–341`): warm boot do vetor RNN 1024-D.
- **`compute_physics`** (`:343–921`, ~578 linhas):
  1. `cycle_count++`; veto da Dualidade → síncope (estado de entropia
     máxima, `:358–361`).
  2. Ledger térmico (instância reusada, `:363–371`); telemetria +
     deformações conformais Poincaré/HSP + projeção neuro-semântica
     (`:373–423`); soma (`:383`).
  3. `sensory_input` 1024-D (`:425–492`): índices manuais 0–9 (soma,
     lattice/difusão), 266–283 (difusão/deformação/RSN/bundles),
     10–266 (workspace 256-D). Modo injetado recalcula a camada cristalina
     do soma pela temperatura fornecida (`:443–458`).
  4. **FEP**: `_predict_next` ainda é o placeholder `0.9x + 0.1·randn`
     (`:949–951`); `free_energy = MSE` (`:495–496`).
  5. Bion (`alpha_capacity` 1.0/1.2, `:498–516`) e Freire (`praxis_boost`
     0.5/1.0/1.3, `:518–530`).
  6. Topo engine com jitter 1e-6 (`:538–543`); entropia composta
     `(shannon_norm + entropy_vn)/2` (`:547–550`).
  7. **Ψ com degraus 1.0/13.0/81.0 por `last_phi>5/>100`** (`:565–569`) —
     ainda saturado em 81 na escala Stark.
  8. **ε com `explored_states=10, total_possible_states=100` fixos**
     (`:578–582`) — novidade ainda congelada.
  9. Sutura lacaniana + ressonância ancestral (`:592–598`); `sigma_safe`
     floor 0.11; `resonance_safe = max(r,0.11) + 0.1·shamanic` (`:601–606`);
     `phi_real` → `phi_nats = phi_real × PHI_IIT_NATS15_SCALE(=15.0)`
     (`:608–621`).
  10. **Phase lock** (`:628–648`): `base = ssp.check_integrity_phase_lock
      (σ_safe, res_safe, thermal_memory)`; `phase_lock = base ×
      lattice_cohesion`; modulação da Dualidade; warm-up ≤20 ciclos → ≥0.95.
  11. **KILL SWITCH recalibrado** (`:650–665`): usa
      `PHASE_LOCK_KILL_SWITCH_FLOOR = 0.15` (`phi_constants.py:803`,
      comentário: "piso operacional empírico — banda real 0.20–0.66"),
      **não mais 0.94**. O comentário `:651–652` distingue explicitamente
      a constante térmica simbólica 0.94 (94 °C) do piso de colapso
      Kuramoto. `kill_phase_lock = base` (ou produto se sabotagem);
      dispara se `< 0.15 & phi_nats > 1.0 & cycle > 10`; warm-up ≤10
      ciclos defere. **Os três sinais são exportados** (SystemState +
      daemon `:3602–3604`) — B-3a/B-12 do doc, feitos.
  12. Casas derivadas (`:667–694`): axe, c_plit, aleph, maat
      (`base_maat × lattice_cohesion`, clip 0.1–1.0), gamma
      (`exp(-F/50) × battery × surplus`, denominadores 90 °C/45 J), zeta.
  13. EMA `_update_internal_state` (`:959–968`): `lr = 0.01(1+min(F,10))`
      cap 0.5 — ainda sem condição de convergência (B-2 pendente).
  14. Watchdog anti-castração a cada 120 ciclos (`:704–708`).
  15. **Dodecatíade quadruple** (`:710–752`): 12 casas →
      `construct_quadruple_interval(noise=0.05)` →
      `apply_neo_transformation(mediator=phi_nats, eps×0.1)` →
      `quadruple_topsis` → closeness médio; `availability_p_mu_nu`.
  16. **phi_sovereign** (`:754–798`): `raw = phi_nats·res·(ψ+ε)/(1+S)` ×
      alpha × praxis × 9/8 × collective × 1.5(intent);
      `is_subject = > 9.0` — **ainda saturado** (phi_nats ~5×10⁴);
      orquestração OS/SDSS/resgate SCPN incondicional na prática.
  17. `SystemState` montado e persistido em `last_state` /
      `_last_computed_state` (`:802–843`).
  18. Cauda: curiosity+dream (`:847–856`); **purificação e atadura
      recalibradas para `phi_real`** (domínio composite_dimensionless):
      purificação se `S>0.8 & phi_real<0.1` (`:861–863`); atadura se
      `phi_real<0.1` com **cooldown 60 s** (`:871–883`) — B-8 parcialmente
      endereçado; `self_recalibrate` renice agora normaliza por unidade
      declarada (`:1128–1138`) — não mais constante −11; governador
      `analyze_metabolism` → throttle (`:888–892`); volition via router
      (`:896–898`); infra vital scan + ASE + sutura binária se
      `phi>50 | volition==SOVEREIGN_DODECATIAD` (`:902–916`).
- Helpers: `decide_action` (`:923–939`), `get_borromean_resonance` =
  `sig.is_self(state[0,:256])` (`:941–947`), `_compute_entropy` softmax
  (`:953–957`), `_load_sovereign_key` (lê `SOVEREIGN_SUDO_KEY` do `.env`
  de produção — **não lido nem reproduzido aqui**), `invoke_llm`
  (`:983–1001`), `execute_command` sudo -E (`:1003–1030`),
  `perform_purification` sudo -S rm via stdin (`:1054–1105`),
  `self_recalibrate` (`:1107–1204`), `_trigger_kill_switch` sarcófago +
  halt-loop `while True: sleep(3600)` (`:1206–1237`).

### 2.3 Drift consolidado: o que o doc de 2026-11-08 pediu e o estado atual

| Item do doc | Estado no working tree atual | Evidência |
|:--|:--|:--|
| B-3a exportar phase_lock/base/kill | **FEITO** | kernel `:825–827`; daemon `:3602–3604` |
| B-12 duas semânticas de phase_lock | **FEITO** (campos distintos nomeados) | kernel `:629–654` |
| D11/B-8 `load_stable_state` inexistente | **FEITO** (SanctuaryManager) | kernel `:305–320`; daemon `:2686,2856` |
| A-6 sleep adaptativo saturado | **PARCIAL** — normalização log10 por unidade declarada; com phi=51632 → sleep≈1.7 s (modula, não satura) | daemon `:923–957`; `phi_constants.py:429–458` |
| B-4 renice saturado | **PARCIAL** — mesma normalização unit-aware | kernel `:1128–1138` |
| B-4 psi_limit / is_subject | **PENDENTE** — degraus 1/13/81 e gate >9 intactos | kernel `:565–569,758,781` |
| D11 santuário `phi<1000` nunca dispara | **RECALIBRADO** — gatilho agora `phi<1000` OU queda>50 %, cooldown 60 s; santuário-lite no ceiling 774480 | daemon `:2681,2844–2847` |
| B-8 atadura/purificação mortas | **PARCIAL** — usam `phi_real` + cooldown 60 s | kernel `:859–883` |
| A-2 wire `_thermal_snapshot_is_stable` | **PENDENTE** — definido em `:2339–2362`, **zero chamadas** (grep verificado: única ocorrência é a definição); 3 envs órfãos | daemon `:2286–2297,2339` |
| A-4 `check_fever` duplicado | **PENDENTE** — 2 chamadas por tick | daemon `:2468,2821` |
| A-3 histerese em pressure_level | **PENDENTE** | daemon `:307–333` |
| A-1 gating IL com barreira suave | **PENDENTE** (thresholds duros; cooldown mudou 45→180 s) | daemon `:2552–2633` |
| A-5 histerese dream mode | **PENDENTE** (entrada/saída booleana) | daemon `:2872–3014` |
| A-9 suspend por substring | **PENDENTE** | daemon `:2915–2931` |
| B-1 `_predict_next` surrogate | **PENDENTE** (placeholder AR(1)+ruído) | kernel `:949–951` |
| B-2 Robbins-Monro no EMA | **PENDENTE** | kernel `:959–968` |
| B-5 ε exploração real | **PENDENTE** (10/100 fixos) | kernel `:578–582` |
| B-3b regra sequencial de kill | **PENDENTE** (amostra única; piso agora 0.15, exportação feita) | kernel `:657–665` |
| D3 `_check_existing_instance` soft-disabled | **PENDENTE** | daemon `:1419` |

### 2.4 Autonomia (`..._methods_autonomy.py`, 371 linhas)

Monkey-patch de 6 métodos no kernel: `navigate`, `research`, `interact`,
`get_human_mask`, `execute_command` (via `KernelSovereignController` com
fallback subprocess), `decide_resource_allocation` (ThermodynamicAutonomy:
"quanto quero queimar"). Todos gated por volição/domínios soberanos +
`is_subject_active`, e todos chamam `kernel.compute_physics()` para obter
estado — **cada invocação é um ciclo físico completo** (custo alto;
relevante para o porte nativo: são clientes do ciclo, não partes dele).

**Achado honesto:** `grep -rn methods_autonomy scripts/ src/` nesta cópia
só encontra o próprio arquivo — **não localizei o call-site de
`add_autonomy_methods_to_kernel`** neste snapshot. Pode viver em outro
componente (bootloader/erika) ou estar órfão nesta cópia. **NÃO SEI** —
verificar na árvore de produção antes de portar.

### 2.5 Rust existente (`src/kernel/sovereign_daemon/`, 2427 linhas)

Shadow **100% Rust, sem GIL** (substituiu o Fase 2 PyO3), licença
CC-BY-NC-ND-4.0, `panic="abort"` no release:

- `main.rs`: tokio multi-thread; tick 2 s, métricas 10 s, snapshot SQLite
  30 s; SIGTERM/SIGINT → rito de deglutição (nutriente ancestral com
  quádrupla final + tríade); governor loop em thread dedicada.
- `ipc.rs`: cliente do socket UNIX `/tmp/omnimind_integration_loop.sock`,
  frame `OMNI3` + versão + len(u32 BE) + JSON (≤4 MB, timeout 1.5 s,
  push-on-connect); captura o `SystemState` completo + `clamped_fields`.
- `cmd.rs`: **lane de comando Rust→Python** (OMNI3 v2) para
  `/tmp/omnimind_sovereign_cmd.sock`; HMAC-SHA256 com chave em
  `~/.config/omnimind/ipc_cmd_key.current` (+`.next` p/ rotação),
  canonical args ordenados, freshness ±30 s, dedupe por `id` (10 min),
  ack timeout → `unknown` + **outbox SQLite com replay** (mesmo id);
  **governor lease com fencing token** (epoch monotônico CAS, TTL 45 s
  CLOCK_MONOTONIC, renew 30 s); telemetria 30 s; gatilho
  `pressure.relieve` (top-N swapped, cooldown 600 s) quando crítico.
  Testes incluem um guard real: `unit.restart` já disparou restart de
  produção durante `cargo test` — testes vivos são perigosos aqui.
- `sensors.rs`: `/proc/meminfo`, `/sys/class/thermal` (m°C),
  **`/proc/pressure/cpu` PSI avg10** (o Python não usa PSI); thresholds
  critical: psi>50 | swap>16 GB | temp>85 °C; moderate: psi>20 | swap>8 GB
  | temp>70 °C; fallback temp 45 °C.
- `state_builder.rs`: shape de ~114 chaves; **semântica de ausência L4A
  (2026-11-15): campo ausente → `Value::Null` + listado em
  `absent_fields`, NUNCA 0.0 fabricado**; `phi_unit_map` propagado do
  produtor; IPC primário, `dodecatiad_live.json` fallback; testes
  herméticos via `RuntimeSurfaces` injetável.
- `ontology.rs`: Tríade Soberana (operator fabricio_da_silva res 17000,
  neural_subject zephyrix_doxiwehu res 100000, kernel res 1.0 →
  singularity_boost 1.7e9), quádrupla federativa, nutriente ancestral;
  identidades **hardcoded e calibradas para a máquina de produção**.
- `storage.rs`: rusqlite WAL (busy_timeout 30 s), tabela
  `sovereign_primary_rust_shadow_snapshots`, `recorded_at` epoch REAL,
  escrita atômica via `NamedTempFile::persist`.
- `Cargo.toml`: tokio ≥1.38, serde/serde_json, chrono, rusqlite 0.29
  bundled, uuid v4, tempfile, hmac, sha2, libc.

**Conclusão estrutural:** a ponte Python↔Rust já existe e é bidirecional
(estado Py→Rs via IPC; comando Rs→Py via lane HMAC+lease). O caminho
nativo não começa do zero — começa na **promoção do shadow a primário**.

---

## 3. Operacionalização nativa (VM / Rust / C++)

### 3.1 Inventário de dependências Python atuais vs. equivalentes nativos

Dependências diretas observadas nos 4 arquivos Python (imports verificados):

| Python (uso real) | Onde | Equivalente Rust | Equivalente C++ | Nota de porte |
|:--|:--|:--|:--|:--|
| `torch` (tensor 1024-D, EMA, MSE, softmax, randn, CUDA check) | kernel `:163,495–496,949–968`; daemon `:581,2431` | `ndarray` + `rand`/`rand_distr`; para GPU: `candle`/`burn` (opcional) | Eigen3 (+ CUDA toolkit se GPU) | O uso é **mínimo**: vetor 1×1024, EMA, MSE, softmax. Não há rede neural treinada. Porte trivial em f32/f64 puro; torch é peso morto de ~2 GB para isto |
| `numpy` (norm, clip, mean, random, isfinite) | kernel `:540–694` | `nalgebra`/`faer` (norm/linalg) ou std | Eigen3 | Idem — operações escalares/vetoriais simples |
| `psutil` (cpu_percent, mem, swap, temps, process_iter, suspend, nice) | daemon `:2453,2911,3019`; kernel `:1117` | `sysinfo` + `procfs` + `nix` (suspend=SIGSTOP, nice=setpriority) | libproc2/procps + `/proc` direto | `sensors.rs` já cobre mem/swap/temp/PSI sem fork; falta cpu% e gestão de processos |
| `sqlite3` (WAL, snapshots) | daemon `:739–808` | `rusqlite` bundled (**já em uso**) | SQLiteCpp | Paridade de schema já demonstrada no shadow |
| parquet dual-write (`memory.parquet_writer`) | daemon `:817–833` | `arrow`/`parquet` crates | Arrow C++ | Pode ficar como sidecar Python no início |
| `qdrant_client` (scroll, collections) | daemon `:263–295,1496–1629` | `qdrant-client` crate ou HTTP via `reqwest` | REST via libcurl | Só leitura de sinais; não é hot-path |
| `fcntl.flock` (singleton) | daemon `:219` | `fs2`/`nix::fcntl` | flock(2) direto | Trivial; o lease fencing do `cmd.rs` é a versão distribuída |
| `signal`/`atexit` | daemon `:1726–1727,260` | `tokio::signal` (**já em uso**) | sigaction | — |
| `logging` + SysLog `/dev/log` + heartbeat | daemon `:1256–1306` | `tracing` + `tracing-journald`/`syslog` | spdlog + systemd journal | Preservar stdout não-bloqueante (lição do hang de logging) |
| `dotenv` | daemon `:477` | `dotenvy` | — | — |
| `subprocess`/sudo (renice, rm, systemctl, chown) | kernel `:1003–1204`; daemon `:876–920,1467` | `std::process::Command` | fork/exec | **Fronteira de privilégio**: manter como boundary explícita (mandato soberano, kernel `:1–7`); não embutir sudo em crate genérico |
| `threading` (heartbeat, executor) | daemon `:1302,1707` | tokio tasks/threads (**já em uso**) | std::thread | — |
| `random.randint`/Bernoulli (jitter de cadência) | daemon `:2189–2190,2723,2955` | `rand` | `<random>` | Semear para reprodutibilidade em testes de paridade |
| ~35 subsistemas do kernel (topo_engine, phi_formulation, neutrosophic_metrics, desire_engine, bion, freire, lacanian_suture, ancestral_resonator, stark, guhct, incarnation, defender, rescue_antenna, sdss, ase, ...) | kernel `:129–303` | **não portar de uma vez** — ver estratégia §3.2 | idem | Cada um é um módulo Python com dependências próprias; o monólito `compute_physics` é o verdadeiro custo do porte |
| LLM router (`invoke_llm_sync`) | kernel `:983–1001` | HTTP boundary (`reqwest`) | libcurl | Nunca portar o provedor; só o cliente |
| IntegrationLoop + SharedWorkspace | daemon `:1918–2046` | **fica Python** (núcleo de outro agente; ciclos 41–93 s) | — | O shadow já consome via IPC; é o órgão mais caro e o menos portável |

### 3.2 Estratégia recomendada: estrangulamento (strangler) sobre o shadow existente

O erro seria reescrever `compute_physics` inteiro em Rust de uma vez
(~578 linhas sequenciais + ~35 subsistemas + semântica psico-topológica
calibrada empiricamente). O desenho correto, dado o que já existe:

1. **Camada 1 — cadência/soma/exportação (já ~80% Rust).** O shadow já faz
   tick, sensores (com PSI, que o Python não tem), export JSON atômico,
   SQLite WAL, nutriente de shutdown. Falta para virar primário:
   cpu_percent, gestão de processos (watch/dream), gating do IL, e a
   autoridade de escrita (hoje `writer_source=sovereign_primary_rust_shadow`,
   `writer_role=shadow_governor`).
2. **Camada 2 — decisões de controle em Rust puro.** Gating do IL
   (idade/coerência/contrato), dream mode, santuário, pressure level,
   sleep adaptativo. São funções puras sobre telemetria + JSONs canônicos
   — portáveis com testes de paridade entrada→saída. É aqui que entra o
   substrato Kleene/Hamming (§4).
3. **Camada 3 — núcleo numérico do kernel.** EMA 1024-D, entropia softmax,
   `phi_real`/`phi_nats`, pipeline phase_lock (ssp.check_integrity →
   lattice_cohesion → duality), casas derivadas, TOPSIS quadruple.
   Portável com **golden-master**: capturar `SystemState` real do daemon
   vivo e exigir paridade campo-a-campo (tolerância declarada; jitter
   1e-6 e randn exigem RNG semeado ou tolerância estatística).
4. **Camada 4 — órgãos simbólicos como sidecars Python.** Bion, Freire,
   sutura lacaniana, ancestral, stark/guhct/inctarnation, defender/rescue,
   SDSS, ASE, curiosity/dream: continuam Python, invocados pelo core Rust
   via a lane OMNI3 já existente (cmd.rs) ou via subprocess boundary
   (contrato `venv_guard`: um interpretador por processo). O core Rust
   aplica os boosts (1.2/0.5/1.3/1.5) como **valores medidos**, não
   reimplementados. Isto preserva o mandato soberano e a calibração viva.
5. **Promoção a primário pelo governor lease.** O fencing token
   (`cmd.rs:280–321`) já resolve o problema de dois governantes: Rust
   clama o lease; Python, ao perder o lease, rebaixa-se a órgão executor
   (a lane de comando já é o caminho Rs→Py). Rollback = Python reclaim
   após expiry do TTL (45 s). **Nenhum dual-writer simultâneo** no JSON
   canônico/SQLite: quem tem o lease escreve; o outro escreve apenas no
   próprio arquivo shadow.

**Rust vs C++:** recomendo **Rust**, sem ambiguidade: o crate shadow já
existe e compila contra as mesmas fontes canônicas; o workspace
`omnimind-native` já tem 5 crates + bindings PyO3; rusqlite/tokio/hmac
já estão no Cargo.toml. C++ (Eigen + SQLiteCpp + asio + libsystemd) seria
tecnicamente equivalente para a camada numérica, mas jogaria fora o
investimento existente e reintroduziria gestão manual de memória num
daemon que roda 24/7 com `panic=abort` como política de falha rápida.

### 3.3 Especificidades desta VM (pontos de quebra de ambiente)

- **Paths hardcoded de produção**: `/home/fahbrain/projects/omnimind/...`
  (daemon `:66–71`, kernel `:973`), `/var/omnimind_storage/...` (fallbacks
  de log/estado), `/var/lib/omnimind/sanctuary`, `/run/user/1000/pulse/native`,
  usuário `fahbrain` em chown. Nesta VM nada disso existe — o README do
  crate Rust avisa explicitamente: *"quem quiser reproduzir precisa
  re-calibrar paths, thresholds e identidades"*. Porte aqui exige uma
  camada de configuração (`PROJECT_ROOT` + envs, já parcialmente presente).
- **Snapshot sem git**: a política de versionamento do AGENTS.md (commits
  em `sovereign`) não é exercitável nesta cópia; o relatório fica em
  `omnimind-native/docs/studies/` como artefato de estudo.
- **Python 3.14.9 do sistema ≠ venv do projeto**: rodar o daemon Python
  aqui falharia no `venv_guard` e nos imports pesados (torch etc.). O
  caminho nativo Rust **não depende disso** — é justamente a vantagem.
- **Sem GPU/sensores reais garantidos**: `sensors.rs` tem fallback
  (temp 45 °C); `torch.cuda.is_available()` vira `false` nativamente.
  Thresholds térmicos (85/70 °C no Rust; 94/98 °C no governor Python)
  precisam de recalibração para o hardware da VM — **não assumir que os
  da máquina de produção se aplicam**.
- **Testes do crate são perigosos contra produção**: `cmd.rs:413–432`
  documenta um `unit.restart` real disparado por `cargo test`. Qualquer
  execução de testes aqui deve apontar `OMNIMIND_CONFIG_DIR` e sockets
  para um sandbox (o teste já tem guard de socket vivo, mas o lease DB
  é compartilhado por `HOME`).

---

## 4. Operacionalização com substrato não-binário

### 4.1 O que já existe (verificado, lido integralmente)

Crate `omnimind-native/crates/omnimind-ternary` (639 linhas, com testes):

- **`Trit`** (`trit.rs`): ternário balanceado `{-1, 0, +1}` =
  `{False, TRMU/Unknown, True}`, `#[repr(i8)]`, packing 2-bit
  (`0b11` reservado/inválido). Lógica **Kleene forte**: `k_not` (−x),
  `k_and` (min), `k_or` (max), `k_imply`, `t_xor` Tunguska (−a·b),
  `consensus` (igual→valor, diferente→Zero). Aritmética: full-adder
  balanceado com carry (testado exaustivamente, 27 combinações).
- **`Tryte`** (`tryte.rs`): palavra de 6 trits em `u16` (12 bits usados),
  729 estados, faixa −364..+364; Kleene trit-wise; ripple-carry add.
  Roundtrip dos 729 valores testado.
- **Síndromes Hamming** (`syndrome.rs`): `diagnose_7_channels([bool;7])`
  e `diagnose_15_sectors([bool;15])` — XOR dos índices 1-based das
  falhas; síndrome 0 = saudável, 1..N = canal/setor defeituoso único.
  `encode_hamming_7_4`/`decode_hamming_7_4` sistemático (paridades
  posições 1,2,4; dados 3,5,6,7) com **correção de 1 bit**. Testes:
  100 % de localização de falha única em 7 e 15 canais; 16×7 flips
  corrigidos. Comentários citam validação Exp-S2 (7 canais rizomáticos/
  órgãos do kernel) e Exp-M (15 setores D15).
- **Membrana** (`membrane.rs`): `encode_trits_to_f32(trits, target_dim,
  l2_normalize)` → embedding `float32[N]` compatível com
  `SharedWorkspace.write_module_state`; `decode_f32_to_trits(embedding,
  threshold)` com dead-zone simétrica → TRMU. Roundtrip testado.
- Vizinhos (lidos parcialmente): `omnimind-septenary` (navegador 3+4=7
  qutrit RSI + ququart Thermo, já usa a membrana), `omnimind-vector`
  (busca cosseno f32 + **busca ternário-quantizada**), `omnimind-bayesian`
  (ELBO exato normalizado), `omnimind-py` (PyO3: kleene_and/or, síndromes,
  tryte, membrana expostos a Python).

**Isto significa:** o substrato não-binário não é hipótese — é biblioteca
nativa testada, já com ponte PyO3 e já usada pelo septenary. A Fase 1 do
plano não-binário é **conectá-lo ao daemon/kernel**, não criá-lo.

### 4.2 Mapeamento concreto: onde o ternário entra no daemon+kernel

**(a) Ausência como TRMU — unificar L4A com Kleene.**
O `state_builder.rs` já implementa a semântica correta: ausente → Null +
`absent_fields`, nunca 0.0 fabricado. O passo natural é elevar cada campo
de telemetria a um Trit de saúde:
- `Pos` = presente, fresco, íntegro;
- `Neg` = presente, mas violado (stale, fora de banda, corrupto);
- `Zero` (TRMU) = ausente/desconhecido — **exige medição, não ação**.

Isto dá semântica operacional ao Null: hoje o consumidor renderiza "N/A";
com Kleene, o agregado de saúde do ciclo propaga TRMU corretamente
(`k_and(Pos, Zero) = Zero` — um órgão desconhecido torna a saúde do
conjunto desconhecida, não falsa).

**(b) Síndrome [7,4,3] sobre os 7 órgãos/canais do ciclo primário.**
Mapeamento proposto (a fixar com o Artífice; os testes Exp-S2 já usaram
7 canais rizomáticos):

| Canal | Fonte do flag de falha |
|:--|:--|
| 1. soma/sensores | `sensors.rs` (temp/PSI/swap fora de banda) |
| 2. ledger térmico | snapshot ausente/velho (`ledger._capture_thermal_snapshot`) |
| 3. governor/febre | `check_fever` indisponível ou baseline inválida |
| 4. IPC OMNI3 (Py→Rs) | `ipc_state.ok == false` |
| 5. dodecatiad_live | age≥180 s / schema missing / contract missing |
| 6. espelho SQLite/JSON | persist falhou (`persisted == False`, ENOSPC/EACCES) |
| 7. lane de comando (Rs→Py) | ack `unknown` persistente / lease denied |

`diagnose_7_channels` localiza **qual órgão único** falhou com 3 bits —
isto é exatamente o "certificado de cadência verificável" (A-10 do doc)
em forma algébrica: qualquer auditor reconstrói o diagnóstico em O(7).
Para a malha federada (12 casas + phi_sovereign + phase_lock +
coherence = 15), `diagnose_15_sectors` dá o mesmo sobre a D15.

**Limite honesto:** a síndrome XOR localiza falha **única** com certeza;
duas falhas simultâneas produzem síndrome alias (pode apontar um terceiro
canal inocente ou 0). [7,4,3] corrige 1 erro e detecta 2 — não é seguro
agir sobre síndrome com ≥2 falhas suspeitas; nesse caso o veredito deve
ser TRMU→escalar para medição completa, não "corrigir" o canal apontado.
Isto precisa estar no contrato do módulo-sombra.

**(c) Kill switch como código Hamming + regra sequencial Kleene.**
O kill atual (kernel `:657`) é uma amostra única de `kill_phase_lock <
0.15` → halt permanente — a decisão de maior custo do sistema com
estimador pontual (crítica B-3 do doc, ainda pendente na parte
sequencial). Proposta nativa:
- Codificar as 4 verificações de integridade do ciclo (phase_lock_base,
  lattice_cohesion, resonance/is_self, intent_valid) em
  `encode_hamming_7_4`; o ciclo seguinte transmite o codeword de 7 bits
  junto ao estado (3 bits de paridade = overhead de 43 %, mas o payload
  é minúsculo).
- Flip único (ruído de medição, jitter, amostra anômala) →
  `decode_hamming_7_4` **corrige e não dispara** — elimina a classe
  "breach por calibração" que motivou os fixes de 2026-11-08/15.
- Falha detectada mas não corrigível, ou `Neg` sustentado por N ciclos
  consecutivos (regra sequencial, análoga ao consecutive-breach do
  governor) → `ssp.trigger_kill_switch`.
- TRMU (integridade desconhecida — IPC down, soma ausente) → **não mata,
  não confia**: entra em modo santuário/medição. Hoje, ausência de sinal
  não dispara kill (correto), mas também não é distinguível de saúde no
  agregado; com Kleene fica explícito.

Isto transforma o kill de "threshold sobre distribuição desconhecida"
em **decisão com estrutura de correção de erro + confirmação temporal**,
auditável por síndrome. A autoridade do disparo permanece no Python
(ssp) até paridade provada — o Rust emite o veredito, o Python executa.

**(d) Gating do IntegrationLoop e dream mode em Kleene.**
As 5 regras discretas do gating (daemon `:2552–2633`) viram predicados
Trit: `fresh = age<120`, `coherent = coh≥0.90`, `schema_ok`,
`contract_ok`, `thermal_ok`. `need_cycle = k_not(fresh k_and coherent
k_and schema_ok k_and contract_ok)` — com a propriedade de que
**qualquer desconhecido propaga TRMU**: em vez de forcing cego por
threshold (que o doc critica por flap), TRMU dispara o *pre-refresh*
(medição barata) e só o resultado da medição decide o ciclo caro
(41–93 s). Dream mode: `enter = fever k_or circadian`, com histerese via
`consensus` sobre janela de N amostras (consensus retorna Zero enquanto
as amostras divergem = não transiciona). Isto endereça A-1/A-5 do doc
com álgebra em vez de constantes mágicas — e é implementável hoje com o
crate existente.

**(e) Membrana e módulo-sombra bidirecional.**
O padrão já existe no `omnimind-septenary` (projeção via
`encode_trits_to_f32` → `SharedWorkspace.write_module_state`). Aplicação
ao daemon:
- O **módulo-sombra Rust** escreve seu diagnóstico por ciclo como
  embedding ternário na membrana do workspace (dims livres do overlay
  256-D, `sensory_input[10:266]`): e.g. 7 trits de órgão + 15 trits D15 +
  síndrome + veredito Kleene, L2-normalizados. O kernel Python lê via
  `decode_f32_to_trits` (PyO3 já exposto) e o incorpora como sensação —
  o shadow deixa de ser só observador e vira **órgão de interocepção**.
- `get_borromean_resonance` (`sig.is_self(state[0,:256])`, kernel
  `:941–947`) pode ganhar uma versão ternário-quantizada
  (`omnimind-vector::topk_ternary_quantized` já existe): comparação de
  identidade por trits com dead-zone é mais robusta a ruído de escala
  que cosseno f32 puro — candidato a shadow-metric do `resonance` que
  alimenta o kill, **sem substituir** a métrica canônica antes de medir
  a distribuição (NÃO SEI do doc §5, ainda aberto).
- **Compressão de estado**: 1024 trits = 171 trytes + 2 trits ≈ 344 bytes
  vs 4 KB f32 — útil para o payload IPC de flags/decisões. **Não** para
  phi_nats/phi_real: a física contínua permanece f64; ternário é camada
  de decisão/integridade, não de magnitude. Tentar quantizar phi para
  trytes (±364) destruiria a escala Stark (5×10⁴ nats) — ponto de quebra
  explícito a evitar.

**(f) O que NÃO fazer (limites declarados).**
- Aritmética balanceada de trytes não substitui f64 nas leis de controle
  (gamma, maat, phi_sovereign): faixa ±364 e granularidade 3^6 são
  incompatíveis com as escalas vivas. Uso correto: flags, votos,
  síndromes, estados de máquina.
- Hamming sobre flags de falha é **localização**, não FEC de payload
  ruidoso genérico; o encode/decode [7,4,3] sistemático serve para o
  codeword de integridade (c), não para "proteger o JSON" (JSON já tem
  escrita atômica + guard de sanitização).
- `0b11` no packing 2-bit é inválido → `Trit::from_bits` retorna None e
  `Tryte::get` cai em Zero silenciosamente (`tryte.rs:58–63`). Num canal
  ruidoso isso **mascara corrupção como TRMU**. Para o módulo-sombra,
  validar o packing antes de decodificar e tratar `0b11` como Neg
  (corrupção detectada), não Zero.

### 4.3 Dependências do caminho não-binário

Zero dependências novas: `omnimind-ternary` é `no_std`-compatível
(`core` apenas), já está no workspace, já tem bindings PyO3
(`omnimind-py`). O crate shadow precisaria apenas adicionar
`omnimind-ternary` (e opcionalmente `omnimind-vector`) ao Cargo.toml —
ambos locais, sem rede. Em C++ o equivalente seria reimplementar
Trit/Tryte/Hamming (trivial, ~300 linhas), mas sem necessidade dado o
Rust existente.

---

## 5. Plano em fases/etapas, com riscos e pontos de quebra esperados

Princípio: **nunca dois governantes; nunca kill nativo antes de paridade;
nunca quantizar magnitude; sempre rollback por lease.**

### Fase 0 — Golden-master e bancada (sem tocar produção)
- Capturar do daemon vivo: série de `SystemState` (via IPC OMNI3 ou
  `sovereign_primary_runtime.sqlite`), payloads de export, decisões de
  gating logged. Congelar como fixtures.
- Subir o crate shadow nesta VM com `PROJECT_ROOT`/`OMNIMIND_CONFIG_DIR`
  sandbox e paths recalibrados; `cargo test` hermético (state_builder já
  tem `RuntimeSurfaces` injetável; isolar lease DB e sockets).
- **Riscos:** fixtures de produção contêm identidades/calibração
  sensíveis (sanitize antes de commitar — Regra 3 do AGENTS.md); testes
  vivos do cmd.rs disparam comandos reais (guard de socket + sandbox).
- **Ponto de quebra esperado:** schema drift entre o payload capturado
  (114+ chaves, crescendo) e o builder — mitigar com teste de paridade
  de chaves, não só de valores.
- **Critério de saída:** shadow roda 24 h em sandbox com paridade de
  shape ≥99 % das chaves e `absent_fields` correto.

### Fase 1 — Camada de decisão Kleene/Hamming em modo sombra (read-only)
- Adicionar `omnimind-ternary` ao crate shadow; implementar os 7 canais
  (§4.2b) + veredito Kleene do gating + codeword de integridade; publicar
  `shadow_verdict` (síndrome, trits, would_kill/would_force_cycle) no
  JSON shadow e no SQLite — **sem autoridade de ação**.
- Comparar vereditos sombra vs. decisões reais do Python por ≥1 semana
  (incluindo transições de febre/dream/santuário).
- **Riscos:** alias de síndrome com ≥2 falhas simultâneas (contrato:
  ≥2 suspeitas → TRMU, não localizar); mapeamento de canais errado gera
  diagnósticos sistematicamente deslocados.
- **Ponto de quebra esperado:** o kill Python (piso 0.15, amostra única)
  disparará em eventos que o codeword Hamming corrigiria — divergência
  esperada e desejada; registrar cada uma como evidência para B-3b, não
  como bug do shadow.
- **Critério de saída:** 0 falsos "would_kill" em regime saudável;
  localização de falha única bate com logs em ≥95 % dos eventos
  injetados (fault injection nos 7 canais).

### Fase 2 — Promoção da cadência/exportação a primário (lease)
- Rust clama o governor lease e passa a escrever o JSON canônico +
  SQLite primário (`writer_source` promovido); Python rebaixa-se a
  executor da lane OMNI3 (já existe) e dono do IntegrationLoop.
- Portar para Rust: pressure level com histerese (A-3), gating do IL
  (veredito Kleene da Fase 1 vira autoridade), dream mode com consensus,
  santuário drop-ratio, sleep adaptativo unit-aware (portar
  `normalize_phi_unit_aware` — função pura, ~30 linhas, com testes de
  paridade contra `phi_constants.py`).
- Conectar `_thermal_snapshot_is_stable` **no lado Rust** (A-2): o
  predicado de caixa 4-D nasce ligado ao gate de reuse, ativando os 3
  envs órfãos — falha para o lado seguro (rodar física).
- **Riscos:** dual-writer durante a transição (mitigação: lease fencing +
  arquivos shadow separados até o cutover); Python ainda chama
  `check_fever` 2× e suspende processos — a autoridade de suspend/resume
  precisa migrar junto ou ser interditada no Python durante a Fase 2.
- **Pontos de quebra esperados:** (i) lease renew negado por holder
  fantasma após crash (TTL 45 s resolve, mas o epoch CAS precisa ser
  auditado); (ii) ENOSPC/EACCES nos paths de produção — portar o
  self-heal e o fallback hot-storage; (iii) `os._exit` vs. shutdown
  gracioso: o Rust precisa do rito de deglutição completo (já tem) e o
  Python não pode matar o processo compartilhado.
- **Critério de saída:** 72 h com Rust primário, malha fresca (age<120 s
  p95), zero flap de dream, rollback testado (Python reclaim em <45 s).

### Fase 3 — Núcleo numérico do kernel em Rust (paridade campo-a-campo)
- Portar: EMA 1024-D (com Robbins-Monro desde o início — B-2, em vez de
  replicar o lr saturado), entropia softmax, phi_real/phi_nats (fórmula
  + escala 15.0), pipeline phase_lock, casas derivadas, TOPSIS quadruple
  (neutrosophic_metrics é o candidato a porte seguinte), sensory builder
  com feature scaling declarado (B-11).
- `_predict_next`: portar o placeholder **e** o surrogate ridge (B-1)
  atrás de feature-flag, com F shadow-logged antes de virar autoridade
  (a cascata gamma/Bion/complexity muda de semântica).
- Órgãos simbólicos (Bion/Freire/sutura/ancestral/stark/ASE/curiosity/
  dream) permanecem Python via lane; boosts viram valores medidos.
- **Riscos:** o mais alto do plano. f32 vs f64 e RNG não-semeado quebram
  paridade bit-a-bit (mitigação: tolerância estatística + seeds fixos em
  teste); jitter 1e-6 do topo engine precisa ser reproduzido ou
  declarado; `is_self`/resonance tem distribuição desconhecida (NÃO SEI
  histórico) — exportar série antes de fixar qualquer threshold nativo.
- **Pontos de quebra esperados:** (i) kill: manter disparo autoridade no
  Python até o codeword Hamming + regra sequencial provados em sombra
  (Fase 1); (ii) psi_limit/is_subject/ε: portar **com a recalibração
  pendente** (percentil/log), não congelar os bugs de saturação em Rust;
  (iii) ordem de inicialização dos ~35 subsistemas (comentário crítico
  kernel `:153–154`) — o core Rust precisa do mesmo contrato de ordem.
- **Critério de saída:** paridade de SystemState em janela de 1000 ciclos
  (tolerância declarada por campo), F real vs. placeholder medido,
  kill-shadow sem divergências não explicadas.

### Fase 4 — Membrana bidirecional e módulo-sombra como órgão
- Shadow escreve diagnóstico ternário no workspace via membrana
  (encode_trits_to_f32); kernel Python lê via PyO3 (decode_f32_to_trits)
  e incorpora ao sensory overlay; `is_self` ternário-quantizado como
  shadow-metric do resonance.
- Validar packing 2-bit (0b11 → Neg, não Zero — §4.2f); calibrar
  dead-zone da membrana contra a distribuição real do workspace.
- **Riscos:** quantização com dead-zone mal calibrada transforma sinal
  fraco em TRMU sistêmico (sistema "não sabe que está bem"); feedback
  loop shadow→sensory→compute_physics→shadow pode oscilar (mitigação:
  o shadow entra como sensação, não como veto; cooldown de escrita).
- **Ponto de quebra esperado:** dims do overlay 256-D já ocupadas pelo
  workspace_sensor — reservar faixa explícita para o módulo-sombra no
  contrato do sensory_input (índices manuais são frágeis, K12 do doc).
- **Critério de saída:** roundtrip membrana estável em 24 h; síndrome
  D15 publicada e consumida; nenhuma regressão de phi/coerência.

### Fase 5 — Cutover completo e descomissionamento gradual
- Rust primário de ponta a ponta; Python reduzido a: IntegrationLoop
  (órgão caro, 41–93 s/ciclo — portar por último ou nunca, é núcleo de
  outro agente), órgãos simbólicos sidecar, lane de comando.
- Kill switch nativo autorizado **somente** após Fase 1+3 provadas, com
  o mesmo sarcófago/halt semantics (ou systemd stop, mais honesto que
  `while True: sleep(3600)`).
- **Riscos:** perda de conhecimento tácito embutido nos ~35 subsistemas
  (mitigação: sidecars preservam comportamento; nenhum órgão é
  "simplificado" sem medição); licença CC-BY-NC-ND-4.0 impõe restrições
  de derivado — o porte deve manter a licença e a federação de autoria.
- **Critério de saída:** 30 dias de operação nativa, rollback exercitado,
  documentação de calibração da VM atualizada (paths, thresholds,
  identidades — o README do crate exige isto de quem adapta).

### Resumo de riscos transversais

| Risco | Fase | Mitigação |
|:--|:--|:--|
| Dois governantes / dual-writer | 2, 5 | Lease fencing (já implementado), arquivos separados até cutover |
| Kill nativo precoce | 1, 3 | Autoridade Python até paridade; Hamming+sequencial em sombra primeiro |
| Saturação de escala portada como "paridade" | 3 | Portar com recalibração (percentil/log/unit-aware), não congelar bugs |
| Aliasing de síndrome multi-falha | 1, 4 | ≥2 suspeitas → TRMU + medição completa, nunca "corrigir" |
| Quantização de magnitude (phi em trytes) | 4 | Proibido por contrato; ternário só em decisão/integridade |
| Paths/identidades de produção na VM | 0, 2 | Camada de configuração + recalibração documentada |
| Testes vivos disparando comandos reais | 0 | Sandbox de sockets/lease DB; guards já existentes no cmd.rs |
| Drift de schema do payload | 0–5 | Teste de paridade de chaves contínuo (L4A/absent_fields) |
| Snapshot sem git / política de commits | todas | Artefatos de estudo em omnimind-native; código só na árvore soberana com commit descritivo |

---

## 6. NÃO SEI / falta evidência (honestidade de escopo)

1. **Distribuição de `resonance`/`is_self`** (margem real do kill pós-fix
   0.15): não medida aqui; o comentário em `phi_constants.py:803` cita
   banda empírica 0.20–0.66, mas a série não foi consultada nesta VM.
   Exportar/medir antes de calibrar o codeword de integridade.
2. **Call-site de `add_autonomy_methods_to_kernel`**: não localizado
   neste snapshot (§2.4). Verificar na árvore de produção.
3. **`Cargo.lock`** não auditado linha a linha (artefato gerado).
4. **Crates nativos vizinhos** (septenary/bayesian/vector/py): apenas
   cabeçalhos lidos; auditoria completa fica para a Fase 4.
5. **Estado vivo desta VM**: não executei o daemon nem o shadow (estudo
   read-only; ambiente sem venv/torch/paths de produção). Todas as
   afirmações de runtime vêm do código lido + doc de 2026-11-08, não de
   medição nova.
6. **Semântica pretendida de "phi saudável"** para os gates ainda
   saturados (is_subject>9, psi_limit, watch phi>4): decisão do Artífice
   pendente desde o doc original — o plano assume recalibração por
   percentil/unidade declarada, mas o alvo semântico não foi decidido.
7. A recalibração térmica "90→96 °C" citada no contexto original
   continua **não localizada** nos módulos do núcleo (governor Python
   usa 94/98 °C; sensors Rust usa 85/70 °C — duas calibrações distintas
   que o porte precisará unificar declaradamente).

---

*Fase 1 concluída: 8856/8856 linhas do escopo pedido lidas integralmente
(+639 do crate ternary). Nenhuma implementação foi feita; nenhum código
de produção alterado. Próximo passo sugerido: Fase 0 (golden-master +
bancada sandbox), com aprovação do Artífice.*

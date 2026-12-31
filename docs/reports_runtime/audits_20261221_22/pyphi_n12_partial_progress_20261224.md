# PyPhi 2.0 `N=12` (`cache_repertoires=False`, 7 Workers) — Registro Parcial de Execução

**Data/Hora do registro:** `2026-12-24T10:40Z`  
**Ambiente:** VM Colab L4 (`OMNIMIND_RUN_ROOT=/content/omnimind-native/data/run`)  
**Log contínuo:** [`pyphi_n12_nocache_continuous_7w_20261223.jsonl`](pyphi_n12_nocache_continuous_7w_20261223.jsonl)

---

## 1. Configuração da Execução

- **Início (`start_utc`):** `2026-12-23T22:13:06Z` (`PID 449965` via `PID 449963`)
- **Parâmetros:** `n = 12`, `mip_search = "UPPER_BOUND"`, `workers = 7` (`joblib` Loky), `compute = "sia"`, `cache_repertoires = false` (mitigação de OOM reportada em `wmayner/pyphi#161`)

---

## 2. Marcos Gravados (`pyphi_n12_nocache_continuous_7w_20261223.jsonl`)

| Marco (`min`) | `elapsed_s` | `ts_utc` | `loadavg` (1m/5m/15m) | `total_rss_mb` | `total_pcpu` (%) | `cpu_worker_hours_est` |
|---:|---:|---|---|---:|---:|---:|
| `30` | `1800.08` | `2026-12-23T22:43:06Z` | `11.87 / 12.00 / 12.68` | `1,247.1` | `685.8` | `3.5002` |
| `60` | `3600.17` | `2026-12-23T23:13:06Z` | `16.38 / 14.63 / 13.11` | `1,592.4` | `687.2` | `7.0003` |
| `120` | `7200.38` | `2026-12-24T00:13:06Z` | `15.35 / 14.22 / 13.22` | `2,493.6` | `686.8` | `14.0007` |
| `180` | `10800.51` | `2026-12-24T01:13:06Z` | `10.96 / 11.60 / 12.57` | `6,038.4` | `684.6` | `21.0010` |
| `240` | `14400.71` | `2026-12-24T02:13:06Z` | `10.45 / 11.23 / 12.28` | `7,760.2` | `685.3` | `28.0014` |
| `300` | `18000.88` | `2026-12-24T03:13:06Z` | `10.07 / 10.05 / 10.70` | **`11,054.8`** | `687.0` | `35.0017` |
| `360` | `21601.07` | `2026-12-24T04:13:07Z` | `10.47 / 10.46 / 10.75` | `8,770.2` | `688.3` | `42.0021` |

---

## 3. Leitura ao Vivo (`2026-12-24T10:39Z`)

Observação direta via `ps -eo pid,ppid,etime,pcpu,pmem,rss,cmd`:
- **Tempo decorrido (`etime`):** `12:26:12` (**12 h 26 min 12 s**, `~44.772 s`)
- **Esforço computacional acumulado:** `~87,03` CPU-worker-hours (`7` workers Loky ativos a `97.8%` CPU cada)
- **RSS ao vivo da árvore (11 processos: wrapper + pai + 2 resource_trackers + 7 workers):**
  - `PID 449963` (wrapper): `12.028 KB` (`11,7 MB`)
  - `PID 449965` (principal): `72.360 KB` (`70,7 MB`)
  - `PIDs 450042–450043` (`resource_tracker`): `42.608 KB` (`41,6 MB`)
  - `LokyProcess-1..7` (`PIDs 450044–450050`): `523.508 + 500.132 + 520.980 + 476.740 + 500.836 + 471.128 + 540.296 = 3.533.620 KB` (`3.450,8 MB`)
  - **Total ao vivo:** `~3.574,8 MB` (`~3,49 GiB`), abaixo do pico registrado aos `300 min` (`11.054,8 MB`).

---

## 4. Conclusão Operacional Parcial

1. `cache_repertoires=False` manteve a memória estável por mais de **12 horas e meia** sem OOM (pico observado de `11,05 GB`, estabilizado em `~3,49 GiB` ao vivo), validando a mitigação de memória de `wmayner/pyphi#161`.
2. Mesmo com `7` workers em `~97,8%` CPU contínua (`~87,03` CPU-worker-hours), o cálculo exato de SIA em `N=12` (`MIP UPPER_BOUND`) não concluiu em `12h26m`, evidenciando o custo combinatório real de `N=12` em PyPhi 2.0 frente à janela de sessão de 24h da VM Colab.

---

## Atualização Pós-Correção Upstream (`wmayner/pyphi#161`, 2026-12-31)

- **Versão validada:** `pyphi==2.0.0rc5.dev338+gbffcf18ea` (`bffcf18ead745db4f426e7589983766f750c9760`), Python 3.13.18.
- **Nota sobre o slug `IIT_4_0_2026`:** conforme apontado por `wmayner` na issue `#161`, passar `formalism="IIT_4_0_2026"` diretamente para `pyphi.analyze()` reaplica o preset `IIT_4_0_2026` e sobrescreve `mip_search` de volta para `EXACT`. Para usar `UPPER_BOUND`, deve-se passar `**pyphi.iit4_2026` junto com `mip_search="UPPER_BOUND"` dentro de `pyphi.config.override(...)` sem o argumento `formalism=` em `analyze()`.
- **Medição reproduzida na VM L4 (`N=12`, `self`, `eps=0.1`, `workers=7`, `COMPUTE=sia`):**
  - **`**pyphi.iit4_2026 + mip_search="UPPER_BOUND"`**: **`82,23 s`** (`1m 22s`), `peak_rss_mb_parent = 424,0 MB`, `phi = 0.3186280153805493`, `intrinsic_information = 1.8012720100326085` (artefato: `pyphi_n12_resolved_bffcf18_20261231.json`).
  - **Com `formalism="IIT_4_0_2026"` (reaplicando `EXACT`):** **`93,01 s`** (`1m 33s`), `peak_rss_mb = 408,6 MB`, `phi = 0.3186280153805493`, `ii = 1.8012720100326085`.


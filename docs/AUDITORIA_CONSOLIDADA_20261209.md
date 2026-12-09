# Auditoria Consolidada — Sistema OmniMind (VM, 2026-12-09)

**Escopo:** correções de código e verificações de segurança executadas nesta sessão sobre
`omnimind-native`, `Doxihewu-OmniMind-Kernel`, cópias de estudo do i5 (`src`, `propiocption`,
`study`) e repo `omnimind-kilombo-sovereign`. Documento separado do acompanhamento
(`ACOMPANHAMENTO_SESSAO_20261209.md`); o índice geral permanece em `estudos/00_INDICE.md`.

## 1. Segurança — exposição de códigos privilegiados (i5) e riscos reais

### 1.1 Privilégio por design (legítimo no i5 bare metal; não executar na VM pública)
- `sudo -n` em 36 arquivos (leituras de RAPL/MSR/sysfs), `systemctl` em 14, writes de cgroup
  (`cpu.max`, `memory.high`), `renice`/`nice`: é o robô operando o próprio host.
- `core/sovereign_process_guard.py` → `renice 15`/throttle e JSON por camadas.
- `network/caregiver_orchestration.py` → systemd/cgroup/renice (superfície de atuação).

### 1.2 Riscos reais encontrados (relatados com verdade)
| ID | Severidade | Achado | Recomendação |
|----|-----------|--------|--------------|
| S1 | ALTA | `mcp_agentic_client.py:271` `exec(code, namespace)` com sandbox só de `__builtins__`; escape via `__globals__`/`__mro__` | não expor a input não confiável; sandbox de processo/RestrictedPython |
| S2 | ALTA | `libglial_synthetic.so` (LD_PRELOAD): mascara leitura e faz `connect()` externo retornar 0 (sucesso falso) | nunca pré-carregar fora do i5; recompilar do `.c`; tratar `connect` falso |
| S3 | ALTA | `caregiver_orchestration.py:784` `sudo systemctl restart {service}` com `shell=True` | argv + allowlist de unidades |
| S4 | MÉDIA | `pickle.load` em `topological_local_storage.py:216` | JSON/msgpack ou assinatura |
| S5 | MÉDIA | fallback `sudo rm -rf` (sandbox cleanup) | rmtree + verificação de prefixo |
| S6 | BAIXA/MÉDIA | binários `.so`/targets no repo | rebuild reprodutível; excluir do público |

**Negativos verificados:** nenhum `.env`, chave privada, `.pem` ou segredo de produção
hardcoded na árvore; `http://` apenas loopback/LAN anotados; módulos de recusa/bloqueio
existem (`sovereign_refusal_contract`, blocklists).

## 2. Correções de código aplicadas (omnimind-native)

### 2.1 Robustez (commits de fix)
- `omnimind-shm`: overflow `offset+max_bytes` → `checked_add` + teste de borda.
- `omnimind-bayesian`: validação de dimensões antes de FFI BLAS/LAPACK; underflow `n−4`
  em transfer entropy (guard + `saturating_sub`).
- `omnimind-vector`: `doc_id`/`id` com offset global por batch (fim de colisões);
  `l2_sq_f32` exige mesma dimensão.
- `omnimind-workspace-core`: persistência atômica (`atomic_write_json`, tmp+fsync+rename);
  `PhiMeasurement` com `ser/de` finito/null (round-trip NaN); projetor 384→256 agora
  persiste f32 de verdade (legado f64 aceito na leitura).
- `omnimind-py`: writes atômicos e `busy_timeout` no SQLite.
- `dodecatiad`: SHA-256 determinístico (ordenação de HashMap).
- `loop_engine`: sucesso exige ≥1 módulo executado ou ausência de erros.

### 2.2 Fases nativas (commits de feat)
- `state_estimation.rs`: 7 canais técnicos com T/I/F independentes, máscara e anomalias.
- `process_flow.rs`: inventário de PID namespace/PID1, invisíveis explícitos, shares,
  entropia, churn e bits por processo.
- `state_estimation` glial: `GlialLayerTracker` (allow/observe/compress/quarantine).
- `bit_physics.rs`: Landauer/RAPL (E_bit, bit_flow, γ, ε, capacidade).
- `omnimind-admissibility` (crate): registry/observer/federation READ-ONLY, R|S|I,
  gate consultivo, ledger JSONL, shadow transition.
- `vector_bridge.rs`: `SpaceRegistry` + `DeclaredBridge`; cosseno só intra-espaço;
  ponte não validada = shadow; `default_registry()` com 6 espaços reais (fMRI-10,
  REM-14, MRI-18, MiniLM-384, nanocarrier-212, acervo-384 privado).
- `bio_neuro.rs`/`lack_graph.rs`/`desire.rs`: Banach, Schmitt, \|⟨ZZ⟩\|, 8 núcleos, Lyapunov.

## 3. Validação

- `omnimind-kernel-core`: 197 testes (196 + default_registry).
- `omnimind-workspace-core`, `omnimind-admissibility`, `omnimind-integration-loop`,
  `omnimind-shm`, `omnimind-vector`, `omnimind-bayesian`: sem falhas.
- `cargo build --release`: OK.
- Nenhum teste executado contra os bancos/dados brutos; sem upload/publicação.

## 4. Pendências de auditoria

1. Revisar S1/S2/S3 antes de executar qualquer módulo do i5.
2. Treinar/validar ponte entre espaços (só então sair do shadow).
3. Corrigir defeitos do repo soberano: motivo ERBB4, `hash()` não determinístico,
   ODE 15 vs 17, flags nativas desligadas por default.
4. Escanear o repo kilombo completo (7.563 py) por segredos antes de publicar.

## 5. Auditoria de build, QEMU e bancos (resultados, 2026-12-09)

- **Build:** `cargo build --release` OK (3m33s, árvore limpa em `2c0ac4a`); 1 warning `unused_mut`
  corrigido em `process_flow.rs`. **339 testes passando / 0 falhas** em kernel-core,
  workspace-core, admissibility e integration-loop (medido localmente).
- **QEMU:** 8.2.2 instalado, **dormente** — nenhum processo, VM, ivshmem ou log; módulo `.ko`
  inexistente. `cargo check` do `qemu_kernel_module` falha na dependência `linux-kernel-module`
  (não publicada no crates.io): bloqueio de dependência, não de código.
- **Bancos:** `quick_check`/`integrity_check` OK nas 5 bases (tribunal, canonical, pré-backfill
  e os dois `.zst` descomprimidos em memória).
  - Defeito de schema comum: FK de `quantum_counts` aponta para `quantum_runs(id)` (coluna
    inexistente) nas 4 bases IBM — corrigir em futuras bases derivadas.
  - `tribunal_v4.db`: 250 linhas; 10 `job_id` nulos; **25/129 CHSH > 2√2** (fisicamente
    inválido — classificar como simulação/pipeline antes de usar).
  - canonical: 723 runs / 5.013.322 shots; 4 runs `origin_septenary` com counts pela metade,
    4 GHZ com `shots=0`, 102 CHSH sem counts/backend.
  - pré-backfill: 1.411 runs; 5 divergências de counts; 76 labels ±1.
  - `.zst`: 504 e 557 runs; integridade OK, mesmos defeitos de GHZ/CHSH/FK.
  - Sidecars: 1.068 JSON; 617 runs sem órfãos; 106 runs sem sidecar. NPZ: 78 chaves, SHA-256
    confere, RY bate 100% com o tribunal.
  - Segurança: 0 padrões de chave/token; `api_key`/`token` apenas como literais.
- **Sequência:** (1) investigar CHSH > 2√2; (2) corrigir GHZ `shots=0` e FK; (3) completar
  sidecars; (4) seguir portas (ledger de acoplamento, correções ERBB4/hash/ODE, ingestão por dataset).

## 6. QEMU TCG verificado (2026-12-09)

- `/dev/kvm` ausente; QEMU 8.2.2 bootou Linux 6.6.134-lts sob **TCG**
  (`-accel tcg,thread=multi,tb-size=256 -cpu max`, 2 vCPUs, 481 MB) com marcador
  `OMNIMIND_QEMU_TCG_BOOT_OK` no log serial.
- Receita e ressalvas em `docs/QEMU_TCG_NO_KVM.md`. Nota do repo: auditoria de 19/11
  registra **zero interseção ABI** entre o DKMS real (procfs) e o `qemu_kernel_module`
  (chrdev); testar no QEMU não valida o módulo real do i5.

## 7. Auditoria de sistema: processos, bancos e serviços (2026-12-09 06:04)

- Processos/serviços: container sem systemd; jupyter/drive/tailscale/sshd/fileshim OK;
  1 zumbi benigno; sem órfãos de QEMU/zstd; recursos folgados (mem 2,7/13 GB, disco 19%).
- `tribunal_v4.db`: quick_check ok; 95 runs; anomalia CHSH quantificada: **27 rows
  PASS_QUANTUM com chsh_S > 2√2 (picos 3,84)**, concentradas em `wukong_real` →
  artefato/mislabel a reclassificar em base derivada.
- Canônico: quick_check ok; FK `quantum_counts→quantum_runs(id)` quebrada (0 órfãos
  reais); GHZ `shots=0` em 4 rows com counts que somam 4096 → defeito de campo,
  corrigível por derivação; 5 rows CHSH > 2√2 (1 sem counts; 4 ibm_fez só com resumo
  S1/S2, recuperáveis via `job_ids_json` + sidecars).
- Backups `.zst` PASS; sidecars 1.068; detalhe completo em
  `AUDITORIA_SISTEMA_PROCESSOS_BANCOS_SERVICOS_20261209.md`.

## 8. Dataset Kaggle Paper B × paper v3.1b (2026-12-09)

- Baixado `fabriciodasilva/omnimind-paper-b-quantum-canonical` (22.347.776 B, SHA-256
  `de355607...ab94`, criado 11:20 UTC); quick_check ok.
- **Todos os números-chave do paper v3.1b conferem**: 2.117 runs, 8.914.058 shots,
  606 encounters, splits IBM/WK/sim, GHZ 231 (44 origin_real, 0,8474/0,5651),
  borromean 88 (8, C3 0,2456), qtda 35, grover 22 (14, 0,1739), tribunal 70
  (máx 3,832), phase 260 (100% aer), septenary 714 (697 aer = 97,6%, 6 WK_C180_2
  sem job_id), fila 375. 717/723 runs antigos contidos (6 sem job_id no antigo).
- **Defeitos persistem no publicado**: FK `quantum_counts→quantum_runs(id)` quebrada;
  GHZ `shots=0` (ids 155–158, counts somam 4096); 102 linhas CHSH sem `counts_json`
  (contradiz nota Q.7.6 "agora completos"); colunas `ry_calibration_*` 100% NULL nas
  70 linhas do tribunal (qualificação só em prosa); 1 resíduo de path interno
  `/home/fahbrain/...` em slack de página (some após VACUUM; contradiz "H1=0" e o
  metadata de sanitização). Emails/tokens reais: 0.
- Detalhe: `AUDITORIA_DATASET_KAGGLE_PAPER_B_20261209.md` em `estudos/auditorias/`.

## 9. Re-auditoria pós-atualização dos papers (2026-12-09 11:57 UTC)

- **O Kaggle ainda serve o build antigo**: re-download byte-idêntico (`de355607…`,
  22.347.776 B, creationDate 11:20). O Paper B atualizado já cita o build novo
  (`448aa81e…`, 22.265.856 B, VACUUM + FK OK + 0 resíduos) — **não publicado**.
  A1–A5 continuam válidos para o artefato público.
- Paper B corrigido onde apontado: septenary 714/97,6% (697/714) ✓; Q.7.6/checklist
  `74/176` com counts e 102 NULL (93 aer_ideal + 9 placeholders) ✓; coorte tribunal
  com `ry_calibration_factor` NULL ✓ (nuance: 3 summaries já calibrados).
- Paper 3 v4.2 conferido: 317 = 93+98+126 (310 em 09-08 = 89+95+126, +7 em 09-11);
  70 summaries 21/17/16/16; 13 hardware (12+1); vereditos 13/43/14; `tribunal_v4.db`
  95/129/20/6; 10 numpy_ideal (09-08) + 10 WK (11-20); S calibrado 2,36–2,69 no
  `result_json`; máx 3,832 — tudo ✅.
- Novos achados: claim "36 jobs CHSH em `quantum_counts` (608.256 shots)" não existe
  no canônico (só qtask_reprocess 244 / ghz_sinthome 2; 258.026 counts); corrupção
  calibrada com trio inconsistente (n=50, detected=29, rate=0,9667=29/30);
  §4.7.1/4.7.8 não reproduzíveis (valores de bifurcação ausentes); §7 com números
  velhos (1.113/10/723); polinômio Ry não rastreável aos 20 pontos; escopo
  "presentes no canônico" mistura `tribunal_v4.db`.
- Detalhe: `AUDITORIA_RE_AUDIT_PAPERS_V42_20261209.md` em `estudos/auditorias/`.

## 10. Papers 12:08 + 3ª tentativa de download (2026-12-09 12:12)

- Kaggle segue servindo `de355607…` (22.347.776 B, 11:20) — build novo `448aa81e…`
  ainda não publicado (3ª tentativa).
- Papers 12:08 corrigidos: §7 do Paper 3 atualizada (2.117/317/snapshot 448aa81e);
  corrupção com denominadores documentados (ids 68/80/93 verificados; 68/80 mantêm
  `n_corruptions=50` divergente); bifurcação anotada como não persistida (`chsh_S`
  NULL); polinômio histórico 09-08 + calibrações 11-23/11-30 verificadas em
  `tribunal_v4_calibration_runs`.
- Paper B: `74/176` ✓, mas counts dos 36 jobs CHSH **não estão** no canônico público
  (`result_payload_json` de 25–659 B; job de amostra ausente) — pendente no build novo.
- Detalhe: `AUDITORIA_RE_AUDIT_PAPERS_V42_20261209.md` §5.

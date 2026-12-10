# Auditoria com Hermes/Cline — achados, correções e pendências

Data: 2026-12-10. Ferramentas: Hermes Agent v1.0.0 (`hermes -z`, até 880 s) e
Cline 3.0.76 (`cline -p`, até 880 s), em modo somente leitura/planejamento.
Uso: interlocutor/varredura, não autoridade final.

## Top riscos (Hermes) e status

1. **Control plane exposure** — write de tryte, `/daemon/tick` sobe daemon por
   request e proxy LLM; sem semaphore. **Corrigido (parcial)**: binding padrão
   `127.0.0.1` + auth fail-closed (token obrigatório quando habilitado; loopback
   auto-auth local; non-loopback sem token recusa 503). Documentado em
   `docs/SUPERVISOR_DUAL_MODE.md` §9. Pendente: rate limit/semaphore e exposição
   externa (usar `OMNI_ERIKA_REQUIRE_AUTH=1` + token atrás de proxy).
2. **Supervisor com PID/restart cego** — stop limpava `daemon.pid`/`server.pid`
   enquanto os writes usavam `gemelo-daemon.pid`/`erika-server.pid`; restart
   reiniciava ambos mesmo um saudável; `run` systemd era one-shot. **Corrigido**:
   nomes consistentes, `services_to_restart()` restarta só o doente e `run`
   systemd é loop de auditoria/reconciliação. Testes novos.
3. **Kernel `0666` / escrita simulada não atômica** — shim C com `0666` e
   `write_text` direto. **Parcial**: `/kernel/ternary/write` agora escreve com
   tmp+rename fora de `/proc` (procfs mantém escrita direta); `0666` remanescente
   vai para hardening (`0660`/grupo dedicado + audit/rate).
4. **MCP read-only não confinado** — `omnimind_hf_mcp.py` permite path/SQL
   arbitrário e carrega tabela inteira; o MCP de estado aceitava qualquer path.
   **Corrigido no MCP de estado**: allowlist (repo/`/content/models`/`/proc`),
   `resolve`/symlink, cap 1000 linhas, NPZ 50/512 MB. `omnimind_hf_mcp.py`
   continua study-only (não exponher multiusuário).
5. **Modelo/config desalinhado** — defaults `qwen3-8b/8192` vs artefato real
   27B/64 principais/ctx 262144. **Documentado/validado** em
   `docs/ERIKA_27B_EXTRACTION.md` (modelo, flags, ctx 4096, 64×5120, MTP 64).

## Ciclo de vida

- Daemon nativo não tem filhos; supervisor gerencia PID/restart; systemd usa
  `Restart=always`. Worker: `/erika/unload` `/reload` sem auth e swap_scheduler
  podem derrubar o modelo — fora do escopo base, registrar.
- Após a correção: restart por serviço doente, PID cleanup correto, systemd `run`
  em loop (systemd mantém o restart), `once` one-shot sem órfãos.

## MCP mínimo proposto vs implementado

| Proposto | Implementado (`mcp/omnimind_state_mcp.py`) |
|---|---|
| `kernel_read` com source/schema/age | `kernel_state`/`kernel_sources` (allowlist, sem write) |
| `sqlite_summary`/`recent` limitado | `sqlite_tables`/`sqlite_query`/`db_integrity` (`mode=ro`, whitelist, cap 1000) |
| `gguf_metadata` header-only | `gguf_metadata` (header, allowlist) |
| `npz_summary` com `allow_pickle=False` | `activation_npz` (50 arquivos/512 MB, resumo) |
| allowlist/realpath/timeouts/caps | raízes por env, `resolve`/symlink, caps, CLI/testes |

`omnimind_hf_mcp.py` (parquet/DuckDB) permanece study-only; tem caveats de
path/SQL arbitrário e carregamento completo em `vector_search`.

## Extração validada (27B `qwen35`)

- 65 `block_count`, mas bloco 64 é MTP/nextn (`nextn.*`, pesos não usados);
  camadas principais **0–63 (64)**, hidden 5120, FFN 17408, `attn_qkv`
  5120×10240, `attn_gate` 5120×6144 (24×256), 24/4, rope 64, ~27,321B params.
- `llama-server` com patch `cb_eval`, CUDA 89, `-ngl 99 -c 4096 -fa on`,
  KV q8_0. L4 23 GB: load ~48 s, ~16,2 GB usado, chat ok.
- MPS `64 5120` (1.310.720 B float32); servidor Erika reporta
  `attn_source=llama_server_cb_eval`, `chi_eff_mean=12.5359`,
  `svd_entropy_mean=0.2223`, `ipr_mean=0.004391`; NPZ `(64,5120)` float16.
- `max_tokens=16` retornava content vazio (template/raciocínio); usar 128–256.
- Builder de steering (`scripts/build_steer_matrix.py`, `docs/STEER_MATRIX.md`);
  upstream 464D → 5120 é experimental e rotulado (flag explícita).
- Malha upstream `omnimind-psychoanalytic-mesh` é 464D (entradas 64/32), não
  5120; steering exige projeção/expansão explícita.

## O que não fazer agora (Hermes)

- Não subir o 27B como cérebro/autonomia nem usar `/v1/chat/completions` como
  loop de agente; usar ctx 8k–32k e medir VRAM/tok/s/qualidade.
- Não fine-tunar/quantizar nem trocar ternary por logits do LLM; manter
  ternário/rule-based, SQLite read-only e MCP de metadados.
- Depois: modelo menor com avaliação fixa.

## Validação

- 38 testes Python no conjunto explícito (supervisor 14, server 13, audit 3,
  MCP 8); 28 no crate Rust.
- Demo loop+simulated (280→280, `simulated`, `once` sem órfãos); QEMU edges;
  extração L4 acima.
- Testes novos: PID names, restart só doente, allowlist de caminhos, cap de linhas.

## Pendências

- Control plane: rate limit/semaphore (auth/loopback default implementados);
  C `0666` → `0660`/grupo dedicado.
- `omnimind_hf_mcp.py`: endurecer path/SQL ou não expor.
- Steering 464D→5120 (projeção, camadas/alpha); MTP/draft como cabeça separada.
- Análise de camadas/`pr_traj`/`contract_drift` com tarefas; modelo menor com
  avaliação fixa antes de qualquer autonomia.
- 2026-12-10: auditorias Hermes/Cline ampliadas (livro/papers/bancos/port/
  calibração). Ver `docs/STATUS_2026-12-10.md` e
  `docs/PYTHON_NATIVE_PORT.md`. Exportador nativo validado (paridade 0.0013);
  launcher GPU 27B smoke validado; port/orquestração/calibração/retestes
  continuam pendentes (não finalizar como concluído).
# Pendências de desenvolvimento — 2026-12-10

Status: working backlog, not a promise of order. P0/P1 are the ones that block a
clean audit/runtime or a production claim; P2/P3 are follow-ups. Evidence paths
are in this repo unless marked `/tmp` or external.

## P0 — blocking audit/runtime

1. **PyPhi environment/calibration split** — PyPhi 1.2.0 works on Python 3.9.25
   (`.venv-pyphi39`, direct 2-node smoke, canonical `--help`) but fails on
   3.13/3.14 (`collections.Iterable`). The 3.14 runtime must not include PyPhi;
   `requirements-pyphi.txt` + `scripts/bootstrap_pyphi_env.sh` separate it.
   Latest mesh is `skipped/no_recurrent_scc`; historical logs show empty
   unpartitioned CES/null SIA; there is no nonzero Phi to recalibrate. Next:
   valid recurrent SCC/TPM/segment or `--main-complex`/`--node-level`, then run
   and calibrate only after a real result. Old `pyphi_validator.py` is orphan,
   needs torch/topology, and is not the lane. See `PYPHI_AUDIT_2026-12-10.md`.
   Full runtime is 25/25/doctor ok/pip check clean; PyPhi stays in
   `.venv-pyphi39`/3.9; keep the split/lock.

## P1 — production/audit gaps

3. **Dependabot PRs 3/5/7** — `ureq` 3, `parquet` 60 and `rand_chacha` 0.10 fail
   by API (`AgentBuilder`/`Request`, trait ambiguity, `seed_from_u64`/ambiguous
   `{float}`). PRs 1/2/4/8 are green; PR 6 closed. No merges; 3/5/7 need code
   adaptation or should stay open. Reruns preserved the same failures.
4. **Restore drill — done 2026-12-10** — latest backup `20261210T143225Z-b292f9bf`
   restored to `/tmp/omnimind/restore-drill-20261210`: manifest 583 files/
   271.809.493 bytes, restore script `ok:true`; target 584 entries/261M incl.
   marker. Full live restore still pending. Keep retention 2 and backup hygiene.
5. **Long 90k coding / Erika Qwen** — Gemma is out of scope in this VM. Keep
   Erika 27B Qwen as the target. The 90k scaffold/prompt is truncated at 30k
   chars (~84.365 tokens); 1024/4096 completions are partial/observed, not a
   full six-task validation. Run the 90k coding scope with Erika, register
   finish/tokens/latency/VRAM/RSS, and apply/test any patch. Two large
   concurrent loads still return HTTP 500; sequential works.
6. **Erika multi-turn/VRAM/KV — partial** — 90k: 2 turns, GPU 19.496/23.034 GiB
   stable, RSS 6.610→7.541 GB (+931 MB), third request HTTP 400 at the 90k
   context limit. 76k: 3 turns, all `stop`, GPU stable, RSS
   7.557→10.555 GB (+2.998 GB). No VRAM growth; RSS grows per turn. Next:
   isolate RSS/KV/allocator cause, 90k three-turn with a shorter seed/session,
   one-large + one-small, 2048/4096. Do not promise 90k stability beyond the
   observed two turns/context limit.
7. **omnimind-py CI/link gate** — build is fixed with `maturin develop` (14.44 s,
   import OK, 12/12 PyO3 tests; core 449/0; clippy clean). CI may still exclude
   `omnimind-py` or build it with `cargo build`; add an explicit extension gate
   (maturin + import + tests) and keep it out of `cargo test --workspace`.
   Dependabot Security Gate failures for PRs 3/5/7 are dependency API, not this
   link, but the CI gate should be explicit.

## P2 — follow-ups

8. **cargo fmt — done 2026-12-10** — `cargo fmt --all` formatted 92 Rust files
   (formatting-only); `cargo fmt --check` clean; core tests and clippy
   `-D warnings` pass. Keep as a dedicated style commit; no semantic changes.
9. **Hermes max-turns/context validation** — `agent.max_turns=300` now (150 →
   300; 500 available), context 524288, compaction 0.90/target 0.20. Validate
   new sessions/long loops, 1M models (`1048576`) and the ~520k provider cutoff;
   monitor that compaction is not early. This is config/ops, not a code blocker.
10. **90k coding prompt/full scope** — the 30k-char truncation keeps the scaffold
    but may drop full-scope material; 4096/1024 runs are not a full solution.
    Need a full-scope prompt/token budget and a final Erika Qwen/proxy decision.
    Gemma is out of scope in this VM.
11. **Psychodiagnostic battery validation** — manifest/scaffold exists; no
    execution/clinical/PHI; V11 4.961 caveat, AGGREGATE orphan, CSV missing,
    3 PyO3 crates, N=3. Validate or explicitly keep as scaffold before any
    clinical/aggregate claim.
12. **Control plane :8081/HTTP audit** — restart/reload the old control plane to
    expose `/erika/status` and `/machine/state`, rerun the HTTP audit; keep
    `--no-http` for online. This is separate from Erika 8098/18098.
13. **Backup/NPZ/restore hygiene** — NPZ active/archive preserved; backup valid;
    restore drill pending; full runtime/PyPhi split should be included in the next
    backup/restore evidence.

## P3 — research/port

14. **Python native port M1–M6** — choose Rust vs C++/llama.rs, freeze ABI/schema
   /fixtures, synthetic metrics/HF datasets, M2/M3/M4/M5, then 27B benchmark.
15. **Hardening/installer/Colab** — auth/rate, C 0666, HF MCP, Colab
    `SONAR_TOKEN`/userdata/scanner path, clarify `omni_gate` scope; do not copy
    from `omni_worker`/other repos.

Use `docs/STATUS_2026-12-10.md` for the session narrative and commit/push
evidence; this file is the actionable backlog.
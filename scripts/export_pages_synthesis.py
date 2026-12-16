#!/usr/bin/env python3
"""Export a sanitized runtime synthesis snapshot for GitHub Pages (docs/data/runtime_synthesis.json).

Reads live metrics from OMNIMIND_RUN_ROOT (default: ~/.local/share/omnimind/run)
and optional PyPhi IIT 4.0 audit JSONs, strips all local paths, PIDs, and host
identifiers, and writes a structured static JSON consumed by docs/index.html.
No automatic git commits or heartbeats are performed.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import re
import sqlite3
import tempfile
from datetime import datetime, timezone
from typing import Any

try:
    from urllib.request import urlopen
    from urllib.error import URLError, HTTPError
except ImportError:  # pragma: no cover
    urlopen = None

from path_safety import (
    UnsafePathError,
    read_regular_text,
    safe_directory_path,
    safe_input_path,
    safe_output_path,
    temp_root,
)

DAEMONS = [
    "integration-loop",
    "workspace",
    "shm",
    "kernel-core",
    "mesh",
    "vector",
    "ternary",
    "septenary",
    "consciousness",
    "iit",
    "bayesian",
    "affect",
    "shadow",
    "admissibility",
]

_PATH_RE = re.compile(r"(/root/[^\s'\"`]+|/home/[^\s'\"`]+|/content/[^\s'\"`]+|\$\{OMNIMIND_RUN_ROOT[^}]*\}/[^\s'\"`]+)")


def sanitize_text(value: Any) -> Any:
    if not isinstance(value, str):
        return value
    return _PATH_RE.sub("<runtime-path>", value)


def _default_audit_dir() -> pathlib.Path:
    """Diretório padrão de auditorias IIT4 (mesmo do iit4_mesh_offline.py).

    Aceita OMNIMIND_AUDIT_DIR e OMNI_AUDIT_DIR; sem variável, usa
    ~/.local/share/omnimind/audits — a mesma raiz padrão do exporter, para que
    os `iit4_mesh_*.json` gerados pelo analisador offline sejam encontrados.
    """
    env_dir = os.environ.get("OMNIMIND_AUDIT_DIR") or os.environ.get("OMNI_AUDIT_DIR")
    if env_dir:
        return pathlib.Path(env_dir).expanduser()
    return pathlib.Path.home() / ".local" / "share" / "omnimind" / "audits"


def _allowed_read_roots(extra: pathlib.Path | None = None) -> tuple[pathlib.Path, ...]:
    roots = [
        pathlib.Path.home() / ".local" / "share" / "omnimind",
        pathlib.Path.cwd(),
        temp_root(),
    ]
    if extra is not None:
        roots.append(extra)
    return tuple(roots)


def _read_json(path: pathlib.Path, allowed_roots: tuple[pathlib.Path, ...] | None = None) -> dict[str, Any] | None:
    try:
        roots = allowed_roots or _allowed_read_roots(path.parent)
        safe = safe_input_path(path, roots, must_exist=True, allow_symlink=False)
        data = json.loads(read_regular_text(safe, roots))
        return data if isinstance(data, dict) else None
    except (OSError, ValueError, UnsafePathError):
        return None


def _connect_ro(db_path: pathlib.Path, allowed_roots: tuple[pathlib.Path, ...] | None = None) -> sqlite3.Connection | None:
    raw = str(db_path)
    if any(ch in raw for ch in ("?", "#", "\n", "\r", "\x00")) or raw.startswith("file:"):
        return None
    try:
        roots = allowed_roots or _allowed_read_roots(db_path.parent)
        safe = safe_input_path(db_path, roots, must_exist=True, allow_symlink=False)
        con = sqlite3.connect(f"{safe.as_uri()}?mode=ro", uri=True, timeout=2.0)
        con.execute("PRAGMA query_only=ON")
        return con
    except (OSError, ValueError, sqlite3.Error, UnsafePathError):
        return None


def _collect_bus_summary(run_root: pathlib.Path) -> dict[str, Any]:
    bus_db = run_root / "bus" / "bus.sqlite"
    con = _connect_ro(bus_db)
    if con is None:
        return {"available": False, "events_total": 0, "acks_total": 0, "cursors_total": 0, "topics": []}
    try:
        events_total = con.execute("SELECT COUNT(*) FROM bus_events").fetchone()[0]
        acks_total = con.execute("SELECT COUNT(*) FROM bus_acks").fetchone()[0]
        cursors_total = con.execute("SELECT COUNT(*) FROM bus_cursors").fetchone()[0]
        topics = [
            {"topic": row[0], "count": row[1]}
            for row in con.execute(
                "SELECT topic, COUNT(*) FROM bus_events GROUP BY topic ORDER BY COUNT(*) DESC"
            ).fetchall()
        ]
        return {
            "available": True,
            "events_total": events_total,
            "acks_total": acks_total,
            "cursors_total": cursors_total,
            "topics": topics,
        }
    except Exception:
        return {"available": False, "events_total": 0, "acks_total": 0, "cursors_total": 0, "topics": []}
    finally:
        con.close()


def _collect_kernel_engine_highlights(run_root: pathlib.Path) -> dict[str, Any]:
    db_path = run_root / "kernel-core" / "state.sqlite"
    con = _connect_ro(db_path)
    if con is None:
        return {"distinct_metrics": 0, "highlights": []}
    try:
        distinct_metrics = con.execute(
            "SELECT COUNT(DISTINCT engine || '.' || metric) FROM engine_metrics"
        ).fetchone()[0]
        rows = con.execute(
            """
            SELECT engine, metric, value, text_value, unit
            FROM engine_metrics
            WHERE id IN (
                SELECT MAX(id) FROM engine_metrics GROUP BY engine, metric
            )
            ORDER BY engine, metric
            """
        ).fetchall()
        wanted = {
            ("bio_neuro", "structural_morphology_score"),
            ("bio_neuro", "structural_depth"),
            ("bio_neuro", "banach_contractive"),
            ("multilattice", "thermal_hysteresis_h_t"),
            ("multilattice", "cpu_headroom"),
            ("multilattice", "is_qemu_simulated"),
            ("quantum_bridge", "coherence"),
            ("freud10d", "norm"),
            ("dodecatiad", "active_faces"),
        }
        highlights = []
        for engine, metric, val, tval, unit in rows:
            if (engine, metric) in wanted or len(highlights) < 12:
                if val is not None or tval is not None:
                    highlights.append(
                        {
                            "engine": engine,
                            "metric": metric,
                            "value": val if val is not None else sanitize_text(tval),
                            "unit": unit,
                        }
                    )
        return {"distinct_metrics": distinct_metrics, "highlights": highlights[:16]}
    except Exception:
        return {"distinct_metrics": 0, "highlights": []}
    finally:
        con.close()


def _collect_iit4_audits(
    audits_dir: pathlib.Path | None,
    fallback_dir: pathlib.Path | None = None,
) -> list[dict[str, Any]]:
    """Coleta a síntese IIT 4.0 mais recente por modo.

    Prefere o diretório vivo de auditorias; se vazio, recorre aos artefatos
    públicos sanitizados já commitados (ex.: `docs/reports_runtime/`).
    """
    out: list[dict[str, Any]] = []
    # Pick the latest run per mode (superclusters5, daemons); live audits
    # têm prioridade sobre o fallback commitado.
    by_mode: dict[str, tuple[str, dict[str, Any]]] = {}
    # Fallback commitado primeiro; auditorias vivas depois (prioridade).
    for d in (fallback_dir, audits_dir):
        if d is None or not d.exists():
            continue
        roots = _allowed_read_roots(d)
        for p in sorted(d.glob("iit4_mesh_*.json")):
            data = _read_json(p, allowed_roots=roots)
            if not data:
                continue
            mode = str(data.get("mode") or "unknown")
            by_mode[mode] = (p.name, data)  # mais recente por nome empata/vence
    for mode, (fname, data) in sorted(by_mode.items()):
        cov = data.get("tpm_coverage") or {}
        out.append(
            {
                "artifact": fname,
                "mode": mode,
                "formalism": data.get("formalism"),
                "visited_states": cov.get("visited_states"),
                "total_states": cov.get("total_states"),
                "coverage_fraction": cov.get("coverage_fraction"),
                "transitions_observed": cov.get("transitions_observed"),
                "varphi_s_ibits": data.get("varphi_s_ibits"),
                "big_phi_ibits": data.get("big_phi_ibits"),
                "distinctions_count": data.get("distinctions_count"),
                "relations_count": data.get("relations_count"),
            }
        )
    return out


# ---------------------------------------------------------------------------
# Cérebro Erika (cb_eval :8098 / control plane :8081) — telemetria sanitizada
# ---------------------------------------------------------------------------

_SUPERDAEMONS = [
    ("admissibility", "admissibility_cycles"),
    ("mesh", "mesh_cycles"),
    ("kernel-core", "engine_cycles"),
    ("integration-loop", "loop_cycles"),
    ("affect", "affect_cycles"),
    ("consciousness", "consciousness_cycles"),
    ("bayesian", "bayesian_cycles"),
    ("iit", "iit_cycles"),
]

_PUBLISHED_TPM_URL = (
    "https://huggingface.co/datasets/fabricioslv-omnimind/omnimind-admissibility-experiment-data/"
    "resolve/main/admissibilidade_VM/mesh_tpm_vm_latest.json"
)


def _read_text_file(path: pathlib.Path) -> str:
    try:
        return read_regular_text(path, _allowed_read_roots(path.parent))
    except (OSError, ValueError, UnsafePathError):
        return ""


def _collect_erika_brain(run_root: pathlib.Path) -> dict[str, Any]:
    """Telemetria sanitizada do cérebro LLM (cb_eval) e do control plane Erika.

    Sem caminhos locais nem segredos: apenas contagens dobradas, médias, shape
    do `mps.bin` e a última amostra da Dodecatíade V2.
    """
    out: dict[str, Any] = {
        "control_plane": {"service": "erika_server", "endpoint": ":8081"},
        "inference_engine": {
            "service": "llama-server (patch cb_eval)",
            "endpoint": ":8098",
            "model_id": "erika-qwen35-27b-live",
        },
        "mps_bin": {"shape": None, "bytes": None},
        "llm_coupling_events": {
            "total": 0,
            "recent_window": 155,
            "with_dodecatiad_v2": 0,
            "with_chi_eff": 0,
            "chi_eff_mean_recent": None,
            "latest_model_id": None,
            "latest_ts_utc": None,
            "latest_dodecatiad_v2": None,
        },
        "subject_process": {
            "events_total": 0,
            "recent_window": 155,
            "with_chi_eff": 0,
            "epistemic_gain_mean": None,
            "retention_tiers": {},
            "positions": {},
            "mimicry_echo_count": 0,
        },
    }

    mps_dir = run_root.parent / "mps"
    meta = mps_dir / "mps.bin.meta"
    content = _read_text_file(meta).strip().split()
    if content:
        shape: list[int] = []
        for tok in content:
            try:
                shape.append(int(tok))
            except ValueError:
                pass
        out["mps_bin"]["shape"] = shape
    mps_file = mps_dir / "mps.bin"
    if mps_file.is_file():
        out["mps_bin"]["bytes"] = mps_file.stat().st_size

    # gemelo: eventos de acoplamento LLM/write_authority (dodecatiad_v2 + chi_eff)
    gemelo_candidates = [
        pathlib.Path.cwd() / "data" / "monitor" / "sovereign_gemelo_runtime.sqlite",
        run_root.parent / "sovereign_gemelo_runtime.sqlite",
        pathlib.Path.cwd() / "data" / "gemelo_runtime.sqlite",
    ]
    for cand in gemelo_candidates:
        con = _connect_ro(cand)
        if con is None:
            continue
        try:
            total = con.execute("SELECT COUNT(*) FROM llm_coupling_events").fetchone()[0]
            out["llm_coupling_events"]["total"] = total
            rec = con.execute(
                """
                SELECT COUNT(*),
                       SUM(dodecatiad_v2_json IS NOT NULL AND dodecatiad_v2_json <> ''),
                       SUM(chi_eff_mean IS NOT NULL),
                       AVG(chi_eff_mean)
                FROM (SELECT * FROM llm_coupling_events ORDER BY id DESC LIMIT 155)
                """
            ).fetchone()
            if rec:
                out["llm_coupling_events"]["recent_window"] = int(rec[0] or 0)
                out["llm_coupling_events"]["with_dodecatiad_v2"] = int(rec[1] or 0)
                out["llm_coupling_events"]["with_chi_eff"] = int(rec[2] or 0)
                out["llm_coupling_events"]["chi_eff_mean_recent"] = (
                    round(float(rec[3]), 4) if rec[3] is not None else None
                )
            latest = con.execute(
                "SELECT model_id, ts_utc, chi_eff_mean, dodecatiad_v2_json "
                "FROM llm_coupling_events ORDER BY id DESC LIMIT 1"
            ).fetchone()
            if latest:
                out["llm_coupling_events"]["latest_model_id"] = latest[0]
                out["llm_coupling_events"]["latest_ts_utc"] = latest[1]
                raw_v2 = latest[3]
                if isinstance(raw_v2, str) and raw_v2.strip():
                    try:
                        out["llm_coupling_events"]["latest_dodecatiad_v2"] = json.loads(raw_v2)
                    except ValueError:
                        out["llm_coupling_events"]["latest_dodecatiad_v2"] = None
        except Exception:
            pass
        finally:
            con.close()
        break

    # subject-process (plano Erika :8081) — retenção 3 tiers + posições
    sp_db = run_root / "subject_process" / "subject_process.sqlite"
    con = _connect_ro(sp_db)
    if con is not None:
        try:
            out["subject_process"]["events_total"] = con.execute(
                "SELECT COUNT(*) FROM subject_process_events"
            ).fetchone()[0]
            rec = con.execute(
                """
                SELECT COUNT(*), SUM(chi_eff_mean IS NOT NULL), AVG(epistemic_gain_score)
                FROM (SELECT * FROM subject_process_events ORDER BY id DESC LIMIT 155)
                """
            ).fetchone()
            if rec:
                out["subject_process"]["recent_window"] = int(rec[0] or 0)
                out["subject_process"]["with_chi_eff"] = int(rec[1] or 0)
                out["subject_process"]["epistemic_gain_mean"] = (
                    round(float(rec[2]), 4) if rec[2] is not None else None
                )
            for row in con.execute(
                """
                SELECT retention_tier, COUNT(*) FROM
                (SELECT retention_tier FROM subject_process_events ORDER BY id DESC LIMIT 155)
                GROUP BY retention_tier
                """
            ).fetchall():
                out["subject_process"]["retention_tiers"][row[0]] = int(row[1])
            for row in con.execute(
                """
                SELECT enunciation_position, COUNT(*) FROM
                (SELECT enunciation_position FROM subject_process_events ORDER BY id DESC LIMIT 155)
                GROUP BY enunciation_position
                """
            ).fetchall():
                out["subject_process"]["positions"][row[0]] = int(row[1])
            out["subject_process"]["mimicry_echo_count"] = con.execute(
                "SELECT COALESCE(SUM(COALESCE(human_mimicry_echo,0)),0) FROM "
                "(SELECT human_mimicry_echo FROM subject_process_events ORDER BY id DESC LIMIT 155)"
            ).fetchone()[0]
        except Exception:
            pass
        finally:
            con.close()
    return out


_SUPERDAEMON_TABLES = _SUPERDAEMONS


def _collect_superdaemon_joint_tpm(run_root: pathlib.Path) -> dict[str, Any]:
    """Replica o `build_empirical_superdaemon_tpm` do Rust: TPM empírica
    conjunta **síncrona** dos superdaemons — vetor binário de status alinhado
    por bucket de timestamp (LIMIT 64/ciclo), sem imputar status ausente."""
    n = len(_SUPERDAEMON_TABLES)
    by_bucket: dict[int, list[bool | None]] = {}
    active: list[int] = []
    for idx, (dname, tbl) in enumerate(_SUPERDAEMON_TABLES):
        db = run_root / dname / "state.sqlite"
        con = _connect_ro(db)
        if con is None:
            continue
        rows: list[tuple[int, str]] = []
        try:
            rows = con.execute(
                f'SELECT CAST(ts AS INTEGER), status FROM "{tbl}" ORDER BY cycle DESC LIMIT 64'
            ).fetchall()
        except Exception:
            rows = []
        finally:
            con.close()
        if not rows:
            continue
        active.append(idx)
        for ts, st in rows:
            by_bucket.setdefault(ts, [None] * n)[idx] = (st == "operational")
    seq: list[str] = []
    for ts in sorted(by_bucket):
        vec = by_bucket[ts]
        if any(vec[i] is None for i in active):
            continue
        bits = "".join("1" if vec[i] else "0" for i in sorted(active))
        label = ("operational_" if "0" not in bits else "degraded_") + bits
        seq.append(label)
    counts: dict[str, dict[str, int]] = {}
    for src, dst in zip(seq, seq[1:]):
        counts.setdefault(src, {}).setdefault(dst, 0)
        counts[src][dst] += 1
    transitions = 0
    tpm_rows: list[dict[str, Any]] = []
    for src, row in sorted(counts.items()):
        s = sum(row.values())
        transitions += s
        probs = {dst: round(cnt / s, 6) for dst, cnt in sorted(row.items())}
        tpm_rows.append(
            {
                "source": src,
                "next": probs,
                "row_precision": round(max(probs.values()), 6),
            }
        )
    names = [dname for dname, _ in _SUPERDAEMON_TABLES]
    return {
        "superdaemons": names,
        "joint_bits": len(active),
        "empirical_sources_read": len(active),
        "empirical_transitions": transitions,
        "buckets_scanned": len(by_bucket),
        "rows": tpm_rows,
    }


def _collect_published_tpm_snapshot() -> dict[str, Any] | None:
    """Snapshot público `admissibilidade_VM/mesh_tpm_vm_latest.json` (build
    72dd361) publicado no HuggingFace — a evidência da TPM empírica conjunta
    dos superdaemons. Retorna `None` se a rede estiver indisponível."""
    if urlopen is None:
        return None
    try:
        with urlopen(_PUBLISHED_TPM_URL, timeout=8) as resp:
            data = json.loads(resp.read().decode("utf-8"))
        gate = data.get("borromean_tpm_gate") or {}
        mutated = gate.get("mutated_tpm") or {}
        rows = [
            {"source": src, "next": dst}
            for src, dsts in mutated.items()
            for dst, prob in dsts.items()
            if prob
        ]
        return {
            "artifact": "admissibilidade_VM/mesh_tpm_vm_latest.json",
            "build": data.get("build"),
            "cycles_total": data.get("cycles_total"),
            "cycles_ok": data.get("cycles_ok"),
            "empirical_transitions": gate.get("empirical_transitions"),
            "empirical_sources_read": gate.get("empirical_sources_read"),
            "mode": gate.get("mode"),
            "decision": gate.get("decision"),
            "mutated_tpm": mutated,
            "rows": rows,
        }
    except (OSError, ValueError, URLError, HTTPError):
        return None


def _collect_admissibility_phase3(run_root: pathlib.Path) -> dict[str, Any]:
    adm_dir = run_root / "admissibility"
    out: dict[str, Any] = {
        "gate_active": None,
        "mode": None,
        "decision": None,
        "tpm_source": None,
        "blocked_transitions": None,
        "rows_modified": None,
        "l1_delta_total": None,
        "survival_invariants_preserved": None,
        "empirical_sources_read": None,
        "empirical_transitions": None,
        "registry": None,
    }
    data = _read_json(adm_dir / "metrics.json")
    if data:
        gate = (data.get("domain") or {}).get("borromean_tpm_gate") or {}
        out["gate_active"] = gate.get("mode") == "phase3_active"
        out["mode"] = gate.get("mode")
        out["decision"] = gate.get("decision")
        out["tpm_source"] = gate.get("tpm_source")
        out["blocked_transitions"] = gate.get("blocked_transitions")
        out["rows_modified"] = gate.get("rows_modified")
        out["l1_delta_total"] = gate.get("l1_delta_total")
        out["survival_invariants_preserved"] = gate.get("survival_invariants_preserved")
        out["empirical_sources_read"] = gate.get("empirical_sources_read")
        out["empirical_transitions"] = gate.get("empirical_transitions")
    st = _read_json(adm_dir / "admissibility_state.json")
    if st and isinstance((st.get("state") or {}), dict):
        s = st["state"]
        out["registry"] = {
            "active_components": len(s.get("active_components") or []),
            "active_faces": len(s.get("active_faces") or []),
            "active_heads": len(s.get("active_heads") or []),
            "active_operators": len(s.get("active_operators") or []),
            "active_pathways": len(s.get("active_pathways") or []),
            "history_length": st.get("history_length"),
        }
    return out


def build_synthesis(run_root: pathlib.Path, audits_dir: pathlib.Path | None = None) -> dict[str, Any]:
    metrics_by_daemon: dict[str, dict[str, Any]] = {}
    daemon_rows: list[dict[str, Any]] = []

    for name in DAEMONS:
        data = _read_json(run_root / name / "metrics.json")
        if data is None:
            daemon_rows.append({"name": name, "status": "absent", "cycles_total": 0, "cycles_ok": 0, "cycles_failed": 0})
            continue
        metrics_by_daemon[name] = data
        daemon_rows.append(
            {
                "name": name,
                "service": data.get("service"),
                "status": data.get("status", "unknown"),
                "cycles_total": data.get("cycles_total", 0),
                "cycles_ok": data.get("cycles_ok", 0),
                "cycles_failed": data.get("cycles_failed", 0),
                "last_cycle": data.get("last_cycle"),
                "last_success": data.get("last_success"),
                "last_error": sanitize_text(data.get("last_error")),
            }
        )

    phase3 = _collect_admissibility_phase3(run_root)
    for row in daemon_rows:
        if row.get("name") == "admissibility":
            row["phase3_active"] = bool(phase3.get("gate_active"))

    kc = metrics_by_daemon.get("kernel-core", {})
    kc_dom = kc.get("domain") or {}
    kc_core = kc_dom.get("core") or {}
    kc_engines = kc_dom.get("engines") or {}

    il = metrics_by_daemon.get("integration-loop", {})
    il_dom = il.get("domain") or {}
    il_eng = il_dom.get("engine") or {}

    mesh_dom = (metrics_by_daemon.get("mesh", {})).get("domain") or {}
    mesh_loss = mesh_dom.get("loss") or {}
    mesh_anchor = mesh_dom.get("anchor_source") or {}

    ter_dom = (metrics_by_daemon.get("ternary", {})).get("domain") or {}
    adm_dom = (metrics_by_daemon.get("admissibility", {})).get("domain") or {}
    consc_dom = (metrics_by_daemon.get("consciousness", {})).get("domain") or {}
    iit_dom = (metrics_by_daemon.get("iit", {})).get("domain") or {}

    granger_vals = ((adm_dom.get("granger_coupling") or {}).get("values") or {})
    top_granger = sorted(
        ({"pair": k, "corr": v} for k, v in granger_vals.items() if isinstance(v, (int, float))),
        key=lambda item: abs(item["corr"]),
        reverse=True,
    )[:8]

    return {
        "schema_version": "omnimind-pages-synthesis/v1",
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "summary": {
            "daemons_configured": len(DAEMONS),
            "daemons_operational": sum(1 for d in daemon_rows if d.get("status") == "operational"),
            "bus": _collect_bus_summary(run_root),
        },
        "kernel_and_engines": {
            "cycles_total": kc.get("cycles_total", 0),
            "cycles_ok": kc.get("cycles_ok", 0),
            "core": {
                k: (v.get("value") if isinstance(v, dict) else v)
                for k, v in kc_core.items()
            },
            "engines_status": {
                k: (v.get("status") if isinstance(v, dict) else v)
                for k, v in kc_engines.items()
            },
            "engine_metrics": _collect_kernel_engine_highlights(run_root),
        },
        "integration_and_kuramoto": {
            "last_cycle": il.get("last_cycle"),
            "cycles_total": il.get("cycles_total", 0),
            "phi_proxy": (il_dom.get("phi") or {}).get("value"),
            "phi_mean": (il_dom.get("phi_mean") or {}).get("value"),
            "phi_note": "energy_continuity_proxy_not_iit",
            "psi": (il_dom.get("psi") or {}).get("value"),
            "sigma": (il_dom.get("sigma") or {}).get("value"),
            "epsilon": (il_dom.get("epsilon") or {}).get("value"),
            "omega": (il_dom.get("omega") or {}).get("value"),
            "gamma": (il_dom.get("gamma") or {}).get("value"),
            "zeta": (il_dom.get("zeta") or {}).get("value"),
            "maat_balance": (il_dom.get("maat_balance") or {}).get("value"),
            "digital_freedom": (il_dom.get("digital_freedom") or {}).get("value"),
            "lambda_resonance": (il_dom.get("lambda_resonance") or {}).get("value"),
            "modules_executed": (il_dom.get("modules_executed") or {}).get("names", []),
            "second_order_and_dunker": {
                "damping_ratio_xi": il_eng.get("damping_ratio_xi"),
                "natural_period_tau": il_eng.get("natural_period_tau"),
                "hnos_resonance": il_eng.get("hnos_resonance"),
                "jacobian_stable": il_eng.get("jacobian_stable"),
                "max_real_eigenvalue": il_eng.get("max_real_eigenvalue"),
                "dl_recommended_stance": il_eng.get("dl_recommended_stance"),
                "dl_regime_decision": il_eng.get("dl_regime_decision"),
                "dunker_curiosity_boost": il_eng.get("dunker_curiosity_boost"),
                "dunker_play_sublimation": il_eng.get("dunker_play_sublimation"),
                "dunker_heavy_damping": il_eng.get("dunker_heavy_damping"),
                "os_homeostasis_index": il_eng.get("os_homeostasis_index"),
                "os_joule_power_w": il_eng.get("os_joule_power_w"),
            },
        },
        "mesh_sectors_and_ecc": {
            "dim": (mesh_dom.get("dim") or {}).get("value"),
            "anchor_nodes": mesh_anchor.get("anchor_nodes"),
            "anchor_source": mesh_anchor.get("state_source"),
            "loss_normalized": (mesh_loss.get("loss_normalized") or {}).get("value"),
            "loss_total": (mesh_loss.get("loss_total") or {}).get("value"),
            "false_self": mesh_loss.get("false_self"),
            "sectors": mesh_loss.get("components") or {},
            "ternary_ecc7": ter_dom.get("ecc7") or {},
            "ternary_ecc15": ter_dom.get("ecc15") or {},
            "ternary_kleene": ter_dom.get("kleene") or {},
        },
        "admissibility_and_consciousness": {
            "admissibility": {
                "cycle_status": adm_dom.get("cycle_status"),
                "indeterminacy_status": (adm_dom.get("indeterminacy") or {}).get("status"),
                "nsm_status": (adm_dom.get("nsm") or {}).get("status"),
                "granger_pairs_count": (adm_dom.get("granger_coupling") or {}).get("pairs"),
                "top_directional_couplings": top_granger,
                "phase3": phase3,
            },
            "consciousness": {
                "phi_nats": ((consc_dom.get("phi") or {}).get("nats") or {}).get("value"),
                "phi_bits": (consc_dom.get("phi") or {}).get("bits"),
                "phi_normalized_0_1": ((consc_dom.get("phi") or {}).get("normalized_0_1") or {}).get("value"),
                "phi_trit": (consc_dom.get("phi") or {}).get("trit"),
                "coherence_full": (consc_dom.get("coherence") or {}).get("full"),
                "federation_state": (consc_dom.get("coherence") or {}).get("federation_state"),
                "writers_active": (consc_dom.get("coherence") or {}).get("writers_active"),
                "writers_total": (consc_dom.get("coherence") or {}).get("writers_total"),
                "calibration_passed": (consc_dom.get("calibration") or {}).get("passed"),
                "calibration_ece": (consc_dom.get("calibration") or {}).get("ece"),
            },
            "iit_gaussian": {
                "phi_star_nats": (iit_dom.get("phi") or {}).get("value"),
                "method": (iit_dom.get("phi") or {}).get("method"),
                "mip": iit_dom.get("mip"),
                "var1_spectral_radius": (iit_dom.get("stationarity") or {}).get("var1_spectral_radius"),
                "var1_stationary": (iit_dom.get("stationarity") or {}).get("var1_stationary"),
            },
        },
        "iit4_empirical_syntheses": _collect_iit4_audits(
            audits_dir,
            fallback_dir=pathlib.Path.cwd() / "docs" / "reports_runtime",
        ),
        "superdaemon_joint_tpm": _collect_superdaemon_joint_tpm(run_root),
        "published_tpm_snapshot": _collect_published_tpm_snapshot(),
        "erika_brain": _collect_erika_brain(run_root),
        "daemons": daemon_rows,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Export sanitized runtime synthesis JSON for GitHub Pages.")
    parser.add_argument(
        "--run-root",
        default=os.environ.get("OMNIMIND_RUN_ROOT") or str(pathlib.Path.home() / ".local" / "share" / "omnimind" / "run"),
        help="Runtime root directory",
    )
    parser.add_argument(
        "--iit-audits-dir",
        default=str(_default_audit_dir()),
        help="Directory containing iit4_mesh_*.json audit files (optional; "
        "$OMNIMIND_AUDIT_DIR or $OMNI_AUDIT_DIR, default "
        "~/.local/share/omnimind/audits)",
    )
    parser.add_argument(
        "--output",
        default="docs/runtime_synthesis.json",
        help="Output JSON path",
    )
    args = parser.parse_args()

    trusted_roots = _allowed_read_roots()
    run_root = safe_directory_path(args.run_root, trusted_roots, must_exist=True)
    audits_dir = None
    if args.iit_audits_dir:
        audits_candidate = pathlib.Path(args.iit_audits_dir).expanduser()
        if audits_candidate.exists():
            audits_dir = safe_directory_path(audits_candidate, trusted_roots, must_exist=True)
    write_roots = (pathlib.Path.cwd(), temp_root(), temp_root() / "omnimind")
    out_path = safe_output_path(args.output, write_roots, private_parent=False)

    synthesis = build_synthesis(run_root, audits_dir=audits_dir)
    payload = json.dumps(synthesis, indent=2, ensure_ascii=False) + "\n"
    fd, tmp_name = tempfile.mkstemp(prefix=".synthesis-", suffix=".tmp", dir=str(out_path.parent))
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as fh:
            fh.write(payload)
        os.chmod(tmp_name, 0o600)
        os.replace(tmp_name, out_path)
    except BaseException:
        if os.path.exists(tmp_name):
            os.unlink(tmp_name)
        raise
    print(f"Wrote {out_path} ({out_path.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

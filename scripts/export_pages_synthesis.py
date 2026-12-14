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


def _collect_iit4_audits(audits_dir: pathlib.Path | None) -> list[dict[str, Any]]:
    if audits_dir is None or not audits_dir.exists():
        return []
    roots = _allowed_read_roots(audits_dir)
    out: list[dict[str, Any]] = []
    # Pick the latest run per mode (superclusters5, daemons)
    by_mode: dict[str, tuple[str, dict[str, Any]]] = {}
    for p in sorted(audits_dir.glob("iit4_mesh_*.json")):
        data = _read_json(p, allowed_roots=roots)
        if not data:
            continue
        mode = str(data.get("mode") or "unknown")
        by_mode[mode] = (p.name, data)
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
        "iit4_empirical_syntheses": _collect_iit4_audits(audits_dir),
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

# SPDX-License-Identifier: Apache-2.0
"""Analise longitudinal (somente leitura) das series temporais vivas na VM."""

from __future__ import annotations

import json
import math
import os
import sqlite3
import statistics
from pathlib import Path
from typing import Any

RUN_ROOT = Path(
    os.getenv("OMNIMIND_RUN_ROOT")
    or str(Path.home() / ".local" / "share" / "omnimind" / "run")
)
OUT_PATH = (
    Path(
        os.getenv(
            "OMNIMIND_AUDIT_DIR",
            str(Path.home() / ".local" / "share" / "omnimind" / "audits"),
        )
    )
    / "LIVE_TIME_SERIES_ANALYSIS.md"
)


def _ro(rel: str) -> sqlite3.Connection:
    path = RUN_ROOT / rel
    return sqlite3.connect(f"file:{path}?mode=ro", uri=True, timeout=5.0)


def _stats(vals: list[float]) -> dict[str, float]:
    clean = [float(v) for v in vals if v is not None and math.isfinite(float(v))]
    if not clean:
        return {"n": 0, "mean": 0.0, "std": 0.0, "min": 0.0, "max": 0.0}
    return {
        "n": len(clean),
        "mean": round(statistics.mean(clean), 4),
        "std": round(statistics.pstdev(clean), 4),
        "min": round(min(clean), 4),
        "max": round(max(clean), 4),
    }


def _pearson(xs: list[float], ys: list[float]) -> float | None:
    pairs = [
        (float(x), float(y))
        for x, y in zip(xs, ys)
        if x is not None and y is not None and math.isfinite(float(x)) and math.isfinite(float(y))
    ]
    if len(pairs) < 3:
        return None
    mx = sum(p[0] for p in pairs) / len(pairs)
    my = sum(p[1] for p in pairs) / len(pairs)
    num = sum((x - mx) * (y - my) for x, y in pairs)
    den_x = math.sqrt(sum((x - mx) ** 2 for x, _ in pairs))
    den_y = math.sqrt(sum((y - my) ** 2 for _, y in pairs))
    if den_x <= 1e-12 or den_y <= 1e-12:
        return None
    return round(num / (den_x * den_y), 4)


def analyze_dodecatiad() -> dict[str, Any]:
    con = _ro("integration-loop/federation/dodecatiad_live.sqlite")
    rows = con.execute(
        """
        SELECT cycle, phi, psi, sigma, epsilon, omega, gamma, zeta, maat, status
        FROM dodecatiad_snapshots
        WHERE cycle IS NOT NULL
        ORDER BY rowid ASC
        """
    ).fetchall()
    # Sample 600 evenly spaced payload_json rows for extended channels
    total = len(rows)
    step = max(1, total // 600)
    sampled = con.execute(
        f"""
        SELECT cycle, phi, psi, sigma, epsilon, maat, payload_json
        FROM dodecatiad_snapshots
        WHERE rowid % {step} = 0
        ORDER BY rowid ASC
        """
    ).fetchall()
    con.close()

    cols = ["phi", "psi", "sigma", "epsilon", "omega", "gamma", "zeta", "maat"]
    slices = {
        "early_1k": rows[:1000],
        "mid_1k": rows[max(0, total // 2 - 500) : max(0, total // 2 + 500)],
        "recent_1k": rows[-1000:],
    }
    slice_stats: dict[str, Any] = {}
    for name, sl in slices.items():
        if not sl:
            continue
        slice_stats[name] = {
            "cycles": f"{sl[0][0]}..{sl[-1][0]}",
            "n": len(sl),
            "metrics": {c: _stats([r[idx] for r in sl]) for idx, c in enumerate(cols, start=1)},
        }

    # Extract lambda, axe, aleph, betti_1_spectral, desire_alpha_lack, somatic_heat
    ext: dict[str, list[float]] = {
        "phi": [],
        "maat": [],
        "lambda": [],
        "axe": [],
        "aleph": [],
        "betti_1_spectral": [],
        "desire_alpha_lack": [],
        "somatic_heat": [],
    }
    for _, phi, _, _, _, maat, pjson in sampled:
        try:
            houses = (json.loads(pjson) or {}).get("houses") or {}
        except Exception:
            continue
        dbg = ((houses.get("epsilon_channels") or {}).get("epsilon_debug")) or {}
        ext["phi"].append(phi)
        ext["maat"].append(maat)
        ext["lambda"].append(houses.get("lambda"))
        ext["axe"].append(houses.get("axe"))
        ext["aleph"].append(houses.get("aleph"))
        ext["betti_1_spectral"].append(houses.get("betti_1_spectral"))
        ext["desire_alpha_lack"].append(dbg.get("desire_alpha_lack"))
        ext["somatic_heat"].append(dbg.get("somatic_heat"))

    corrs = {
        "phi_vs_maat": _pearson(ext["phi"], ext["maat"]),
        "phi_vs_axe": _pearson(ext["phi"], ext["axe"]),
        "phi_vs_aleph": _pearson(ext["phi"], ext["aleph"]),
        "phi_vs_desire_alpha_lack": _pearson(ext["phi"], ext["desire_alpha_lack"]),
        "betti1_vs_maat": _pearson(ext["betti_1_spectral"], ext["maat"]),
    }
    return {
        "total_snapshots": total,
        "cycle_range": f"{rows[0][0]}..{rows[-1][0]}" if rows else "empty",
        "slices": slice_stats,
        "extended_sample_stats": {k: _stats(v) for k, v in ext.items()},
        "correlations": corrs,
    }


def analyze_mesh() -> dict[str, Any]:
    con = _ro("mesh/state.sqlite")
    early = con.execute(
        "SELECT cycle, loss_total, false_self_dominance, operational_confidence, loss_regime, operator, anchor_source FROM mesh_cycles ORDER BY rowid ASC LIMIT 1000"
    ).fetchall()
    recent = con.execute(
        "SELECT cycle, loss_total, false_self_dominance, operational_confidence, loss_regime, operator, anchor_source FROM mesh_cycles ORDER BY rowid DESC LIMIT 1000"
    ).fetchall()
    total = con.execute("SELECT COUNT(*) FROM mesh_cycles").fetchone()[0]
    con.close()

    def _summarize(rows: list[tuple[Any, ...]]) -> dict[str, Any]:
        regimes: dict[str, int] = {}
        ops: dict[str, int] = {}
        sources: dict[str, int] = {}
        for r in rows:
            regimes[str(r[4])] = regimes.get(str(r[4]), 0) + 1
            ops[str(r[5])] = ops.get(str(r[5]), 0) + 1
            sources[str(r[6])] = sources.get(str(r[6]), 0) + 1
        return {
            "n": len(rows),
            "cycles": f"{min(r[0] for r in rows)}..{max(r[0] for r in rows)}" if rows else "empty",
            "loss_total": _stats([r[1] for r in rows]),
            "false_self_dominance": _stats([r[2] for r in rows]),
            "operational_confidence": _stats([r[3] for r in rows]),
            "regimes": regimes,
            "operators": ops,
            "anchor_sources": sources,
        }

    return {"total": total, "early_1k": _summarize(early), "recent_1k": _summarize(recent)}


def analyze_affect_and_consciousness() -> dict[str, Any]:
    con_a = _ro("affect/state.sqlite")
    a_total = con_a.execute("SELECT COUNT(*) FROM affect_cycles").fetchone()[0]
    a_recent = con_a.execute(
        "SELECT basal_neg, basal_pos, soler_neg, soler_pos, frame28_entropy, roundtrip_fidelity FROM affect_cycles ORDER BY rowid DESC LIMIT 1000"
    ).fetchall()
    con_a.close()

    con_c = _ro("consciousness/state.sqlite")
    c_total = con_c.execute("SELECT COUNT(*) FROM consciousness_cycles").fetchone()[0]
    c_cols = [r[1] for r in con_c.execute("PRAGMA table_info(consciousness_cycles)").fetchall()]
    phi_col = "phi_gaussian" if "phi_gaussian" in c_cols else ("phi" if "phi" in c_cols else None)
    c_phi = (
        _stats([r[0] for r in con_c.execute(f"SELECT {phi_col} FROM consciousness_cycles ORDER BY rowid DESC LIMIT 1000").fetchall()])
        if phi_col
        else {}
    )
    con_c.close()

    con_adm = _ro("admissibility/state.sqlite")
    adm_total = con_adm.execute("SELECT COUNT(*) FROM admissibility_cycles").fetchone()[0]
    adm_recent = con_adm.execute(
        "SELECT status, changed, active_components, active_faces, houses_count, frame_verified FROM admissibility_cycles ORDER BY rowid DESC LIMIT 1000"
    ).fetchall()
    con_adm.close()

    return {
        "affect": {
            "total": a_total,
            "recent_1k": {
                "basal_neg": _stats([r[0] for r in a_recent]),
                "basal_pos": _stats([r[1] for r in a_recent]),
                "soler_neg": _stats([r[2] for r in a_recent]),
                "soler_pos": _stats([r[3] for r in a_recent]),
                "frame28_entropy": _stats([r[4] for r in a_recent]),
                "roundtrip_fidelity": _stats([r[5] for r in a_recent]),
            },
        },
        "consciousness": {"total": c_total, "phi_col": phi_col, "recent_1k": c_phi},
        "admissibility": {
            "total": adm_total,
            "recent_1k_changed": sum(int(r[1] or 0) for r in adm_recent),
            "active_faces": _stats([r[3] for r in adm_recent]),
            "houses_count": _stats([r[4] for r in adm_recent]),
            "frame_verified_rate": round(sum(int(r[5] or 0) for r in adm_recent) / max(1, len(adm_recent)), 4),
        },
    }


def main() -> None:
    dodeca = analyze_dodecatiad()
    mesh = analyze_mesh()
    ac = analyze_affect_and_consciousness()

    lines = [
        "# Analise Longitudinal das Series Temporais Vivas (VM Local)",
        "",
        "Leitura somente-leitura (`?mode=ro`) dos bancos vivos em `~/.local/share/omnimind/run`.",
        "",
        f"## 1. Dodecatiade Viva (`dodecatiad_live.sqlite` — {dodeca['total_snapshots']} snapshots, ciclos `{dodeca['cycle_range']}`)",
        "",
        "| Janela | Ciclos | Phi (mean±std) | Psi | Sigma | Epsilon | Maat |",
        "| :--- | :--- | ---: | ---: | ---: | ---: | ---: |",
    ]
    for name, sl in dodeca["slices"].items():
        m = sl["metrics"]
        lines.append(
            f"| {name} | {sl['cycles']} | {m['phi']['mean']}±{m['phi']['std']} | "
            f"{m['psi']['mean']} | {m['sigma']['mean']} | {m['epsilon']['mean']} | {m['maat']['mean']} |"
        )
    lines.extend([
        "",
        f"- **Correlacoes (amostra espaçada n={dodeca['extended_sample_stats']['phi']['n']}):** `{json.dumps(dodeca['correlations'])}`",
        f"- **Casas estendidas (amostra):** `lambda={dodeca['extended_sample_stats']['lambda']['mean']}`, `axe={dodeca['extended_sample_stats']['axe']['mean']}`, `aleph={dodeca['extended_sample_stats']['aleph']['mean']}`, `betti_1_spectral={dodeca['extended_sample_stats']['betti_1_spectral']['mean']}`",
        "",
        f"## 2. Malha 464D & Fluxo 3 (`mesh/state.sqlite` — {mesh['total']} ciclos)",
        "",
        f"- **Early 1k (`{mesh['early_1k']['cycles']}`):** `loss_total={mesh['early_1k']['loss_total']['mean']}±{mesh['early_1k']['loss_total']['std']}`, `regimes={mesh['early_1k']['regimes']}`, `anchor={mesh['early_1k']['anchor_sources']}`",
        f"- **Recent 1k (`{mesh['recent_1k']['cycles']}`):** `loss_total={mesh['recent_1k']['loss_total']['mean']}±{mesh['recent_1k']['loss_total']['std']}` (`{mesh['recent_1k']['loss_total']['min']}..{mesh['recent_1k']['loss_total']['max']}`), `false_self={mesh['recent_1k']['false_self_dominance']['mean']}`, `regimes={mesh['recent_1k']['regimes']}`, `operators={mesh['recent_1k']['operators']}`, `anchor={mesh['recent_1k']['anchor_sources']}`",
        "",
        "## 3. Affect, Consciousness & Admissibility (Recentes 1k)",
        "",
        f"- **Affect (`{ac['affect']['total']}` ciclos):** `basal_neg={ac['affect']['recent_1k']['basal_neg']['mean']}`, `basal_pos={ac['affect']['recent_1k']['basal_pos']['mean']}`, `soler_neg={ac['affect']['recent_1k']['soler_neg']['mean']}`, `soler_pos={ac['affect']['recent_1k']['soler_pos']['mean']}`, `frame28_entropy={ac['affect']['recent_1k']['frame28_entropy']['mean']}`, `roundtrip_fidelity={ac['affect']['recent_1k']['roundtrip_fidelity']['mean']}`",
        f"- **Consciousness (`{ac['consciousness']['total']}` ciclos):** `{ac['consciousness']['phi_col']}={ac['consciousness']['recent_1k']}`",
        f"- **Admissibility (`{ac['admissibility']['total']}` ciclos):** `changed_1k={ac['admissibility']['recent_1k_changed']}`, `active_faces={ac['admissibility']['active_faces']['mean']}`, `houses_count={ac['admissibility']['houses_count']['mean']}`, `frame_verified_rate={ac['admissibility']['frame_verified_rate']}`",
        "",
    ])
    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_text("\n".join(lines), encoding="utf-8")
    os.chmod(OUT_PATH, 0o600)
    print(f"Wrote {OUT_PATH}")


if __name__ == "__main__":
    main()

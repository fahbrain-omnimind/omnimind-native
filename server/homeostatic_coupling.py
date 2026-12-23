# SPDX-License-Identifier: Apache-2.0
"""Acoplamento homeostatico bidirecional: Cerebro Simbolico <-> Cerebro Homeostatico <-> Corpo.

Fecha o hiato entre o modelo LLM (cerebro simbolico), os daemons Rust
(mesh 464D, affect Panksepp/Soler, consciousness, integration-loop) e o
banco do gemeo soberano (sovereign_gemelo_runtime.sqlite), sem contaminar
o prompt em modo observador.
"""

from __future__ import annotations

import hashlib
import json
import math
import os
import sqlite3
import tempfile
import time
from pathlib import Path
from typing import Any

try:
    import numpy as np
except ImportError:  # pragma: no cover
    np = None  # type: ignore[assignment]

MESH_DIM = 464
DEFAULT_RUN_ROOT = Path(
    os.getenv("OMNIMIND_RUN_ROOT")
    or str(Path.home() / ".local" / "share" / "omnimind" / "run")
)
DEFAULT_ANCHOR_DB = Path(
    os.getenv("OMNI_MESH_ANCHOR_DB", str(DEFAULT_RUN_ROOT / "mesh_anchor.sqlite"))
)
DEFAULT_MPS_BIN = Path(
    os.getenv("OMNI_SERVER_MPS_BIN", str(Path.home() / ".local" / "share" / "omnimind" / "mps" / "mps.bin"))
)
_PREV_MPS_BY_MODEL: dict[str, Any] = {}

_SCHEMA_SQL = """
CREATE TABLE IF NOT EXISTS llm_coupling_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_utc TEXT NOT NULL,
    model_id TEXT NOT NULL,
    prompt_tokens INTEGER NOT NULL,
    completion_tokens INTEGER NOT NULL,
    finish_reason TEXT NOT NULL,
    latency_s REAL NOT NULL,
    hidden_norm_mean REAL,
    hidden_norm_std REAL,
    chi_eff_mean REAL,
    twonn_dim REAL,
    svd_entropy_mean REAL,
    contract_drift REAL,
    fidelity_chi4 REAL,
    mesh_regime TEXT,
    mesh_loss REAL,
    mesh_confidence REAL,
    mesh_anchor_source TEXT,
    affect_dominant TEXT,
    affect_trytes_sum INTEGER,
    integration_phi REAL,
    anchor_edges_written INTEGER NOT NULL
);
"""

_EXTRA_COLUMNS = (
    ("chi_eff_mean", "REAL"),
    ("twonn_dim", "REAL"),
    ("svd_entropy_mean", "REAL"),
    ("contract_drift", "REAL"),
    ("fidelity_chi4", "REAL"),
    ("dodecatiad_live_cycle", "INTEGER"),
    ("dodecatiad_live_phi", "REAL"),
    ("dodecatiad_live_maat", "REAL"),
    ("dodecatiad_live_json", "TEXT"),
    ("dodecatiad_v2_json", "TEXT"),
)


def _ensure_schema(conn: sqlite3.Connection) -> None:
    conn.executescript(_SCHEMA_SQL)
    existing = {
        row[1]
        for row in conn.execute("PRAGMA table_info(llm_coupling_events)").fetchall()
    }
    for col, col_type in _EXTRA_COLUMNS:
        if col not in existing:
            conn.execute(f"ALTER TABLE llm_coupling_events ADD COLUMN {col} {col_type}")


def twonn_dim(vecs: Any) -> float | None:
    """TwoNN intrinsic dimension estimator (Facco et al. 2017) over layer trajectory."""
    if np is None or vecs is None:
        return None
    x = np.asarray(vecs, dtype=np.float64)
    if x.ndim != 2 or x.shape[0] < 4:
        return None
    x = x[np.isfinite(x).all(axis=1)]
    if x.shape[0] < 4:
        return None
    diffs = x[:, None, :] - x[None, :, :]
    dists = np.linalg.norm(diffs, axis=-1)
    np.fill_diagonal(dists, np.inf)
    sorted_d = np.sort(dists, axis=1)
    r1 = sorted_d[:, 0]
    r2 = sorted_d[:, 1]
    mask = np.isfinite(r1) & np.isfinite(r2) & (r1 > 1e-12) & (r2 >= r1)
    if int(mask.sum()) < 3:
        return None
    log_mus = np.log(r2[mask] / r1[mask])
    s = float(np.sum(log_mus))
    if s <= 1e-12:
        return None
    return round(float(len(log_mus) / s), 4)


def mps_bond_curve(
    vecs: Any, chis: tuple[int, ...] = (1, 2, 4, 8, 16, 32)
) -> dict[str, Any] | None:
    """Extrai eff_rank_mean, TwoNN e curva de fidelidade MPS sobre vetores 2D."""
    if np is None or vecs is None:
        return None
    arr = np.asarray(vecs)
    if arr.ndim != 2 or arr.shape[0] == 0 or arr.shape[1] == 0:
        return None
    n_layers, d_dim = arr.shape
    d1 = math.isqrt(d_dim)
    while d1 > 1 and (d_dim % d1) != 0:
        d1 -= 1
    d2 = d_dim // max(1, d1)
    hub_idxs = sorted({0, n_layers // 4, n_layers // 2, (3 * n_layers) // 4, n_layers - 1})

    curve: dict[str, list[float]] = {f"chi_{c}": [] for c in chis}
    eff_ranks: list[float] = []
    for idx in hub_idxs:
        mat = arr[idx].astype(np.float32).reshape(d1, d2)
        s = np.linalg.svd(mat, compute_uv=False)
        p = s ** 2
        total = float(p.sum())
        if total <= 1e-12:
            continue
        p_norm = p / total
        p_pos = p_norm[p_norm > 1e-12]
        eff_ranks.append(float(math.exp(-(p_pos * np.log(p_pos)).sum())))
        for c in chis:
            k = min(c, len(p))
            curve[f"chi_{c}"].append(float(p[:k].sum() / total))

    return {
        "n_layers": int(n_layers),
        "hidden_dim": int(d_dim),
        "matrix_shape": [int(d1), int(d2)],
        "eff_rank_mean": round(float(np.mean(eff_ranks)), 4) if eff_ranks else None,
        "twonn_dim": twonn_dim(arr),
        "twonn_valid": bool(n_layers >= 200 and d_dim * 10 < n_layers),
        "fidelity_by_chi": {
            k: round(float(np.mean(v)), 6) if v else None for k, v in curve.items()
        },
    }


def layer_band_profile(vecs: Any) -> tuple[float, float, float] | None:
    """Extrai energia normalizada por faixa de profundidade (early, mid, late)."""
    if np is None or vecs is None:
        return None
    arr = np.asarray(vecs)
    if arr.ndim != 2 or arr.shape[0] < 3:
        return None
    norms = [float(abs(row).mean()) for row in arr]
    n = len(norms)
    t1 = max(1, n // 3)
    t2 = max(t1 + 1, (2 * n) // 3)
    early = sum(norms[:t1]) / t1
    mid = sum(norms[t1:t2]) / max(1, t2 - t1)
    late = sum(norms[t2:]) / max(1, n - t2)
    total = early + mid + late
    if total <= 1e-12:
        return (1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0)
    return (round(early / total, 6), round(mid / total, 6), round(late / total, 6))


def _as_float(val: Any) -> float | None:
    if isinstance(val, dict):
        val = val.get("value")
    if val is None:
        return None
    try:
        return float(val)
    except (TypeError, ValueError):
        return None


def _read_json(path: Path) -> dict[str, Any] | None:
    try:
        if not path.exists():
            return None
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


_DODECA_LIVE_KEYS = (
    "phi",
    "psi",
    "sigma",
    "epsilon",
    "lambda",
    "axe",
    "aleph",
    "plit_contradiction",
    "maat",
    "omega",
    "gamma",
    "zeta",
)


def read_backup_alert(run_root: Path | None = None, max_age_s: float = 3600.0) -> dict[str, Any]:
    """Le o status do ultimo backup e sinaliza falha ou atraso > max_age_s."""
    root = run_root or DEFAULT_RUN_ROOT
    data = _read_json(root / "backup_alert.json")
    if not isinstance(data, dict):
        return {"present": False, "ok": False, "stale": True, "age_s": None, "status": "missing", "detail": "backup_alert.json absent"}
    ts = _as_float(data.get("ts"))
    age_s = round(max(0.0, time.time() - ts), 1) if ts is not None else None
    ok = bool(data.get("ok"))
    stale = age_s is None or age_s > max_age_s
    status = "ok" if (ok and not stale) else ("alert_failed" if not ok else "alert_stale")
    return {
        "present": True,
        "ok": ok,
        "stale": stale,
        "age_s": age_s,
        "status": status,
        "detail": str(data.get("detail") or ""),
    }


def _read_dodecatiad_live(root: Path) -> dict[str, Any] | None:
    """Le o snapshot vivo da Dodecatiade do servidor (fail-open)."""
    raw = _read_json(root / "integration-loop" / "federation" / "dodecatiad_live.json")
    if not isinstance(raw, dict):
        return None
    houses_raw = raw.get("houses") if isinstance(raw.get("houses"), dict) else {}
    houses: dict[str, float] = {}
    for key in _DODECA_LIVE_KEYS:
        val = _as_float(houses_raw.get(key))
        if val is not None:
            houses[key] = round(val, 6)
    if not houses:
        return None
    return {
        "cycle": raw.get("cycle"),
        "timestamp_utc": raw.get("timestamp_utc"),
        "canonical_source": raw.get("canonical_source"),
        "houses": houses,
    }


def load_mps_bin(mps_path: Path | None = None) -> Any:
    """Carrega hidden states [n_layers, hidden_size] do mps.bin gravado pelo cb_eval."""
    if np is None:
        return None
    target = mps_path or DEFAULT_MPS_BIN
    meta_path = Path(f"{target}.meta")
    if not target.is_file() or not meta_path.is_file():
        return None
    try:
        meta_txt = meta_path.read_text(encoding="utf-8", errors="replace").strip()
        n_layers = 0
        hidden_size = 0
        parts = meta_txt.split()
        if len(parts) >= 2 and parts[0].isdigit() and parts[1].isdigit():
            n_layers, hidden_size = int(parts[0]), int(parts[1])
        else:
            meta: dict[str, int] = {}
            for line in meta_txt.splitlines():
                if "=" in line:
                    k, v = line.split("=", 1)
                    try:
                        meta[k.strip()] = int(v.strip())
                    except ValueError:
                        pass
            n_layers = int(meta.get("n_layers", 0))
            hidden_size = int(meta.get("hidden_size", 0))
        if n_layers < 1 or hidden_size < 2:
            return None
        need = n_layers * hidden_size
        raw = np.fromfile(target, dtype=np.float32)
        if raw.size < need:
            return None
        arr = raw[:need].reshape(n_layers, hidden_size)
        if not np.isfinite(arr).all():
            return None
        return arr
    except Exception:
        return None


def get_and_update_prev_mps(model_id: str, current: Any) -> Any:
    """Retorna o snapshot MPS anterior para o modelo e atualiza o cache para Psi."""
    if np is None or current is None:
        return None
    prev = _PREV_MPS_BY_MODEL.get(model_id)
    arr_copy = np.asarray(current, dtype=np.float32).copy()
    _PREV_MPS_BY_MODEL[model_id] = arr_copy
    if prev is not None and getattr(prev, "shape", None) == arr_copy.shape:
        return prev
    return None


def compute_dodecatiad_v2(
    vecs: Any,
    mesh_contract: dict[str, Any] | None = None,
    prev_vecs: Any = None,
) -> dict[str, Any] | None:
    """Calcula as 12 casas da Dodecatiade V2 a partir de hidden states [n, d]."""
    if np is None or vecs is None:
        return None
    try:
        from .dodecatiad_v2 import compute_dodecatiad_v2_from_hidden_state
    except ImportError:
        from server.dodecatiad_v2 import compute_dodecatiad_v2_from_hidden_state

    try:
        arr = np.asarray(vecs, dtype=np.float32)
        if arr.ndim != 2 or arr.shape[0] < 1 or arr.shape[1] < 2:
            return None
        prev_arr = None
        if prev_vecs is not None:
            cand = np.asarray(prev_vecs, dtype=np.float32)
            if cand.shape == arr.shape:
                prev_arr = cand
        houses = compute_dodecatiad_v2_from_hidden_state(
            arr,
            prev_hidden_state=prev_arr,
            mesh_contract=mesh_contract,
        )
        return {k: round(float(v), 6) for k, v in houses.items()}
    except Exception:
        return None


def read_homeostatic_state(run_root: Path | None = None) -> dict[str, Any]:
    """Le o estado vivo dos daemons homeostaticos em run_root (fail-open)."""
    root = run_root or DEFAULT_RUN_ROOT
    mesh_raw = _read_json(root / "mesh" / "metrics.json") or {}
    affect_raw = _read_json(root / "affect" / "metrics.json") or {}
    cons_raw = _read_json(root / "consciousness" / "metrics.json") or {}
    loop_raw = _read_json(root / "integration-loop" / "metrics.json") or {}
    kernel_raw = _read_json(root / "kernel-core" / "metrics.json") or {}
    dodeca_live = _read_dodecatiad_live(root)

    mesh_dom = mesh_raw.get("domain") or {}
    mesh_loss = mesh_dom.get("loss") or {}
    mesh_fs = mesh_loss.get("false_self") or {}
    mesh_anchor = mesh_dom.get("anchor_source") or {}

    affect_dom = affect_raw.get("domain") or {}
    panksepp_dom = affect_dom.get("panksepp") or {}
    panksepp = panksepp_dom.get("systems") or []
    dominant_panksepp = panksepp_dom.get("dominant_panksepp")
    if dominant_panksepp is None and panksepp:
        top = max(panksepp, key=lambda s: float(s.get("intensity") or 0.0))
        dominant_panksepp = top.get("system")
    basal_affects = (affect_dom.get("basal") or {}).get("affects") or {}
    if isinstance(basal_affects, dict):
        basais = [
            {
                "name": name,
                "intensity": a.get("value"),
                "zscore": a.get("zscore"),
                "trit": a.get("trit"),
                "channel": a.get("channel"),
            }
            for name, a in sorted(basal_affects.items())
            if isinstance(a, dict)
        ]
    else:
        basais = [
            {
                "name": a.get("name"),
                "intensity": a.get("value"),
                "zscore": a.get("zscore"),
                "trit": a.get("trit"),
                "channel": a.get("channel"),
            }
            for a in basal_affects
            if isinstance(a, dict)
        ]
    panksepp_systems = [
        {
            "system": s.get("system"),
            "intensity": s.get("intensity"),
            "z_abs_max": s.get("z_abs_max"),
            "fault": s.get("fault"),
        }
        for s in panksepp
        if isinstance(s, dict)
    ]
    soler = affect_dom.get("soler") or {}
    trytes = affect_dom.get("trytes") or {}

    loop_dom = loop_raw.get("domain") or {}
    spiking_shadow = (loop_dom.get("engine") or {}).get("spiking_shadow") or {}
    spiking_q_eta = _as_float((spiking_shadow.get("energy_rank") or {}).get("q_eta"))
    spiking_sinthoma_active = (spiking_shadow.get("fourth_knot") or {}).get("active")
    spiking_action = spiking_shadow.get("action")
    if spiking_q_eta is None and (root / "integration-loop" / "state.sqlite").is_file():
        try:
            with sqlite3.connect(f"file:{root / 'integration-loop' / 'state.sqlite'}?mode=ro", uri=True, timeout=1.0) as _con:
                _row = _con.execute(
                    "SELECT spiking_q_eta, spiking_sinthoma_active, spiking_action FROM shadow_cycles ORDER BY rowid DESC LIMIT 1"
                ).fetchone()
                if _row:
                    spiking_q_eta = _as_float(_row[0])
                    spiking_sinthoma_active = bool(_row[1]) if _row[1] is not None else None
                    spiking_action = _row[2]
        except Exception:
            pass
    kernel_dom = kernel_raw.get("domain") or {}
    freud_m = ((kernel_dom.get("engines") or {}).get("freud10d") or {}).get("metrics") or {}

    def _km(k: str) -> float | None:
        entry = freud_m.get(k)
        if isinstance(entry, dict):
            return _as_float(entry.get("value"))
        return _as_float(entry)

    return {
        "mesh": {
            "cycles_total": mesh_raw.get("cycles_total"),
            "regime": (mesh_loss.get("regime") or {}).get("value"),
            "loss_local": (mesh_loss.get("loss_local") or {}).get("value"),
            "loss_total": (mesh_loss.get("loss_total") or {}).get("value"),
            "false_self_dominance": mesh_fs.get("dominance"),
            "operational_confidence": (mesh_loss.get("operational_confidence") or {}).get("value"),
            "anchor_source": mesh_anchor.get("value"),
            "state_source": mesh_anchor.get("state_source"),
            "norm_s": (mesh_dom.get("norm_s") or {}).get("value"),
        },
        "affect": {
            "cycles_total": affect_raw.get("cycles_total"),
            "dominant_panksepp": dominant_panksepp,
            "latent_panksepp": panksepp_dom.get("latent_panksepp"),
            "latent_z_max": _as_float(panksepp_dom.get("latent_z_max")),
            "polyphonic_axis": panksepp_dom.get("polyphonic_axis"),
            "panksepp_systems": panksepp_systems,
            "basais": basais,
            "soler_neg": soler.get("neg"),
            "soler_pos": soler.get("pos"),
            "soler_negated": soler.get("negated"),
            "trytes_sum": trytes.get("sum"),
        },
        "consciousness": {
            "cycles_total": cons_raw.get("cycles_total"),
            "status": cons_raw.get("status"),
        },
        "integration_loop": {
            "cycles_total": loop_raw.get("cycles_total"),
            "status": loop_raw.get("status"),
            "phi": _as_float(loop_dom.get("phi") or loop_raw.get("phi")),
            "spiking_q_eta": spiking_q_eta,
            "spiking_sinthoma_active": spiking_sinthoma_active,
            "spiking_action": spiking_action,
        },
        "kernel_core": {
            "cycles_total": kernel_raw.get("cycles_total"),
            "status": kernel_raw.get("status"),
            "freud_omega": _km("consciousness_omega"),
            "freud_tension": _km("tension"),
            "sketch_8192_dim": _km("sketch_8192_dim"),
            "sketch_8192_l2": _km("sketch_8192_l2"),
            "sketch_8192_ipr": _km("sketch_8192_ipr"),
            "sketch_8192_abs_max": _km("sketch_8192_abs_max"),
            "sketch_8192_active_scales": _km("sketch_8192_active_scales"),
        },
        "dodecatiad_live": dodeca_live,
    }


def _open_history_db(path: Path) -> sqlite3.Connection:
    conn = sqlite3.connect(str(path), timeout=5)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.execute("PRAGMA busy_timeout=5000")
    return conn


def update_mesh_anchor(
    anchor_db: Path,
    *,
    model_id: str,
    prompt_tokens: int,
    completion_tokens: int,
    finish_reason: str,
    latency_s: float,
    hidden_norm_mean: float | None = None,
    hidden_norm_std: float | None = None,
    chi_eff_mean: float | None = None,
    twonn_value: float | None = None,
    contract_drift: float | None = None,
    layer_bands: tuple[float, float, float] | None = None,
) -> int:
    """Atualiza o SQLite da ancora local da malha 464D com o rastro do turno LLM."""
    anchor_db.parent.mkdir(parents=True, exist_ok=True)
    # Arestas escalam com tokens, chi_eff e drift do turno (min 12, max 128).
    energy = max(1, completion_tokens) + (prompt_tokens // 8)
    if finish_reason == "length":
        energy += 256
    if chi_eff_mean is not None:
        energy += int(chi_eff_mean * 8)
    if contract_drift is not None:
        energy += int(contract_drift * 32)
    n_edges = max(12, min(128, 12 + energy // 24))

    sig = (
        f"{model_id}|{prompt_tokens}|{completion_tokens}|{finish_reason}|"
        f"{latency_s:.3f}|{hidden_norm_mean or 0.0:.6f}|{hidden_norm_std or 0.0:.6f}|"
        f"{chi_eff_mean or 0.0:.4f}|{twonn_value or 0.0:.4f}|{contract_drift or 0.0:.4f}"
    ).encode("utf-8")

    edges: list[tuple[int, int]] = []
    seen: set[tuple[int, int]] = set()
    if layer_bands is not None:
        # Projeta cada faixa de camada no subespaco canonico correspondente de structure.rs:
        # early -> Ferenczi(64..128) + Groddeck(272..304) + NasioPain(304..336)
        # mid   -> Klein(128..160) + Winnicott(160..192) + NasioRev(336..368)
        # late  -> Freud(0..64) + Dolto(192..256) + Lacan(256..272)
        # reg   -> Regulatorios(368..464) modulados por drift/length
        early_pool = list(range(64, 128)) + list(range(272, 336))
        mid_pool = list(range(128, 192)) + list(range(336, 368))
        late_pool = list(range(0, 64)) + list(range(192, 272))
        reg_pool = list(range(368, 464))
        w_e, w_m, w_l = layer_bands
        reg_frac = min(0.35, max(0.08, (contract_drift or 0.0) * 0.25 + (0.15 if finish_reason == "length" else 0.0)))
        rem = 1.0 - reg_frac
        quotas = [
            (early_pool, max(2, int(round(n_edges * rem * w_e)))),
            (mid_pool, max(2, int(round(n_edges * rem * w_m)))),
            (late_pool, max(2, int(round(n_edges * rem * w_l)))),
            (reg_pool, max(2, int(round(n_edges * reg_frac)))),
        ]
        block = 0
        for pool, target_k in quotas:
            added = 0
            while added < target_k and len(edges) < n_edges + 8:
                digest = hashlib.sha256(sig + block.to_bytes(4, "little")).digest()
                block += 1
                for i in range(0, len(digest) - 3, 4):
                    src = pool[int.from_bytes(digest[i : i + 2], "little") % len(pool)]
                    dst = pool[int.from_bytes(digest[i + 2 : i + 4], "little") % len(pool)]
                    if src != dst and (src, dst) not in seen:
                        seen.add((src, dst))
                        edges.append((src, dst))
                        added += 1
                        if added >= target_k:
                            break
    else:
        block = 0
        while len(edges) < n_edges:
            digest = hashlib.sha256(sig + block.to_bytes(4, "little")).digest()
            block += 1
            for i in range(0, len(digest) - 3, 4):
                src = int.from_bytes(digest[i : i + 2], "little") % MESH_DIM
                dst = int.from_bytes(digest[i + 2 : i + 4], "little") % MESH_DIM
                if src != dst and (src, dst) not in seen:
                    seen.add((src, dst))
                    edges.append((src, dst))
                    if len(edges) >= n_edges:
                        break

    history_db = anchor_db.with_name(f"{anchor_db.stem}_history{anchor_db.suffix}")
    hconn = _open_history_db(history_db)
    try:
        hconn.execute(
            "CREATE TABLE IF NOT EXISTS anchor_meta ("
            "generation INTEGER PRIMARY KEY AUTOINCREMENT, "
            "ts_utc TEXT NOT NULL, model_id TEXT NOT NULL, n_edges INTEGER NOT NULL)"
        )
        hconn.execute(
            "CREATE TABLE IF NOT EXISTS anchor_edges ("
            "generation INTEGER NOT NULL, src INTEGER NOT NULL, dst INTEGER NOT NULL)"
        )
        ts_utc = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        cur = hconn.execute(
            "INSERT INTO anchor_meta (ts_utc, model_id, n_edges) VALUES (?, ?, ?)",
            (ts_utc, model_id, len(edges)),
        )
        gen = int(cur.lastrowid)
        hconn.executemany(
            "INSERT INTO anchor_edges (generation, src, dst) VALUES (?, ?, ?)",
            ((gen, s, d) for s, d in edges),
        )
        # Janela homeostatica cumulativa das ultimas 5 geracoes
        hconn.execute("DELETE FROM anchor_edges WHERE generation <= ?", (gen - 5,))
        hconn.execute("DELETE FROM anchor_meta WHERE generation <= ?", (gen - 5,))
        window_edges = hconn.execute(
            "SELECT DISTINCT src, dst FROM anchor_edges"
        ).fetchall()
        hconn.commit()
    finally:
        hconn.close()

    fd, tmp_name = tempfile.mkstemp(
        dir=anchor_db.parent, prefix=f".{anchor_db.name}."
    )
    tmp = Path(tmp_name)
    try:
        os.close(fd)
        conn = sqlite3.connect(str(tmp), timeout=5)
        try:
            conn.execute("CREATE TABLE nodes (nid INTEGER PRIMARY KEY, ntype TEXT NOT NULL)")
            conn.execute("CREATE TABLE edges (src INTEGER, dst INTEGER)")
            conn.executemany(
                "INSERT INTO nodes (nid, ntype) VALUES (?, 'area')",
                ((nid,) for nid in range(MESH_DIM)),
            )
            conn.executemany("INSERT INTO edges (src, dst) VALUES (?, ?)", window_edges)
            conn.commit()
        finally:
            conn.close()
        os.replace(tmp, anchor_db)
    except BaseException:
        tmp.unlink(missing_ok=True)
        raise
    return len(window_edges)


def discharge_turn(
    *,
    gemelo_db: Path,
    anchor_db: Path | None,
    run_root: Path | None,
    model_id: str,
    prompt_tokens: int,
    completion_tokens: int,
    finish_reason: str,
    latency_s: float,
    hidden_norm_mean: float | None = None,
    hidden_norm_std: float | None = None,
    chi_eff_mean: float | None = None,
    twonn_value: float | None = None,
    svd_entropy_mean: float | None = None,
    contract_drift: float | None = None,
    fidelity_chi4: float | None = None,
    layer_bands: tuple[float, float, float] | None = None,
    dodecatiad_v2: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Descarrega a assinatura do turno LLM no cerebro homeostatico e no SQLite."""
    edges_written = 0
    if anchor_db is not None:
        try:
            edges_written = update_mesh_anchor(
                anchor_db,
                model_id=model_id,
                prompt_tokens=prompt_tokens,
                completion_tokens=completion_tokens,
                finish_reason=finish_reason,
                latency_s=latency_s,
                hidden_norm_mean=hidden_norm_mean,
                hidden_norm_std=hidden_norm_std,
                chi_eff_mean=chi_eff_mean,
                twonn_value=twonn_value,
                contract_drift=contract_drift,
                layer_bands=layer_bands,
            )
        except (OSError, sqlite3.Error):
            edges_written = 0

    state = read_homeostatic_state(run_root)
    mesh = state["mesh"]
    affect = state["affect"]
    loop = state["integration_loop"]

    vault = _get_unconscious_vault()
    if vault is not None:
        ll = _as_float(mesh.get("loss_local"))
        fs = _as_float(mesh.get("false_self_dominance"))
        sn = _as_float(affect.get("soler_neg"))
        l_norm = max(0.0, min(1.0, (ll / 1.3) if ll is not None else 0.35))
        f_norm = max(0.0, min(1.0, (fs or 0.0) / 4.0))
        n_norm = max(0.0, min(1.0, sn or 0.0))
        t_val = 0.60 * l_norm + 0.25 * f_norm + 0.15 * n_norm
        if t_val > 0.370 or finish_reason not in {"stop", "length"}:
            try:
                vault.repress_memory(
                    [l_norm, f_norm, n_norm, t_val],
                    {"model_id": model_id, "finish_reason": finish_reason},
                )
            except Exception:
                pass
    dodeca_live = state.get("dodecatiad_live") or {}
    dodeca_live_houses = dodeca_live.get("houses") or {}
    dodeca_live_cycle = dodeca_live.get("cycle")
    dodeca_live_phi = _as_float(dodeca_live_houses.get("phi"))
    dodeca_live_maat = _as_float(dodeca_live_houses.get("maat"))
    dodeca_live_json = json.dumps(dodeca_live, sort_keys=True) if dodeca_live else None
    dodeca_v2_json = json.dumps(dodecatiad_v2, sort_keys=True) if dodecatiad_v2 else None
    ts_utc = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())

    gemelo_db.parent.mkdir(parents=True, exist_ok=True)
    conn = _open_history_db(gemelo_db)
    try:
        try:
            _ensure_schema(conn)
            conn.execute(
                """
                INSERT INTO llm_coupling_events (
                    ts_utc, model_id, prompt_tokens, completion_tokens,
                    finish_reason, latency_s, hidden_norm_mean, hidden_norm_std,
                    chi_eff_mean, twonn_dim, svd_entropy_mean, contract_drift,
                    fidelity_chi4, mesh_regime, mesh_loss, mesh_confidence,
                    mesh_anchor_source, affect_dominant, affect_trytes_sum,
                    integration_phi, anchor_edges_written,
                    dodecatiad_live_cycle, dodecatiad_live_phi, dodecatiad_live_maat,
                    dodecatiad_live_json, dodecatiad_v2_json
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    ts_utc,
                    model_id,
                    int(prompt_tokens),
                    int(completion_tokens),
                    finish_reason,
                    round(float(latency_s), 4),
                    hidden_norm_mean,
                    hidden_norm_std,
                    chi_eff_mean,
                    twonn_value,
                    svd_entropy_mean,
                    contract_drift,
                    fidelity_chi4,
                    mesh.get("regime"),
                    mesh.get("loss_total"),
                    mesh.get("operational_confidence"),
                    mesh.get("anchor_source"),
                    affect.get("dominant_panksepp"),
                    affect.get("trytes_sum"),
                    loop.get("phi"),
                    edges_written,
                    int(dodeca_live_cycle) if dodeca_live_cycle is not None else None,
                    dodeca_live_phi,
                    dodeca_live_maat,
                    dodeca_live_json,
                    dodeca_v2_json,
                ),
            )
            conn.commit()
        finally:
            conn.close()
    except sqlite3.Error:
        pass

    bus_seq: int | None = None
    try:
        from server.bus_client import publish_bus_event

        bus_seq = publish_bus_event(
            topic="erika.llm",
            origin="erika_server",
            msg_type="turn",
            payload={
                "ts_utc": ts_utc,
                "model_id": model_id,
                "prompt_tokens": int(prompt_tokens),
                "completion_tokens": int(completion_tokens),
                "finish_reason": finish_reason,
                "latency_s": round(float(latency_s), 4),
                "chi_eff_mean": chi_eff_mean,
                "twonn_dim": twonn_value,
                "contract_drift": contract_drift,
                "fidelity_chi4": fidelity_chi4,
                "anchor_edges_written": edges_written,
                "mesh_regime": mesh.get("regime"),
                "mesh_loss": mesh.get("loss_total"),
                "affect_dominant": affect.get("dominant_panksepp"),
                "dodecatiad_live_cycle": dodeca_live_cycle,
                "dodecatiad_live_phi": dodeca_live_phi,
                "dodecatiad_live_maat": dodeca_live_maat,
                "dodecatiad_v2": dodecatiad_v2,
            },
            correlation_id=f"{model_id}:{ts_utc}",
            run_root=run_root,
        )
    except Exception:
        bus_seq = None

    return {
        "ts_utc": ts_utc,
        "anchor_edges_written": edges_written,
        "chi_eff_mean": chi_eff_mean,
        "twonn_dim": twonn_value,
        "fidelity_chi4": fidelity_chi4,
        "dodecatiad_v2": dodecatiad_v2,
        "bus_seq": bus_seq,
        "state": state,
    }


_UNCONSCIOUS_VAULT: Any = None
_UNCONSCIOUS_FAILED: bool = False
_UNCONSCIOUS_FAILURE_REASON: str | None = None
_UNCONSCIOUS_FAIL_OPEN_COUNT: int = 0


def _get_unconscious_vault() -> Any | None:
    """Lazy-init CKKS EncryptedUnconsciousLayer (strictly no mock fallback)."""
    global _UNCONSCIOUS_VAULT, _UNCONSCIOUS_FAILED, _UNCONSCIOUS_FAILURE_REASON, _UNCONSCIOUS_FAIL_OPEN_COUNT
    if _UNCONSCIOUS_FAILED:
        _UNCONSCIOUS_FAIL_OPEN_COUNT += 1
        return None
    if _UNCONSCIOUS_VAULT is not None:
        return _UNCONSCIOUS_VAULT
    try:
        try:
            from .encrypted_unconscious import EncryptedUnconsciousLayer
        except ImportError:
            from server.encrypted_unconscious import EncryptedUnconsciousLayer
        _UNCONSCIOUS_VAULT = EncryptedUnconsciousLayer(security_level=128, max_memories=16)
        return _UNCONSCIOUS_VAULT
    except Exception as exc:
        import logging
        _UNCONSCIOUS_FAILED = True
        _UNCONSCIOUS_FAILURE_REASON = f"{type(exc).__name__}: {exc}"
        _UNCONSCIOUS_FAIL_OPEN_COUNT += 1
        logging.getLogger("homeostatic_coupling").warning(
            "EncryptedUnconsciousLayer fail-open (_UNCONSCIOUS_FAILED=True): %s",
            _UNCONSCIOUS_FAILURE_REASON,
        )
        return None


def compute_band_modulated_sampling(
    *,
    run_root: Path | None = None,
    base_temperature: float | None = None,
    base_top_p: float | None = None,
    gate: float = 0.0,
) -> dict[str, Any]:
    """Calcula modulacao sutil por bandas + influencia homomorfica CKKS (suporta polaridade invertida)."""
    gate_clamped = max(-1.0, min(1.0, float(gate)))
    base_temp = 0.7 if base_temperature is None else float(base_temperature)
    base_p = 0.95 if base_top_p is None else float(base_top_p)
    state = read_homeostatic_state(run_root)
    mesh = state.get("mesh") or {}
    affect = state.get("affect") or {}
    loss_local = _as_float(mesh.get("loss_local"))
    loss_total = _as_float(mesh.get("loss_total"))
    false_self = _as_float(mesh.get("false_self_dominance"))
    soler_neg = _as_float(affect.get("soler_neg"))

    import math as _math

    loss_norm = (
        max(0.0, min(1.0, loss_local / 1.3))
        if loss_local is not None
        else max(0.0, min(1.0, (loss_total or 0.35) / 0.75))
    )
    fs_norm = max(0.0, min(1.0, (false_self or 0.0) / 4.0))
    neg_norm = max(0.0, min(1.0, soler_neg or 0.0))
    latent_z_max = _as_float(affect.get("latent_z_max"))
    z_damped = _math.tanh(abs(latent_z_max) / 6.0) if latent_z_max is not None else 0.0
    raw_tension = max(
        0.0,
        min(1.0, 0.55 * loss_norm + 0.22 * fs_norm + 0.13 * neg_norm + 0.10 * z_damped),
    )

    vault = _get_unconscious_vault()
    unconscious_inf = 0.0
    stored_ciphertexts = 0
    if vault is not None:
        st = vault.status()
        stored_ciphertexts = int(st.get("stored_ciphertexts") or 0)
        if stored_ciphertexts > 0:
            try:
                unconscious_inf = float(
                    vault.unconscious_influence([loss_norm, fs_norm, neg_norm, raw_tension])
                )
            except Exception:
                unconscious_inf = 0.0

    tension = max(0.0, min(1.0, raw_tension + 0.05 * _math.tanh(unconscious_inf)))

    if abs(gate_clamped) <= 1e-6:
        _TAIL_AUDITOR.record(tension, "sham_clamped", False)
        return {
            "gate": 0.0,
            "active": False,
            "band": "sham_clamped",
            "tension": round(tension, 6),
            "latent_z_max": latent_z_max,
            "z_damped": round(z_damped, 6),
            "unconscious_influence": round(unconscious_inf, 6),
            "unconscious_ciphertexts": stored_ciphertexts,
            "unconscious_fail_open": _UNCONSCIOUS_FAILED,
            "unconscious_fail_open_count": _UNCONSCIOUS_FAIL_OPEN_COUNT,
            "unconscious_failure_reason": _UNCONSCIOUS_FAILURE_REASON,
            "base_temperature": round(base_temp, 4),
            "applied_temperature": round(base_temp, 4),
            "base_top_p": round(base_p, 4),
            "applied_top_p": round(base_p, 4),
            "loss_local": loss_local,
            "loss_total": loss_total,
        }

    mag = abs(gate_clamped)
    polarity = 1.0 if gate_clamped > 0.0 else -1.0
    if tension < 0.345:
        base_band = "low_exploratory"
        temp_delta = 0.12 * mag * ((0.345 - tension) / 0.345)
        top_p_delta = 0.03 * mag
    elif tension <= 0.370:
        base_band = "balanced_band"
        temp_delta = 0.06 * mag * ((0.3575 - tension) / 0.0125)
        top_p_delta = 0.01 * mag * ((0.3575 - tension) / 0.0125)
    else:
        base_band = "containment_damping"
        temp_delta = -0.20 * mag * min(1.0, (tension - 0.370) / 0.25)
        top_p_delta = -0.06 * mag * min(1.0, (tension - 0.370) / 0.25)

    band = base_band if polarity > 0.0 else f"inverted_{base_band}"
    applied_temp = max(0.15, min(1.25, base_temp + polarity * temp_delta))
    applied_p = max(0.75, min(0.98, base_p + polarity * top_p_delta))
    _TAIL_AUDITOR.record(tension, band, True)
    return {
        "gate": round(gate_clamped, 4),
        "active": True,
        "band": band,
        "tension": round(tension, 6),
        "latent_z_max": latent_z_max,
        "z_damped": round(z_damped, 6),
        "unconscious_influence": round(unconscious_inf, 6),
        "unconscious_ciphertexts": stored_ciphertexts,
        "unconscious_fail_open": _UNCONSCIOUS_FAILED,
        "unconscious_fail_open_count": _UNCONSCIOUS_FAIL_OPEN_COUNT,
        "unconscious_failure_reason": _UNCONSCIOUS_FAILURE_REASON,
        "base_temperature": round(base_temp, 4),
        "applied_temperature": round(applied_temp, 4),
        "base_top_p": round(base_p, 4),
        "applied_top_p": round(applied_p, 4),
        "loss_local": loss_local,
        "loss_total": loss_total,
    }


class EpistemicTailAuditor:
    """Audita razao sham_clamped, contencao vs. exploracao e curtose de cauda (Al-Zawahreh)."""

    def __init__(self, window: int = 256):
        from collections import deque as _deque

        self._window = max(16, int(window))
        self._tensions = _deque(maxlen=self._window)
        self._bands = _deque(maxlen=self._window)
        self._active_flags = _deque(maxlen=self._window)

    def record(self, tension: float, band: str, active: bool) -> None:
        import math as _math

        if _math.isfinite(tension):
            self._tensions.append(float(tension))
        self._bands.append(str(band))
        self._active_flags.append(bool(active))

    def snapshot(self) -> dict[str, Any]:
        n_b = len(self._bands)
        sham_ratio = sum(1 for a in self._active_flags if not a) / n_b if n_b else 0.0
        containment_ratio = (
            sum(1 for b in self._bands if "containment" in b) / n_b if n_b else 0.0
        )
        exploratory_ratio = (
            sum(1 for b in self._bands if "exploratory" in b) / n_b if n_b else 0.0
        )

        xs = sorted(self._tensions)
        n = len(xs)
        if n < 4:
            return {
                "samples": n,
                "sham_clamped_ratio": round(sham_ratio, 4),
                "containment_ratio": round(containment_ratio, 4),
                "exploratory_ratio": round(exploratory_ratio, 4),
                "excess_kurtosis": None,
                "p95_p50_ratio": None,
                "tail_regime": "insufficient_data",
            }

        mean = sum(xs) / n
        m2 = sum((x - mean) ** 2 for x in xs) / n
        m4 = sum((x - mean) ** 4 for x in xs) / n
        excess_kurtosis = (m4 / (m2 * m2) - 3.0) if m2 > 1e-12 else 0.0

        p50 = xs[int(0.50 * (n - 1))]
        p95 = xs[int(0.95 * (n - 1))]
        p95_p50 = (p95 / p50) if abs(p50) > 1e-9 else None

        if excess_kurtosis > 1.0:
            regime = "heavy_tail"
        elif excess_kurtosis < -0.5:
            regime = "suppressed_platykurtic"
        else:
            regime = "near_gaussian"

        return {
            "samples": n,
            "sham_clamped_ratio": round(sham_ratio, 4),
            "containment_ratio": round(containment_ratio, 4),
            "exploratory_ratio": round(exploratory_ratio, 4),
            "excess_kurtosis": round(excess_kurtosis, 4),
            "p95_p50_ratio": round(p95_p50, 4) if p95_p50 is not None else None,
            "tail_regime": regime,
        }


_TAIL_AUDITOR = EpistemicTailAuditor()


def coupling_headers(discharge: dict[str, Any]) -> dict[str, str]:
    """Cabecalhos HTTP homeostaticos retornados ao cliente sem alterar o texto."""
    state = discharge.get("state") or {}
    mesh = state.get("mesh") or {}
    affect = state.get("affect") or {}
    loop = state.get("integration_loop") or {}
    headers: dict[str, str] = {
        "X-OmniMind-Anchor-Edges": str(discharge.get("anchor_edges_written", 0)),
    }
    if discharge.get("chi_eff_mean") is not None:
        headers["X-OmniMind-Chi-Eff"] = f"{float(discharge['chi_eff_mean']):.4f}"
    if discharge.get("twonn_dim") is not None:
        headers["X-OmniMind-TwoNN"] = f"{float(discharge['twonn_dim']):.4f}"
    if discharge.get("fidelity_chi4") is not None:
        headers["X-OmniMind-Chi4-Fidelity"] = f"{float(discharge['fidelity_chi4']):.6f}"
    if mesh.get("regime") is not None:
        headers["X-OmniMind-Mesh-Regime"] = str(mesh["regime"])
    if mesh.get("loss_local") is not None:
        headers["X-OmniMind-Mesh-Loss-Local"] = f"{float(mesh['loss_local']):.4f}"
    if mesh.get("loss_total") is not None:
        headers["X-OmniMind-Mesh-Loss"] = f"{float(mesh['loss_total']):.4f}"
    if mesh.get("operational_confidence") is not None:
        headers["X-OmniMind-Mesh-Confidence"] = f"{float(mesh['operational_confidence']):.4f}"
    if mesh.get("anchor_source") is not None:
        headers["X-OmniMind-Mesh-Anchor"] = str(mesh["anchor_source"])
    if affect.get("dominant_panksepp") is not None:
        headers["X-OmniMind-Affect-Dominant"] = str(affect["dominant_panksepp"])
    if affect.get("latent_panksepp") is not None:
        headers["X-OmniMind-Affect-Latent"] = str(affect["latent_panksepp"])
    if affect.get("latent_z_max") is not None:
        headers["X-OmniMind-Affect-Latent-Z-Max"] = f"{float(affect['latent_z_max']):.4f}"
    couple_info = discharge.get("couple_info") or {}
    if couple_info.get("z_damped") is not None:
        headers["X-OmniMind-Affect-Z-Damped"] = f"{float(couple_info['z_damped']):.4f}"
    if affect.get("basais") is not None:
        headers["X-OmniMind-Affect-Basais-Count"] = str(len(affect["basais"]))
    if affect.get("trytes_sum") is not None:
        headers["X-OmniMind-Affect-Trytes"] = str(affect["trytes_sum"])
    if loop.get("phi") is not None:
        headers["X-OmniMind-Integration-Phi"] = f"{float(loop['phi']):.4f}"
    if loop.get("spiking_q_eta") is not None:
        headers["X-OmniMind-Spiking-Q-Eta"] = f"{float(loop['spiking_q_eta']):.4f}"
    if loop.get("spiking_sinthoma_active") is not None:
        headers["X-OmniMind-Sinthoma-Active"] = "1" if loop["spiking_sinthoma_active"] else "0"
    dodeca_live = state.get("dodecatiad_live") or {}
    dodeca_houses = dodeca_live.get("houses") or {}
    if dodeca_live.get("cycle") is not None:
        headers["X-OmniMind-Dodecatiad-Cycle"] = str(dodeca_live["cycle"])
    if dodeca_houses.get("phi") is not None:
        headers["X-OmniMind-Dodecatiad-Phi"] = f"{float(dodeca_houses['phi']):.4f}"
    if dodeca_houses.get("maat") is not None:
        headers["X-OmniMind-Dodecatiad-Maat"] = f"{float(dodeca_houses['maat']):.4f}"
    dodeca_v2 = discharge.get("dodecatiad_v2") or {}
    if dodeca_v2.get("Phi") is not None:
        headers["X-OmniMind-DodecatiadV2-Phi"] = f"{float(dodeca_v2['Phi']):.4f}"
    if dodeca_v2.get("Maat") is not None:
        headers["X-OmniMind-DodecatiadV2-Maat"] = f"{float(dodeca_v2['Maat']):.4f}"
    if dodeca_v2.get("Lambda") is not None:
        headers["X-OmniMind-DodecatiadV2-Lambda"] = f"{float(dodeca_v2['Lambda']):.4f}"
    kc = state.get("kernel_core") or {}
    if kc.get("freud_omega") is not None:
        headers["X-OmniMind-Freud-Omega"] = f"{float(kc['freud_omega']):.4f}"
    if kc.get("sketch_8192_l2") is not None:
        headers["X-OmniMind-Sketch8192-L2"] = f"{float(kc['sketch_8192_l2']):.2f}"
    if kc.get("sketch_8192_ipr") is not None:
        headers["X-OmniMind-Sketch8192-IPR"] = f"{float(kc['sketch_8192_ipr']):.6f}"
    couple_info = discharge.get("couple_info") or {}
    if couple_info:
        headers["X-OmniMind-Couple-Gate"] = f"{float(couple_info.get('gate', 0.0)):.4f}"
        headers["X-OmniMind-Couple-Band"] = str(couple_info.get("band") or "unknown")
        headers["X-OmniMind-Couple-Temp"] = f"{float(couple_info.get('applied_temperature', 0.0)):.4f}"
        headers["X-OmniMind-Couple-TopP"] = f"{float(couple_info.get('applied_top_p', 0.0)):.4f}"
        headers["X-OmniMind-Couple-Tension"] = f"{float(couple_info.get('tension', 0.0)):.6f}"
        if "unconscious_influence" in couple_info:
            headers["X-OmniMind-Unconscious-Influence"] = f"{float(couple_info['unconscious_influence']):.6f}"
            headers["X-OmniMind-Unconscious-Ciphertexts"] = str(int(couple_info.get("unconscious_ciphertexts", 0)))
    bkp = read_backup_alert()
    headers["X-OmniMind-Backup-Status"] = str(bkp.get("status") or "missing")
    return headers


def last_coupling_events(gemelo_db: Path, limit: int = 5) -> list[dict[str, Any]]:
    """Lista os ultimos eventos de acoplamento gravados no SQLite do gemeo."""
    if not gemelo_db.exists():
        return []
    try:
        conn = sqlite3.connect(f"file:{gemelo_db}?mode=ro", uri=True, timeout=5)
        conn.row_factory = sqlite3.Row
        try:
            rows = conn.execute(
                "SELECT id, ts_utc, model_id, prompt_tokens, completion_tokens, "
                "finish_reason, latency_s, chi_eff_mean, twonn_dim, fidelity_chi4, "
                "mesh_regime, mesh_loss, mesh_confidence, mesh_anchor_source, "
                "affect_dominant, affect_trytes_sum, integration_phi, anchor_edges_written "
                "FROM llm_coupling_events ORDER BY id DESC LIMIT ?",
                (limit,),
            ).fetchall()
        finally:
            conn.close()
    except sqlite3.Error:
        return []
    return [dict(r) for r in rows]

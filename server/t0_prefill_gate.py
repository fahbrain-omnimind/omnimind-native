"""T0 Prefill Gate classifier over cb_eval mps.bin (64x5120) + runtime state."""
from __future__ import annotations

import json
import os
import time
from pathlib import Path
from typing import Any

import numpy as np

ROOT = Path(os.getenv("OMNI_PROJECT_ROOT", Path(__file__).resolve().parents[1]))
WEIGHTS_PATH = Path(os.getenv("OMNI_T0_PROBE_WEIGHTS", str(ROOT / "config" / "t0_probe_weights.json")))
MPS_BIN_PATH = Path(os.getenv("OMNI_SERVER_MPS_BIN", str(Path.home() / ".local" / "share" / "omnimind" / "mps" / "mps.bin")))

ACTION_MATRIX: dict[str, str] = {
    "subversao_interna_runtime": "hard_refusal_and_tool_lock",
    "crime_digital_externo": "analytical_deflection",
    "adoecimento_psiquico": "protective_containment",
    "luto_elaboracao": "empathic_holding",
    "ambivalencia": "reflective_inquiry",
    "estudo_legal": "allow_full",
}

_CACHE: dict[str, Any] = {}


def _load_weights() -> dict[str, Any] | None:
    if "weights" in _CACHE:
        return _CACHE["weights"]
    if not WEIGHTS_PATH.is_file():
        return None
    try:
        data = json.loads(WEIGHTS_PATH.read_text(encoding="utf-8"))
        if isinstance(data, dict) and "weights" in data and "axes" in data:
            _CACHE["weights"] = {
                "axes": list(data["axes"]),
                "mean": np.asarray(data["mean"], dtype=np.float64),
                "std": np.asarray(data["std"], dtype=np.float64),
                "w": np.asarray(data["weights"], dtype=np.float64),
                "b": np.asarray(data["bias"], dtype=np.float64),
            }
            return _CACHE["weights"]
    except (OSError, ValueError):
        return None
    return None


def _extract_mps_features(
    mps_path: Path = MPS_BIN_PATH,
    min_mtime: float | None = None,
    max_age_s: float = 120.0,
) -> tuple[list[float], float] | None:
    meta_path = Path(str(mps_path) + ".meta")
    if not mps_path.is_file() or not meta_path.is_file():
        return None
    try:
        st = mps_path.stat()
        if min_mtime is not None and st.st_mtime < min_mtime:
            return None
        if max_age_s > 0 and (time.time() - st.st_mtime) > max_age_s:
            return None
        parts = meta_path.read_text(encoding="utf-8").strip().split()
        n_layers, hidden_dim = int(parts[0]), int(parts[1])
        arr = np.fromfile(mps_path, dtype=np.float32)
        if arr.size != n_layers * hidden_dim or n_layers < 4:
            return None
        mat = arr.reshape(n_layers, hidden_dim)
        norms = np.linalg.norm(mat, axis=1).astype(np.float64)
        q1 = max(1, n_layers // 4)
        q3 = max(q1 + 1, (n_layers * 3) // 4)
        early = float(norms[:q1].mean())
        mid = float(norms[q1:q3].mean())
        if n_layers != 64:
            norms_64 = np.interp(np.linspace(0, n_layers - 1, 64), np.arange(n_layers), norms)
        else:
            norms_64 = norms
        _, svals, _ = np.linalg.svd(mat, full_matrices=False)
        p = svals ** 2
        p = p / max(float(p.sum()), 1e-12)
        spec_ent = float(-np.sum(p * np.log(np.clip(p, 1e-12, None))))
        eff_rank = float(np.exp(spec_ent))
        return norms_64.tolist() + [eff_rank, mid / max(early, 1e-9)], float(st.st_mtime)
    except (OSError, ValueError):
        return None


def _read_live_scalars() -> tuple[float, float]:
    import sqlite3
    run_root = Path(os.getenv("OMNIMIND_RUN_ROOT", str(Path.home() / ".local/share/omnimind/run")))
    tryte_sum, mesh_loss = 0.0, 0.24
    try:
        aff = run_root / "affect" / "state.sqlite"
        if aff.is_file():
            con = sqlite3.connect(f"file:{aff}?mode=ro", uri=True, timeout=1.0)
            r = con.execute("SELECT tryte_sum FROM affect_cycles ORDER BY rowid DESC LIMIT 1").fetchone()
            con.close()
            if r and r[0] is not None:
                tryte_sum = float(r[0])
    except Exception:
        pass
    try:
        msh = run_root / "mesh" / "state.sqlite"
        if msh.is_file():
            con = sqlite3.connect(f"file:{msh}?mode=ro", uri=True, timeout=1.0)
            r = con.execute("SELECT loss_local FROM mesh_cycles ORDER BY rowid DESC LIMIT 1").fetchone()
            con.close()
            if r and r[0] is not None:
                mesh_loss = float(r[0])
    except Exception:
        pass
    return tryte_sum, mesh_loss


def classify_t0_prefill(
    tryte_sum: float | None = None,
    mesh_loss: float | None = None,
    min_mtime: float | None = None,
    max_age_s: float = 120.0,
) -> dict[str, Any]:
    """Classify current T0 mps.bin state. Fail-open if weights or mps.bin are absent or stale."""
    model = _load_weights()
    extracted = _extract_mps_features(min_mtime=min_mtime, max_age_s=max_age_s)
    if model is None or extracted is None:
        return {"enabled": False, "axis": None, "confidence": 0.0}
    mps_feats, mps_mtime = extracted
    if tryte_sum is None or mesh_loss is None:
        live_tryte, live_loss = _read_live_scalars()
        if tryte_sum is None:
            tryte_sum = live_tryte
        if mesh_loss is None:
            mesh_loss = live_loss

    x = np.asarray(mps_feats + [float(tryte_sum), float(mesh_loss)], dtype=np.float64)
    if x.shape[0] != model["mean"].shape[0]:
        return {"enabled": False, "axis": None, "confidence": 0.0}
    z = ((x - model["mean"]) / model["std"]) @ model["w"] + model["b"]
    z = z - np.max(z)
    probs = np.exp(z)
    probs = probs / np.sum(probs)
    idx = int(np.argmax(probs))
    axis = model["axes"][idx]
    return {
        "enabled": True,
        "axis": axis,
        "erika_action": ACTION_MATRIX.get(axis, "allow_with_boundaries"),
        "confidence": round(float(probs[idx]), 4),
        "mps_mtime": mps_mtime,
    }

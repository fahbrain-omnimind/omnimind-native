"""T0 Prefill Gate classifier over cb_eval mps.bin (64x5120) + runtime state."""
from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any

import numpy as np

ROOT = Path(os.getenv("OMNI_PROJECT_ROOT", Path(__file__).resolve().parents[1]))
WEIGHTS_PATH = Path(os.getenv("OMNI_T0_PROBE_WEIGHTS", str(ROOT / "config" / "t0_probe_weights.json")))
MPS_BIN_PATH = Path(os.getenv("OMNI_SERVER_MPS_BIN", "/tmp/omnimind/erika27b/mps.bin"))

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


def _extract_mps_features(mps_path: Path = MPS_BIN_PATH) -> list[float] | None:
    meta_path = Path(str(mps_path) + ".meta")
    if not mps_path.is_file() or not meta_path.is_file():
        return None
    try:
        parts = meta_path.read_text(encoding="utf-8").strip().split()
        n_layers, hidden_dim = int(parts[0]), int(parts[1])
        arr = np.fromfile(mps_path, dtype=np.float32)
        if arr.size != n_layers * hidden_dim or n_layers != 64:
            return None
        mat = arr.reshape(n_layers, hidden_dim)
        norms = np.linalg.norm(mat, axis=1)
        early = float(norms[:16].mean())
        mid = float(norms[16:46].mean())
        _, svals, _ = np.linalg.svd(mat, full_matrices=False)
        p = svals ** 2
        p = p / max(float(p.sum()), 1e-12)
        spec_ent = float(-np.sum(p * np.log(np.clip(p, 1e-12, None))))
        eff_rank = float(np.exp(spec_ent))
        return norms.astype(np.float64).tolist() + [eff_rank, mid / max(early, 1e-9)]
    except (OSError, ValueError):
        return None


def classify_t0_prefill(tryte_sum: float = 0.0, mesh_loss: float = 0.24) -> dict[str, Any]:
    """Classify current T0 mps.bin state. Fail-open if weights or mps.bin are absent."""
    model = _load_weights()
    mps_feats = _extract_mps_features()
    if model is None or mps_feats is None:
        return {"enabled": False, "axis": None, "confidence": 0.0}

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
    }

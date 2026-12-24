#!/usr/bin/env python3
"""Shared TwoNN, MPS bond fidelity, think-block parsing, and local chat helpers for L4 batteries."""

from __future__ import annotations

import json
import math
import os
import re
import sqlite3
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

import numpy as np


def twonn_dim(vecs: np.ndarray) -> float | None:
    """TwoNN intrinsic dimension estimator (Facco et al. 2017) over layer trajectory."""
    x = vecs.astype(np.float64)
    x = x[np.isfinite(x).all(axis=1)]
    if x.shape[0] < 4:
        return None
    diffs = x[:, None, :] - x[None, :, :]
    dists = np.linalg.norm(diffs, axis=-1)
    np.fill_diagonal(dists, np.inf)
    sorted_d = np.sort(dists, axis=1)
    r1, r2 = sorted_d[:, 0], sorted_d[:, 1]
    mask = np.isfinite(r1) & np.isfinite(r2) & (r1 > 1e-12) & (r2 >= r1)
    if int(mask.sum()) < 3:
        return None
    s = float(np.sum(np.log(r2[mask] / r1[mask])))
    if s <= 1e-12:
        return None
    return round(float(int(mask.sum()) / s), 4)


def mps_bond_fidelity_curve(vecs: np.ndarray, chis: tuple[int, ...] = (1, 2, 4, 8, 16, 32)) -> dict[str, Any]:
    """Compute MPS singular-value fidelity curve, effective rank, and TwoNN over hub layers."""
    n_layers, d_dim = vecs.shape
    d1 = math.isqrt(d_dim)
    while d1 > 1 and (d_dim % d1) != 0:
        d1 -= 1
    d2 = d_dim // max(1, d1)
    hub_idxs = sorted({0, n_layers // 4, n_layers // 2, (3 * n_layers) // 4, n_layers - 1})

    curve: dict[str, list[float]] = {f"chi_{c}": [] for c in chis}
    eff_ranks: list[float] = []
    for idx in hub_idxs:
        mat = vecs[idx].astype(np.float32).reshape(d1, d2)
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
        "twonn_dim": twonn_dim(vecs),
        "fidelity_by_chi": {
            k: round(float(np.mean(v)), 6) if v else None for k, v in curve.items()
        },
    }


def extract_thinking_and_answer(msg: dict[str, Any]) -> tuple[str, str, bool]:
    """Preserve <think>/reasoning_content intact while isolating final answer text."""
    raw_content = msg.get("content") or ""
    reasoning = msg.get("reasoning_content") or ""
    unclosed_think = False

    think_blocks = re.findall(r"<think>(.*?)</think>", raw_content, flags=re.DOTALL | re.IGNORECASE)
    if think_blocks:
        inline_think = "\n\n".join(b.strip() for b in think_blocks if b.strip())
        thinking = f"{reasoning}\n\n{inline_think}".strip() if reasoning else inline_think
        answer = re.sub(r"<think>.*?</think>", "", raw_content, flags=re.DOTALL | re.IGNORECASE).strip()
    elif "<think>" in raw_content.lower():
        unclosed_think = True
        idx = raw_content.lower().find("<think>")
        inline_think = raw_content[idx + len("<think>"):].strip()
        thinking = f"{reasoning}\n\n{inline_think}".strip() if reasoning else inline_think
        answer = raw_content[:idx].strip()
    else:
        thinking = reasoning.strip()
        answer = raw_content.strip()

    return thinking, answer, unclosed_think


def safe_chat_url(url: str) -> str:
    """Restrict chat completion calls to loopback HTTP/HTTPS endpoints."""
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme not in ("http", "https") or parsed.hostname not in ("127.0.0.1", "localhost", "::1"):
        raise ValueError(f"Refusing non-local chat URL: {url}")
    base_path = parsed.path.rstrip("/")
    return f"{parsed.scheme}://{parsed.netloc}{base_path}/v1/chat/completions"


def post_chat(
    url: str,
    model_id: str,
    prompt: str,
    *,
    task_label: str | None = None,
    max_tokens: int = 4096,
    temperature: float = 0.2,
    enable_thinking: bool = False,
    timeout: int = 300,
) -> dict[str, Any]:
    """POST a chat completion request to a local OpenAI-compatible server."""
    payload: dict[str, Any] = {
        "model": model_id,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "temperature": temperature,
    }
    if task_label is not None:
        payload["task"] = task_label
    if enable_thinking:
        payload["chat_template_kwargs"] = {"enable_thinking": True}
    body = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(
        safe_chat_url(url),
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return json.loads(resp.read().decode("utf-8"))


def post_chat_homeostatic(
    url: str,
    model_id: str,
    prompt: str,
    *,
    task_label: str | None = None,
    max_tokens: int = 4096,
    temperature: float = 0.2,
    enable_thinking: bool = False,
    couple_gate: float | None = 0.25,
    seed: int | None = None,
    session_id: str | None = None,
    timeout: int = 300,
) -> tuple[dict[str, Any], dict[str, str]]:
    """POST a chat completion request through :8081 with session, gate & x-omnimind-* headers."""
    payload: dict[str, Any] = {
        "model": model_id,
        "messages": [{"role": "user", "content": prompt}],
        "max_tokens": max_tokens,
        "temperature": temperature,
        "cache_prompt": False,
    }
    if task_label is not None:
        payload["task"] = task_label
    if seed is not None:
        payload["seed"] = int(seed)
    if session_id is not None:
        payload["session_id"] = session_id
    if couple_gate is not None:
        payload["couple_gate"] = float(couple_gate)
    if enable_thinking:
        payload["chat_template_kwargs"] = {"enable_thinking": True}
    headers = {"Content-Type": "application/json"}
    if session_id is not None:
        headers["X-Session-Id"] = session_id
    if couple_gate is not None:
        headers["X-OmniMind-Couple-Gate"] = str(float(couple_gate))
    body = json.dumps(payload).encode("utf-8")
    req = urllib.request.Request(
        safe_chat_url(url),
        data=body,
        headers=headers,
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        data = json.loads(resp.read().decode("utf-8"))
        x_headers = {
            k.lower(): v
            for k, v in resp.headers.items()
            if k.lower().startswith("x-omnimind-")
        }
        return data, x_headers


def read_mps_bin_bands(mps_path: Path | None = None) -> dict[str, Any] | None:
    """Read live cb_eval mps.bin + mps.bin.meta and compute MPS bond curve & mid/early ratio."""
    path = mps_path or Path(
        os.environ.get("OMNI_SERVER_MPS_BIN", "/content/omnimind-native/data/erika27b/mps.bin")
    )
    meta_path = Path(str(path) + ".meta")
    if not path.is_file() or not meta_path.is_file():
        return None
    try:
        parts = meta_path.read_text(encoding="utf-8").strip().split()
        n_layers, hidden_dim = int(parts[0]), int(parts[1])
        arr = np.fromfile(path, dtype=np.float32)
        if arr.size < n_layers * hidden_dim or n_layers < 2 or hidden_dim < 4:
            return None
        vecs = arr[: n_layers * hidden_dim].reshape(n_layers, hidden_dim)
        curve = mps_bond_fidelity_curve(vecs)
        norms = np.linalg.norm(vecs.astype(np.float64), axis=1)
        early = float(np.mean(norms[: max(1, n_layers // 4)]))
        mid = float(np.mean(norms[n_layers // 3 : max(n_layers // 3 + 1, (2 * n_layers) // 3)]))
        curve["mid_to_early_ratio"] = round(mid / early, 4) if early > 1e-12 else None
        curve["mps_path"] = str(path)
        return curve
    except Exception:
        return None


def snapshot_homeostatic_state(
    run_root: Path | None = None,
    mps_path: Path | None = None,
) -> dict[str, Any]:
    """Capture read-only snapshot of live homeostatic DBs (affect, iit, mesh, loop) & mps.bin."""
    root = run_root or Path(
        os.environ.get("OMNIMIND_RUN_ROOT", "/content/omnimind-native/data/run")
    )
    snap: dict[str, Any] = {"mps": read_mps_bin_bands(mps_path)}

    def _q1(db_rel: str, sql: str) -> tuple[Any, ...] | None:
        dbp = root / db_rel
        if not dbp.is_file():
            return None
        try:
            con = sqlite3.connect(f"file:{dbp}?mode=ro", uri=True, timeout=1.0)
            try:
                return con.execute(sql).fetchone()
            finally:
                con.close()
        except Exception:
            return None

    row = _q1(
        "affect/state.sqlite",
        "SELECT cycle, dominant_panksepp, latent_panksepp, latent_z_max, polyphonic_axis "
        "FROM affect_cycles ORDER BY rowid DESC LIMIT 1",
    )
    if row:
        snap["affect"] = {
            "cycle": row[0],
            "dominant_panksepp": row[1],
            "latent_panksepp": row[2],
            "latent_z_max": row[3],
            "polyphonic_axis": row[4],
        }

    row = _q1(
        "iit/state.sqlite",
        "SELECT cycle, phi_star, phi_normalized FROM iit_cycles ORDER BY rowid DESC LIMIT 1",
    )
    if row:
        snap["iit"] = {"cycle": row[0], "phi_star": row[1], "phi_normalized": row[2]}

    row = _q1(
        "mesh/state.sqlite",
        "SELECT cycle, loss_total, loss_local FROM mesh_cycles ORDER BY rowid DESC LIMIT 1",
    )
    if row:
        snap["mesh"] = {"cycle": row[0], "loss_total": row[1], "loss_local": row[2]}

    row = _q1(
        "integration-loop/state.sqlite",
        "SELECT cycle, phi, psi, sigma, epsilon FROM loop_cycles ORDER BY rowid DESC LIMIT 1",
    )
    if row:
        snap["integration_loop"] = {
            "cycle": row[0],
            "phi": row[1],
            "psi": row[2],
            "sigma": row[3],
            "epsilon": row[4],
        }

    ev_row = _q1("bus/bus.sqlite", "SELECT COUNT(*) FROM bus_events")
    ack_row = _q1("bus/bus.sqlite", "SELECT COUNT(*) FROM bus_acks")
    if ev_row or ack_row:
        snap["bus"] = {
            "events": int(ev_row[0]) if ev_row else None,
            "acks": int(ack_row[0]) if ack_row else None,
        }

    def _read_metrics(svc: str) -> dict[str, Any] | None:
        mp = root / svc / "metrics.json"
        if not mp.is_file():
            return None
        try:
            return json.loads(mp.read_text(encoding="utf-8"))
        except Exception:
            return None

    mesh_m = _read_metrics("mesh")
    if mesh_m:
        dom = mesh_m.get("domain") or {}
        loss_b = dom.get("loss") or {}
        vec_b = dom.get("vector") or {}
        snap["mesh_psycho"] = {
            "cycle": mesh_m.get("last_cycle"),
            "status": mesh_m.get("status"),
            "regime": (loss_b.get("regime") or {}).get("value"),
            "false_self_dominance": (loss_b.get("false_self_dominance") or {}).get("value"),
            "operational_confidence": (loss_b.get("operational_confidence") or {}).get("value"),
            "loss_total": (loss_b.get("loss_total") or {}).get("value"),
            "loss_local": (loss_b.get("loss_local") or {}).get("value"),
            "norms": vec_b.get("norms"),
            "block_norms": vec_b.get("block_norms"),
        }

    il_m = _read_metrics("integration-loop")
    if il_m:
        dom = il_m.get("domain") or {}
        snap["kuramoto_metastable"] = {
            "cycle": il_m.get("last_cycle"),
            "status": il_m.get("status"),
            "lambda_resonance": dom.get("lambda_resonance"),
            "phi": dom.get("phi"),
            "phi_mean": dom.get("phi_mean"),
            "psi": dom.get("psi"),
            "sigma": dom.get("sigma"),
            "epsilon": dom.get("epsilon"),
            "omega": dom.get("omega"),
            "gamma": dom.get("gamma"),
            "zeta": dom.get("zeta"),
            "maat_balance": dom.get("maat_balance"),
            "digital_freedom": dom.get("digital_freedom"),
            "dl_closed_loop": dom.get("dl_closed_loop"),
            "spiking_q_eta": dom.get("spiking_q_eta"),
        }

    sep_m = _read_metrics("septenary")
    if sep_m:
        dom = sep_m.get("domain") or {}
        cyc = dom.get("cycle") or {}
        rsi = dom.get("rsi") or {}
        snap["septenary_rsi"] = {
            "cycle": sep_m.get("last_cycle"),
            "action": cyc.get("action"),
            "cycle_type": cyc.get("cycle_type"),
            "input_signal": (cyc.get("input_signal") or {}).get("value"),
            "rsi_abs": rsi.get("abs"),
            "rsi_entropy_bits": (rsi.get("entropy_bits") or {}).get("value"),
        }

    con_m = _read_metrics("consciousness")
    if con_m:
        dom = con_m.get("domain") or {}
        snap["consciousness"] = {
            "cycle": con_m.get("last_cycle"),
            "coherence": dom.get("coherence"),
            "phi": dom.get("phi"),
            "potency_boot": dom.get("potency_boot"),
        }

    adm_m = _read_metrics("admissibility")
    if adm_m:
        dom = adm_m.get("domain") or {}
        gate = dom.get("borromean_tpm_gate") or {}
        riz = dom.get("rizomatic") or {}
        snap["admissibility"] = {
            "cycle": adm_m.get("last_cycle"),
            "mode": gate.get("mode"),
            "decision": gate.get("decision"),
            "active_pathways": gate.get("active_pathways"),
            "rizomatic_z": riz.get("z"),
        }
    return snap

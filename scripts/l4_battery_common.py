#!/usr/bin/env python3
"""Shared TwoNN, MPS bond fidelity, think-block parsing, and local chat helpers for L4 batteries."""

from __future__ import annotations

import json
import math
import re
import urllib.parse
import urllib.request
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

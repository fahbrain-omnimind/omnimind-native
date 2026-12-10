#!/usr/bin/env python3
"""
Build o binário de steering consumido pelo llama-server patchado / servidor Erika.

Formato (igual a `omni_worker/vendor/llama_cb_eval.patch` e
`server/erika_gguf_server.py::_write_steer_matrix_bin`):

    <i32 n_layers><i32 hidden_dim><f32 alpha>
    + n_layers * hidden_dim float32, row-major (layer-major)

O patch aplica `vec += alpha * svec` em cada `l_out-<layer>` quando
`layer_idx < n_layers`, `s_dim == hidden_dim` e `alpha != 0`.

Fontes:
  --vectors FILE(.npy/.npz)  matriz (k, hidden_dim) ou vetor 1D expandido.
  --upstream-mesh FILE(.pt)  state_dict da malha 464D; os tensores são
                            achatados e projetados deterministicamente para
                            hidden_dim. Isso é experimental (não validação
                            clínica/psi); exige --allow-experimental-upstream.

Camadas: --layers all|spread|0,2,3 (padrão spread). Com "all", k precisa
igualar --n-layers.

Exemplo:
  python3 scripts/build_steer_matrix.py \
    --vectors vectors.npy --hidden-dim 5120 --n-layers 64 \
    --layers spread --alpha 0.02 --out /tmp/steer.bin

  OMNI_SERVER_STEER_BIN=/tmp/steer.bin ... (subir/restartar o llama-server)
"""
from __future__ import annotations

import argparse
import io
import json
import struct
import sys
from collections.abc import Sequence
from pathlib import Path

import numpy as np
from path_safety import (
    DEFAULT_READ_ROOTS,
    DEFAULT_WRITE_ROOTS,
    atomic_write_binary,
    read_regular_bytes,
    safe_input_path,
)


def write_steer_bin(path: str | Path, vectors: np.ndarray, alpha: float) -> None:
    vecs = np.ascontiguousarray(vectors, dtype=np.float32)
    if vecs.ndim != 2:
        raise ValueError("vectors must be 2D (n_layers, hidden_dim)")
    header = struct.pack("<iif", int(vecs.shape[0]), int(vecs.shape[1]), float(alpha))
    # Write through a unique private temp in the destination directory and
    # atomically replace the target; never write a predictable .tmp path that
    # another local user could pre-create or symlink.
    atomic_write_binary(
        path,
        header + vecs.tobytes(order="C"),
        roots=DEFAULT_WRITE_ROOTS,
        mode=0o644,
    )


def read_steer_meta(path: str | Path) -> tuple[int, int, float]:
    payload = read_regular_bytes(path, DEFAULT_READ_ROOTS)
    if len(payload) < 12:
        raise ValueError("short steer header")
    n_layers, hidden_dim, alpha = struct.unpack("<iif", payload[:12])
    return n_layers, hidden_dim, alpha


def load_vectors(path: str | Path) -> np.ndarray:
    resolved = safe_input_path(path, DEFAULT_READ_ROOTS, must_exist=True)
    payload = read_regular_bytes(resolved, DEFAULT_READ_ROOTS)
    if resolved.suffix == ".npy":
        arr = np.load(io.BytesIO(payload), allow_pickle=False)
    elif resolved.suffix == ".npz":
        with np.load(io.BytesIO(payload), allow_pickle=False) as archive:
            if "vectors" in archive:
                arr = archive["vectors"]
            else:
                arr = archive[archive.keys().__iter__().__next__()]
    else:
        raise ValueError("use .npy ou .npz")
    arr = np.asarray(arr, dtype=np.float32)
    if arr.ndim == 1:
        arr = arr[None, :]
    if arr.ndim != 2:
        raise ValueError("vectors must be 1D/2D")
    return arr


def _orthonormal_projector(in_dim: int, hidden_dim: int, seed: int = 42) -> np.ndarray:
    if in_dim > hidden_dim:
        raise ValueError("in_dim > hidden_dim for this deterministic projector")
    rng = np.random.default_rng(seed)
    q, _ = np.linalg.qr(rng.standard_normal((hidden_dim, in_dim)))
    return q[:, :in_dim]  # hidden_dim x in_dim, colunas ortonormais


def project_vectors(vectors: np.ndarray, hidden_dim: int, seed: int = 42) -> np.ndarray:
    vecs = np.asarray(vectors, dtype=np.float32)
    if vecs.ndim == 1:
        vecs = vecs[None, :]
    if vecs.ndim != 2:
        raise ValueError("vectors must be 2D")
    in_dim = vecs.shape[1]
    if in_dim == hidden_dim:
        return vecs.copy()
    projector = _orthonormal_projector(in_dim, hidden_dim, seed=seed)
    return (vecs @ projector.T).astype(np.float32)


def _mesh_source_vectors(pt_path: str | Path) -> list[np.ndarray]:
    import torch

    payload = read_regular_bytes(pt_path, DEFAULT_READ_ROOTS)
    obj = torch.load(io.BytesIO(payload), map_location="cpu", weights_only=True)
    if not isinstance(obj, dict):
        raise ValueError(  # noqa: TRY004 - CLI contract catches ValueError
            "mesh .pt must be a dict/state_dict"
        )
    vectors: list[np.ndarray] = []
    for key in sorted(obj):
        tensor = obj[key]
        if not torch.is_tensor(tensor):
            continue
        arr = tensor.detach().cpu().numpy()
        if arr.size == 0:
            continue
        vectors.append(arr.reshape(-1).astype(np.float32))
    if not vectors:
        raise ValueError("no numeric tensors in mesh .pt")
    return vectors


def resolve_layers(n_layers: int, layers_arg: str, k: int) -> list[int]:
    if n_layers <= 0:
        raise ValueError("n_layers must be > 0")
    if k <= 0:
        raise ValueError("need at least one source vector")
    if layers_arg == "all":
        if k != n_layers:
            raise ValueError(f"'all' needs {n_layers} vectors, got {k}")
        return list(range(n_layers))
    if layers_arg == "spread":
        if k > n_layers:
            raise ValueError(f"k={k} > n_layers={n_layers}")
        picked = np.unique(np.linspace(0, n_layers - 1, k).round().astype(int))
        if len(picked) < k:
            extra = [i for i in range(n_layers) if i not in set(picked.tolist())][: k - len(picked)]
            picked = np.concatenate([picked, np.asarray(extra, dtype=int)])
        return picked[:k].tolist()
    layers = [int(part) for part in str(layers_arg).split(",") if part.strip()]
    if len(layers) < k:
        raise ValueError(f"need {k} layers for {k} vectors, got {len(layers)}")
    for layer in layers[:k]:
        if layer < 0 or layer >= n_layers:
            raise ValueError(f"layer {layer} out of range [0, {n_layers - 1}]")
    return layers[:k]


def build_matrix(
    source_vectors: Sequence[np.ndarray],
    hidden_dim: int,
    n_layers: int,
    layers: Sequence[int],
    alpha: float,
    seed: int = 42,
) -> np.ndarray:
    if len(source_vectors) != len(layers):
        raise ValueError("source_vectors and layers must have the same length")
    matrix = np.zeros((n_layers, hidden_dim), dtype=np.float32)
    for layer, source in zip(layers, source_vectors):
        projected = project_vectors(np.asarray(source, dtype=np.float32)[None, :], hidden_dim, seed=seed)[0]
        matrix[layer] = projected
    return matrix


def build(
    *,
    vectors: np.ndarray | None = None,
    upstream_mesh: str | Path | None = None,
    hidden_dim: int,
    n_layers: int,
    layers_arg: str,
    alpha: float,
    seed: int = 42,
    allow_experimental_upstream: bool = False,
) -> tuple[np.ndarray, list[int], str]:
    if (vectors is None) == (upstream_mesh is None):
        raise ValueError("provide exactly one of --vectors or --upstream-mesh")
    if upstream_mesh is not None and not allow_experimental_upstream:
        raise ValueError(
            "upstream mesh projection is experimental; pass --allow-experimental-upstream"
        )
    if vectors is not None:
        source = [np.asarray(vecs, dtype=np.float32).reshape(-1) for vecs in vectors]
        label = "vectors"
    else:
        source = _mesh_source_vectors(upstream_mesh)
        label = "upstream-mesh(experimental)"
    layers = resolve_layers(n_layers, layers_arg, len(source))
    matrix = build_matrix(source, hidden_dim, n_layers, layers, alpha, seed=seed)
    return matrix, layers, label


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Build steering binary for patched llama-server")
    parser.add_argument("--vectors", help=".npy/.npz com (k, hidden_dim) ou vetor 1D")
    parser.add_argument("--upstream-mesh", help=".pt state_dict da malha (experimental)")
    parser.add_argument("--hidden-dim", type=int, default=5120)
    parser.add_argument("--n-layers", type=int, default=64)
    parser.add_argument("--layers", default="spread", help="all|spread|0,2,3")
    parser.add_argument("--alpha", type=float, default=0.02)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--out", required=True)
    parser.add_argument(
        "--allow-experimental-upstream",
        action="store_true",
        help="permite projetar a malha 464D para hidden_dim (experimental)",
    )
    args = parser.parse_args(argv)

    try:
        vectors = load_vectors(args.vectors) if args.vectors else None
        matrix, layers, label = build(
            vectors=vectors,
            upstream_mesh=args.upstream_mesh,
            hidden_dim=args.hidden_dim,
            n_layers=args.n_layers,
            layers_arg=args.layers,
            alpha=args.alpha,
            seed=args.seed,
            allow_experimental_upstream=args.allow_experimental_upstream,
        )
        write_steer_bin(args.out, matrix, args.alpha)
        n_layers, hidden_dim, written_alpha = read_steer_meta(args.out)
    except (ValueError, OSError) as exc:
        print(json.dumps({"ok": False, "error": str(exc)}), file=sys.stderr)
        return 2

    print(
        json.dumps(
            {
                "ok": True,
                "out": str(args.out),
                "source": label,
                "layers": layers,
                "n_layers": n_layers,
                "hidden_dim": hidden_dim,
                "alpha": written_alpha,
                "bytes": Path(args.out).stat().st_size,
            },
            ensure_ascii=False,
            indent=2,
        )
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
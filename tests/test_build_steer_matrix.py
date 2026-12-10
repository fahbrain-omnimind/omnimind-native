from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))

import build_steer_matrix as builder


def test_roundtrip_and_layout(tmp_path) -> None:
    vectors = np.arange(4 * 8, dtype=np.float32).reshape(4, 8) / 100.0
    out = tmp_path / "steer.bin"

    builder.write_steer_bin(out, vectors, 0.25)

    assert builder.read_steer_meta(out) == (4, 8, 0.25)
    raw = np.fromfile(out, dtype=np.float32, offset=12)
    np.testing.assert_allclose(raw.reshape(4, 8), vectors)


def test_resolve_layers_spread_and_bounds() -> None:
    assert builder.resolve_layers(64, "spread", 4) == [0, 21, 42, 63]
    assert builder.resolve_layers(8, "all", 8) == list(range(8))
    assert builder.resolve_layers(8, "0,2,4", 3) == [0, 2, 4]

    with pytest.raises(ValueError):
        builder.resolve_layers(8, "all", 4)
    with pytest.raises(ValueError):
        builder.resolve_layers(8, "0,99", 2)
    with pytest.raises(ValueError):
        builder.resolve_layers(8, "spread", 9)


def test_upstream_projection_shapes(tmp_path) -> None:
    torch = pytest.importorskip("torch")
    mesh = tmp_path / "mesh.pt"
    torch.save(
        {
            "freud.superego_projection.weight": torch.randn(4, 4),
            "nasio.A": torch.randn(2, 2),
        },
        mesh,
    )

    source = builder._mesh_source_vectors(mesh)
    assert len(source) == 2
    assert source[0].size == 16
    assert source[1].size == 4

    layers = builder.resolve_layers(4, "spread", len(source))
    matrix = builder.build_matrix(
        source, hidden_dim=16, n_layers=4, layers=layers, alpha=0.1, seed=7
    )
    assert matrix.shape == (4, 16)
    assert np.isfinite(matrix).all()
    assert np.any(matrix[layers[0]] != 0)
    assert np.any(matrix[layers[1]] != 0)
    # nao-selected layers ficam zero
    zero_layers = [i for i in range(4) if i not in layers]
    assert np.all(matrix[zero_layers] == 0)


def test_upstream_requires_experimental_flag(tmp_path) -> None:
    torch = pytest.importorskip("torch")
    mesh = tmp_path / "mesh.pt"
    torch.save({"a": torch.randn(4, 4)}, mesh)

    with pytest.raises(ValueError, match="experimental"):
        builder.build(upstream_mesh=mesh, hidden_dim=8, n_layers=2, layers_arg="spread", alpha=0.1)

def test_write_is_atomic_rejects_symlink_and_respects_roots(tmp_path, monkeypatch) -> None:
    vectors = np.arange(4 * 8, dtype=np.float32).reshape(4, 8) / 100.0
    out = tmp_path / "steer.bin"
    builder.write_steer_bin(out, vectors, 0.25)
    assert not list(tmp_path.glob("*.tmp"))
    link = tmp_path / "link.bin"
    link.symlink_to(out)
    with pytest.raises(ValueError):
        builder.write_steer_bin(link, vectors, 0.25)
    assert builder.read_steer_meta(out) == (4, 8, 0.25)

    allowed = tmp_path / "allowed"
    allowed.mkdir(mode=0o700)
    monkeypatch.setattr(builder, "DEFAULT_WRITE_ROOTS", (allowed.resolve(),))
    outside = tmp_path / "outside.bin"
    with pytest.raises(ValueError):
        builder.write_steer_bin(outside, vectors, 0.25)


def test_read_and_load_reject_symlink_and_outside_roots(tmp_path, monkeypatch) -> None:
    vectors = np.arange(4 * 8, dtype=np.float32).reshape(4, 8) / 100.0
    allowed = tmp_path / "allowed"
    allowed.mkdir(mode=0o700)
    steer = allowed / "steer.bin"
    builder.write_steer_bin(steer, vectors, 0.1)
    link = allowed / "steer-link.bin"
    link.symlink_to(steer)
    with pytest.raises(ValueError):
        builder.read_steer_meta(link)

    npy = allowed / "vectors.npy"
    np.save(npy, vectors)
    npy_link = allowed / "vectors-link.npy"
    npy_link.symlink_to(npy)
    with pytest.raises(ValueError):
        builder.load_vectors(npy_link)

    outside = tmp_path / "outside.npy"
    np.save(outside, vectors)
    monkeypatch.setattr(builder, "DEFAULT_READ_ROOTS", (allowed.resolve(),))
    n_layers, hidden_dim, alpha = builder.read_steer_meta(steer)
    assert (n_layers, hidden_dim) == (4, 8)
    assert alpha == pytest.approx(0.1)
    with pytest.raises(ValueError):
        builder.load_vectors(outside)

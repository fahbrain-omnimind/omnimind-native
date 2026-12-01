#!/usr/bin/env python3
"""Gerador do fixture de paridade Φ*/Φ_G (Rust × Python).

CONTRATO DE HONESTIDADE (AGENTS.md / REGRA DE INTEGRIDADE):
- Os VALORES DE REFERÊNCIA deste fixture são calculados pela implementação Python
  de produção do OmniMind (`scripts/mesh/mesh_continuous_phi.py`) — nenhum número
  foi digitado à mão, estimado ou simulado.
- As ENTRADAS são geradas com `numpy` e seed fixa, depois CONGELADAS no JSON: o
  teste Rust não tem RNG; ele só relê as mesmas entradas e compara as saídas.
- O fixture é dado de teste/paridade, NÃO é evidência empírica sobre a malha.

Uso:
    .venv/bin/python crates/omnimind-iit/tests/fixtures/generate_gaussian_phi_parity_fixture.py

Saída:
    crates/omnimind-iit/tests/fixtures/gaussian_phi_parity.json
"""
from __future__ import annotations

import json
import os
import sys
from pathlib import Path

import numpy as np

def _find_repo_root() -> Path:
    """Localiza o repo omnimind (tem scripts/mesh/mesh_continuous_phi.py).

    O crate vive em omnimind-native/ (repo irmão), então a busca sobe a árvore e
    também testa os filhos `omnimind` de cada nível. Override: OMNIMIND_REPO_ROOT.
    """
    env = os.environ.get("OMNIMIND_REPO_ROOT")
    if env:
        cand = Path(env)
        if (cand / "scripts" / "mesh" / "mesh_continuous_phi.py").is_file():
            return cand
        raise RuntimeError(f"OMNIMIND_REPO_ROOT={env} não contém scripts/mesh/mesh_continuous_phi.py")
    here = Path(__file__).resolve()
    for parent in here.parents:
        for cand in (parent, parent / "omnimind"):
            if (cand / "scripts" / "mesh" / "mesh_continuous_phi.py").is_file():
                return cand
    raise RuntimeError(
        "repo omnimind não localizado acima de "
        f"{here}; esperado um diretório com scripts/mesh/mesh_continuous_phi.py "
        "(ou defina OMNIMIND_REPO_ROOT)"
    )


REPO_ROOT = _find_repo_root()
sys.path.insert(0, str(REPO_ROOT / "scripts" / "mesh"))

from mesh_continuous_phi import compute_gaussian_phi_star  # noqa: E402  (implementação de produção)

OUT = Path(__file__).resolve().parent / "gaussian_phi_parity.json"


def _case(name: str, X: np.ndarray, method: str, var_names: list[str]) -> dict:
    res = compute_gaussian_phi_star(X, method=method, var_names=var_names)
    return {
        "name": name,
        "method": method,
        "var_names": var_names,
        "n_samples": int(X.shape[0]),
        "n_vars": int(X.shape[1]),
        "X": [[float(v) for v in row] for row in X],
        "expected": {
            "phi_star": float(res["phi_star"]),
            "phi_star_normalized": float(res["phi_star_normalized"]),
            "mutual_information_full": float(res["mutual_information_full"]),
            "mip": {
                "m1_indices": [int(i) for i in res["mip"]["m1_indices"]],
                "m2_indices": [int(i) for i in res["mip"]["m2_indices"]],
                "phi": float(res["mip"]["phi"]),
                "phi_normalized": float(res["mip"]["phi_normalized"]),
                "K_p": float(res["mip"]["K_p"]),
            },
            "partitions_evaluated": int(res["partitions_evaluated"]),
            "bisection_method": str(res["bisection_method"]),
            "spectral_lambda_2": (
                float(res["spectral_lambda_2"])
                if res["spectral_lambda_2"] is not None
                else None
            ),
            "reg_used": float(res["reg_used"]),
            "gershgorin_bound": float(res["gershgorin_bound"]),
            "var1_spectral_radius": float(res["var1_spectral_radius"]),
            "var1_stationary": bool(res["var1_stationary"]),
            "n_partitions_total": len(res["all_partitions"]),
            "all_partitions_top": [
                {
                    "m1_indices": [int(i) for i in p["m1_indices"]],
                    "m2_indices": [int(i) for i in p["m2_indices"]],
                    "phi": float(p["phi"]),
                    "phi_normalized": float(p["phi_normalized"]),
                }
                for p in res["all_partitions"][:5]
            ],
        },
    }


def _ar_series(T: int, coeffs: list[float], noise: float, rng) -> list[float]:
    """AR(T) multivariado de 1ª ordem: x_{t+1} = c·x_t + e, e ~ N(0, noise)."""
    d = len(coeffs)
    X = np.zeros((T, d))
    for t in range(T - 1):
        for i in range(d):
            X[t + 1, i] = coeffs[i] * X[t, i] + rng.normal(0, noise)
    return X


def _coupled_pair(T: int, rng) -> np.ndarray:
    y = np.zeros((T, 2))
    for t in range(T - 1):
        y[t + 1, 0] = 0.4 * y[t, 0] + 0.5 * y[t, 1] + rng.normal(0, 0.5)
        y[t + 1, 1] = 0.5 * y[t, 0] + 0.4 * y[t, 1] + rng.normal(0, 0.5)
    return y


def _triad_peripheral(T: int, rng) -> np.ndarray:
    z = np.zeros((T, 4))
    for t in range(T - 1):
        z[t + 1, 0] = 0.3 * z[t, 0] + 0.4 * z[t, 2] + rng.normal(0, 0.5)
        z[t + 1, 1] = 0.3 * z[t, 1] + 0.4 * z[t, 0] + rng.normal(0, 0.5)
        z[t + 1, 2] = 0.3 * z[t, 2] + 0.4 * z[t, 1] + rng.normal(0, 0.5)
        z[t + 1, 3] = 0.8 * z[t, 3] + rng.normal(0, 1.0)
    return z


def _solar_27(T: int, rng) -> np.ndarray:
    X = rng.randn(T, 27)
    for t in range(T - 1):
        X[t + 1, :13] += 0.35 * X[t, :13]
        X[t + 1, 13:] += 0.35 * X[t, 13:]
    return X


def _random_15(T: int, rng) -> np.ndarray:
    """15 variáveis, dois blocos acoplados + bloco periférico (força MIP espectral)."""
    X = rng.randn(T, 15)
    for t in range(T - 1):
        X[t + 1, :5] += 0.45 * X[t, :5].mean() + 0.05 * rng.randn(5)
        X[t + 1, 5:10] += 0.30 * X[t, 5:10].mean() + 0.05 * rng.randn(5)
        X[t + 1, 10:] += 0.20 * X[t, 10:].mean() + 0.05 * rng.randn(5)
    return X


def main() -> int:
    rng = np.random.RandomState(42)
    T = 2000

    cases = [
        # 1. Exaustivo (D=2): dois AR(1) independentes → Φ* ≈ 0
        _case("decoupled_ar1_d2", _ar_series(T, [0.7, 0.5], 1.0, rng), "brute_force",
              ["indep1", "indep2"]),
        # 2. Exaustivo (D=2): par acoplado bidirecionalmente → Φ* > 0
        _case("coupled_pair_d2", _coupled_pair(T, rng), "brute_force",
              ["coupled1", "coupled2"]),
        # 3. Exaustivo (D=4): triângulo cibernético + nó periférico isolado
        _case("triad_peripheral_d4", _triad_peripheral(T, rng), "brute_force",
              ["loop1", "loop2", "loop3", "perif4"]),
        # 4. Exaustivo com D > max_exact_dim via method explícito (D=6)
        _case("random_block_d6", _random_15(1200, rng)[:, :6], "brute_force",
              [f"b{i}" for i in range(6)]),
        # 5. Espectral (Fiedler) D=15
        _case("random_block_d15", _random_15(1200, rng), "spectral",
              [f"v{i}" for i in range(15)]),
        # 6. Espectral (Fiedler) D=27 (solar)
        _case("solar_d27", _solar_27(300, rng), "spectral",
              [f"s{i}" for i in range(27)]),
        # 7. auto com D=4 (deve resolver em brute_force)
        _case("auto_d4", _triad_peripheral(T, rng), "auto",
              ["loop1", "loop2", "loop3", "perif4"]),
    ]

    payload = {
        "generator": "crates/omnimind-iit/tests/fixtures/generate_gaussian_phi_parity_fixture.py",
        "reference_implementation": "scripts/mesh/mesh_continuous_phi.py::compute_gaussian_phi_star",
        "python_version": sys.version.split()[0],
        "numpy_version": np.__version__,
        "provenance_note": "Valores esperados calculados pela implementação Python de produção; entradas congeladas. Fixture de paridade, não evidência empírica.",
        "cases": cases,
    }
    OUT.write_text(json.dumps(payload))
    print(f"fixture escrito: {OUT} ({OUT.stat().st_size/1024:.1f} KB, {len(cases)} casos)")
    for c in cases:
        e = c["expected"]
        print(f"  {c['name']:24s} method={c['method']:11s} D={c['n_vars']:2d} "
              f"phi*={e['phi_star']:.6f} mip={len(e['mip']['m1_indices'])}x{len(e['mip']['m2_indices'])} "
              f"parts={e['partitions_evaluated']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
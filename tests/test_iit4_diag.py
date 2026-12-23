#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Tests T1-T8 for scripts/iit4_diag.py."""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import iit4_diag as d  # noqa: E402


def _base_rec(**kw) -> d.Iit4Record:
    defaults = dict(
        run_id="t",
        cycle=1,
        ts=1.0,
        scale="d12",
        formalism="IIT_4_0_2026",
        formalism_version="2.0.0rc5",
        tpm_regime="interventional",
        unit="ibits",
        layer="nodes",
        n_features=0,
        n_nodes=6,
        state_index=0,
        state=[0, 0, 0, 0, 0, 0],
        mip_search="EXACT",
        status="ok",
        phi=0.4,
        signed_phi=0.5,
        ii=0.4,
        tpm_sha256="a" * 64,
        big_phi_scope="not_computed",
    )
    defaults.update(kw)
    return d.Iit4Record(**defaults)


def test_t1_t2_2026_cap_and_2023_positive_part() -> None:
    assert d.schema_validate(_base_rec()) == []
    assert d.schema_validate(_base_rec(phi=0.5)) != []
    assert d.schema_validate(_base_rec(formalism="IIT_4_0_2023", phi=0.5, ii=None)) == []
    assert d.schema_validate(_base_rec(formalism="IIT_4_0_2023", signed_phi=-0.2, phi=0.0, ii=None)) == []


def test_t3_iit3_units_and_big_phi_forbidden() -> None:
    assert d.schema_validate(
        _base_rec(formalism="IIT_3_0", unit="bits", big_phi=None, big_phi_scope="not_defined_3_0")
    ) == []
    assert d.schema_validate(
        _base_rec(formalism="IIT_3_0", unit="ibits", big_phi=None, big_phi_scope="not_defined_3_0")
    ) != []
    assert d.schema_validate(
        _base_rec(formalism="IIT_3_0", unit="bits", big_phi=0.1, big_phi_scope="not_defined_3_0")
    ) != []


def test_t4_t5_layer_and_upper_bound_invariants() -> None:
    assert d.schema_validate(_base_rec(layer="features", n_features=42, n_nodes=0)) == []
    assert d.schema_validate(_base_rec(layer="features", n_features=42, n_nodes=6)) != []
    assert d.schema_validate(_base_rec(mip_search="UPPER_BOUND", partition_margin=0.1)) != []
    assert d.schema_validate(_base_rec(mip_search="UPPER_BOUND", partition_margin=None)) == []


def test_t6_t7_coverage_and_tpm_sha256() -> None:
    bits = np.array([[0, 0], [0, 1], [1, 0], [1, 1]], dtype=np.int64)
    cov = d.coverage_from_bits(bits)
    assert cov.visited == 4 and cov.total == 4 and cov.denominator == "2^2"
    tpm = np.array([[0.5, 0.5], [0.5, 0.5]], dtype=np.float64)
    assert len(d.tpm_sha256(tpm)) == 64
    assert d.schema_validate(_base_rec(status="timeout", phi=None)) == []
    assert d.schema_validate(_base_rec(status="ok", tpm_sha256=None)) != []

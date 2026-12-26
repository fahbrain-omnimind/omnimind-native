"""PyO3 parity and contract tests for `omnimind_native` belief & passive neutrosophic bindings.

Covers all 10 functions registered in `crates/omnimind-py/src/belief.rs`:
  - belief_dempster_combine
  - belief_yager_combine
  - belief_adaptive_combine
  - belief_wilson_neff
  - belief_likelihood_contour
  - belief_effective_sample_size
  - belief_dull_null_verdict
  - neutrosophic_passive_compose_product
  - neutrosophic_passive_compose_minmax
  - neutrosophic_passive_project_n3

Run:
  pytest -q tests/test_belief_pyo3.py
"""

from __future__ import annotations

import math
import pytest

omnimind_native = pytest.importorskip("omnimind_native")

TOL = 1e-12


def test_dempster_audit_cases_exact() -> None:
    # 1. agree_integrated: m1=(0.80, 0.05, 0.15), m2=(0.75, 0.05, 0.20)
    res = omnimind_native.belief_dempster_combine(0.80, 0.05, 0.15, 0.75, 0.05, 0.20)
    assert math.isclose(res["conflict_k"], 0.0775, abs_tol=TOL)
    assert math.isclose(res["p"], 0.8725 / 0.9225, abs_tol=TOL)
    assert math.isclose(res["q"], 0.0200 / 0.9225, abs_tol=TOL)
    assert math.isclose(res["r"], 0.0300 / 0.9225, abs_tol=TOL)
    assert math.isclose(res["p"] + res["q"] + res["r"], 1.0, abs_tol=TOL)
    assert math.isclose(res["bel"], res["p"], abs_tol=TOL)
    assert math.isclose(res["pl"], 1.0 - res["q"], abs_tol=TOL)

    # 2. missing_io_sensor_vacuous: m1 ⊕ (0, 0, 1) == m1, K = 0
    vac = omnimind_native.belief_dempster_combine(0.80, 0.05, 0.15, 0.0, 0.0, 1.0)
    assert math.isclose(vac["conflict_k"], 0.0, abs_tol=TOL)
    assert math.isclose(vac["p"], 0.80, abs_tol=TOL)
    assert math.isclose(vac["q"], 0.05, abs_tol=TOL)
    assert math.isclose(vac["r"], 0.15, abs_tol=TOL)

    # 3. conflict_kernel_vs_io: m_k=(0.85, 0.05, 0.10), m_io=(0.05, 0.80, 0.15)
    conf = omnimind_native.belief_dempster_combine(0.85, 0.05, 0.10, 0.05, 0.80, 0.15)
    assert math.isclose(conf["conflict_k"], 0.6825, abs_tol=TOL)
    assert math.isclose(conf["p"], 0.175 / 0.3175, abs_tol=TOL)
    assert math.isclose(conf["q"], 0.1275 / 0.3175, abs_tol=TOL)
    assert math.isclose(conf["r"], 0.015 / 0.3175, abs_tol=TOL)


def test_dempster_total_conflict_and_invalid_masses_raise() -> None:
    with pytest.raises(ValueError, match="Total conflict"):
        omnimind_native.belief_dempster_combine(1.0, 0.0, 0.0, 0.0, 1.0, 0.0)
    with pytest.raises(ValueError):
        omnimind_native.belief_dempster_combine(-0.1, 0.5, 0.6, 0.5, 0.5, 0.0)
    with pytest.raises(ValueError):
        omnimind_native.belief_dempster_combine(0.0, 0.0, 0.0, 0.5, 0.5, 0.0)


def test_yager_and_adaptive_conflict_switching() -> None:
    # High conflict K=0.6825: Yager redirects K into ignorance r
    yag = omnimind_native.belief_yager_combine(0.85, 0.05, 0.10, 0.05, 0.80, 0.15)
    assert math.isclose(yag["conflict_k"], 0.6825, abs_tol=TOL)
    assert math.isclose(yag["p"], 0.175, abs_tol=TOL)
    assert math.isclose(yag["q"], 0.1275, abs_tol=TOL)
    assert math.isclose(yag["r"], 0.6975, abs_tol=TOL)
    assert math.isclose(yag["p"] + yag["q"] + yag["r"], 1.0, abs_tol=TOL)

    # Adaptive rule: selects dempster below threshold (0.50), yager above
    low_k = omnimind_native.belief_adaptive_combine(0.80, 0.05, 0.15, 0.75, 0.05, 0.20, 0.50)
    assert low_k["rule_used"] == "dempster"
    assert low_k["conflict_k"] < 0.50

    high_k = omnimind_native.belief_adaptive_combine(0.85, 0.05, 0.10, 0.05, 0.80, 0.15, 0.50)
    assert high_k["rule_used"] == "yager"
    assert math.isclose(high_k["r"], 0.6975, abs_tol=TOL)


def test_wilson_neff_and_i5_real_abstain_case() -> None:
    # Exact i5 real regime at N=100: p_hat=0.349, n_eff=5.57 -> abstain on [0.30, 0.40]
    bpa_neff = omnimind_native.belief_wilson_neff(0.349, 5.57)
    bpa_iid = omnimind_native.belief_wilson_neff(0.349, 100.0)

    assert bpa_neff["r"] > bpa_iid["r"] * 3.0
    assert bpa_neff["bel"] <= 0.349 <= bpa_neff["pl"]
    assert math.isclose(bpa_neff["p"] + bpa_neff["q"] + bpa_neff["r"], 1.0, abs_tol=TOL)

    verdict = omnimind_native.belief_dull_null_verdict(
        bpa_neff["p"], bpa_neff["q"], bpa_neff["r"], 0.30, 0.40
    )
    assert verdict == "abstain"


def test_likelihood_contour_bernoulli() -> None:
    bpa_small = omnimind_native.belief_likelihood_contour(0.349, 10.0)
    bpa_large = omnimind_native.belief_likelihood_contour(0.349, 200.0)

    assert bpa_small["bel"] < 0.349 < bpa_small["pl"]
    assert bpa_large["bel"] < 0.349 < bpa_large["pl"]
    assert bpa_small["r"] > bpa_large["r"]

    # Boundary safety at p_hat = 0.0 and p_hat = 1.0
    b0 = omnimind_native.belief_likelihood_contour(0.0, 20.0)
    b1 = omnimind_native.belief_likelihood_contour(1.0, 20.0)
    assert math.isclose(b0["bel"], 0.0, abs_tol=TOL) and b0["pl"] > 0.0
    assert math.isclose(b1["pl"], 1.0, abs_tol=TOL) and b1["bel"] < 1.0


def test_effective_sample_size_bartlett() -> None:
    # Block-persistent binary series (alternating runs of 20 ones and 20 zeros)
    persistent = ([1.0] * 20 + [0.0] * 20) * 10
    n_eff, deff = omnimind_native.belief_effective_sample_size(persistent, 25)
    # Square wave of half-period 20 has negative ACF for lags 11..25 (rho_20 = -1), giving deff ~ 4.57
    assert deff > 4.0
    assert n_eff < len(persistent) / 4.0

    # Strictly alternating series (negative lag-1 autocorrelation -> deff clamped to >= 1.0)
    alt = [1.0, 0.0] * 100
    n_eff_alt, deff_alt = omnimind_native.belief_effective_sample_size(alt, 5)
    assert deff_alt >= 1.0
    assert n_eff_alt <= len(alt)


def test_dull_null_verdict_all_three_outcomes() -> None:
    # Fully inside [0.30, 0.40] -> accept (high n_eff around 0.35)
    b_acc = omnimind_native.belief_wilson_neff(0.35, 500.0)
    assert omnimind_native.belief_dull_null_verdict(b_acc["p"], b_acc["q"], b_acc["r"], 0.30, 0.40) == "accept"

    # Clearly above [0.30, 0.40] -> reject
    b_hi = omnimind_native.belief_wilson_neff(0.75, 40.0)
    assert omnimind_native.belief_dull_null_verdict(b_hi["p"], b_hi["q"], b_hi["r"], 0.30, 0.40) == "reject"

    # Clearly below [0.30, 0.40] -> reject
    b_lo = omnimind_native.belief_wilson_neff(0.05, 40.0)
    assert omnimind_native.belief_dull_null_verdict(b_lo["p"], b_lo["q"], b_lo["r"], 0.30, 0.40) == "reject"

    # Overlapping -> abstain
    b_abs = omnimind_native.belief_wilson_neff(0.42, 20.0)
    assert omnimind_native.belief_dull_null_verdict(b_abs["p"], b_abs["q"], b_abs["r"], 0.30, 0.40) == "abstain"


def test_neutrosophic_passive_algebraic_properties() -> None:
    a = (0.8, 0.4, 0.7)  # independent: T + F = 1.5 != 1.0
    b = (0.6, 0.2, 0.3)
    c = (0.9, 0.5, 0.1)
    ident = (1.0, 0.0, 0.0)

    # Product operator: commutativity, associativity, identity
    ab = omnimind_native.neutrosophic_passive_compose_product(*a, *b)
    ba = omnimind_native.neutrosophic_passive_compose_product(*b, *a)
    for x, y in zip(ab, ba):
        assert math.isclose(x, y, abs_tol=TOL)

    ab_c = omnimind_native.neutrosophic_passive_compose_product(*ab, *c)
    bc = omnimind_native.neutrosophic_passive_compose_product(*b, *c)
    a_bc = omnimind_native.neutrosophic_passive_compose_product(*a, *bc)
    for x, y in zip(ab_c, a_bc):
        assert math.isclose(x, y, abs_tol=TOL)

    a_id = omnimind_native.neutrosophic_passive_compose_product(*a, *ident)
    for x, y in zip(a_id, a):
        assert math.isclose(x, y, abs_tol=TOL)

    # Minmax operator: idempotence & identity
    aa = omnimind_native.neutrosophic_passive_compose_minmax(*a, *a)
    for x, y in zip(aa, a):
        assert math.isclose(x, y, abs_tol=TOL)
    a_mm_id = omnimind_native.neutrosophic_passive_compose_minmax(*a, *ident)
    for x, y in zip(a_mm_id, a):
        assert math.isclose(x, y, abs_tol=TOL)

    # Explicit projection to N3 simplex (t + i + f = 1) + zero fallback
    n3 = omnimind_native.neutrosophic_passive_project_n3(*a)
    assert math.isclose(sum(n3), 1.0, abs_tol=TOL)
    assert math.isclose(n3[0], 0.8 / 1.9, abs_tol=TOL)
    assert omnimind_native.neutrosophic_passive_project_n3(0.0, 0.0, 0.0) == (0.0, 1.0, 0.0)
import math
import os
from pathlib import Path
import sys
import numpy as np
import pytest

_IN_REPO_CONSCIOUSNESS_DIR = str(Path(__file__).resolve().parents[1] / "python" / "consciousness")
if _IN_REPO_CONSCIOUSNESS_DIR not in sys.path:
    sys.path.insert(0, _IN_REPO_CONSCIOUSNESS_DIR)

import omnimind_native
from septenary_logic import SeptenaryNavigator as PySeptenaryNavigator
from phi_envelope import (
    calibrate_temperature_scaling as py_cal,
    compute_expected_calibration_error as py_ece,
    validate_calibration_gate as py_gate,
    validate_external_phi_source as py_val_src,
)
from potency_boot import BootConfig as PyBootConfig, PotencyBoot as PyPotencyBoot, cv_pct as py_cv, cv_pct_log as py_cv_log


def test_kleene_logic():
    assert omnimind_native.kleene_and([1, 1, -1, 0], [0, -1, 0, 0]) == [0, -1, -1, 0]
    assert omnimind_native.kleene_or([1, -1, -1, 0], [0, 0, 1, 0]) == [1, 0, 1, 0]


def test_tryte_roundtrip():
    for v in (-364, -123, -1, 0, 1, 42, 364):
        trits = omnimind_native.tryte_from_int(v)
        assert len(trits) == 6
        assert omnimind_native.tryte_to_int(trits) == v


def test_hamming_syndromes_100_percent():
    assert omnimind_native.diagnose_hamming_7([False] * 7) == (0, None)
    for ch in range(7):
        flags = [False] * 7
        flags[ch] = True
        assert omnimind_native.diagnose_hamming_7(flags) == (ch + 1, ch)

    assert omnimind_native.diagnose_hamming_15([False] * 15) == (0, None)
    for sec in range(15):
        flags = [False] * 15
        flags[sec] = True
        assert omnimind_native.diagnose_hamming_15(flags) == (sec + 1, sec)


def test_membrane_encode_decode():
    emb = omnimind_native.encode_trits_membrane([1, 0, -1, 1], target_dim=8, l2_normalize=True)
    assert len(emb) == 8
    norm = math.sqrt(sum(x * x for x in emb))
    assert abs(norm - 1.0) < 1e-5
    decoded = omnimind_native.decode_membrane_to_trits(emb[:4], threshold=0.2)
    assert decoded == [1, 0, -1, 1]


def test_exact_elbo_includes_normalization_constant():
    d, k = 4, 2
    lam = 2.0
    sigma = [1.0 / math.sqrt(lam)] * k
    res = omnimind_native.exact_elbo(
        x=[0.0] * d,
        w_flat=[0.0] * (d * k),
        b=[0.0] * d,
        mu=[0.0] * k,
        sigma=sigma,
        tau_x=1.0,
        lambda_p=lam,
    )
    expected_log_p = -0.5 * d * math.log(2.0 * math.pi)
    assert abs(res["elbo"] - expected_log_p) < 1e-12
    assert abs(res["kl_to_prior"]) < 1e-12


def test_septenary_python_rust_parity():
    rs_nav = omnimind_native.SeptenaryNavigator(seed=1)
    py_nav = PySeptenaryNavigator() if PySeptenaryNavigator is not None else None

    for cycle in range(1, 22):
        rs_res = rs_nav.run_cycle(0.3, draw=0.05)
        assert len(rs_res["rsi_state"]) == 3
        assert len(rs_res["thermo_state"]) == 4

        if py_nav is not None:
            # Use deterministic draw=0.05 so both select WAIT_FOR_INPUT (basal state dominant)
            py_nav.step_1_encode_rsi(0.3)
            py_nav.step_2_project_symbolic()
            py_nav.step_3_activate_imaginary()
            py_nav.step_4_couple_thermo()
            py_nav.step_6_update_desire("WAIT_FOR_INPUT")
            py_nav.step_7_dissipate()
            if cycle % 21 == 0:
                py_nav.rsi_state = np.array([0.1, 0.8, 0.1], dtype=np.complex128)
                py_nav.rsi_state /= np.linalg.norm(py_nav.rsi_state)

            assert np.allclose(np.abs(py_nav.rsi_state), rs_res["rsi_state"], atol=1e-12)
            assert np.allclose(np.abs(py_nav.thermo_state), rs_res["thermo_state"], atol=1e-12)

    emb = rs_nav.to_ternary_membrane(target_dim=32, deadzone=0.1)
    assert len(emb) == 32


def test_parallel_septenary_and_laplace_and_vector():
    pnav = omnimind_native.ParallelSeptenaryNavigator(batch_size=8, base_seed=42)
    actions = pnav.run_parallel_cycle([0.1 * i for i in range(8)])
    assert len(actions) == 8
    batch_emb = pnav.to_membrane_batch(target_dim=16)
    assert len(batch_emb) == 8 * 16

    lap = omnimind_native.laplace_evidence(
        x=[1.2, -0.4, 0.8],
        w_flat=[0.5, -0.2, 0.3, 0.7, -0.4, 0.6],
        b=[0.1, 0.0, -0.1],
        tau_x=1.5,
        lambda_p=0.8,
    )
    elbo = omnimind_native.exact_elbo(
        x=[1.2, -0.4, 0.8],
        w_flat=[0.5, -0.2, 0.3, 0.7, -0.4, 0.6],
        b=[0.1, 0.0, -0.1],
        mu=lap["mu_map"],
        sigma=[0.5, 0.5],
        tau_x=1.5,
        lambda_p=0.8,
    )
    assert elbo["elbo"] <= lap["log_evidence_exact"] + 1e-12

    low_u = omnimind_native.risk_decide([1.0, 1.5], [2.0, 0.1], [0.1, 0.1], [1.0, 1.0])
    high_u = omnimind_native.risk_decide([1.0, 1.5], [2.0, 0.1], [1.0, 1.0], [1.0, 1.0])
    assert low_u[0] == 0
    assert high_u[0] == 1

    top = omnimind_native.topk_cosine_search(
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0, 0.9, 0.1, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0],
        dim=4,
        k=2,
    )
    assert top[0][0] == 1
    top_t = omnimind_native.topk_ternary_search(
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0, 0.9, 0.1, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0],
        dim=4,
        k=1,
        threshold=0.2,
    )
    assert top_t[0][0] == 1


def test_omnihot1_python_wire_compatibility(tmp_path):
    import gzip
    import hashlib
    import json
    import struct

    payload_obj = {"cycle": 77, "modules": {"shadow_ternary_septenary": [0.5, -0.5, 0.0]}}
    compressed = gzip.compress(json.dumps(payload_obj).encode("utf-8"), compresslevel=6)
    sha = hashlib.sha256(compressed).hexdigest()
    header = json.dumps({
        "magic": "OMNIHOT1",
        "version": 1,
        "encoding": "gzip+json",
        "payload_size": len(compressed),
        "payload_sha256": sha,
        "cycle": 77,
        "module_count": 1,
    }).encode("utf-8")
    frame = b"OMNIHOT1" + struct.pack(">II", len(header), len(compressed)) + header + compressed

    cycle, mod_count, actual_sha, payload_str = omnimind_native.parse_omnihot1_bytes(frame)
    assert cycle == 77
    assert mod_count == 1
    assert actual_sha == sha
    assert json.loads(payload_str)["cycle"] == 77

    # Also test read_omnihot1_snapshot from file at offset 1024
    shm_file = tmp_path / "omnimind_test_shm"
    shm_file.write_bytes(b"\x00" * 1024 + frame)
    c2, m2, s2, p2 = omnimind_native.read_omnihot1_snapshot(str(shm_file), offset=1024, max_bytes=4096)
    assert (c2, m2, s2) == (77, 1, sha)
    assert json.loads(p2)["modules"]["shadow_ternary_septenary"] == [0.5, -0.5, 0.0]


def test_gaussian_phi_star_and_granger_var1():
    phi_ind = omnimind_native.gaussian_phi_star([1.0, 0.0, 0.0, 1.0], dim=2, ridge=1e-9)
    phi_corr = omnimind_native.gaussian_phi_star([1.0, 0.8, 0.8, 1.0], dim=2, ridge=1e-9)
    assert phi_ind < 1e-6
    assert phi_corr > 0.4

    t_steps = 40
    series = []
    for t in range(t_steps):
        s_t = math.sin(t * 0.7)
        d_t = 0.0 if t == 0 else (2.0 * math.sin((t - 1) * 0.7) + 0.05 * math.cos(t * 1.3))
        series.extend([s_t, d_t])
    log_ratio, f_stat, p_val = omnimind_native.granger_var1(series, t_steps, 2, 0, 1)
    assert log_ratio > 1.0
    assert f_stat > 20.0
    assert p_val < 1e-6


def test_consciousness_running_stats_phi_and_complexity():
    rs = omnimind_native.RunningStats(warmup=5, clip_z=10.0)
    for x in [1.0, 2.0, 3.0, 4.0, 5.0, 10.0, 12.0, 14.0]:
        rs.update(x)
    assert rs.count == 8
    assert rs.zscore(14.0) > 1.0
    assert abs(omnimind_native.phi_normalize_unit_aware(7.5, "nats", 15.0) - 0.5) < 1e-12
    h_bits, h_norm, active = omnimind_native.vector_complexity([1.0, 1.0, 1.0, 1.0], 0.1)
    assert abs(h_bits - 2.0) < 1e-12
    assert abs(h_norm - 1.0) < 1e-12
    assert abs(active - 1.0) < 1e-12

    md, pe, ns, rf = omnimind_native.realization_metrics([1.0] * 8, [10, 10, 10], 3, True)
    assert abs(md - 1.0) < 1e-12
    assert abs(pe - 1.0) < 1e-12
    assert abs(ns - 0.0) < 1e-12
    assert abs(rf - 1.0) < 1e-12

    logits = [-2.0, -1.0, 1.0, 2.0]
    outcomes = [0.0, 0.0, 1.0, 1.0]
    t_py, p_py = py_cal(logits, outcomes, are_logits=True)
    t_rs, p_rs = omnimind_native.temperature_scaling(logits, outcomes, True)
    assert abs(t_py - t_rs) < 1e-12
    assert np.allclose(p_py, p_rs, atol=1e-12)
    assert abs(py_cv([10.0, 20.0, 30.0]) - omnimind_native.potency_cv_pct([10.0, 20.0, 30.0])) < 1e-12
    assert abs(py_cv_log([1e-2, 1.0, 1e4]) - omnimind_native.potency_cv_pct_log([1e-2, 1.0, 1e4])) < 1e-12

    confs = [0.1, 0.2, 0.8, 0.9]
    assert abs(py_ece(confs, outcomes, n_bins=10) - omnimind_native.expected_calibration_error(confs, outcomes, 10)) < 1e-12
    gate_py = py_gate(confs, outcomes, ece_threshold=0.25, n_bins=10)
    gate_rs = omnimind_native.calibration_gate(confs, outcomes, 0.25, 10, False, False)
    assert abs(gate_py.ece - gate_rs["ece"]) < 1e-12
    assert abs(gate_py.brier_score - gate_rs["brier_score"]) < 1e-12
    assert gate_py.passed == gate_rs["passed"]

    assert omnimind_native.validate_phi_source("daemon_a", "gen1", "daemon_a", None) == py_val_src(
        payload_producer="daemon_a", payload_generation="gen1", consumer_id="daemon_a"
    )
    assert abs(omnimind_native.convert_phi_unit(7.5, "nats", "ratio_0_1", 15.0) - 0.5) < 1e-12

    # PotencyBoot Python <-> Rust parity
    py_boot = PyPotencyBoot(PyBootConfig(enabled=True, alpha=0.15, target_cv=10.0, warmup_steps=2, persist_path=""))
    rs_boot = omnimind_native.PotencyBoot(enabled=True, alpha=0.15, target_cv=10.0, warmup_steps=2)
    for _ in range(2):
        py_boot.step()
        rs_boot.step()
    w_d15 = {s: (0.41 if s <= 5 else 0.90) for s in range(1, 16)}
    py_boosted = py_boot.boost_d15(w_d15)
    rs_boosted = rs_boot.boost_d15(w_d15)
    for s in range(1, 16):
        assert abs(py_boosted[s] - rs_boosted[s]) < 1e-12
    py_a, py_cv_res = py_boot.auto_alpha(w_d15, target_cv=25.0)
    rs_a, rs_cv_res = rs_boot.auto_alpha(w_d15, 25.0)
    assert abs(py_a - rs_a) < 1e-12
    assert abs(py_cv_res - rs_cv_res) < 1e-12

    # RunningNormalizer
    rn = omnimind_native.RunningNormalizer(warmup=3, clip_z=10.0)
    for v in [1.0, 2.0, 3.0, 4.0]:
        rn.update("phi", v)
    assert rn.normalize("phi", 4.0) > 0.5
    assert 0.5 < rn.update_and_normalize_01("phi", 5.0) <= 1.0


def test_psychoaffective_soler_panksepp_and_28d():
    assert omnimind_native.soler_product_neg_third(1, 1, -1) == 1
    assert omnimind_native.soler_product_neg_third(1, 1, 1) == -1
    assert omnimind_native.soler_product_neg_third(1, 1, 0) == 0
    assert omnimind_native.soler_passion_verdict(1, -1) == 1

    flags = [False] * 7
    flags[2] = True
    assert omnimind_native.diagnose_panksepp_7(flags) == (3, 2)

    emb = omnimind_native.pack_psychoaffective_membrane([1] * 18, [0] * 12, [-1] * 6, target_dim=64)
    assert len(emb) == 64

    v28 = omnimind_native.normalize_affect_28d([0.5, float("nan")])
    assert isinstance(v28, list) and len(v28) == 28 and v28[1] == 0.0


def test_shared_workspace_core_and_oizumi_phi_star():
    ws = omnimind_native.SharedWorkspaceCore(embedding_dim=4, max_history=2)
    ws.write_module("shadow_ternary_septenary", [1.0, -1.0], 100.0, 10.0)
    ws.write_module("qualia", [0.2, 0.3, 0.4, 0.5, 0.6], 105.0, 50.0)
    ws.write_module("narrative", [0.1], 108.0, 50.0)
    assert ws.history_len() == 2
    assert ws.get_embedding("shadow_ternary_septenary") == [1.0, -1.0, 0.0, 0.0]
    assert ws.prune_expired(115.0) == 1
    assert ws.module_count() == 2

    series = []
    for t in range(40):
        series.extend([math.sin(t * 0.7), math.sin((t - 1) * 0.7) * 0.9 + 0.05 * math.cos(t * 1.3)])
    phi = omnimind_native.oizumi_phi_star(series, 40, 2, 1e-6)
    assert phi >= 0.0

    coh = omnimind_native.polyphonic_federation_coherence([
        (False, False, 0.8, 0.7, 0.6),
        (False, False, 0.75, 0.65, 0.55),
        (True, False, 0.6, 0.5, 0.5),
    ])
    assert coh["federation_state"] == "federated_multiplicity_operational"
    assert coh["coherence_full"] >= 0.55





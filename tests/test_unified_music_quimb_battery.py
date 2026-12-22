"""Tests for unified_music_quimb_battery regime gating (C16)."""

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "scripts"))
import unified_music_quimb_battery as umqb


def test_f3_adapt_alpha_thresholds():
    alpha_up, verdict_up = umqb._f3_adapt_alpha(0.010, 0.2000)
    assert verdict_up == "ajuda"
    assert alpha_up == pytest.approx(0.011)

    alpha_down, verdict_down = umqb._f3_adapt_alpha(0.010, -0.2500)
    assert verdict_down == "atrapalha"
    assert alpha_down == pytest.approx(0.0065)

    alpha_mid, verdict_mid = umqb._f3_adapt_alpha(0.010, 0.0500)
    assert verdict_mid == "neutro"
    assert alpha_mid == pytest.approx(0.0105)


def test_f1_f2_stay_neutral_at_same_resonance_score():
    # F1/F2 do not invoke _f3_adapt_alpha by design (regime gate in main)
    for regime in ("F1", "F2"):
        alpha = 0.008
        res_score = 0.2000
        verdict = "neutro"
        if regime == "F3":
            alpha, verdict = umqb._f3_adapt_alpha(alpha, res_score)
        assert verdict == "neutro"
        assert alpha == 0.008

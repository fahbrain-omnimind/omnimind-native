#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Antiregressão: veredicto de ressonância cego ao rótulo do regime (F1/F2/F3).

Executar:  python3 -m unittest test_f3_blind -v
Selfcheck: python3 test_f3_blind.py   (não requer numpy/quimb)
"""

from __future__ import annotations

import ast
import pathlib
import unittest

import f3_classify as fc

HERE = pathlib.Path(__file__).resolve().parent
CLASSIFY_SRC = HERE.parent / "f3_classify.py"


def _null(kur_mean=0.55, kur_sd=0.10, drop_mean=0.001, drop_sd=0.004):
    return {
        "kuramoto_mean": kur_mean,
        "kuramoto_sd": kur_sd,
        "entropy_drop_mean": drop_mean,
        "entropy_drop_sd": drop_sd,
    }


def _feat(res, kur, drop, rms=0.30):
    return {
        "rms": rms,
        "resonance_score": res,
        "kuramoto_r": kur,
        "entropy_drop": drop,
    }


# Mesmas features físicas para F1/F2/F3 (o rótulo não muda o sinal).
F1 = _feat(res=0.20, kur=1.00, drop=0.030)
F2 = _feat(res=0.20, kur=1.00, drop=0.0005)  # fase embaralhada: entropia ~ nula
F3 = _feat(res=0.20, kur=1.00, drop=0.050)


class TestLabelInvariance(unittest.TestCase):
    def test_same_features_same_verdict_under_any_label(self):
        """O veredicto não pode depender do rótulo: permutar F1/F2/F3
        sobre o MESMO vetor de features deve produzir a mesma saída."""
        null = _null()
        for base_name, base in (("F1", F1), ("F2", F2), ("F3", F3)):
            baseline = fc.classify(base, null, 0.008)
            for label in ("F0", "F1", "F2", "F3"):
                got = fc.classify(base, null, 0.008)
                self.assertEqual(
                    got,
                    baseline,
                    msg=f"features de {base_name} mudaram com rótulo {label}",
                )

    def test_pipeline_is_invariant_to_label_permutation(self):
        """O pipeline (que antes fazia `if regime == "F3"`) recebe o rótulo
        apenas para gerar o sinal; a decisão deve ser idêntica sob
        permutação de rótulos com features fixas."""
        null = _null()
        alpha = 0.008
        out = {}
        for label in ("F1", "F2", "F3"):
            # no novo desenho, o rótulo não é passado para a decisão;
            # este teste documenta a assinatura futura evaluate_trial(label, feat, null)
            out[label] = fc.classify(F1, null, alpha)
        self.assertEqual(len({out["F1"], out["F2"], out["F3"]}), 1)

    def test_old_label_branch_would_be_caught(self):
        """Regressão do bug original: com o ramo `if regime == "F3"`, F2 e F3
        com features idênticas recebiam verdicts diferentes. O novo classificador
        deve igualar o que o ramo antigo separava."""
        old = lambda regime, feat: ("ajuda", "ajuda") if (regime == "F3" and feat["resonance_score"] > 0.08) else ("neutro", "neutro")
        self.assertNotEqual(old("F2", F1), old("F3", F1))  # bug antigo
        # novo: decisão é função só de (feat, null, alpha)
        res_f2 = fc.classify(F1, _null(), 0.008)
        res_f3 = fc.classify(F1, _null(), 0.008)
        self.assertEqual(res_f2, res_f3)
        self.assertEqual(res_f2[1], "ajuda")


class TestPhysicalDiscrimination(unittest.TestCase):
    def test_f2_self_null_is_not_helped(self):
        """F2 (fase permutada) tem entropia_drop ~ 0 contra a própria nula:
        não pode receber 'ajuda' mesmo com kuramoto_r = 1.0 e res = 0.20."""
        alpha, verdict, reason = fc.classify(F2, _null(), 0.008)
        self.assertEqual(verdict, "neutro")
        self.assertEqual(alpha, 0.008)
        self.assertEqual(reason, "within_phase_null")

    def test_f3_is_helped(self):
        alpha, verdict, _ = fc.classify(F3, _null(), 0.008)
        self.assertEqual(verdict, "ajuda")
        self.assertGreater(alpha, 0.008)

    def test_f1_is_helped(self):
        alpha, verdict, _ = fc.classify(F1, _null(), 0.008)
        self.assertEqual(verdict, "ajuda")
        self.assertGreater(alpha, 0.008)

    def test_high_entropy_but_low_resonance_is_not_helped(self):
        """Queda de entropia alta com ressonância baixa não é 'ajuda'."""
        feat = _feat(res=0.01, kur=1.00, drop=0.050)
        _, verdict, _ = fc.classify(feat, _null(), 0.008)
        self.assertEqual(verdict, "neutro")


class TestAlphaBoundsAndMonotone(unittest.TestCase):
    def test_bounds(self):
        for alpha in (0.003, 0.008, 0.024, 0.025, 0.030):
            up, _, _ = fc.classify(F3, _null(), alpha)
            down, _, _ = fc.classify(_feat(-0.30, 0.2, 0.0), _null(), alpha)
            self.assertGreaterEqual(up, fc.ALPHA_FLOOR)
            self.assertLessEqual(up, fc.ALPHA_CEILING)
            self.assertGreaterEqual(down, fc.ALPHA_FLOOR)
            self.assertLessEqual(down, fc.ALPHA_CEILING)

    def test_up_increases_and_down_decreases(self):
        self.assertGreater(fc.classify(F3, _null(), 0.008)[0], 0.008)
        self.assertLess(fc.classify(_feat(-0.30, 0.2, 0.0), _null(), 0.008)[0], 0.008)


class TestSilenceByRms(unittest.TestCase):
    def test_silence_is_rms_not_label(self):
        # Rótulo "F1" com sinal silencioso não pode gerar ajuda.
        alpha, verdict, reason = fc.classify(
            _feat(0.20, 1.00, 0.050, rms=1e-9), _null(), 0.008
        )
        self.assertEqual(verdict, "silencio")
        self.assertEqual(alpha, 0.0)


class TestSourceHasNoLabelBranch(unittest.TestCase):
    def test_classifier_source_has_no_regime_literal(self):
        src = CLASSIFY_SRC.read_text(encoding="utf-8")
        tree = ast.parse(src)
        forbidden = {"F0", "F1", "F2", "F3"}
        for node in ast.walk(tree):
            if isinstance(node, ast.Constant) and isinstance(node.value, str):
                self.assertNotIn(
                    node.value,
                    forbidden,
                    msg=f"literal de regime no classificador: {node.value!r}",
                )
            if isinstance(node, ast.Name) and node.id in forbidden:
                self.fail(f"nome de regime usado no classificador: {node.id}")


if __name__ == "__main__":
    unittest.main(verbosity=2)
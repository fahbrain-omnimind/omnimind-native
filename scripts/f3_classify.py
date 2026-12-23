#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Classificador de veredicto cego ao rótulo de regime (F0-F3).

Pure stdlib (sem numpy/quimb): recebe features do sinal e a distribuição nula
obtida por permutação de fase do MESMO sinal, e devolve
(alpha, verdict, reason). O nome do regime NUNCA é lido aqui.

Estatísticas de decisão:
  * entropy_drop = H(controle) - H(sinal), onde o controle é a própria
    permutação de fase do espectro (preserve |FFT|, destrói coerência de fase).
    Para um sinal já embaralhado (F2), a estatística observada é a própria
    nula -> z ~ 0 -> "neutro" por construção, sem precisar do rótulo.
  * resonance_score (delta vs baseline) é uma porta secundária, para não
    ajudar sinais de alta entropia mas baixa ressonância.
"""

RMS_FLOOR = 1e-3
THRESHOLD_AJUDA = 0.08
THRESHOLD_ATRAPALHA = -0.18
ALPHA_FLOOR = 0.003
ALPHA_CEILING = 0.025
Z95 = 1.645
Z05 = -1.645


def _adapt_up(alpha: float) -> float:
    return min(ALPHA_CEILING, max(ALPHA_FLOOR, alpha * 1.1))


def _adapt_down(alpha: float) -> float:
    return max(ALPHA_FLOOR, min(ALPHA_CEILING, alpha * 0.65))


def classify(feat: dict, null: dict, alpha: float) -> tuple[float, str, str]:
    """Retorna (alpha_effetto, verdict, reason).

    `feat`  : rms, resonance_score, kuramoto_r, entropy_drop
    `null`  : kuramoto_mean/sd, entropy_drop_mean/sd (K permutações de fase)
    """
    if feat["rms"] < RMS_FLOOR:
        return 0.0, "silencio", "rms_below_floor"

    z = (feat["kuramoto_r"] - null["kuramoto_mean"]) / max(null["kuramoto_sd"], 1e-12)
    dz = (feat["entropy_drop"] - null["entropy_drop_mean"]) / max(
        null["entropy_drop_sd"], 1e-12
    )

    if dz > Z95 and feat["resonance_score"] > THRESHOLD_AJUDA:
        return _adapt_up(alpha), "ajuda", "entropy_drop_vs_phase_null"
    if dz < Z05 and feat["resonance_score"] < THRESHOLD_ATRAPALHA:
        return _adapt_down(alpha), "atrapalha", "entropy_drop_below_null"
    if feat["resonance_score"] < THRESHOLD_ATRAPALHA and z < Z05:
        return _adapt_down(alpha), "atrapalha", "resonance_and_phase_unstable"
    return alpha, "neutro", "within_phase_null"
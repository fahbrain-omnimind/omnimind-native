// SPDX-License-Identifier: Apache-2.0
//! Modelo T1/T2 de decoerencia e extrapolacao Zero-Noise (ZNE1/ZNE2) com criterio F3.

use serde::{Deserialize, Serialize};

pub const F3_ZNE2_THRESHOLD: f64 = 0.015;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZneOrder {
    Zne1Linear,
    Zne2Quadratic,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ZneEstimate {
    pub extrapolated: f64,
    pub curvature_f3: f64,
    pub order: ZneOrder,
}

/// Fator de decoerencia exponencial D(t) = exp(-t / T2), limitado a [0, 1].
pub fn decoherence_factor(elapsed_ms: f64, t2_ms: f64) -> f64 {
    if !elapsed_ms.is_finite() || !t2_ms.is_finite() || t2_ms <= 0.0 || elapsed_ms < 0.0 {
        return 0.0;
    }
    (-elapsed_ms / t2_ms).exp().clamp(0.0, 1.0)
}

/// Concorrencia efetiva atenuada por T1/T2 e impingement.
pub fn effective_concurrence(raw_concurrence: f64, d_factor: f64, impingement: f64) -> f64 {
    if !raw_concurrence.is_finite() || !d_factor.is_finite() || !impingement.is_finite() {
        return 0.0;
    }
    let atten = d_factor * (1.0 - 0.5 * impingement.clamp(0.0, 1.0));
    (raw_concurrence.clamp(0.0, 1.0) * atten).clamp(0.0, 1.0)
}

/// Extrapolacao ZNE para escalas de ruido (1, 2, 3) com selecao por curvatura F3 > 0.015.
pub fn zne_extrapolate(c1: f64, c2: f64, c3: f64) -> ZneEstimate {
    if !c1.is_finite() || !c2.is_finite() || !c3.is_finite() {
        return ZneEstimate {
            extrapolated: 0.0,
            curvature_f3: 0.0,
            order: ZneOrder::Zne1Linear,
        };
    }
    let curvature_f3 = (c1 - 2.0 * c2 + c3).abs();
    if curvature_f3 > F3_ZNE2_THRESHOLD {
        // Lagrange em x=0 para pontos (1, c1), (2, c2), (3, c3): 3*c1 - 3*c2 + c3
        let zne2 = (3.0 * c1 - 3.0 * c2 + c3).clamp(0.0, 1.0);
        ZneEstimate {
            extrapolated: zne2,
            curvature_f3,
            order: ZneOrder::Zne2Quadratic,
        }
    } else {
        // Linear em x=0 para (1, c1), (2, c2): 2*c1 - c2
        let zne1 = (2.0 * c1 - c2).clamp(0.0, 1.0);
        ZneEstimate {
            extrapolated: zne1,
            curvature_f3,
            order: ZneOrder::Zne1Linear,
        }
    }
}

// SPDX-License-Identifier: Apache-2.0
//! Calibracao deterministica em grade de 840 estados (N=120x7 ou N=70x12) e criterio ZNE.

use serde::{Deserialize, Serialize};

use crate::decoherence::{decoherence_factor, effective_concurrence, zne_extrapolate, ZneOrder};

pub const CALIBRATION_TARGET_STATES: usize = 840;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationLayout {
    Grid120x7,
    Grid70x12,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationSummary {
    pub layout: CalibrationLayout,
    pub total_evaluations: usize,
    pub mean_concurrence: f64,
    pub mean_curvature_f3: f64,
    pub zne2_fraction: f64,
}

/// Executa varredura deterministica de 840 estados sobre (t_ms, impingement) e extrapola ZNE.
pub fn run_calibration_840(layout: CalibrationLayout, t2_ms: f64) -> CalibrationSummary {
    let (n_outer, n_inner) = match layout {
        CalibrationLayout::Grid120x7 => (120usize, 7usize),
        CalibrationLayout::Grid70x12 => (70usize, 12usize),
    };
    let mut total = 0usize;
    let mut sum_conc = 0.0;
    let mut sum_f3 = 0.0;
    let mut zne2_count = 0usize;

    for i in 0..n_outer {
        let elapsed_ms = 5.0 + (i as f64 / n_outer as f64) * 120.0;
        let d_base = decoherence_factor(elapsed_ms, t2_ms);
        for j in 0..n_inner {
            let impingement = (j as f64 / n_inner as f64) * 0.75;
            let raw_c = 0.92 - 0.15 * impingement;
            let c1 = effective_concurrence(raw_c, d_base, impingement);
            let c2 = effective_concurrence(raw_c, d_base * d_base, impingement);
            let c3 = effective_concurrence(raw_c, d_base * d_base * d_base, impingement);
            let est = zne_extrapolate(c1, c2, c3);
            sum_conc += est.extrapolated;
            sum_f3 += est.curvature_f3;
            if est.order == ZneOrder::Zne2Quadratic {
                zne2_count += 1;
            }
            total += 1;
        }
    }

    CalibrationSummary {
        layout,
        total_evaluations: total,
        mean_concurrence: sum_conc / total as f64,
        mean_curvature_f3: sum_f3 / total as f64,
        zne2_fraction: zne2_count as f64 / total as f64,
    }
}

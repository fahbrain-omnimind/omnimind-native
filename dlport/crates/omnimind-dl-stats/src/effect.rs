use omnimind_dl_core::error::{DlError, DegenerateReason};

#[derive(Debug, Clone)]
pub struct EffectSizes {
    pub cohen_d: f64,
    pub hedges_g: f64,
    pub eta_squared: f64,
    pub partial_eta_squared: f64,
    pub phi: Option<f64>,
    pub odds_ratio: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct OneWayEffect {
    pub eta_squared: f64,
    pub f: Option<f64>,
}

pub fn two_sample_effect(x: &[f64], y: &[f64]) -> Result<EffectSizes, DlError> {
    let nx = x.len();
    let ny = y.len();
    if nx < 2 || ny < 2 {
        return Err(DlError::InsufficientData {
            observed: nx + ny,
            required: 4,
            reason: "need at least 2 observations per group",
        });
    }

    let mean_x: f64 = x.iter().sum::<f64>() / (nx as f64);
    let mean_y: f64 = y.iter().sum::<f64>() / (ny as f64);

    let var_x: f64 = x.iter().map(|&v| (v - mean_x).powi(2)).sum::<f64>() / (nx as f64 - 1.0);
    let var_y: f64 = y.iter().map(|&v| (v - mean_y).powi(2)).sum::<f64>() / (ny as f64 - 1.0);

    if var_x.is_nan() || var_y.is_nan() || var_x.is_infinite() || var_y.is_infinite() {
        return Err(DlError::InvalidInput {
            field: "sample values",
            reason: "non-finite values in input",
        });
    }

    let pooled_var = ((nx as f64 - 1.0) * var_x + (ny as f64 - 1.0) * var_y) / (nx as f64 + ny as f64 - 2.0);
    if pooled_var.is_nan() || pooled_var.is_infinite() || pooled_var == 0.0 {
        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
    }

    let s_pooled = pooled_var.sqrt();
    let cohen_d = (mean_x - mean_y) / s_pooled;

    let correction = 1.0 - (3.0 / (4.0 * (nx + ny - 2) as f64 - 1.0));
    let hedges_g = cohen_d * correction;

    let df_between = 1usize;
    let df_within = nx + ny - 2;
    let f = if df_within > 0 {
        let eta2 = (cohen_d.powi(2)) / (cohen_d.powi(2) + df_within as f64 / df_between as f64);
        Some(eta2 / (1.0 - eta2))
    } else {
        None
    };
    let eta_squared = f.map_or(0.0, |f| f / (1.0 + f));

    let phi: Option<f64> = if nx == 1 || ny == 1 {
        None
    } else {
        Some(cohen_d.abs())
    };

    let odds_ratio = None;

    Ok(EffectSizes {
        cohen_d,
        hedges_g,
        eta_squared,
        partial_eta_squared: eta_squared,
        phi,
        odds_ratio,
    })
}

pub fn one_way_effect(
    ss_between: f64, ss_within: f64, _df_between: usize, df_within: usize,
) -> Result<OneWayEffect, DlError> {
    if df_within == 0 {
        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
    }
    if ss_between < 0.0 || ss_within < 0.0 {
        return Err(DlError::InvalidInput {
            field: "sum of squares",
            reason: "must be non-negative",
        });
    }

    let eta_squared = ss_between / (ss_between + ss_within);
    let f_value = if ss_within > 0.0 && eta_squared < 1.0 {
        Some(eta_squared / (1.0 - eta_squared))
    } else {
        None
    };

    Ok(OneWayEffect {
        eta_squared,
        f: f_value,
    })
}
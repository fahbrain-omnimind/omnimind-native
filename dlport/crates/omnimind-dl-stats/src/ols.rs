use omnimind_dl_core::error::{DlError, DegenerateReason};

#[derive(Debug, Clone, Copy)]
pub struct OLSResult {
    pub slope: f64,
    pub intercept: f64,
    pub r_squared: f64,
    pub rmse: f64,
}

pub fn ols_simple(x: &[f64], y: &[f64]) -> Result<OLSResult, DlError> {
    let n = x.len();
    if n != y.len() {
        return Err(DlError::InvalidInput {
            field: "x and y",
            reason: "must have same length",
        });
    }
    if n < 2 {
        return Err(DlError::InsufficientData {
            observed: n,
            required: 2,
            reason: "need at least 2 observations",
        });
    }

    let mean_x: f64 = x.iter().sum::<f64>() / (n as f64);
    let mean_y: f64 = y.iter().sum::<f64>() / (n as f64);

    let ssx = x.iter().map(|&v| (v - mean_x).powi(2)).sum::<f64>();
    let sxy = x.iter().zip(y.iter()).map(|(&vx, &vy)| (vx - mean_x) * (vy - mean_y)).sum::<f64>();

    if ssx == 0.0 {
        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
    }

    let slope = sxy / ssx;
    let intercept = mean_y - slope * mean_x;

    let ss_res = y.iter().zip(x.iter()).map(|(&vy, &vx)| {
        let pred = slope * vx + intercept;
        (vy - pred).powi(2)
    }).sum::<f64>();

    let ssy = y.iter().map(|&v| (v - mean_y).powi(2)).sum::<f64>();
    let r_squared = if ssy > 0.0 {
        1.0 - ss_res / ssy
    } else {
        0.0
    };
    let r_squared = r_squared.max(0.0).min(1.0);

    let rmse_n = n as f64 - 2.0;
    let rmse = (ss_res / rmse_n).sqrt();

    Ok(OLSResult { slope, intercept, r_squared, rmse })
}
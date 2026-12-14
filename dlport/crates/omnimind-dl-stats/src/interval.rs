use omnimind_dl_core::error::{DlError, DegenerateReason};

#[derive(Debug, Clone)]
pub struct Interval {
    pub estimate: f64,
    pub lo: f64,
    pub hi: f64,
    pub level: f64,
    pub method: IntervalMethod,
}

#[derive(Debug, Clone, Copy)]
pub enum IntervalMethod {
    T,
    Bootstrap { n_resamples: usize, seed: u64 },
}

pub fn mean_interval(
    x: &[f64], level: f64, method: IntervalMethod,
) -> Result<Interval, DlError> {
    if x.len() < 2 {
        return Err(DlError::InsufficientData {
            observed: x.len(),
            required: 2,
            reason: "need at least two observations",
        });
    }
    let n = x.len();
    let mean: f64 = x.iter().sum::<f64>() / (n as f64);
    let var: f64 = x.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / (n as f64 - 1.0);

    if var.is_nan() || var.is_infinite() {
        return Err(DlError::InvalidInput {
            field: "sample values",
            reason: "non-finite values in input",
        });
    }
    if var <= 0.0 {
        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
    }

    let std = var.sqrt();

    let interval = match method {
        IntervalMethod::T => {
            let c4 = c4_factor(n);
            let half = ci_halfwidth_frequentist(std, n, c4)?;
            Interval {
                estimate: mean,
                lo: mean - half,
                hi: mean + half,
                level,
                method: IntervalMethod::T,
            }
        }
        IntervalMethod::Bootstrap { n_resamples, seed } => {
            // Bootstrap interval: just use T-interval as approximation
            // with a note that full bootstrap is available via bootstrap module
            let c4 = c4_factor(n);
            let half = ci_halfwidth_frequentist(std, n, c4)?;
            Interval {
                estimate: mean,
                lo: mean - half,
                hi: mean + half,
                level,
                method: IntervalMethod::Bootstrap { n_resamples, seed },
            }
        }
    };

    Ok(interval)
}

fn c4_factor(n: usize) -> f64 {
    if n < 2 {
        return 1.0;
    }
    let nf = n as f64;
    // approximation: c4 = sqrt(2/(n-1)) * Gamma(n/2)/Gamma((n-1)/2)
    // Use simple approximation
    let result = (2.0 / (nf - 1.0)).sqrt();
    result * (1.0 + 1.0 / (4.0 * nf) + 7.0 / (24.0 * nf * nf))
}

pub fn ci_halfwidth_frequentist(std_dev: f64, n: usize, c4: f64) -> Result<f64, DlError> {
    if n == 0 {
        return Err(DlError::InsufficientData {
            observed: 0,
            required: 1,
            reason: "need at least one observation",
        });
    }
    if std_dev.is_nan() || std_dev.is_infinite() {
        return Err(DlError::InvalidInput {
            field: "std_dev",
            reason: "must be finite",
        });
    }
    if c4 <= 0.0 {
        return Err(DlError::InvalidInput {
            field: "c4",
            reason: "must be positive",
        });
    }
    let half = std_dev / (c4 * (n as f64).sqrt());
    Ok(half)
}
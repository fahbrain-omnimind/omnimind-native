use omnimind_dl_core::error::DlError;

/* Bootstrap with replacement (sampling with replacement), separate from
   subsampling (without replacement) and permutation tests.
   Uses a deterministic xorshift64 RNG seeded with the provided u64 seed. */

fn next_xorshift64(state: &mut u64) -> u64 {
    let mut s = *state;
    s ^= s << 13;
    s ^= s >> 7;
    s ^= s << 17;
    *state = s;
    s
}

/// Bootstrap with replacement for the mean.
pub fn bootstrap_mean_with_replacement(x: &[f64], n_resamples: usize, seed: u64) -> Result<f64, DlError> {
    if x.is_empty() {
        return Err(DlError::InsufficientData {
            observed: 0,
            required: 1,
            reason: "need at least one observation",
        });
    }
    if n_resamples == 0 {
        return Err(DlError::InvalidInput {
            field: "n_resamples",
            reason: "must be positive",
        });
    }

    let mut rng_state = if seed == 0 { 0x9e3779b97f4a7c15 } else { seed };
    let n = x.len();
    let mut sum = 0.0f64;
    for _ in 0..n_resamples {
        let mut s = 0.0f64;
        for _ in 0..n {
            let z = next_xorshift64(&mut rng_state);
            let idx = (z % (n as u64)) as usize;
            s += x[idx];
        }
        sum += s / (n as f64);
    }
    Ok(sum / (n_resamples as f64))
}

/// Bootstrap with replacement for standard deviation of the resampled mean.
pub fn bootstrap_std_with_replacement(x: &[f64], n_resamples: usize, seed: u64) -> Result<f64, DlError> {
    if x.is_empty() {
        return Err(DlError::InsufficientData {
            observed: 0,
            required: 1,
            reason: "need at least one observation",
        });
    }
    if n_resamples == 0 {
        return Err(DlError::InvalidInput {
            field: "n_resamples",
            reason: "must be positive",
        });
    }

    let mut rng_state = if seed == 0 { 0x9e3779b97f4a7c15 } else { seed };
    let n = x.len();
    let mean = x.iter().sum::<f64>() / (n as f64);
    let mut sumsq = 0.0f64;

    for _ in 0..n_resamples {
        let mut s = 0.0f64;
        for _ in 0..n {
            let z = next_xorshift64(&mut rng_state);
            let idx = (z % (n as u64)) as usize;
            s += x[idx];
        }
        let sample_mean = s / (n as f64);
        sumsq += (sample_mean - mean).powi(2);
    }

    let variance = sumsq / (n_resamples as f64);
    Ok(variance.sqrt())
}
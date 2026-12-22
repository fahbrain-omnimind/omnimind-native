// SPDX-License-Identifier: Apache-2.0
//! Pure-Rust MATASS / Zhang / Copeland / Frequentist CI evaluation metrics.
//! Ported from `Doxihewu-OmniMind-Kernel/src/kernel/metrics/src/lib.rs` (commit 974ec46).

/// Zhang robustness parameter `S` comparing perturbed `wt` against baseline `w0`.
pub fn robustness_param_s(w0: &[Vec<f64>], wt: &[Vec<f64>]) -> Result<f64, String> {
    if w0.is_empty() || w0.len() != wt.len() {
        return Err("w0 and wt must be non-empty with equal row counts".into());
    }
    let mut num = 0.0;
    let mut den = 0.0;
    for (r0, rt) in w0.iter().zip(wt.iter()) {
        if r0.len() != rt.len() {
            return Err("row length mismatch between w0 and wt".into());
        }
        for (&a, &b) in r0.iter().zip(rt.iter()) {
            let d = a - b;
            num += d * d;
            den += a * a;
        }
    }
    if den <= 1e-12 {
        return Ok(0.0);
    }
    Ok(1.0 / (1.0 + (num / den).sqrt()))
}

/// Comprehensive robustness across multiple perturbed weight matrices.
pub fn robustness_comprehensive_s(
    w0: &[Vec<f64>],
    perturbed: &[Vec<Vec<f64>>],
) -> Result<f64, String> {
    if perturbed.is_empty() {
        return Err("perturbed list cannot be empty".into());
    }
    let mut sum = 0.0;
    for wt in perturbed {
        sum += robustness_param_s(w0, wt)?;
    }
    Ok(sum / perturbed.len() as f64)
}

/// Frequentist 95% CI half-width using sample std, sample size `n >= 2`, and `c4` correction.
pub fn frequentist_ci_halfwidth(std: f64, n: usize, c4: f64) -> Result<f64, String> {
    if n < 2 || !std.is_finite() || std < 0.0 || !c4.is_finite() || c4 <= 1e-12 {
        return Err("invalid arguments for frequentist_ci_halfwidth".into());
    }
    let z = 1.959963984540054;
    Ok(z * (std / c4) / (n as f64).sqrt())
}

/// Weighted TOPSIS score over `(alternatives x criteria)` matrix.
/// `benefit_flags[j]` = true if higher is better, false if lower is better.
pub fn matass_weighted_topsis(
    matrix: &[Vec<f64>],
    weights: &[f64],
    benefit_flags: &[bool],
) -> Result<Vec<f64>, String> {
    if matrix.is_empty() {
        return Err("matrix cannot be empty".into());
    }
    let m = matrix.len();
    let k = matrix[0].len();
    if k == 0 || weights.len() != k || benefit_flags.len() != k {
        return Err("dimension mismatch in matass_weighted_topsis".into());
    }
    let mut norm_cols = vec![0.0; k];
    for row in matrix {
        if row.len() != k {
            return Err("non-rectangular matrix".into());
        }
        for (j, &v) in row.iter().enumerate() {
            norm_cols[j] += v * v;
        }
    }
    for s in &mut norm_cols {
        *s = s.sqrt().max(1e-12);
    }

    let mut weighted = vec![vec![0.0; k]; m];
    for i in 0..m {
        for j in 0..k {
            weighted[i][j] = (matrix[i][j] / norm_cols[j]) * weights[j];
        }
    }

    let mut ideal_pos = vec![0.0; k];
    let mut ideal_neg = vec![0.0; k];
    for j in 0..k {
        let col_min = (0..m).map(|i| weighted[i][j]).fold(f64::INFINITY, f64::min);
        let col_max = (0..m).map(|i| weighted[i][j]).fold(f64::NEG_INFINITY, f64::max);
        if benefit_flags[j] {
            ideal_pos[j] = col_max;
            ideal_neg[j] = col_min;
        } else {
            ideal_pos[j] = col_min;
            ideal_neg[j] = col_max;
        }
    }

    let mut scores = Vec::with_capacity(m);
    for i in 0..m {
        let d_pos = (0..k)
            .map(|j| (weighted[i][j] - ideal_pos[j]).powi(2))
            .sum::<f64>()
            .sqrt();
        let d_neg = (0..k)
            .map(|j| (weighted[i][j] - ideal_neg[j]).powi(2))
            .sum::<f64>()
            .sqrt();
        let denom = d_pos + d_neg;
        scores.push(if denom > 1e-12 { d_neg / denom } else { 0.5 });
    }
    Ok(scores)
}

/// Copeland pairwise aggregation across `method_scores` (each row = scores of one method across alternatives).
/// Returns `(copeland_points, 0-based_ranking_best_first)`.
pub fn copeland_aggregate(method_scores: &[Vec<f64>]) -> Result<(Vec<i64>, Vec<usize>), String> {
    if method_scores.is_empty() || method_scores[0].is_empty() {
        return Err("method_scores cannot be empty".into());
    }
    let n_alt = method_scores[0].len();
    for row in method_scores {
        if row.len() != n_alt {
            return Err("all method score vectors must have equal length".into());
        }
    }
    let mut points = vec![0i64; n_alt];
    for a in 0..n_alt {
        for b in (a + 1)..n_alt {
            let mut wins_a = 0i64;
            let mut wins_b = 0i64;
            for m in method_scores {
                if m[a] > m[b] + 1e-12 {
                    wins_a += 1;
                } else if m[b] > m[a] + 1e-12 {
                    wins_b += 1;
                }
            }
            if wins_a > wins_b {
                points[a] += 1;
                points[b] -= 1;
            } else if wins_b > wins_a {
                points[b] += 1;
                points[a] -= 1;
            }
        }
    }
    let mut order: Vec<usize> = (0..n_alt).collect();
    order.sort_by(|&i, &j| points[j].cmp(&points[i]).then_with(|| i.cmp(&j)));
    Ok((points, order))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_matass_topsis_and_copeland() {
        let m = vec![vec![0.9, 0.1], vec![0.4, 0.6], vec![0.2, 0.9]];
        let s = matass_weighted_topsis(&m, &[0.6, 0.4], &[true, false]).unwrap();
        assert!(s[0] > s[1] && s[1] > s[2]);

        let (pts, ord) = copeland_aggregate(&[vec![0.9, 0.4, 0.2], vec![0.8, 0.5, 0.1]]).unwrap();
        assert_eq!(pts, vec![2, 0, -2]);
        assert_eq!(ord, vec![0, 1, 2]);

        let r = robustness_param_s(&[vec![1.0, 0.0]], &[vec![1.0, 0.0]]).unwrap();
        assert!((r - 1.0).abs() < 1e-9);
    }
}

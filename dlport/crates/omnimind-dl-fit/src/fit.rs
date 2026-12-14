use crate::sigmoid::{
    Convergence, FitOptions, FitOutcome, FitStats, Gompertz, Logistic, SigmoidKind, SigmoidModel,
    TailRule, Weibull,
};
use omnimind_dl_core::error::DlError;
use omnimind_dl_core::provenance::Provenance;
use omnimind_dl_core::report::Report;

pub struct FitData {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub counts: Option<Vec<u64>>,
}

pub fn rmse_center(y: &[f64], y_hat: &[f64]) -> f64 {
    if y.is_empty() || y.len() != y_hat.len() {
        return f64::NAN;
    }
    let sum_sq: f64 = y.iter().zip(y_hat.iter()).map(|(&a, &p)| (a - p).powi(2)).sum();
    (sum_sq / y.len() as f64).sqrt()
}

pub fn tail_rmse(
    actual: &[f64],
    pred: &[f64],
    counts: &[u64],
    rule: &TailRule,
) -> Option<(f64, usize)> {
    if actual.len() != pred.len() || actual.len() != counts.len() || actual.is_empty() {
        return None;
    }

    let total_count: u64 = counts.iter().sum();
    if total_count == 0 {
        return None;
    }

    let mut cum_count = 0u64;
    let mut sum_sq = 0.0f64;
    let mut in_tail = 0usize;

    // Accumulate quantile along the caller's x-ordered sequence (not sorted by count magnitude).
    for ((&count_i, &actual_i), &pred_i) in counts.iter().zip(actual.iter()).zip(pred.iter()) {
        cum_count += count_i;
        let q = cum_count as f64 / total_count as f64;
        if q <= rule.low || q >= rule.high {
            let err = actual_i - pred_i;
            sum_sq += err * err;
            in_tail += 1;
        }
    }

    if in_tail == 0 {
        return None;
    }
    Some(((sum_sq / in_tail as f64).sqrt(), in_tail))
}

fn solve_linear(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for i in 0..n {
        let mut piv = i;
        let mut max_v = a[i][i].abs();
        for r in (i + 1)..n {
            if a[r][i].abs() > max_v {
                max_v = a[r][i].abs();
                piv = r;
            }
        }
        if max_v < 1e-14 || !max_v.is_finite() {
            return None;
        }
        a.swap(i, piv);
        b.swap(i, piv);
        let inv = 1.0 / a[i][i];
        for r in (i + 1)..n {
            let f = a[r][i] * inv;
            for c in i..n {
                a[r][c] -= f * a[i][c];
            }
            b[r] -= f * b[i];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for c in (i + 1)..n {
            s -= a[i][c] * x[c];
        }
        x[i] = s / a[i][i];
        if !x[i].is_finite() {
            return None;
        }
    }
    Some(x)
}

fn eval_residuals(model: &SigmoidModel, x: &[f64], y: &[f64]) -> Option<Vec<f64>> {
    let mut res = Vec::with_capacity(x.len());
    for (&xi, &yi) in x.iter().zip(y.iter()) {
        let p = model.predict(xi)?;
        if !p.is_finite() {
            return None;
        }
        res.push(p - yi);
    }
    Some(res)
}

fn initial_model(kind: SigmoidKind, x: &[f64], y: &[f64]) -> SigmoidModel {
    let y_max = y.iter().copied().fold(f64::NEG_INFINITY, f64::max).max(1.0);
    let y_min = y.iter().copied().fold(f64::INFINITY, f64::min);
    let x_mid = 0.5 * (x.first().copied().unwrap_or(0.0) + x.last().copied().unwrap_or(1.0));
    match kind {
        SigmoidKind::Gompertz => SigmoidModel::Gompertz(Gompertz {
            k_inf: y_max,
            b: 0.5,
            c: x_mid,
        }),
        SigmoidKind::Weibull => SigmoidModel::Weibull(Weibull {
            k_inf: y_min.min(y_max * 0.5),
            k0: y_max,
            b: 1.0,
            c: 1.5,
        }),
        SigmoidKind::Logistic => SigmoidModel::Logistic(Logistic {
            k_inf: y_max,
            b: 0.8,
            c: x_mid,
        }),
    }
}

pub fn fit_sigmoid_xy(x: &[f64], y: &[f64], opts: &FitOptions) -> Result<FitOutcome, DlError> {
    if x.is_empty() || x.len() != y.len() {
        return Err(DlError::InvalidInput {
            field: "data",
            reason: "empty or mismatched x/y lengths",
        });
    }
    if x.iter().chain(y.iter()).any(|v| !v.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "data",
            reason: "non-finite values in input",
        });
    }
    if matches!(opts.kind, SigmoidKind::Weibull) && x.iter().any(|&xi| xi <= 0.0) {
        return Err(DlError::InvalidInput {
            field: "x",
            reason: "Weibull requires strictly positive x > 0",
        });
    }

    let mut model = initial_model(opts.kind, x, y);
    let k = model.n_params();
    let n = x.len() as f64;
    let mut lambda = opts.lm_damping_min.max(1e-4);
    let mut res = eval_residuals(&model, x, y).ok_or(DlError::InvalidInput {
        field: "initial_model",
        reason: "model evaluation undefined on input domain",
    })?;
    let mut sse: f64 = res.iter().map(|r| r * r).sum();
    let mut converged = false;
    let mut iterations = 0usize;

    for it in 0..opts.max_iter {
        iterations = it + 1;
        let rmse = (sse / n).sqrt();
        if rmse <= opts.rtol {
            converged = true;
            break;
        }

        let mut jtj = vec![vec![0.0; k]; k];
        let mut jtr = vec![0.0; k];
        for (i, &xi) in x.iter().enumerate() {
            let jac = match model.jacobian(xi) {
                Some(j) if j.iter().all(|v| v.is_finite()) => j,
                _ => {
                    return Err(DlError::NonConvergence {
                        iterations,
                        residual: rmse,
                    })
                }
            };
            for r in 0..k {
                jtr[r] -= jac[r] * res[i];
                for c in 0..k {
                    jtj[r][c] += jac[r] * jac[c];
                }
            }
        }
        for d in 0..k {
            jtj[d][d] += lambda * (jtj[d][d].max(1e-6));
        }

        let Some(step) = solve_linear(jtj, jtr) else {
            lambda = (lambda * 10.0).min(opts.lm_damping_max.max(1e6));
            continue;
        };

        let step_norm: f64 = step.iter().map(|s| s * s).sum::<f64>().sqrt();
        if step_norm < 1e-10 {
            converged = true;
            break;
        }

        let old_p = model.to_vec();
        let new_p: Vec<f64> = old_p.iter().zip(step.iter()).map(|(a, b)| a + b).collect();
        let cand = SigmoidModel::from_vec(opts.kind, &new_p);
        if let Some(cand_res) = eval_residuals(&cand, x, y) {
            let cand_sse: f64 = cand_res.iter().map(|r| r * r).sum();
            if cand_sse < sse {
                let rel_impr = (sse - cand_sse) / sse.max(1e-18);
                model = cand;
                res = cand_res;
                sse = cand_sse;
                lambda = (lambda * 0.3).max(opts.lm_damping_min.max(1e-9));
                if rel_impr < 1e-12 {
                    converged = true;
                    break;
                }
                continue;
            }
        }
        lambda = (lambda * 5.0).min(opts.lm_damping_max.max(1e6));
    }

    let rmse = (sse / n).sqrt();
    if !converged && rmse > 1e-2 {
        return Err(DlError::NonConvergence {
            iterations,
            residual: rmse,
        });
    }

    let aic = n * (sse / n).max(1e-18).ln() + 2.0 * (k as f64);
    let k_inf = match &model {
        SigmoidModel::Gompertz(g) => g.k_inf,
        SigmoidModel::Logistic(l) => l.k_inf,
        SigmoidModel::Weibull(w) => w.k_inf,
    };
    let stats = FitStats {
        sse,
        rmse,
        n_tail: 0,
        rmse_tail: None,
        k_inf_gt_one: k_inf > 1.0,
        aic,
    };
    let convergence = Convergence {
        iterations,
        residual: rmse,
        damped: true,
    };
    let mut warnings = Vec::new();
    if opts.tail.is_some() {
        warnings.push("tail_rmse requires counts; omitted in ungrouped fit".to_string());
    }

    Ok(FitOutcome {
        params: model,
        stats: stats.clone(),
        convergence,
        report: Report::measured(stats, Provenance::synthetic_fixture(), x.len()),
        warnings,
    })
}

pub fn fit_sigmoid(data: &[f64], opts: &FitOptions) -> Result<FitOutcome, DlError> {
    let offset = if matches!(opts.kind, SigmoidKind::Weibull) {
        0.1
    } else {
        0.0
    };
    let x: Vec<f64> = (0..data.len()).map(|i| i as f64 * 0.1 + offset).collect();
    fit_sigmoid_xy(&x, data, opts)
}

pub fn fit_grouped(data: &FitData, opts: &FitOptions) -> Result<FitOutcome, DlError> {
    if data.x.len() != data.y.len() || data.x.is_empty() {
        return Err(DlError::InvalidInput {
            field: "data",
            reason: "empty or mismatched x/y lengths",
        });
    }
    if data.x.iter().any(|v| !v.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "x",
            reason: "non-finite x values",
        });
    }

    // Keep the original (unsorted) x/y for fit initialization so an outlier
    // endpoint (e.g. x=1000 in [0,1,2,3,1000,4]) does not distort the
    // initial model, but sort only the aligned (x, y, pred, count) rows by
    // x before computing the tail RMSE.
    let mut outcome = fit_sigmoid_xy(&data.x, &data.y, opts)?;
    if let (Some(counts), Some(rule)) = (&data.counts, &opts.tail) {
        if counts.len() == data.x.len() {
            let mut rows: Vec<(f64, f64, u64)> = data
                .x
                .iter()
                .zip(data.y.iter())
                .zip(counts.iter())
                .map(|((&x, &y), &c)| (x, y, c))
                .collect();
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            let sorted_x: Vec<f64> = rows.iter().map(|(x, _, _)| *x).collect();
            let sorted_y: Vec<f64> = rows.iter().map(|(_, y, _)| *y).collect();
            let sorted_counts: Vec<u64> = rows.iter().map(|(_, _, c)| *c).collect();
            let preds: Vec<f64> = sorted_x
                .iter()
                .filter_map(|&xi| outcome.params.predict(xi))
                .collect();
            if let Some((t_rmse, n_tail)) = tail_rmse(&sorted_y, &preds, &sorted_counts, rule) {
                outcome.stats.rmse_tail = Some(t_rmse);
                outcome.stats.n_tail = n_tail;
            }
        }
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sigmoid::ResponseKind;

    fn default_opts(kind: SigmoidKind) -> FitOptions {
        FitOptions {
            kind,
            response: ResponseKind::Count,
            grouped: false,
            multi_start: 1,
            max_iter: 200,
            lm_damping_min: 1e-4,
            lm_damping_max: 1e6,
            rtol: 1e-8,
            tail: None,
        }
    }

    #[test]
    fn parameter_recovery_gompertz() {
        let m = SigmoidModel::Gompertz(Gompertz {
            k_inf: 2.5,
            b: 0.5,
            c: 1.0,
        });
        let y: Vec<f64> = (0..50).map(|i| m.predict(i as f64 * 0.1).unwrap()).collect();
        let result = fit_sigmoid(&y, &default_opts(SigmoidKind::Gompertz)).unwrap();
        assert!(result.stats.rmse < 1e-4, "rmse={}", result.stats.rmse);
    }

    #[test]
    fn parameter_recovery_weibull() {
        let m = SigmoidModel::Weibull(Weibull {
            k_inf: 2.0,
            k0: 5.0,
            b: 1.0,
            c: 2.0,
        });
        let y: Vec<f64> = (0..50)
            .map(|i| m.predict(i as f64 * 0.1 + 0.1).unwrap())
            .collect();
        let result = fit_sigmoid(&y, &default_opts(SigmoidKind::Weibull)).unwrap();
        assert!(result.stats.rmse < 1e-4, "rmse={}", result.stats.rmse);
    }

    #[test]
    fn parameter_recovery_logistic() {
        let m = SigmoidModel::Logistic(Logistic {
            k_inf: 3.0,
            b: 0.8,
            c: 1.5,
        });
        let y: Vec<f64> = (0..50).map(|i| m.predict(i as f64 * 0.1).unwrap()).collect();
        let result = fit_sigmoid(&y, &default_opts(SigmoidKind::Logistic)).unwrap();
        assert!(result.stats.rmse < 1e-4, "rmse={}", result.stats.rmse);
    }

    #[test]
    fn weibull_negative_domain_guard() {
        let x = vec![-1.0, -0.5, 0.0, 1.0];
        let y = vec![1.0, 2.0, 3.0, 4.0];
        let err = fit_sigmoid_xy(&x, &y, &default_opts(SigmoidKind::Weibull));
        assert!(matches!(err, Err(DlError::InvalidInput { .. })));
    }

    #[test]
    fn fit_grouped_preserves_original_order_for_initialization_but_sorts_tail() {
        let x = vec![0.0, 2.0, 1.0, 3.0];
        let y = vec![0.1, 1.9, 0.9, 3.1];
        let counts = vec![10u64, 20, 15, 40];
        let data = FitData {
            x: x.clone(),
            y: y.clone(),
            counts: Some(counts.clone()),
        };
        let opts = FitOptions {
            kind: SigmoidKind::Logistic,
            response: ResponseKind::Count,
            grouped: true,
            multi_start: 1,
            max_iter: 200,
            lm_damping_min: 1e-4,
            lm_damping_max: 1e6,
            rtol: 1e-8,
            tail: Some(TailRule { low: 0.2, high: 0.8 }),
        };
        let fitted = fit_grouped(&data, &opts).unwrap();
        // Tail is computed over x-ordered rows with aligned counts.
        let mut order: Vec<usize> = (0..x.len()).collect();
        order.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
        let sorted_y: Vec<f64> = order.iter().map(|&i| y[i]).collect();
        let sorted_counts: Vec<u64> = order.iter().map(|&i| counts[i]).collect();
        let sorted_x: Vec<f64> = order.iter().map(|&i| x[i]).collect();
        let preds: Vec<f64> = sorted_x
            .iter()
            .filter_map(|&xi| fitted.params.predict(xi))
            .collect();
        let (_, n_tail) = tail_rmse(&sorted_y, &preds, &sorted_counts, &opts.tail.unwrap()).unwrap();
        assert_eq!(fitted.stats.n_tail, n_tail);
        assert!(fitted.stats.rmse_tail.is_some());
    }

    #[test]
    fn fit_grouped_unsorted_with_outlier_endpoint() {
        // x=1000 as an outlier endpoint must not distort the initial model.
        let x = vec![0.0, 1.0, 2.0, 3.0, 1000.0, 4.0];
        let y = vec![0.1, 0.9, 2.0, 3.0, 4.0, 3.9];
        let counts = vec![10u64, 15, 20, 30, 5, 25];
        let data = FitData {
            x: x.clone(),
            y: y.clone(),
            counts: Some(counts.clone()),
        };
        let opts = FitOptions {
            kind: SigmoidKind::Logistic,
            response: ResponseKind::Count,
            grouped: true,
            multi_start: 1,
            max_iter: 200,
            lm_damping_min: 1e-4,
            lm_damping_max: 1e6,
            rtol: 1e-8,
            tail: Some(TailRule { low: 0.2, high: 0.8 }),
        };
        let fitted = fit_grouped(&data, &opts).unwrap();
        assert!(fitted.stats.rmse.is_finite());
        assert!(fitted.stats.rmse < 0.5, "rmse={}", fitted.stats.rmse);
        // Tail is computed over x-sorted aligned rows.
        assert!(fitted.stats.n_tail > 0);
        assert!(fitted.stats.rmse_tail.unwrap().is_finite());
    }

    #[test]
    fn rmse_center_tail_calculations() {
        let actual = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let pred = vec![1.1, 2.0, 2.9, 4.2, 5.0];
        let counts = vec![10, 20, 30, 20, 20];
        let r = rmse_center(&actual, &pred);
        assert!(r > 0.0 && r < 0.2);
        let tail = tail_rmse(
            &actual,
            &pred,
            &counts,
            &TailRule { low: 0.1, high: 0.8 },
        )
        .unwrap();
        assert!(tail.0 > 0.0 && tail.1 > 0);
    }
}

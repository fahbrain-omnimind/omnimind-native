use omnimind_dl_core::report::Report;

#[derive(Debug, Clone, Copy)]
pub enum SigmoidKind {
    Gompertz,
    Weibull,
    Logistic,
}

#[derive(Debug, Clone)]
pub struct Logistic {
    pub k_inf: f64,
    pub b: f64,
    pub c: f64,
}

#[derive(Debug, Clone)]
pub struct Gompertz {
    pub k_inf: f64,
    pub b: f64,
    pub c: f64,
}

#[derive(Debug, Clone)]
pub struct Weibull {
    pub k_inf: f64,
    pub k0: f64,
    pub b: f64,
    pub c: f64,
}

#[derive(Debug, Clone)]
pub enum SigmoidModel {
    Gompertz(Gompertz),
    Weibull(Weibull),
    Logistic(Logistic),
}

impl SigmoidModel {
    pub fn predict(&self, x: f64) -> Option<f64> {
        match self {
            SigmoidModel::Gompertz(g) => Some(g.k_inf * (-g.b * (x - g.c)).exp()),
            SigmoidModel::Weibull(w) => {
                if w.b * x <= 0.0 {
                    None
                } else {
                    let u = w.b * x;
                    let up = u.powf(1.0 / w.c);
                    Some(w.k_inf + (w.k0 - w.k_inf) * (-up).exp())
                }
            }
            SigmoidModel::Logistic(l) => Some(l.k_inf / (1.0 + (-l.b * (x - l.c)).exp())),
        }
    }

    pub fn jacobian(&self, x: f64) -> Option<Vec<f64>> {
        match self {
            SigmoidModel::Gompertz(g) => {
                let bx_c = g.b * (x - g.c);
                let ebx = (-bx_c).exp();
                Some(vec![
                    ebx,
                    -g.k_inf * (x - g.c) * ebx,
                    g.k_inf * g.b * ebx,
                ])
            }
            SigmoidModel::Weibull(w) => {
                if w.b <= 0.0 || w.c.abs() < 1e-12 || w.b * x <= 0.0 {
                    None
                } else {
                    let u = w.b * x;
                    let up = u.powf(1.0 / w.c);
                    let e = (-up).exp();
                    let dk_inf = 1.0 - e;
                    let dk0 = e;
                    let db = (w.k_inf - w.k0) * e * (up / (w.c * w.b));
                    let dc = -(w.k_inf - w.k0) * e * up * u.ln() / (w.c * w.c);
                    Some(vec![dk_inf, dk0, db, dc])
                }
            }
            SigmoidModel::Logistic(l) => {
                let z = (-l.b * (x - l.c)).exp();
                let sig = 1.0 / (1.0 + z);
                let dsig = sig * (1.0 - sig);
                Some(vec![
                    sig,
                    l.k_inf * (x - l.c) * dsig,
                    -l.k_inf * l.b * dsig,
                ])
            }
        }
    }

    pub fn to_vec(&self) -> Vec<f64> {
        match self {
            SigmoidModel::Gompertz(g) => vec![g.k_inf, g.b, g.c],
            SigmoidModel::Logistic(l) => vec![l.k_inf, l.b, l.c],
            SigmoidModel::Weibull(w) => vec![w.k_inf, w.k0, w.b, w.c],
        }
    }

    pub fn from_vec(kind: SigmoidKind, p: &[f64]) -> Self {
        match kind {
            SigmoidKind::Gompertz => SigmoidModel::Gompertz(Gompertz { k_inf: p[0], b: p[1], c: p[2] }),
            SigmoidKind::Logistic => SigmoidModel::Logistic(Logistic { k_inf: p[0], b: p[1], c: p[2] }),
            SigmoidKind::Weibull => SigmoidModel::Weibull(Weibull { k_inf: p[0], k0: p[1], b: p[2], c: p[3] }),
        }
    }

    pub fn n_params(&self) -> usize {
        match self {
            SigmoidModel::Gompertz(_) => 3,
            SigmoidModel::Weibull(_) => 4,
            SigmoidModel::Logistic(_) => 3,
        }
    }

    pub fn supports_negative_x(&self) -> bool {
        match self {
            SigmoidModel::Gompertz(_) => true,
            SigmoidModel::Weibull(_) => false,
            SigmoidModel::Logistic(_) => true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ResponseKind {
    Bernoulli,
    Count,
}

#[derive(Debug, Clone)]
pub struct TailRule {
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Clone)]
pub struct FitOptions {
    pub kind: SigmoidKind,
    pub response: ResponseKind,
    pub grouped: bool,
    pub multi_start: usize,
    pub max_iter: usize,
    pub lm_damping_min: f64,
    pub lm_damping_max: f64,
    pub rtol: f64,
    pub tail: Option<TailRule>,
}

#[derive(Debug, Clone)]
pub struct FitStats {
    pub sse: f64,
    pub rmse: f64,
    pub n_tail: usize,
    pub rmse_tail: Option<f64>,
    pub k_inf_gt_one: bool,
    pub aic: f64,
}

#[derive(Debug, Clone)]
pub struct Convergence {
    pub iterations: usize,
    pub residual: f64,
    pub damped: bool,
}

pub struct FitOutcome {
    pub params: SigmoidModel,
    pub stats: FitStats,
    pub convergence: Convergence,
    pub warnings: Vec<String>,
    pub report: Report<FitStats>,
}

impl FitOutcome {
    pub fn params(&self) -> &SigmoidModel {
        &self.params
    }
}

#[allow(dead_code)]
fn sigmoid_gompertz(x: f64, k_inf: f64, b: f64, c: f64) -> f64 {
    k_inf * (-b * (x - c)).exp()
}

#[allow(dead_code)]
fn sigmoid_weibull(x: f64, k_inf: f64, k0: f64, b: f64, c: f64) -> f64 {
    if x <= 0.0 {
        return f64::NAN;
    }
    let u = b * x;
    let up = u.powf(1.0 / c);
    k_inf + (k0 - k_inf) * (-up).exp()
}

#[allow(dead_code)]
fn residuals(_params: &[f64], x: &[f64], y: &[f64], model: &SigmoidModel) -> Vec<f64> {
    let mut res = Vec::with_capacity(x.len());
    for i in 0..x.len() {
        let xi = x[i];
        let yi = y[i];
        let predicted;
        let mut ok = true;
        match model {
            SigmoidModel::Gompertz(g) => {
                predicted = sigmoid_gompertz(xi, g.k_inf, g.b, g.c);
            }
            SigmoidModel::Weibull(w) => {
                if xi <= 0.0 {
                    ok = false;
                    predicted = f64::NAN;
                } else {
                    predicted = sigmoid_weibull(xi, w.k_inf, w.k0, w.b, w.c);
                }
            }
            SigmoidModel::Logistic(l) => {
                predicted = l.k_inf / (1.0 + (-l.b * (xi - l.c)).exp());
            }
        }
        if !ok || predicted.is_nan() {
            res.push(0.0);
        } else {
            res.push(yi - predicted);
        }
    }
    res
}

pub fn tail_rmse(actual: &[f64], pred: &[f64], v: &[f64], rule: &TailRule) -> Option<(f64, usize)> {
    let n = actual.len();
    if n == 0 {
        return None;
    }

    let mut in_caudal = 0usize;
    let mut sum_sq = 0.0f64;

    for i in 0..n {
        let vi = v.get(i)?;
        let actual_i = actual.get(i)?;
        let pred_i = pred.get(i)?;

        if *vi < rule.low || *vi > rule.high {
            in_caudal += 1;
            let err = actual_i - pred_i;
            sum_sq += err * err;
        }
    }

    if in_caudal == 0 {
        return None;
    }

    let rmse = (sum_sq / in_caudal as f64).sqrt();
    Some((rmse, in_caudal))
}
//! Integração de EDOs: Dormand-Prince 5(4) adaptativo e RK4 passo fixo.
//!
//! O `Rhs` é a fronteira entre o integrador e o modelo. `integrate` valida a
//! entrada, rejeita estados não finitos e conta passos rejeitados do DOPRI5.
//! Se o orçamento de passos esgota antes de `t1`, retorna
//! `DlError::NonConvergence`.

use omnimind_dl_core::error::DlError;

/// Lado direito de um sistema de EDOs `dy/dt = f(t, y)`.
///
/// Implementações devem ser determinísticas e devem rejeitar (com `Err`) domínios
/// inválidos em vez de devolver NaN/Inf silenciosamente.
pub trait Rhs {
    /// Avalia `f(t, y)`.
    fn rhs(&self, t: f64, y: &[f64]) -> Result<Vec<f64>, DlError>;

    /// Jacobiano analítico `∂f_i/∂y_j`.
    fn jacobian(&self, t: f64, y: &[f64]) -> Result<Vec<Vec<f64>>, DlError>;
}

/// Método de integração.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Runge-Kutta de quarta ordem, passo fixo (`max_steps` subdivididos).
    Rk4,
    /// Dormand-Prince 5(4) com controle de erro local e passos rejeitados.
    Dopri5,
}

impl Method {
    /// True para o método adaptativo com controle de erro.
    fn adaptive(self) -> bool {
        matches!(self, Method::Dopri5)
    }
}

/// Configuração de integração.
#[derive(Debug, Clone, Copy)]
pub struct SolverConfig {
    pub method: Method,
    pub t0: f64,
    pub t1: f64,
    pub rtol: f64,
    pub atol: f64,
    pub max_steps: usize,
}

impl SolverConfig {
    /// Cria uma configuração, sem validar (use `integrate` para validar).
    pub fn new(method: Method, t0: f64, t1: f64, rtol: f64, atol: f64, max_steps: usize) -> Self {
        Self {
            method,
            t0,
            t1,
            rtol,
            atol,
            max_steps,
        }
    }
}

impl Default for SolverConfig {
    fn default() -> Self {
        Self {
            method: Method::Dopri5,
            t0: 0.0,
            t1: 1.0,
            rtol: 1e-8,
            atol: 1e-10,
            max_steps: 10_000,
        }
    }
}

/// Trajetória resultante: pontos de tempo, estados, passos aceitos e rejeitados.
#[derive(Debug, Clone, PartialEq)]
pub struct Trajectory {
    pub t: Vec<f64>,
    pub y: Vec<Vec<f64>>,
    pub steps: usize,
    pub rejected: usize,
}

fn invalid(field: &'static str, reason: &'static str) -> DlError {
    DlError::InvalidInput { field, reason }
}

fn validate(cfg: &SolverConfig, y0: &[f64]) -> Result<(), DlError> {
    if !cfg.t0.is_finite() || !cfg.t1.is_finite() {
        return Err(invalid("t0/t1", "limites de tempo não finitos"));
    }
    if cfg.t1 <= cfg.t0 {
        return Err(invalid("t1", "deve ser estritamente maior que t0"));
    }
    if !cfg.rtol.is_finite() || cfg.rtol <= 0.0 {
        return Err(invalid("rtol", "deve ser finito e positivo"));
    }
    if !cfg.atol.is_finite() || cfg.atol <= 0.0 {
        return Err(invalid("atol", "deve ser finito e positivo"));
    }
    if cfg.max_steps == 0 {
        return Err(invalid("max_steps", "deve ser positivo"));
    }
    if y0.is_empty() {
        return Err(invalid("y0", "estado vazio"));
    }
    if y0.iter().any(|v| !v.is_finite()) {
        return Err(invalid("y0", "estado não finito"));
    }
    Ok(())
}

/// Soma `y + h * Σ w_i k_i`.
fn combine(y: &[f64], ks: &[Vec<f64>], weights: &[f64], h: f64) -> Vec<f64> {
    let n = y.len();
    let mut out = y.to_vec();
    for (k, w) in ks.iter().zip(weights.iter()) {
        if *w == 0.0 {
            continue;
        }
        for i in 0..n {
            out[i] += h * w * k[i];
        }
    }
    out
}

/// Passo Dormand-Prince 5(4): devolve a solução de 5ª ordem e a de 4ª
/// ordem (usada no controle de erro). A estágio 7 é reutilizada (FSAL).
fn dopri5_step<T: Rhs + ?Sized>(
    rhs: &T,
    t: f64,
    y: &[f64],
    h: f64,
) -> Result<(Vec<f64>, Vec<f64>), DlError> {
    let k1 = rhs.rhs(t, y)?;

    let y2 = combine(y, &[k1.clone()], &[0.2], h);
    let k2 = rhs.rhs(t + 0.2 * h, &y2)?;

    let y3 = combine(y, &[k1.clone(), k2.clone()], &[3.0 / 40.0, 9.0 / 40.0], h);
    let k3 = rhs.rhs(t + 3.0 * h / 10.0, &y3)?;

    let y4 = combine(
        y,
        &[k1.clone(), k2.clone(), k3.clone()],
        &[44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0],
        h,
    );
    let k4 = rhs.rhs(t + 4.0 * h / 5.0, &y4)?;

    let y5_tmp = combine(
        y,
        &[k1.clone(), k2.clone(), k3.clone(), k4.clone()],
        &[
            19372.0 / 6561.0,
            -25360.0 / 2187.0,
            64448.0 / 6561.0,
            -212.0 / 729.0,
        ],
        h,
    );
    let k5 = rhs.rhs(t + 8.0 * h / 9.0, &y5_tmp)?;

    let y6 = combine(
        y,
        &[k1.clone(), k2.clone(), k3.clone(), k4.clone(), k5.clone()],
        &[
            9017.0 / 3168.0,
            -355.0 / 33.0,
            46732.0 / 5247.0,
            49.0 / 176.0,
            -5103.0 / 18656.0,
        ],
        h,
    );
    let k6 = rhs.rhs(t + h, &y6)?;

    // Solução de 5ª ordem (coeficientes b do Dormand-Prince).
    let y5 = combine(
        y,
        &[k1.clone(), k3.clone(), k4.clone(), k5.clone(), k6.clone()],
        &[
            35.0 / 384.0,
            500.0 / 1113.0,
            125.0 / 192.0,
            -2187.0 / 6784.0,
            11.0 / 84.0,
        ],
        h,
    );
    // Estágio 7 avaliado em y5 (FSAL).
    let k7 = rhs.rhs(t + h, &y5)?;

    // Solução de 4ª ordem (b^*) para o estimador de erro.
    let y4 = combine(
        y,
        &[
            k1.clone(),
            k3.clone(),
            k4.clone(),
            k5.clone(),
            k6.clone(),
            k7.clone(),
        ],
        &[
            5179.0 / 57600.0,
            7571.0 / 16695.0,
            393.0 / 640.0,
            -92097.0 / 339200.0,
            187.0 / 2100.0,
            1.0 / 40.0,
        ],
        h,
    );

    Ok((y5, y4))
}

/// Passo RK4 clássico, passo fixo.
fn rk4_step<T: Rhs + ?Sized>(rhs: &T, t: f64, y: &[f64], h: f64) -> Result<Vec<f64>, DlError> {
    let k1 = rhs.rhs(t, y)?;
    let y2 = combine(y, &[k1.clone()], &[0.5], h);
    let k2 = rhs.rhs(t + 0.5 * h, &y2)?;
    let y3 = combine(y, &[k2.clone()], &[0.5], h);
    let k3 = rhs.rhs(t + 0.5 * h, &y3)?;
    let y4 = combine(y, &[k3.clone()], &[1.0], h);
    let k4 = rhs.rhs(t + h, &y4)?;
    Ok(combine(
        y,
        &[k1, k2, k3, k4],
        &[1.0 / 6.0, 1.0 / 3.0, 1.0 / 3.0, 1.0 / 6.0],
        h,
    ))
}

/// Norma de erro RMS com escala `atol + rtol * max(|y5|, |y4|)`.
fn error_norm(y5: &[f64], y4: &[f64], atol: f64, rtol: f64) -> f64 {
    let n = y5.len().max(1);
    let mut sum = 0.0;
    for i in 0..y5.len() {
        let scale = atol + rtol * y5[i].abs().max(y4[i].abs());
        let d = (y5[i] - y4[i]) / scale;
        sum += d * d;
    }
    (sum / n as f64).sqrt()
}

fn all_finite(v: &[f64]) -> bool {
    v.iter().all(|x| x.is_finite())
}

fn non_convergence(steps: usize) -> DlError {
    DlError::NonConvergence {
        iterations: steps,
        residual: f64::NAN,
    }
}

/// Integra o sistema de `t0` até `t1`.
///
/// # Erros
/// - `InvalidInput`: `t1 <= t0`, `max_steps == 0`, tolerâncias/estados não finitos.
/// - `NonConvergence`: orçamento de passos esgotado ou estado não finito gerado
///   pela integração (a trajetória nunca é retornada com NaN/Inf).
pub fn integrate<T: Rhs + Send + Sync>(
    rhs: &T,
    y0: &[f64],
    cfg: &SolverConfig,
) -> Result<Trajectory, DlError> {
    validate(cfg, y0)?;

    let mut t = cfg.t0;
    let mut y = y0.to_vec();
    let mut ts = vec![t];
    let mut ys = vec![y.clone()];
    let mut steps = 0usize;
    let mut rejected = 0usize;
    let mut attempts = 0usize;

    // RK4 é passo fixo: max_steps subdivisões. DOPRI5 começa com 1/100 do
    // intervalo e ajusta o passo pelo erro local.
    let mut h = if cfg.method.adaptive() {
        (cfg.t1 - cfg.t0) / 100.0
    } else {
        (cfg.t1 - cfg.t0) / cfg.max_steps as f64
    };
    if !(h.is_finite() && h > 0.0) {
        return Err(non_convergence(steps));
    }

    let snap = 1e-12 * (1.0 + cfg.t1.abs());

    while t < cfg.t1 {
        if cfg.t1 - t <= snap {
            t = cfg.t1;
            ts.push(t);
            ys.push(y.clone());
            break;
        }
        if attempts >= cfg.max_steps {
            return Err(non_convergence(steps));
        }

        let h_step = h.min(cfg.t1 - t);
        if !(h_step.is_finite() && h_step > 0.0) {
            return Err(non_convergence(steps));
        }

        let (y_new, err) = match cfg.method {
            Method::Dopri5 => {
                let (y5, y4) = dopri5_step(rhs, t, &y, h_step)?;
                if !(all_finite(&y5) && all_finite(&y4)) {
                    return Err(non_convergence(steps));
                }
                let err = error_norm(&y5, &y4, cfg.atol, cfg.rtol);
                (y5, err)
            }
            Method::Rk4 => {
                let y1 = rk4_step(rhs, t, &y, h_step)?;
                if !all_finite(&y1) {
                    return Err(non_convergence(steps));
                }
                (y1, f64::INFINITY)
            }
        };
        attempts += 1;

        let accept = if cfg.method.adaptive() {
            err.is_finite() && err <= 1.0
        } else {
            all_finite(&y_new)
        };

        if accept {
            t += h_step;
            if cfg.t1 - t <= snap {
                t = cfg.t1;
            }
            y = y_new;
            steps += 1;
            ts.push(t);
            ys.push(y.clone());

            // Ajuste de passo (DOPRI5); RK4 mantém o passo fixo.
            if cfg.method.adaptive() && err.is_finite() && err > 0.0 {
                let factor = (0.9 * err.powf(-0.2)).clamp(0.2, 5.0);
                h = h_step * factor;
            } else {
                h = h_step;
            }
        } else {
            rejected += 1;
            let factor = if cfg.method.adaptive() && err.is_finite() && err > 0.0 {
                (0.9 * err.powf(-0.2)).clamp(0.1, 0.5)
            } else {
                0.5
            };
            h = h_step * factor;
            if !(h.is_finite() && h > 0.0) {
                return Err(non_convergence(steps));
            }
        }
    }

    if t < cfg.t1 {
        return Err(non_convergence(steps));
    }

    Ok(Trajectory {
        t: ts,
        y: ys,
        steps,
        rejected,
    })
}

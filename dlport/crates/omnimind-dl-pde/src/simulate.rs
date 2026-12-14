//! Simulação 2D explícita de reação-difusão (Eq. 5 + Laplacian).
//!
//! A simulação usa diferenças finitas centradas e fronteira periódica, com
//! integração RK4 passo fixo. O grid é limpo por `max_nodes`: sem solver
//! esparso, um grid acima do limite retorna `DlError::Unsupported` antes de
//! alocar/iterar, nunca um snapshot silencioso e errado.
//!
//! `initial[0]` é usado na primeira metade do domínio (`ix < nx/2`) e
//! `initial[1]` na segunda, criando duas condições de início para inspeção de
//! manchas. A API expõe apenas dados (`Trajectory3D`); não há conclusão de
//! "padrão formado". Use [`pattern_formation_check`] para o veredicto epistêmico,
//! que é `Skipped` porque não há métrica de padrão (power spectrum/autocorrelation).

use omnimind_dl_core::{Check, CheckVerdict, DlError};

use crate::model::{plankton_rhs, PlanktonParams};
use crate::turing::validate_figure_metadata;

pub struct SimConfig {
    pub grid: (usize, usize),
    pub x_range: (f64, f64),
    pub y_range: (f64, f64),
    pub t_span: (f64, f64),
    pub dt: f64,
    pub max_nodes: usize,
}

#[derive(Debug)]
pub struct Trajectory3D {
    /// Grid coordinates (length `nx` / `ny`).
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// Time points (length `steps + 1`).
    pub t: Vec<f64>,
    /// `u[time][node]` with `node = iy * nx + ix`, each entry `[u, v, w]`.
    ///
    /// Data only: there is intentionally no `pattern_formed`/conclusion field.
    pub u: Vec<Vec<[f64; 3]>>,
    pub steps: usize,
}

/// Simula o sistema de reação-difusão 2D.
///
/// # Erros
/// - `grid.0 * grid.1 > max_nodes` → `Unsupported` (sem solver esparso).
/// - parâmetros/estado/grid/timal invalidos → `InvalidInput`.
/// - integrador que sai do domínio físico (população negativa/não finita)
///   → `InvalidInput`.
pub fn simulate_reaction_diffusion(
    p: &PlanktonParams,
    initial: &[[f64; 3]; 2],
    cfg: &SimConfig,
) -> Result<Trajectory3D, DlError> {
    validate_figure_metadata(p)?;
    p.validate_numeric()?;

    let (nx, ny) = cfg.grid;
    if nx == 0 || ny == 0 {
        return Err(DlError::InvalidInput {
            field: "grid",
            reason: "grid dimensions must be positive",
        });
    }
    // Guarda obrigatória: sem solver esparso, não alocar/iterar grid grande.
    if nx * ny > cfg.max_nodes {
        return Err(DlError::Unsupported(
            "2D grid exceeds max_nodes; no sparse solver available",
        ));
    }
    if nx < 2 || ny < 2 {
        return Err(DlError::InvalidInput {
            field: "grid",
            reason: "2D grid needs at least 2 points per axis",
        });
    }

    let (x0, x1) = cfg.x_range;
    let (y0, y1) = cfg.y_range;
    let (t0, t1) = cfg.t_span;
    if ![x0, x1, y0, y1, t0, t1, cfg.dt]
        .iter()
        .all(|v| v.is_finite())
    {
        return Err(DlError::InvalidInput {
            field: "config",
            reason: "non-finite config value",
        });
    }
    if !(x0 < x1) || !(y0 < y1) {
        return Err(DlError::InvalidInput {
            field: "ranges",
            reason: "ranges must be increasing",
        });
    }
    if !(t0 < t1) {
        return Err(DlError::InvalidInput {
            field: "t_span",
            reason: "t_span must be increasing",
        });
    }
    if cfg.dt <= 0.0 {
        return Err(DlError::InvalidInput {
            field: "dt",
            reason: "dt must be positive",
        });
    }
    if cfg.max_nodes == 0 {
        return Err(DlError::InvalidInput {
            field: "max_nodes",
            reason: "max_nodes must be positive",
        });
    }
    if initial
        .iter()
        .any(|s| s.iter().any(|v| !v.is_finite() || *v < 0.0))
    {
        return Err(DlError::InvalidInput {
            field: "initial",
            reason: "initial states must be finite and non-negative",
        });
    }

    let dx = (x1 - x0) / (nx - 1) as f64;
    let dy = (y1 - y0) / (ny - 1) as f64;

    let x: Vec<f64> = (0..nx)
        .map(|i| x0 + (x1 - x0) * i as f64 / (nx - 1) as f64)
        .collect();
    let y: Vec<f64> = (0..ny)
        .map(|j| y0 + (y1 - y0) * j as f64 / (ny - 1) as f64)
        .collect();

    let mut times: Vec<f64> = vec![t0];
    let mut t = t0;
    while t < t1 - 1e-15 {
        let h = (t1 - t).min(cfg.dt);
        t += h;
        times.push(t);
    }

    let n = nx * ny;
    let mut state: Vec<[f64; 3]> = vec![[0.0; 3]; n];
    for iy in 0..ny {
        for ix in 0..nx {
            let c = iy * nx + ix;
            state[c] = if ix < nx / 2 { initial[0] } else { initial[1] };
        }
    }

    let mut trajectory: Vec<Vec<[f64; 3]>> = Vec::with_capacity(times.len());
    trajectory.push(state.clone());

    for k in 0..times.len() - 1 {
        let dt = times[k + 1] - times[k];
        let k1 = derivatives(p, &state, nx, ny, dx, dy)?;
        let s2 = add_scaled(&state, &k1, dt / 2.0);
        let k2 = derivatives(p, &s2, nx, ny, dx, dy)?;
        let s3 = add_scaled(&state, &k2, dt / 2.0);
        let k3 = derivatives(p, &s3, nx, ny, dx, dy)?;
        let s4 = add_scaled(&state, &k3, dt);
        let k4 = derivatives(p, &s4, nx, ny, dx, dy)?;

        let mut next: Vec<[f64; 3]> = vec![[0.0; 3]; n];
        for c in 0..n {
            next[c] = [
                state[c][0] + dt / 6.0 * (k1[c][0] + 2.0 * k2[c][0] + 2.0 * k3[c][0] + k4[c][0]),
                state[c][1] + dt / 6.0 * (k1[c][1] + 2.0 * k2[c][1] + 2.0 * k3[c][1] + k4[c][1]),
                state[c][2] + dt / 6.0 * (k1[c][2] + 2.0 * k2[c][2] + 2.0 * k3[c][2] + k4[c][2]),
            ];
            if next[c].iter().any(|v| !v.is_finite() || *v < 0.0) {
                return Err(DlError::InvalidInput {
                    field: "integration",
                    reason: "non-finite or negative state at RK4 stage",
                });
            }
        }
        state = next;
        trajectory.push(state.clone());
    }

    let steps = times.len() - 1;
    Ok(Trajectory3D {
        x,
        y,
        t: times,
        u: trajectory,
        steps,
    })
}

#[allow(clippy::too_many_arguments)]
fn derivatives(
    p: &PlanktonParams,
    state: &[[f64; 3]],
    nx: usize,
    ny: usize,
    dx: f64,
    dy: f64,
) -> Result<Vec<[f64; 3]>, DlError> {
    let n = nx * ny;
    let mut lap_u = vec![0.0; n];
    let mut lap_v = vec![0.0; n];
    let mut lap_w = vec![0.0; n];
    laplacian_field(
        &state.iter().map(|s| s[0]).collect::<Vec<_>>(),
        nx,
        ny,
        dx,
        dy,
        &mut lap_u,
    )?;
    laplacian_field(
        &state.iter().map(|s| s[1]).collect::<Vec<_>>(),
        nx,
        ny,
        dx,
        dy,
        &mut lap_v,
    )?;
    laplacian_field(
        &state.iter().map(|s| s[2]).collect::<Vec<_>>(),
        nx,
        ny,
        dx,
        dy,
        &mut lap_w,
    )?;

    let mut out = vec![[0.0; 3]; n];
    for c in 0..n {
        let [u, v, w] = state[c];
        let [ru, rv, rw] = plankton_rhs(p, &[u, v, w])?;
        out[c] = [
            ru + p.d1 * lap_u[c],
            rv + p.d2 * lap_v[c],
            rw + p.d3 * lap_w[c],
        ];
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn laplacian_field(
    field: &[f64],
    nx: usize,
    ny: usize,
    dx: f64,
    dy: f64,
    out: &mut [f64],
) -> Result<(), DlError> {
    if field.len() != nx * ny || out.len() != nx * ny {
        return Err(DlError::InvalidInput {
            field: "grid",
            reason: "laplacian field size mismatch",
        });
    }
    if !(dx.is_finite() && dy.is_finite() && dx > 0.0 && dy > 0.0) {
        return Err(DlError::InvalidInput {
            field: "dx/dy",
            reason: "invalid grid spacing",
        });
    }
    let inv_dx2 = 1.0 / (dx * dx);
    let inv_dy2 = 1.0 / (dy * dy);
    for iy in 0..ny {
        for ix in 0..nx {
            let c = iy * nx + ix;
            let im = (ix + nx - 1) % nx;
            let ip = (ix + 1) % nx;
            let jm = (iy + ny - 1) % ny;
            let jp = (iy + 1) % ny;
            out[c] = (field[iy * nx + ip] + field[iy * nx + im] - 2.0 * field[c]) * inv_dx2
                + (field[jp * nx + ix] + field[jm * nx + ix] - 2.0 * field[c]) * inv_dy2;
        }
    }
    Ok(())
}

fn add_scaled(base: &[[f64; 3]], inc: &[[f64; 3]], s: f64) -> Vec<[f64; 3]> {
    base.iter()
        .zip(inc.iter())
        .map(|([u0, v0, w0], [u1, v1, w1])| [u0 + s * u1, v0 + s * v1, w0 + s * w1])
        .collect()
}

/// Veredicto de padrão quando nenhuma métrica foi calculada.
///
/// `Trajectory3D` só contém dados; esta função é a única API de "padrão" e
/// retorna `Skipped`, não uma conclusão de formação de manchas.
pub fn pattern_formation_check(_traj: &Trajectory3D) -> Check {
    Check {
        name: "pattern_formation",
        verdict: CheckVerdict::Skipped,
        detail: "nenhuma métrica de padrão (power spectrum/autocorrelation) calculada; \
                 não afirmar formação de padrão/Turing patchy"
            .to_string(),
    }
}

/// Checks de uma simulação, incluindo a não-afirmação de padrão.
pub fn simulation_checks(traj: &Trajectory3D) -> Vec<Check> {
    vec![pattern_formation_check(traj)]
}

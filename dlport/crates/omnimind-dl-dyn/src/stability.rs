//! Estabilidade: autovalores, Routh-Hurwitz e certificado de Lyapunov.
//!
//! Convenções:
//! - `stable` exige `max_real_part < -1e-12` (margem explícita; autovalor
//!   marginal com parte real zero **não** é tratado como estável).
//! - `routh_hurwitz` recebe coeficientes em ordem decrescente
//!   `a0 s^n + a1 s^(n-1) + ... + an` e exige `a0 > 0`; ordem invertida ou
//!   sinal invertido falha com `InvalidInput`, não retorna estável/instável.
//! - `lyapunov_certificate` resolve `A^T P + P A = -Q` pelo sistema de
//!   Kronecker e reporta `P` simétrico definido positivo (via Cholesky).

use nalgebra::DMatrix;
use num_complex::Complex64;

use omnimind_dl_core::error::DlError;

const EIGENVALUE_MARGIN: f64 = 1e-12;

fn invalid(field: &'static str, reason: &'static str) -> DlError {
    DlError::InvalidInput { field, reason }
}

/// Autovalores de uma matriz real quadrada, como `Complex64`.
///
/// Requer matriz finita e quadrada; computação com resultado não finito falha.
pub fn eigenvalues(m: &DMatrix<f64>) -> Result<Vec<Complex64>, DlError> {
    if m.nrows() != m.ncols() {
        return Err(invalid("matrix", "matriz não quadrada"));
    }
    if m.iter().any(|v| !v.is_finite()) {
        return Err(invalid("matrix", "entrada não finita"));
    }
    if m.nrows() == 0 {
        return Err(invalid("matrix", "matriz vazia"));
    }

    let raw = m.clone().complex_eigenvalues();
    let out: Vec<Complex64> = raw.iter().map(|c| Complex64::new(c.re, c.im)).collect();
    if out.iter().any(|c| !c.re.is_finite() || !c.im.is_finite()) {
        return Err(invalid("matrix", "autovalor não finito"));
    }
    Ok(out)
}

/// Veredicto de estabilidade a partir de autovalores já computados.
pub fn stability_from_eigenvalues(ev: &[Complex64]) -> StabilityReport {
    let max_real_part = ev.iter().map(|c| c.re).fold(f64::NEG_INFINITY, f64::max);
    StabilityReport {
        eigenvalues: ev.to_vec(),
        max_real_part,
        // Margem explícita: parte real zero (marginal) não é estável.
        stable: max_real_part < -EIGENVALUE_MARGIN,
    }
}

/// Relatório de estabilidade de uma matriz polinômio/autovalor.
#[derive(Debug, Clone, PartialEq)]
pub struct StabilityReport {
    pub eigenvalues: Vec<Complex64>,
    pub max_real_part: f64,
    pub stable: bool,
}

/// Teste de Routh-Hurwitz para coeficientes decrescentes.
///
/// Ajusta a tabela de Routh e verifica a primeira coluna (todos estritamente
/// positivos). Autovalores são recuperados da matriz companheira para o
/// relatório; `stable` exige primeira coluna positiva **e** margem negativa.
pub fn routh_hurwitz(coeffs_desc: &[f64]) -> Result<StabilityReport, DlError> {
    if coeffs_desc.len() < 2 {
        return Err(invalid(
            "coeffs_desc",
            "necessita ao menos 2 coeficientes (grau >= 1)",
        ));
    }
    if coeffs_desc.iter().any(|c| !c.is_finite()) {
        return Err(invalid("coeffs_desc", "coeficiente não finito"));
    }
    if coeffs_desc[0] == 0.0 {
        return Err(invalid(
            "coeffs_desc",
            "coeficiente líder nulo (ordem decrescente esperada)",
        ));
    }
    if coeffs_desc[0] < 0.0 {
        return Err(invalid(
            "coeffs_desc",
            "ordem decrescente com líder positivo esperado (sinal invertido)",
        ));
    }

    let n = coeffs_desc.len() - 1;
    // Normaliza para polinômio mónico: s^n + a1 s^(n-1) + ... + an.
    let a: Vec<f64> = coeffs_desc.iter().map(|c| c / coeffs_desc[0]).collect();

    // Monta a tabela de Routh com colunas até n (preenchimento com zeros).
    let mut rows: Vec<Vec<f64>> = Vec::with_capacity(n + 1);
    let mut row0 = vec![0.0; n + 1];
    let mut row1 = vec![0.0; n + 1];
    for j in 0..=n {
        if 2 * j <= n {
            row0[j] = a[2 * j];
        }
        if 2 * j + 1 <= n {
            row1[j] = a[2 * j + 1];
        }
    }
    rows.push(row0);
    rows.push(row1);

    let mut zero_pivot = false;
    while rows.len() <= n {
        let upper = rows[rows.len() - 2].clone();
        let lower = rows[rows.len() - 1].clone();
        let scale = upper
            .iter()
            .chain(lower.iter())
            .fold(0.0f64, |m, v| m.max(v.abs()))
            .max(1.0);
        let eps = 1e-12 * scale;

        let l0 = lower[0];
        let u0 = upper[0];
        if l0 == 0.0 || u0 == 0.0 {
            zero_pivot = true;
        }
        let l0s = if l0 == 0.0 { eps } else { l0 };
        let u0s = if u0 == 0.0 { eps } else { u0 };
        let denom = l0s;

        let mut next = vec![0.0; n + 1];
        for j in 0..n {
            // b_j = (lower[0]*upper[j+1] - upper[0]*lower[j+1]) / lower[0]
            next[j] = (l0s * upper[j + 1] - u0s * lower[j + 1]) / denom;
        }
        rows.push(next);
    }

    let routh_stable = !zero_pivot && rows.iter().all(|r| r[0] > 0.0);

    // Autovalores via matriz companheira do polinômio mónico.
    let comp = companion(&a);
    let ev = eigenvalues(&comp)?;
    let max_real_part = ev.iter().map(|c| c.re).fold(f64::NEG_INFINITY, f64::max);

    Ok(StabilityReport {
        eigenvalues: ev,
        max_real_part,
        // Cruzamento com a primeira coluna: Routh e margen de autovalores.
        stable: routh_stable && max_real_part < -EIGENVALUE_MARGIN,
    })
}

/// Matriz companheira (forma de Frobenius) de `s^n + a1 s^(n-1) + ... + an`.
fn companion(a: &[f64]) -> DMatrix<f64> {
    let n = a.len() - 1;
    let mut c = DMatrix::<f64>::zeros(n, n);
    if n == 0 {
        return c;
    }
    // Forma de última linha: subdiagunto 1 e última linha (-an, ..., -a1).
    for i in 0..n - 1 {
        c[(i, i + 1)] = 1.0;
    }
    for j in 0..n {
        c[(n - 1, j)] = -a[n - j];
    }
    c
}

/// Resultado do certificado de Lyapunov.
#[derive(Debug, Clone)]
pub struct LyapunovReport {
    pub matrix: DMatrix<f64>,
    pub max_eigenvalue: f64,
    pub stable: bool,
}

/// Resolve `A^T P + P A = -Q` e verifica `P` simétrico definido positivo.
///
/// A linearização do vetor de estados usa a propriedade
/// `vec(M X N) = (N^T ⊗ M) vec(X)`, gerando a matriz de Kronecker
/// `K = I ⊗ A^T + A^T ⊗ I` e o sistema `K vec(P) = -vec(Q)`.
pub fn lyapunov_certificate(a: &DMatrix<f64>, q: &DMatrix<f64>) -> Result<LyapunovReport, DlError> {
    let n = a.nrows();
    if a.ncols() != n || q.nrows() != n || q.ncols() != n {
        return Err(invalid(
            "matrix",
            "matrizes devem ser quadradas e de mesma ordem",
        ));
    }
    if n == 0 {
        return Err(invalid("matrix", "matriz vazia"));
    }
    if a.iter().chain(q.iter()).any(|v| !v.is_finite()) {
        return Err(invalid("matrix", "entrada não finita"));
    }

    let dim = n * n;
    let mut k = DMatrix::<f64>::zeros(dim, dim);
    for j in 0..n {
        for i in 0..n {
            for jp in 0..n {
                for ip in 0..n {
                    // (I ⊗ A^T): linha (i,j), coluna (ip,jp) = A[jp,j] se i == ip.
                    if i == ip {
                        k[(i + j * n, ip + jp * n)] += a[(jp, j)];
                    }
                    // (A^T ⊗ I): = A[ip,i] se j == jp.
                    if j == jp {
                        k[(i + j * n, ip + jp * n)] += a[(ip, i)];
                    }
                }
            }
        }
    }

    let rhs: Vec<f64> = (0..n)
        .flat_map(|j| (0..n).map(move |i| -q[(i, j)]))
        .collect();
    // Ordem coluna-principal, coerente com o índice i + j*n de K.
    let rhs_col = DMatrix::<f64>::from_column_slice(dim, 1, &rhs);
    let p_sol = k.lu().solve(&rhs_col).ok_or(DlError::NonConvergence {
        iterations: 0,
        residual: f64::NAN,
    })?;
    let mut p = DMatrix::<f64>::from_column_slice(n, n, p_sol.as_slice());
    // Simetrização numérica: o sistema tem solução única para Q simétrico.
    p = (p.clone() + p.transpose()) / 2.0;

    // Resíduo do residuo A^T P + P A + Q.
    let residual = a.transpose() * &p + &p * a + q;
    let scale = 1.0
        + q.iter().fold(0.0f64, |m, v| m.max(v.abs()))
        + a.iter().fold(0.0f64, |m, v| m.max(v.abs()))
            * p.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let max_res = residual.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if max_res > 1e-8 * scale {
        return Err(DlError::NonConvergence {
            iterations: 0,
            residual: max_res,
        });
    }

    let symmetric = (p.clone() + p.transpose()) / 2.0;
    let ev = symmetric.symmetric_eigen();
    let max_eigenvalue = ev
        .eigenvalues
        .iter()
        .cloned()
        .fold(f64::NEG_INFINITY, f64::max);

    let positive_definite = p.clone().cholesky().is_some();
    let stable = positive_definite && max_eigenvalue > 0.0;

    Ok(LyapunovReport {
        matrix: p,
        max_eigenvalue,
        stable,
    })
}

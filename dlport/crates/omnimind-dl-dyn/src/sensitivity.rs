//! PRCC (Partial Rank Correlation Coefficient) baseado em ranks.
//!
//! O método ranqueia cada entrada e a saída, resolve os resíduos de cada
//! variável contra as demais (com intercepto) por mínimos quadrados e calcula
//! a correlação de parêntese dos resíduos. Colunas constantes são
//! `Degenerate(ZeroVariance)`; amostra insuficiente é `InsufficientData`.

use nalgebra::DMatrix;

use omnimind_dl_core::error::{DegenerateReason, DlError};

/// Resultado do PRCC para cada variável de entrada.
#[derive(Debug, Clone)]
pub struct PrccResult {
    pub inputs: Vec<String>,
    pub coefficients: Vec<f64>,
    pub n: usize,
}

/// Ranqueada com rank médio para empates.
fn average_ranks(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        values[a]
            .partial_cmp(&values[b])
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut ranks = vec![0.0; n];
    let mut i = 0;
    while i < n {
        let mut j = i;
        while j + 1 < n && values[order[j + 1]] == values[order[i]] {
            j += 1;
        }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for k in i..=j {
            ranks[order[k]] = avg;
        }
        i = j + 1;
    }
    ranks
}

/// Matriz de projeto `[1, X]` (ou `[1, X excluindo a coluna i]`).
fn design_matrix(ranks: &[Vec<f64>], exclude: Option<usize>) -> DMatrix<f64> {
    let n = ranks.first().map(|c| c.len()).unwrap_or(0);
    let k = ranks.len();
    let ncols = if exclude.is_some() { k } else { k + 1 };
    let mut d = DMatrix::<f64>::zeros(n, ncols);
    for r in 0..n {
        d[(r, 0)] = 1.0;
    }
    let mut col = 1usize;
    for c in 0..k {
        if Some(c) == exclude {
            continue;
        }
        for r in 0..n {
            d[(r, col)] = ranks[c][r];
        }
        col += 1;
    }
    d
}

/// Resíduos de `target` após regressão linear pelas colunas de `design`.
fn residualize(design: &DMatrix<f64>, target: &DMatrix<f64>) -> Result<DMatrix<f64>, DlError> {
    let xt = design.transpose();
    let normal = &xt * design;
    let rhs = xt * target;
    let coef = normal
        .lu()
        .solve(&rhs)
        .ok_or(DlError::Degenerate(DegenerateReason::SingularSystem))?;
    Ok(design * coef - target)
}

/// Calcula PRCC a partir de matrizes de entradas (linhas = amostras) e saídas.
///
/// # Erros
/// - `InsufficientData`: `n < k + 2` ou amostras vazias.
/// - `Degenerate(ZeroVariance)`: coluna constante (entrada ou saída) ou
///   resíduo sem variância.
/// - `InvalidInput`: formatos incompatíveis ou valores não finitos.
pub fn prcc_from_outputs(
    inputs: &[Vec<f64>],
    outputs: &[f64],
    names: &[String],
) -> Result<PrccResult, DlError> {
    let n = outputs.len();
    if inputs.is_empty() {
        return Err(DlError::InsufficientData {
            observed: 0,
            required: 2,
            reason: "sem amostras de entrada",
        });
    }
    let k = inputs[0].len();
    if k == 0 {
        return Err(DlError::InvalidInput {
            field: "inputs",
            reason: "nenhuma variável de entrada",
        });
    }
    if names.len() != k {
        return Err(DlError::InvalidInput {
            field: "names",
            reason: "tamanho diferente do número de variáveis de entrada",
        });
    }
    if n < k + 2 {
        return Err(DlError::InsufficientData {
            observed: n,
            required: k + 2,
            reason: "PRCC requer mais amostras que variáveis + 1",
        });
    }
    if inputs.len() != n {
        return Err(DlError::InvalidInput {
            field: "inputs",
            reason: "número de linhas diferente do de outputs",
        });
    }
    for row in inputs.iter() {
        if row.len() != k {
            return Err(DlError::InvalidInput {
                field: "inputs",
                reason: "linhas com comprimentos diferentes",
            });
        }
        if row.iter().any(|v| !v.is_finite()) {
            return Err(DlError::InvalidInput {
                field: "inputs",
                reason: "valor não finito",
            });
        }
    }
    if outputs.iter().any(|v| !v.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "outputs",
            reason: "valor não finito",
        });
    }
    if outputs.iter().all(|v| *v == outputs[0]) {
        return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
    }
    for c in 0..k {
        if inputs.iter().all(|row| row[c] == inputs[0][c]) {
            return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
        }
    }

    let ranks_x: Vec<Vec<f64>> = (0..k)
        .map(|c| {
            let col: Vec<f64> = inputs.iter().map(|row| row[c]).collect();
            average_ranks(&col)
        })
        .collect();
    let ranks_y = average_ranks(outputs);

    let mut x = DMatrix::<f64>::zeros(n, k);
    for c in 0..k {
        for r in 0..n {
            x[(r, c)] = ranks_x[c][r];
        }
    }
    let y = DMatrix::<f64>::from_row_slice(n, 1, &ranks_y);

    let mut coefficients = Vec::with_capacity(k);
    for i in 0..k {
        let di = design_matrix(&ranks_x, Some(i));
        let col: Vec<f64> = x.column(i).iter().copied().collect();
        let xi = DMatrix::<f64>::from_column_slice(n, 1, &col);
        // Partial correlation: residualiza X_i e Y nas MESMAS outras variáveis.
        let ei = residualize(&di, &xi)?;
        let dy = residualize(&di, &y)?;
        let denom = ei.norm() * dy.norm();
        if denom <= 1e-14 {
            return Err(DlError::Degenerate(DegenerateReason::ZeroVariance));
        }
        let num = (ei.transpose() * &dy)[(0, 0)];
        coefficients.push(num / denom);
    }

    Ok(PrccResult {
        inputs: names.to_vec(),
        coefficients,
        n,
    })
}

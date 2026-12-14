// SPDX-License-Identifier: Apache-2.0
//! Φ* / Φ_G gaussianos contínuos — port nativo (Rust) de
//! `scripts/mesh/mesh_continuous_phi.py::compute_gaussian_phi_star`.
//!
//! Formalismo: Oizumi, Amari, Yanagawa, Fujii & Tsuchiya (PLOS Comput Biol 2016),
//! com fundamentos de Geometria da Informação (PNAS 2016).
//!
//! Diferenças em relação ao PyPhi discreto (IIT-3.0):
//! 1. sem binarização das variáveis contínuas;
//! 2. sem explosão combinatória 2^N — opera sobre covariâncias empíricas;
//! 3. garante analiticamente Φ* = 0 para subsistemas desacoplados.
//!
//! ESTATUTO (AGENTS.md / REGRA DE INTEGRIDADE): este módulo é uma
//! reimplementação numérica de uma fórmula publicada; ele NÃO é, por si,
//! evidência empírica. A paridade com a implementação Python de produção é
//! verificada em `tests/gaussian_phi_parity.rs` contra fixture gerado por
//! `tests/fixtures/generate_gaussian_phi_parity_fixture.py` (valores de
//! referência calculados pelo Python, nunca digitados).

use nalgebra::{Cholesky, DMatrix, Schur, SymmetricEigen};
use std::collections::HashMap;

/// Método de busca da MIP (Minimum Information Partition).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhiStarMethod {
    /// Busca exaustiva de biparticões (2^{D-1}-1 candidatos).
    BruteForce,
    /// Bisseção espectral via vetor de Fiedler (O(D^3) + D-1 sweep cuts + D singletons).
    Spectral,
    /// Exato se D <= `max_exact_dim`, senão espectral.
    Auto,
}

impl PhiStarMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            PhiStarMethod::BruteForce => "brute_force",
            PhiStarMethod::Spectral => "spectral_fiedler",
            PhiStarMethod::Auto => "auto",
        }
    }
}

/// Configuração do cálculo (paridade de defaults com o Python).
#[derive(Debug, Clone)]
pub struct GaussianPhiStarConfig {
    /// Lag temporal τ entre X_t (passado) e X_{t+τ} (futuro).
    pub tau: usize,
    /// Regularização de Tikhonov base (piso efetivo derivado da diagonal de Σ₀₀).
    pub reg: f64,
    /// Método de partição.
    pub method: PhiStarMethod,
    /// Limiar para `Auto` escolher exaustivo.
    pub max_exact_dim: usize,
}

impl Default for GaussianPhiStarConfig {
    fn default() -> Self {
        Self {
            tau: 1,
            reg: 1e-8,
            method: PhiStarMethod::Auto,
            max_exact_dim: 10,
        }
    }
}

/// Uma biparticição candidata e seu φ avaliado.
#[derive(Debug, Clone, PartialEq)]
pub struct PartitionInfo {
    pub m1_indices: Vec<usize>,
    pub m2_indices: Vec<usize>,
    pub phi: f64,
    pub phi_normalized: f64,
    pub k_p: f64,
}

/// Resultado completo — mesmo contrato de campos do dict Python.
#[derive(Debug, Clone)]
pub struct GaussianPhiStarResult {
    pub phi_star: f64,
    pub phi_star_normalized: f64,
    pub mutual_information_full: f64,
    pub mip: PartitionInfo,
    pub n_variables: usize,
    pub n_samples: usize,
    pub lag: usize,
    pub partitions_evaluated: usize,
    pub bisection_method: &'static str,
    pub spectral_lambda_2: Option<f64>,
    pub reg_used: f64,
    pub sigma_00_cond: f64,
    pub gershgorin_bound: f64,
    pub var1_spectral_radius: f64,
    pub var1_stationary: bool,
    /// Todas as partições avaliadas, ordenadas por `phi_normalized` ascendente
    /// (ordem estável, como `sorted` do Python).
    pub all_partitions: Vec<PartitionInfo>,
}

// ─── Álgebra linear auxiliar ────────────────────────────────────────────────

/// ln|Cov| com regularização positiva estável.
///
/// Porta fielmente `cholesky_logdet`: tenta Cholesky de `(cov + reg·I)`
/// simetrizado; se algum elemento da diagonal não for positivo, cai para
/// autovalores com piso 1e-12.
pub fn cholesky_logdet(cov: &DMatrix<f64>, reg: f64) -> f64 {
    let d = cov.nrows();
    let cov_sym = symmetrize(cov);
    let regularized = &cov_sym + &(DMatrix::<f64>::identity(d, d) * reg);
    if let Some(chol) = Cholesky::new(regularized.clone()) {
        let l = chol.l();
        let mut all_positive = true;
        for i in 0..d {
            if l[(i, i)] <= 0.0 || l[(i, i)].is_nan() {
                all_positive = false;
                break;
            }
        }
        if all_positive {
            let mut acc = 0.0;
            for i in 0..d {
                acc += l[(i, i)].ln();
            }
            return 2.0 * acc;
        }
    }
    let eig = SymmetricEigen::new(regularized);
    let mut acc = 0.0;
    for v in eig.eigenvalues.iter() {
        acc += v.max(1e-12).ln();
    }
    acc
}

fn symmetrize(m: &DMatrix<f64>) -> DMatrix<f64> {
    (m + &m.transpose()) * 0.5
}

/// Condicionamento (diagnóstico): razão maior/menor autovalor em módulo.
/// Equivalente ao `np.linalg.cond` para matriz simétrica definida positiva.
fn condition_number(m: &DMatrix<f64>) -> f64 {
    let eig = SymmetricEigen::new(m.clone());
    let mut max_abs = 0.0f64;
    let mut min_abs = f64::INFINITY;
    for v in eig.eigenvalues.iter() {
        max_abs = max_abs.max(v.abs());
        min_abs = min_abs.min(v.abs());
    }
    if min_abs <= 0.0 || !min_abs.is_finite() {
        return f64::INFINITY;
    }
    max_abs / min_abs
}

/// Pseudo-inversa via SVD com corte `rcond` (equivalente a `np.linalg.pinv`).
/// Usada apenas no caminho de fallback quando o Cholesky falha.
fn pseudo_inverse(m: &DMatrix<f64>, rcond: f64) -> DMatrix<f64> {
    let svd = nalgebra::linalg::SVD::new(m.clone(), true, true);
    svd.pseudo_inverse(rcond)
        .unwrap_or_else(|_| DMatrix::<f64>::zeros(m.ncols(), m.nrows()))
}

/// Resolve L·X = B para L triangular inferior (substituição direta).
fn solve_triangular_lower(l: &DMatrix<f64>, b: &DMatrix<f64>) -> DMatrix<f64> {
    let n = l.nrows();
    let m = b.ncols();
    let mut x = DMatrix::<f64>::zeros(n, m);
    for j in 0..m {
        for i in 0..n {
            let mut s = b[(i, j)];
            for k in 0..i {
                s -= l[(i, k)] * x[(k, j)];
            }
            x[(i, j)] = s / l[(i, i)];
        }
    }
    x
}

/// Resolve U·X = B para U triangular superior (substituição reversa).
fn solve_triangular_upper(u: &DMatrix<f64>, b: &DMatrix<f64>) -> DMatrix<f64> {
    let n = u.nrows();
    let m = b.ncols();
    let mut x = DMatrix::<f64>::zeros(n, m);
    for j in 0..m {
        for i in (0..n).rev() {
            let mut s = b[(i, j)];
            for k in (i + 1)..n {
                s -= u[(i, k)] * x[(k, j)];
            }
            x[(i, j)] = s / u[(i, i)];
        }
    }
    x
}

/// (Σ⁻¹B)ᵀ para Σ SPD (via Cholesky), com fallback pseudo-inverso.
/// Porta o par `np.linalg.solve(L, B)` + `np.linalg.solve(L.T, W).T` do Python.
/// Com B = Σ₀₁ devolve A_full = Σ₁₀Σ₀₀⁻¹.
fn spd_solve_pair(sigma: &DMatrix<f64>, b: &DMatrix<f64>) -> DMatrix<f64> {
    if let Some(chol) = Cholesky::new(sigma.clone()) {
        let l = chol.l();
        let w = solve_triangular_lower(&l, b);
        let x = solve_triangular_upper(&l.transpose(), &w);
        return x.transpose();
    }
    let inv = pseudo_inverse(sigma, 1e-12);
    b.transpose() * inv
}

/// 0.5 * (|A·Σ| + |A·Σ|ᵀ) — auxiliar da adjacência informacional da bisseção.
fn symmetrized_abs_sum(a: &DMatrix<f64>, sigma: &DMatrix<f64>) -> DMatrix<f64> {
    let m = a * sigma;
    let t = m.transpose();
    let mut w = DMatrix::<f64>::zeros(m.nrows(), m.ncols());
    for i in 0..m.nrows() {
        for j in 0..m.ncols() {
            w[(i, j)] = 0.5 * (m[(i, j)].abs() + t[(i, j)].abs());
        }
    }
    w
}

// ─── Partições candidatas ───────────────────────────────────────────────────

/// Número exato de bipartições não ordenadas de `d` canais: `2^(d-1)-1`.
///
/// Para `d < 2` o espaço é vazio (0 bipartições). Para `d > 64` o valor não
/// é representável em `usize`; devolve `usize::MAX` para sinalizar "não
/// contável" (nunca igual a uma contagem real de partições avaliadas).
pub fn exhaustive_partition_count(d: usize) -> usize {
    if d < 2 {
        return 0;
    }
    if d > 64 {
        return usize::MAX;
    }
    (1usize << (d - 1)) - 1
}

/// Enumera **todas** as `2^(d-1)-1` bipartições não ordenadas de `d` canais.
///
/// Cada partição é representada exatamente uma vez:
/// - para `|m1| < d/2`, qualquer subconjunto de tamanho `|m1|` serve — o
///   complemento tem metade maior e é a mesma partição não ordenada;
/// - para `d` par e `|m1| == d/2`, fixa-se o canal `0` em `m1` para não
///   enumerar o complemento duas vezes.
///
/// A implementação antiga (canal `0` sempre em `m1`, `|m1| <= d/2`) gerava
/// apenas `sum_{k<=d/2} C(d-1, k-1)` partições e **omitia todas as em que o
/// canal `0` está na metade maior** — 15 das 31 em `D=6`. Como `φ` é
/// invariante ao complemento, isso não é uma questão de ordenação: o conjunto
/// era próprio e o `min` era uma cota superior dependendo da ordem dos canais.
fn brute_force_partitions(d: usize) -> Vec<(Vec<usize>, Vec<usize>)> {
    let indices: Vec<usize> = (0..d).collect();
    let half = d / 2;
    let mut out = Vec::new();
    for k in 1..=half {
        // `d` par e corte ao meio: o complemento é a mesma partição, então o
        // canal 0 fica fixo em `m1` para evitar o par (S, S^c) duplicado.
        let force_zero = 2 * k == d;
        let pool: &[usize] = if force_zero { &indices[1..] } else { &indices };
        for combo in combinations(pool, k - usize::from(force_zero)) {
            let mut m1: Vec<usize> = if force_zero { vec![0] } else { Vec::new() };
            m1.extend_from_slice(&combo);
            m1.sort_unstable();
            let m1_set: std::collections::HashSet<usize> = m1.iter().copied().collect();
            let m2: Vec<usize> = indices
                .iter()
                .copied()
                .filter(|i| !m1_set.contains(i))
                .collect();
            out.push((m1, m2));
        }
    }
    debug_assert_eq!(out.len(), exhaustive_partition_count(d));
    out
}

/// Combinações de `items` tomados `k` a `k`, em ordem lexicográfica.
fn combinations(items: &[usize], k: usize) -> Vec<Vec<usize>> {
    if k == 0 {
        return vec![Vec::new()];
    }
    if items.len() < k {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, &first) in items.iter().enumerate() {
        for rest in combinations(&items[i + 1..], k - 1) {
            let mut c = vec![first];
            c.extend(rest);
            out.push(c);
        }
    }
    out
}

type SpectralPartitions = (Vec<(Vec<usize>, Vec<usize>)>, f64);

/// Partições candidatas por bisseção espectral (vetor de Fiedler) + singletons.
/// Retorna (partições ordenadas lexicograficamente, λ₂ do Laplaciano).
fn spectral_bisection_partitions(
    sigma_00_reg: &DMatrix<f64>,
    a_full: &DMatrix<f64>,
    d: usize,
) -> SpectralPartitions {
    // W = 0.5 * (|A·Σ| + |A·Σ|ᵀ), diagonal zerada, piso 1e-12
    let mut w = symmetrized_abs_sum(a_full, sigma_00_reg);
    for i in 0..d {
        w[(i, i)] = 0.0;
    }
    for v in w.iter_mut() {
        if *v < 1e-12 {
            *v = 1e-12;
        }
    }

    // Laplaciano L = Deg - W
    let mut lap = -w.clone();
    for i in 0..d {
        let mut row_sum = 0.0;
        for j in 0..d {
            row_sum += w[(i, j)];
        }
        lap[(i, i)] += row_sum;
    }

    let eig = SymmetricEigen::new(lap);
    // Ordena autovalores ascendentes e pega o 2º (conectividade algébrica),
    // pareando o autovetor correspondente.
    let mut order: Vec<usize> = (0..d).collect();
    order.sort_by(|&a, &b| {
        eig.eigenvalues[a]
            .partial_cmp(&eig.eigenvalues[b])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let (lambda_2, fiedler_idx) = if d > 1 {
        (eig.eigenvalues[order[1]], order[1])
    } else {
        (0.0, 0)
    };

    let mut fiedler: Vec<f64> = (0..d).map(|i| eig.eigenvectors[(i, fiedler_idx)]).collect();
    if d <= 1 {
        fiedler = vec![0.0; d];
    }
    // argsort estável (ordem por (valor, índice)).
    let mut sorted_idx: Vec<usize> = (0..d).collect();
    sorted_idx.sort_by(|&a, &b| {
        fiedler[a]
            .partial_cmp(&fiedler[b])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });

    let mut cuts: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();

    // 1. sweep cuts ao longo da ordenação de Fiedler (D-1 candidatos)
    for k in 1..d {
        let mut m1: Vec<usize> = sorted_idx[..k].to_vec();
        let mut m2: Vec<usize> = sorted_idx[k..].to_vec();
        m1.sort_unstable();
        m2.sort_unstable();
        if m1[0] > m2[0] {
            std::mem::swap(&mut m1, &mut m2);
        }
        cuts.push((m1, m2));
    }

    // 2. singleton cuts (D candidatos)
    for i in 0..d {
        let mut m1 = vec![i];
        let m1_set: std::collections::HashSet<usize> = [i].into_iter().collect();
        let mut m2: Vec<usize> = (0..d).filter(|j| !m1_set.contains(j)).collect();
        if m1[0] > m2[0] {
            std::mem::swap(&mut m1, &mut m2);
        }
        cuts.push((m1, m2));
    }

    // dedup + ordenação lexicográfica (paridade com `sorted(list(cuts))`)
    cuts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    cuts.dedup();
    (cuts, lambda_2)
}

// ─── Motor principal ────────────────────────────────────────────────────────

/// Calcula Φ* gaussiano contínuo e localiza a MIP.
///
/// `x` é a matriz (T × D) de séries temporais multivariadas.
pub fn compute_gaussian_phi_star(
    x: &DMatrix<f64>,
    config: &GaussianPhiStarConfig,
) -> Result<GaussianPhiStarResult, String> {
    let tau = config.tau;
    let (t, d) = (x.nrows(), x.ncols());
    if t <= tau + d {
        return Err(format!(
            "série temporal muito curta: T={t}, lag={tau}, D={d} (requer T > tau + D)"
        ));
    }
    if d == 0 {
        return Err("matriz sem variáveis (D=0)".to_string());
    }

    // Centralização e divisão passado/futuro
    let mut x_c = DMatrix::<f64>::zeros(t, d);
    for j in 0..d {
        let mut mean = 0.0;
        for i in 0..t {
            mean += x[(i, j)];
        }
        mean /= t as f64;
        for i in 0..t {
            x_c[(i, j)] = x[(i, j)] - mean;
        }
    }

    let n = t - tau; // número de pares (t, t+tau)
    let x0 = x_c.view((0, 0), (n, d)).into_owned();
    let x1 = x_c.view((tau, 0), (n, d)).into_owned();

    // Pré-normalização diagonal (invariância afim de escala de I e Φ*)
    let std0 = column_std(&x0);
    let std1 = column_std(&x1);
    let x0_n = scale_columns(&x0, &std0);
    let x1_n = scale_columns(&x1, &std1);

    // Covariâncias empíricas normalizadas
    let denom = (n as f64) - 1.0;
    let sigma_00 = (&x0_n.transpose() * &x0_n) / denom;
    let sigma_11 = (&x1_n.transpose() * &x1_n) / denom;
    let sigma_10 = (&x1_n.transpose() * &x0_n) / denom;
    let sigma_01 = sigma_10.transpose();

    let mean_diag: f64 = (0..d).map(|i| sigma_00[(i, i)]).sum::<f64>() / d.max(1) as f64;
    let reg_eff = if mean_diag > 0.0 {
        config.reg.max(1e-6 * mean_diag)
    } else {
        config.reg
    };
    let eye = DMatrix::<f64>::identity(d, d);
    let sigma_00_reg = &sigma_00 + &(&eye * reg_eff);
    let sigma_11_reg = &sigma_11 + &(&eye * reg_eff);
    let sigma_00_cond = condition_number(&sigma_00_reg);

    // A_full = Σ₁₀ Σ₀₀⁻¹ (coeficiente VAR(1) completo)
    let a_full = match Cholesky::new(sigma_00_reg.clone()) {
        Some(_) => spd_solve_pair(&sigma_00_reg, &sigma_01),
        None => {
            let inv = pseudo_inverse(&sigma_00_reg, 1e-12);
            &sigma_10 * &inv
        }
    };

    // Cota de Gershgorin: maior soma absoluta por linha
    let mut gershgorin_bound = 0.0f64;
    for i in 0..d {
        let mut s = 0.0;
        for j in 0..d {
            s += a_full[(i, j)].abs();
        }
        gershgorin_bound = gershgorin_bound.max(s);
    }

    // Raio espectral de A_full (estabilidade do VAR(1))
    let var1_spectral_radius = complex_spectral_radius(&a_full);
    let var1_stationary = var1_spectral_radius.is_finite() && var1_spectral_radius < 1.0;

    // Covariância de resíduo do sistema completo: Σ₁₁|₀ = Σ₁₁ - WᵀW
    let w_full = match Cholesky::new(sigma_00_reg.clone()) {
        Some(chol) => {
            let l = chol.l();
            let w = solve_triangular_lower(&l, &sigma_01);
            w.transpose() * w
        }
        None => {
            let inv = pseudo_inverse(&sigma_00_reg, 1e-12);
            &sigma_10 * &inv * &sigma_01
        }
    };
    let sigma_res_full = symmetrize(&(&sigma_11_reg - &w_full));

    let logdet_11 = cholesky_logdet(&sigma_11_reg, reg_eff);
    let logdet_res_full = cholesky_logdet(&sigma_res_full, reg_eff);
    let i_full = (0.5 * (logdet_11 - logdet_res_full)).max(0.0);

    // Conjunto de biparticões
    let (partitions, fiedler_lambda2, method_used) = if config.method == PhiStarMethod::Spectral
        || (config.method == PhiStarMethod::Auto && d > config.max_exact_dim)
    {
        let (p, l2) = spectral_bisection_partitions(&sigma_00_reg, &a_full, d);
        (p, Some(l2), "spectral_fiedler")
    } else {
        (brute_force_partitions(d), None, "brute_force")
    };

    // Cache de A_sub = Σ₁₀_sub Σ₀₀_sub⁻¹ por subconjunto
    let mut subset_a: HashMap<Vec<usize>, DMatrix<f64>> = HashMap::new();
    for (m1, m2) in &partitions {
        for m in [m1, m2] {
            if subset_a.contains_key(m) {
                continue;
            }
            let s00_sub = submatrix(&sigma_00_reg, m, m);
            let s10_sub = submatrix(&sigma_10, m, m);
            let a_sub = match Cholesky::new(s00_sub.clone()) {
                Some(chol) => {
                    let l = chol.l();
                    let w = solve_triangular_lower(&l, &s10_sub.transpose());
                    let x = solve_triangular_upper(&l.transpose(), &w);
                    x.transpose()
                }
                None => {
                    let inv = pseudo_inverse(&s00_sub, 1e-12);
                    &s10_sub * &inv
                }
            };
            subset_a.insert(m.clone(), a_sub);
        }
    }

    // Avaliação de cada partição
    let mut results: Vec<PartitionInfo> = Vec::with_capacity(partitions.len());
    for (m1, m2) in &partitions {
        let mut a_disc = DMatrix::<f64>::zeros(d, d);
        fill_block(&mut a_disc, m1, &subset_a[m1]);
        fill_block(&mut a_disc, m2, &subset_a[m2]);

        // Σ₁₁|₀^part = Σ₁₁ - A_disc Σ₀₁ - Σ₁₀ A_discᵀ + A_disc Σ₀₀ A_discᵀ
        let sigma_res_part = symmetrize(
            &(&sigma_11_reg - &(&a_disc * &sigma_01) - &(&sigma_10 * &a_disc.transpose())
                + &(&(&a_disc * &sigma_00_reg) * &a_disc.transpose())),
        );

        // Mesma regularização efetiva usada no resíduo completo e na cadeia do
        // serviço: `config.reg` (1e-8) seria muito mais frouxa que
        // `reg_eff = max(reg, 1e-6*mean diag Σ₀₀)` quando a covariância é mal
        // condicionada, quebrando a comparação φ_p vs φ_full.
        let logdet_res_part = cholesky_logdet(&sigma_res_part, reg_eff);
        let phi_p = (0.5 * (logdet_res_part - logdet_res_full)).max(0.0);
        let k_p = ((m1.len().min(m2.len())) as f64).max(1e-6);
        results.push(PartitionInfo {
            m1_indices: m1.clone(),
            m2_indices: m2.clone(),
            phi: phi_p,
            phi_normalized: phi_p / k_p,
            k_p,
        });
    }

    // MIP = partição de menor φ normalizado (ordem estável, como `min` do Python)
    let mut min_norm = f64::INFINITY;
    let mut mip_idx = 0usize;
    for (i, p) in results.iter().enumerate() {
        if p.phi_normalized < min_norm {
            min_norm = p.phi_normalized;
            mip_idx = i;
        }
    }

    // Ordenação estável por phi_normalized (paridade com `sorted`)
    let mut sorted = results.clone();
    sorted.sort_by(|a, b| {
        a.phi_normalized
            .partial_cmp(&b.phi_normalized)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mip = results
        .get(mip_idx)
        .cloned()
        .ok_or_else(|| "nenhuma partição avaliada".to_string())?;

    Ok(GaussianPhiStarResult {
        phi_star: mip.phi,
        phi_star_normalized: if min_norm.is_finite() { min_norm } else { 0.0 },
        mutual_information_full: i_full,
        mip,
        n_variables: d,
        n_samples: n,
        lag: tau,
        partitions_evaluated: results.len(),
        bisection_method: method_used,
        spectral_lambda_2: fiedler_lambda2,
        reg_used: reg_eff,
        sigma_00_cond,
        gershgorin_bound,
        var1_spectral_radius,
        var1_stationary,
        all_partitions: sorted,
    })
}

// ─── utilidades numéricas ───────────────────────────────────────────────────

fn column_std(m: &DMatrix<f64>) -> Vec<f64> {
    let n = m.nrows();
    (0..m.ncols())
        .map(|j| {
            let mean: f64 = (0..n).map(|i| m[(i, j)]).sum::<f64>() / n as f64;
            let var: f64 = (0..n).map(|i| (m[(i, j)] - mean).powi(2)).sum::<f64>() / n as f64;
            var.sqrt()
        })
        .collect()
}

/// Divide cada coluna pelo respectivo desvio, com piso 1e-12 (paridade Python).
fn scale_columns(m: &DMatrix<f64>, stds: &[f64]) -> DMatrix<f64> {
    let mut out = m.clone();
    for j in 0..m.ncols() {
        let s = if stds[j] < 1e-12 { 1.0 } else { stds[j] };
        for i in 0..m.nrows() {
            out[(i, j)] = m[(i, j)] / s;
        }
    }
    out
}

/// Submatriz `m[rows][cols]` no estilo `np.ix_`.
fn submatrix(m: &DMatrix<f64>, rows: &[usize], cols: &[usize]) -> DMatrix<f64> {
    DMatrix::from_fn(rows.len(), cols.len(), |i, j| m[(rows[i], cols[j])])
}

/// Escreve `block` em `target[rows][rows]`.
fn fill_block(target: &mut DMatrix<f64>, rows: &[usize], block: &DMatrix<f64>) {
    for (i, &ri) in rows.iter().enumerate() {
        for (j, &rj) in rows.iter().enumerate() {
            target[(ri, rj)] = block[(i, j)];
        }
    }
}

/// Raio espectral (maior |λ|) de matriz real geral, via decomposição de Schur.
fn complex_spectral_radius(m: &DMatrix<f64>) -> f64 {
    // `f64::default_epsilon()` de nalgebra == f64::EPSILON; max_niter=0 = sem limite.
    match Schur::try_new(m.clone(), f64::EPSILON, 0) {
        Some(schur) => schur
            .complex_eigenvalues()
            .iter()
            .map(|c| (c.re * c.re + c.im * c.im).sqrt())
            .fold(0.0, f64::max),
        None => f64::NAN,
    }
}

// ─── testes ─────────────────────────────────────────────────────────────────

/// Gerador determinístico (xorshift64*) — sem RNG externo, sem dependência.
#[cfg(test)]
struct Lcg(u64);
#[cfg(test)]
impl Lcg {
    fn next_f64(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let x = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D);
        ((x >> 11) as f64) / ((1u64 << 53) as f64)
    }
    /// Aproximação de normal via soma de 12 uniformes (média 0, var 1).
    fn normal(&mut self) -> f64 {
        let s: f64 = (0..12).map(|_| self.next_f64()).sum();
        s - 6.0
    }
}

/// D=6 cujo corte fraco é `{4,5}` vs `{0,1,2,3}` — o canal `0` está na
/// metade MAIOR dessa partição (tamanho 4 > d/2 = 3), exatamente o caso
/// que a enumeração antiga omitia.
///
/// Bloco integrado `{0,1,2,3}`: triângulo 0-1-2 com acoplamento forte e
/// 3 amarrado a 0. Par periférico `{4,5}`: acoplamento interno forte
/// (0.45/0.50) e correlação cruzada ~0 com o bloco, de modo que o MIP é o
/// corte que separa o par inteiro — e não um dos canais isolados.
#[cfg(test)]
pub(crate) fn d6_weak_cut_series(t: usize) -> DMatrix<f64> {
    let mut rng = Lcg(0x5EED_F00D_1234_5678);
    let mut x = vec![[0.0f64; 6]; t];
    for i in 0..t - 1 {
        let mut e = |k: f64| k * rng.normal();
        x[i + 1][0] = 0.30 * x[i][0] + 0.30 * x[i][1] + 0.25 * x[i][2] + e(0.5);
        x[i + 1][1] = 0.30 * x[i][1] + 0.30 * x[i][2] + 0.25 * x[i][0] + e(0.5);
        x[i + 1][2] = 0.30 * x[i][2] + 0.25 * x[i][0] + 0.30 * x[i][1] + e(0.5);
        x[i + 1][3] = 0.60 * x[i][3] + 0.30 * x[i][0] + e(0.5);
        x[i + 1][4] = 0.50 * x[i][4] + 0.45 * x[i][5] + e(0.4);
        x[i + 1][5] = 0.50 * x[i][5] + 0.45 * x[i][4] + e(0.4);
    }
    let flat: Vec<f64> = x.iter().flatten().copied().collect();
    DMatrix::from_row_slice(t, 6, &flat)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn permute_columns(x: &DMatrix<f64>, perm: &[usize]) -> DMatrix<f64> {
        let (t, d) = (x.nrows(), x.ncols());
        let mut out = DMatrix::<f64>::zeros(t, d);
        for j in 0..d {
            for i in 0..t {
                out[(i, j)] = x[(i, perm[j])];
            }
        }
        out
    }

    fn all_permutations(d: usize) -> Vec<Vec<usize>> {
        fn rec(d: usize, used: &mut [bool], cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            if cur.len() == d {
                out.push(cur.clone());
                return;
            }
            for i in 0..d {
                if !used[i] {
                    used[i] = true;
                    cur.push(i);
                    rec(d, used, cur, out);
                    cur.pop();
                    used[i] = false;
                }
            }
        }
        let mut out = Vec::new();
        rec(d, &mut vec![false; d], &mut Vec::new(), &mut out);
        out
    }

    fn sides(p: &PartitionInfo) -> (Vec<usize>, Vec<usize>) {
        let mut a = p.m1_indices.clone();
        let mut b = p.m2_indices.clone();
        a.sort_unstable();
        b.sort_unstable();
        (a, b)
    }

    fn is_weak_cut(a: &[usize], b: &[usize]) -> bool {
        (a == vec![4, 5] && b == vec![0, 1, 2, 3]) || (a == vec![0, 1, 2, 3] && b == vec![4, 5])
    }

    #[test]
    fn brute_force_covers_the_full_unordered_space() {
        // 2^(d-1)-1 partições, sem duplicatas e sem par complementar repetido.
        for d in 1..=10 {
            let parts = brute_force_partitions(d);
            assert_eq!(parts.len(), exhaustive_partition_count(d), "D={d}");
            let mut seen = std::collections::HashSet::new();
            for (m1, m2) in &parts {
                assert_eq!(m1.len() + m2.len(), d, "D={d}: partição não particiona");
                assert!(
                    m1.iter().all(|i| !m2.contains(i)),
                    "D={d}: sobreposição em {m1:?}"
                );
                let mut key: Vec<usize> = m1.clone();
                key.sort_unstable();
                assert!(seen.insert(key.clone()), "D={d}: duplicata {key:?}");
                // Representante canônico: lado menor, ou — corte ao meio em d
                // par — o lado que contém o canal 0.
                if d % 2 == 0 && m1.len() == d / 2 {
                    assert!(m1.contains(&0), "D={d}: corte ao meio sem 0 em m1: {m1:?}");
                } else {
                    assert!(m1.len() <= d / 2, "D={d}: lado maior em m1: {m1:?}");
                }
            }
        }
        // Caso concreto apontado pela auditoria: D=6 tem 31, não 16.
        assert_eq!(brute_force_partitions(6).len(), 31);
        // E inclui a partição {0,1,2,3} x {4,5} (canal 0 na metade maior).
        let parts = brute_force_partitions(6);
        assert!(
            parts.iter().any(|(m1, m2)| is_weak_cut(m1, m2)),
            "D=6 deveria conter {{0,1,2,3}} x {{4,5}}"
        );
    }

    #[test]
    fn d6_finds_weak_cut_with_zero_in_larger_half_under_any_permutation() {
        let x = d6_weak_cut_series(400);
        let cfg = GaussianPhiStarConfig {
            method: PhiStarMethod::BruteForce,
            max_exact_dim: 10,
            ..Default::default()
        };
        let res = compute_gaussian_phi_star(&x, &cfg).expect("D=6");
        assert_eq!(res.bisection_method, "brute_force");
        assert_eq!(res.partitions_evaluated, 31, "2^(6-1)-1 = 31");
        assert_eq!(res.partitions_evaluated, exhaustive_partition_count(6));
        assert!(res.var1_stationary, "sistema deveria ser estacionário");
        assert!(res.mutual_information_full > 0.0);

        // O corte fraco é {4,5} vs {0,1,2,3}; a enumeração antiga (16/31)
        // nunca avaliaria a partição com o canal 0 na metade maior.
        let (m1, m2) = sides(&res.mip);
        assert!(
            is_weak_cut(&m1, &m2),
            "MIP deveria ser {{4,5}} vs {{0,1,2,3}}; obtido {m1:?} × {m2:?}"
        );

        // Mudar a ordem dos canais não pode mudar a partição (só os rótulos):
        // testamos as 720 permutações de D=6.
        let perms = all_permutations(6);
        assert_eq!(perms.len(), 720);
        for perm in perms {
            let xp = permute_columns(&x, &perm);
            let rp = compute_gaussian_phi_star(&xp, &cfg).expect("D=6 permutado");
            assert_eq!(rp.partitions_evaluated, 31, "permutação {perm:?}");
            let back = |idx: &[usize]| {
                let mut v: Vec<usize> = idx.iter().map(|&i| perm[i]).collect();
                v.sort_unstable();
                v
            };
            let (a, b) = (back(&rp.mip.m1_indices), back(&rp.mip.m2_indices));
            assert!(
                is_weak_cut(&a, &b),
                "permutação {perm:?}: MIP obtido {a:?} × {b:?}"
            );
        }
    }
}

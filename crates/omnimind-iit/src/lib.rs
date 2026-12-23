// SPDX-License-Identifier: Apache-2.0
//! `omnimind-iit` — motor IIT/Φ nativo do OmniMind.
//!
//! Roadmap do crate (nada aqui substitui o PyPhi sem contrato A/B):
//! - **Módulo C (implementado): `gaussian_phi`** — Φ*/Φ_G gaussianos contínuos
//!   (Oizumi-Amari 2016) com MIP exaustiva e espectral (Fiedler). Port de
//!   `scripts/mesh/mesh_continuous_phi.py`, com paridade verificada em teste.
//! - **Serviço (implementado): [`service`]** — `omnimind-iit-service` amostra a
//!   máquina, calcula Φ* real por ciclo, publica `metric_id`/`ceiling`/limites
//!   declarados, persiste em SQLite WAL + Parquet e serve `--status`.
//! - **Módulo A (planejado): IIT-3.0 exato** — port de `kittoku/rust-phi`
//!   (TPM, bipartições, EMD via LP, conceitos, constelação, complexo).
//! - **Módulo B (planejado): MIP escalável** — port de `Jotarlo/QNodes`
//!   (submodular + memoização, alvo n≈20-22).
//!
//! ESTATUTO: reimplementação numérica de fórmulas publicadas. Não é medida de
//! consciência; fixture de paridade não é evidência empírica.

pub mod gaussian_phi;
pub mod iit4;
pub mod service;
pub mod snapshot;
pub mod snapshot_impl;
pub mod telemetry;

pub use gaussian_phi::{
    cholesky_logdet, compute_gaussian_phi_star, GaussianPhiStarConfig, GaussianPhiStarResult,
    PartitionInfo, PhiStarMethod,
};
pub use iit4::{
    apply_ii_cap, iit4_phi_2023, iit4_phi_2026, reported_phi, signed_phi, store_iit4_cycle,
    Coverage, CoverageDefinition, Iit4Record, Layer, MipSearch, PartitionInfo as Iit4PartitionInfo,
    Status as Iit4Status, IIT4_DDL, IIT4_SCHEMA_VERSION,
};
pub use service::{
    phi_from_series, read_status, run, CycleOutcome, MethodArg, PhiCeiling, PhiMetricIdentity,
    ServiceCommand, ServiceConfig, ServiceError,
};

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::DMatrix;

    /// Gerador determinístico (LCG) — sem RNG externo, sem dependência de numpy.
    struct Lcg(u64);
    impl Lcg {
        fn next_f64(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
        }
        /// Aproximação de normal via soma de 12 uniformes (média 0, var 1).
        fn normal(&mut self) -> f64 {
            let s: f64 = (0..12).map(|_| self.next_f64()).sum();
            s - 6.0
        }
    }

    fn from_rows(rows: Vec<Vec<f64>>) -> DMatrix<f64> {
        let n = rows.len();
        let d = rows[0].len();
        DMatrix::from_row_slice(n, d, &rows.iter().flatten().copied().collect::<Vec<f64>>())
    }

    #[test]
    fn decoupled_ar1_gives_phi_star_near_zero() {
        // Dois AR(1) independentes: x1_{t+1}=0.7x1_t+e1, x2_{t+1}=0.5x2_t+e2
        let t = 3000;
        let mut rng = Lcg(42);
        let mut x1 = vec![0.0; t];
        let mut x2 = vec![0.0; t];
        for i in 0..t - 1 {
            x1[i + 1] = 0.7 * x1[i] + rng.normal();
            x2[i + 1] = 0.5 * x2[i] + rng.normal();
        }
        let x = from_rows((0..t).map(|i| vec![x1[i], x2[i]]).collect());
        let res = compute_gaussian_phi_star(&x, &GaussianPhiStarConfig::default()).unwrap();
        assert_eq!(res.bisection_method, "brute_force");
        assert_eq!(res.partitions_evaluated, 1);
        // Φ* de subsistemas desacoplados é analiticamente ≈ 0 (ruído amostral)
        assert!(
            res.phi_star < 1e-2,
            "Φ* desacoplado deveria ser ~0, obtido {}",
            res.phi_star
        );
    }

    #[test]
    fn coupled_bidirectional_pair_gives_positive_phi_star() {
        // Feedback mútuo: y1_{t+1}=0.4y1+0.5y2+e ; y2_{t+1}=0.5y1+0.4y2+e
        let t = 3000;
        let mut rng = Lcg(7);
        let mut y = vec![[0.0f64; 2]; t];
        for i in 0..t - 1 {
            let e1 = 0.5 * rng.normal();
            let e2 = 0.5 * rng.normal();
            y[i + 1][0] = 0.4 * y[i][0] + 0.5 * y[i][1] + e1;
            y[i + 1][1] = 0.5 * y[i][0] + 0.4 * y[i][1] + e2;
        }
        let x = from_rows((0..t).map(|i| vec![y[i][0], y[i][1]]).collect());
        let res = compute_gaussian_phi_star(&x, &GaussianPhiStarConfig::default()).unwrap();
        assert!(
            res.phi_star > 0.05,
            "Φ* acoplado deveria ser > 0.05, obtido {}",
            res.phi_star
        );
        // MI positiva: passado e futuro são informacionalmente dependentes
        assert!(res.mutual_information_full > 0.0);
    }

    #[test]
    fn triad_with_isolated_peripheral_finds_the_weak_cut() {
        // Triângulo 1→2→3→1 mais nó periférico isolado (4).
        let t = 3000;
        let mut rng = Lcg(99);
        let mut z = vec![[0.0f64; 4]; t];
        for i in 0..t - 1 {
            z[i + 1][0] = 0.3 * z[i][0] + 0.4 * z[i][2] + 0.5 * rng.normal();
            z[i + 1][1] = 0.3 * z[i][1] + 0.4 * z[i][0] + 0.5 * rng.normal();
            z[i + 1][2] = 0.3 * z[i][2] + 0.4 * z[i][1] + 0.5 * rng.normal();
            z[i + 1][3] = 0.8 * z[i][3] + rng.normal();
        }
        let x = from_rows((0..t).map(|i| z[i].to_vec()).collect());
        let res = compute_gaussian_phi_star(&x, &GaussianPhiStarConfig::default()).unwrap();
        // A MIP deve isolar o nó periférico (índice 3) do laço integrado.
        let isolates_peripheral =
            res.mip.m1_indices.contains(&3) || res.mip.m2_indices.contains(&3);
        assert!(
            isolates_peripheral,
            "MIP deveria isolar o nó periférico; obtido {:?} × {:?}",
            res.mip.m1_indices, res.mip.m2_indices
        );
        assert!(res.var1_stationary);
    }

    #[test]
    fn auto_method_switches_to_spectral_above_threshold() {
        let t = 200;
        let mut rng = Lcg(1234);
        let mut x = DMatrix::<f64>::zeros(t, 12);
        for i in 0..t {
            for j in 0..12 {
                x[(i, j)] = rng.next_f64() - 0.5;
            }
        }
        for i in 0..t - 1 {
            for j in 0..6 {
                x[(i + 1, j)] += 0.4 * x[(i, j)];
            }
            for j in 6..12 {
                x[(i + 1, j)] += 0.2 * x[(i, j)];
            }
        }
        let cfg = GaussianPhiStarConfig {
            max_exact_dim: 10,
            ..Default::default()
        };
        let res = compute_gaussian_phi_star(&x, &cfg).unwrap();
        assert_eq!(res.bisection_method, "spectral_fiedler");
        assert!(res.spectral_lambda_2.unwrap() >= 0.0);
        // D=12: 11 sweep cuts + 12 singletons = 23 candidatos, dos quais 2 colidem
        // (o primeiro e o último sweep reproduzem o singleton do primeiro/último
        // nó da ordenação de Fiedler) → 21 após dedup. Consistente com o fixture
        // D=15 (29→27) e D=27 (53→51).
        assert_eq!(res.partitions_evaluated, 21);
    }

    #[test]
    fn cholesky_logdet_matches_known_determinant() {
        // Covariância diagonal [4, 9] → ln|C| = ln(36)
        let cov = DMatrix::from_row_slice(2, 2, &[4.0, 0.0, 0.0, 9.0]);
        let ld = cholesky_logdet(&cov, 1e-12);
        assert!((ld - 36.0f64.ln()).abs() < 1e-9, "obtido {ld}");
    }

    #[test]
    fn rejects_too_short_series() {
        let x = DMatrix::from_row_slice(2, 3, &[1.0; 6]);
        let err = compute_gaussian_phi_star(&x, &GaussianPhiStarConfig::default())
            .expect_err("deveria rejeitar série curta");
        assert!(err.contains("muito curta"), "mensagem inesperada: {err}");
    }
}

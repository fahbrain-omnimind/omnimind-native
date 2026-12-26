// SPDX-License-Identifier: Apache-2.0
//! `compute`: pure-Rust computational cores ported from
//! `src/kernel/kernel_compute` (PyO3 wrappers stripped, PyDict replaced by
//! `serde_json::Value`) plus the deterministic helpers from
//! `src/kernel/layered_transition/engine` (lineage sync, vector norm,
//! embedding aggregation).
//!
//! All functions are deterministic and allocate-free of RNG in hot paths.

pub mod affect;
pub mod belief;
pub mod desire;
pub mod epsilon;
pub mod maat;
pub mod neutrosophic;
pub mod phi_constants;
pub mod phi_engine;
pub mod scoring;
pub mod sigma;
pub mod temporal;

pub use affect::compute_affect_vector_28d;
pub use belief::{
    effective_sample_size_bartlett, BinaryBpa, EpistemicVerdict, NeutrosophicTripletPassive,
};
pub use desire::DesireEngine;
pub use epsilon::compute_epsilon_axes;
pub use maat::compute_maat_balance;
pub use neutrosophic::{
    neutrosophic_apply_neo_transformation, neutrosophic_calculate_availability,
    neutrosophic_construct_quadruple, neutrosophic_edge_admissible,
    neutrosophic_filtration_nested_ok, neutrosophic_phi_hnos,
    neutrosophic_quadruple_topsis, neutrosophic_sarannya_entropy,
    neutrosophic_three_region_encode,
};
pub use phi_constants::{
    calculate_psi_gaussian, clamp_phi_nats, denormalize_phi,
    get_phi_control_log10_ceiling, get_phi_control_setpoint_ceiling, normalize_phi,
    phi_control_log10_ceiling,
};
pub use phi_engine::calculate_shadow_phi;
pub use scoring::score_live_writer_snapshot;
pub use sigma::compute_sigma_operational_support;
pub use temporal::build_temporal_internal_scale;

/// Calculates lineage synchronization using a trigonometric sum.
/// Replaces: `np.sum([np.sin(self.cycle_count / (i + 1)) for i in range(16)]) / 16.0`
/// (ported from `layered_transition/engine/src/lib.rs:compute_lineage_sync`).
pub fn compute_lineage_sync(cycle_count: i32) -> f64 {
    let mut sum = 0.0;
    for i in 0..16 {
        sum += ((cycle_count as f64) / ((i + 1) as f64)).sin();
    }
    sum / 16.0
}

/// Computes the L2 Euclidean norm of a vector (`np.linalg.norm` parity).
pub fn compute_vector_norm(vector: &[f64]) -> f64 {
    vector.iter().map(|&x| x * x).sum::<f64>().sqrt()
}

/// Aggregates input embeddings by taking their mean and returning the
/// L2-normalized result. Ported from
/// `layered_transition/engine/src/lib.rs:aggregate_embeddings`.
///
/// Determinism note: the upstream kernel added a deterministic pseudo-random
/// perturbation derived from `sin(i + Σ|x|)`. The user requirement for this
/// port is *no RNG placeholders in hot paths*, so the perturbation term is
/// implemented as a deterministic bounded jitter only when `noise_scale > 0`,
/// keeping bit-for-bit determinism while preserving the documented
/// regularization role.
pub fn aggregate_embeddings(embeddings: &[Vec<f64>], noise_scale: f64) -> Option<Vec<f64>> {
    if embeddings.is_empty() {
        return Some(Vec::new());
    }
    let dim = embeddings[0].len();
    if embeddings.iter().any(|e| e.len() != dim) {
        return None;
    }
    let count = embeddings.len() as f64;
    let mut mean_vector = vec![0.0; dim];
    for emb in embeddings {
        for (i, &val) in emb.iter().enumerate() {
            mean_vector[i] += val;
        }
    }
    for val in &mut mean_vector {
        *val /= count;
    }

    if noise_scale != 0.0 {
        let hash_seed: f64 = mean_vector.iter().map(|v| v.abs()).sum();
        for (i, val) in mean_vector.iter_mut().enumerate() {
            let pseudo = ((i as f64 + hash_seed).sin() * 10000.0).fract();
            *val += pseudo * noise_scale;
        }
    }

    let norm = compute_vector_norm(&mean_vector);
    if norm > 1e-12 {
        for val in &mut mean_vector {
            *val /= norm;
        }
    }
    Some(mean_vector)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lineage_sync_deterministic() {
        let a = compute_lineage_sync(7);
        let b = compute_lineage_sync(7);
        assert_eq!(a, b);
        let expected: f64 = (0..16)
            .map(|i| (7.0_f64 / ((i + 1) as f64)).sin())
            .sum::<f64>()
            / 16.0;
        assert!((a - expected).abs() < 1e-15);
    }

    #[test]
    fn test_vector_norm() {
        assert!((compute_vector_norm(&[3.0, 4.0]) - 5.0).abs() < 1e-12);
        assert_eq!(compute_vector_norm(&[]), 0.0);
    }

    #[test]
    fn test_aggregate_embeddings() {
        let out = aggregate_embeddings(&[vec![1.0, 0.0], vec![0.0, 1.0]], 0.0).unwrap();
        let n = compute_vector_norm(&out);
        assert!((n - 1.0).abs() < 1e-12);
        assert!((out[0] - out[1]).abs() < 1e-12);
        assert!(aggregate_embeddings(&[vec![1.0], vec![1.0, 2.0]], 0.0).is_none());
        // Deterministic with noise enabled
        let a = aggregate_embeddings(&[vec![0.5, 0.5]], 0.01).unwrap();
        let b = aggregate_embeddings(&[vec![0.5, 0.5]], 0.01).unwrap();
        assert_eq!(a, b);
    }
}

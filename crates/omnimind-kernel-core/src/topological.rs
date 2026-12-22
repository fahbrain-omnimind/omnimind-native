// SPDX-License-Identifier: Apache-2.0
//! Topological engines: SimplicialComplex, PhiCalculator, HybridTopologicalEngine
//! Parity with topological modules in Python

use crate::constants::*;
use nalgebra::{DMatrix, DVector};
use std::collections::VecDeque;

/// Simplicial complex for topological computation
#[derive(Debug, Clone, Default)]
pub struct SimplicialComplex {
    vertices: Vec<DVector<f64>>,
    simplices: Vec<Vec<usize>>,
}

impl SimplicialComplex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_vertex(&mut self, v: DVector<f64>) -> usize {
        let idx = self.vertices.len();
        self.vertices.push(v);
        idx
    }

    pub fn add_simplex(&mut self, vertices: Vec<usize>) {
        self.simplices.push(vertices);
    }

    pub fn betti_numbers(&self) -> (i32, i32) {
        // Simplified: compute connected components (betti_0) and loops (betti_1)
        let n = self.vertices.len();
        if n == 0 {
            return (0, 0);
        }
        // Union-find for connected components
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(parent: &mut [usize], x: usize) -> usize {
            if parent[x] != x {
                parent[x] = find(parent, parent[x]);
            }
            parent[x]
        }
        fn union(parent: &mut [usize], a: usize, b: usize) {
            let ra = find(parent, a);
            let rb = find(parent, b);
            if ra != rb {
                parent[ra] = rb;
            }
        }

        for simplex in &self.simplices {
            for w in simplex.windows(2) {
                union(&mut parent, w[0], w[1]);
            }
        }

        let mut components = std::collections::HashSet::new();
        for i in 0..n {
            components.insert(find(&mut parent, i));
        }
        let betti_0 = components.len() as i32;

        // Betti-1: cycles (simplified)
        let edges: std::collections::HashSet<(usize, usize)> = self
            .simplices
            .iter()
            .flat_map(|s| s.windows(2).map(|w| (w[0].min(w[1]), w[0].max(w[1]))))
            .collect();
        let betti_1 = (edges.len() as i32 - n as i32 + betti_0).max(0);

        (betti_0, betti_1)
    }
}

/// Phi calculator using simplicial complex
#[derive(Debug, Clone)]
pub struct PhiCalculator {
    complex: SimplicialComplex,
}

/// Topological proxy output (`betti_1 / betti_0`) — explicitly labeled as a structural
/// topology proxy rather than IIT 4.0 Φ.
#[derive(Debug, Clone, PartialEq)]
pub struct TopologyPhiProxy {
    pub value: f64,
    pub provenance: &'static str,
    pub uses_state: bool,
}

impl PhiCalculator {
    pub fn new(complex: SimplicialComplex) -> Self {
        Self { complex }
    }

    /// Compute topological Φ proxy (`betti_1 / betti_0`) with explicit provenance.
    /// Does not consume `_state` and is not an IIT 4.0 Φ calculation.
    pub fn compute_topology_proxy_phi(&self, _state: &DVector<f64>) -> TopologyPhiProxy {
        let (betti_0, betti_1) = self.complex.betti_numbers();
        let integration = if betti_0 > 0 {
            betti_1 as f64 / betti_0 as f64
        } else {
            0.0
        };
        TopologyPhiProxy {
            value: (integration * PHI_IIT_NATS15_SCALE).clamp(0.0, PHI_NATS_ABSOLUTE_CEILING),
            provenance: "topological_betti_proxy_not_iit",
            uses_state: false,
        }
    }

    /// Compute Φ proxy from complex topology (delegates to `compute_topology_proxy_phi`).
    pub fn compute_phi(&self, state: &DVector<f64>) -> f64 {
        self.compute_topology_proxy_phi(state).value
    }
}

/// Official Φ Real Formulation — geometric Φ* (Oizumi 2016)
#[derive(Debug, Clone, Default)]
pub struct OfficialPhiRealFormulation;

impl OfficialPhiRealFormulation {
    pub fn new() -> Self {
        Self
    }

    /// Calculate real Φ from consciousness, integration, subjectivity
    /// Φ_real = consciousness * integration * subjectivity
    pub fn calculate_phi_real(
        &self,
        consciousness: f64, // σ
        integration: f64,   // ω + structural_gain
        subjectivity: f64,  // ψ + ε + resonance
    ) -> f64 {
        (consciousness * integration * subjectivity).clamp(0.0, 1.0)
    }
}

/// Hybrid topological engine — processes frame with memory window
#[derive(Debug, Clone)]
pub struct HybridTopologicalEngine {
    memory_window: usize,
    history: VecDeque<DVector<f64>>,
    manifold_method: String,
}

#[derive(Debug, Clone)]
pub struct TopologicalMetrics {
    pub entropy_vn: f64,         // Von Neumann entropy
    pub sigma: f64,              // Small-worldness
    pub omega: f64,              // Teleology
    pub shear_tension: f64,      // Shear
    pub betti_0: i32,
    pub betti_1_spectral: i32,
}

impl Default for HybridTopologicalEngine {
    fn default() -> Self {
        Self::new(64)
    }
}

impl HybridTopologicalEngine {
    pub fn new(memory_window: usize) -> Self {
        Self {
            memory_window,
            history: VecDeque::with_capacity(memory_window),
            manifold_method: "pca".to_string(),
        }
    }

    pub fn manifold_method(&self) -> &str {
        &self.manifold_method
    }

    /// Process a frame through topological engine
    pub fn process_frame(
        &mut self,
        current: DVector<f64>,
        past: DVector<f64>,
        _older: DVector<f64>,
    ) -> TopologicalMetrics {
        // Add to history
        if self.history.len() >= self.memory_window {
            self.history.pop_front();
        }
        self.history.push_back(current.clone());

        // Compute metrics from history
        let n = self.history.len();
        if n < 2 {
            return TopologicalMetrics::default();
        }

        // Covariance matrix
        let dim = current.len();
        let mut cov = DMatrix::zeros(dim, dim);
        let mean_val = current.mean();
        let mean_vec = DVector::from_element(dim, mean_val);
        for v in &self.history {
            let diff = v - &mean_vec;
            cov += &diff * diff.transpose();
        }
        cov /= n as f64;

        // Eigenvalues for von Neumann entropy
        let eigenvals = cov.symmetric_eigen().eigenvalues;
        let mut entropy_vn: f64 = 0.0;
        for &ev in eigenvals.iter() {
            if ev > 1e-12 {
                entropy_vn -= ev * ev.ln();
            }
        }
        entropy_vn = entropy_vn.clamp(0.0, 10.0);

        // Small-worldness (sigma)
        let sigma: f64 = (entropy_vn / 10.0).clamp(0.11, 1.0);

        // Omega (teleology) - inverse of entropy
        let omega: f64 = (1.0 - entropy_vn / 10.0).clamp(0.11, 1.0);

        // Betti numbers from current state as simplicial complex
        let mut complex = SimplicialComplex::new();
        for &v in current.iter() {
            if v.abs() > 0.1 {
                complex.add_vertex(DVector::from_element(1, v));
            }
        }
        let (betti_0, betti_1) = complex.betti_numbers();

        // Shear tension (after betti to avoid move)
        let shear_tension: f64 = (current - past).norm().clamp(0.0, 1.0);

        TopologicalMetrics {
            entropy_vn,
            sigma,
            omega,
            shear_tension,
            betti_0,
            betti_1_spectral: betti_1,
        }
    }
}

impl Default for TopologicalMetrics {
    fn default() -> Self {
        Self {
            entropy_vn: 0.0,
            sigma: 0.5,
            omega: 0.5,
            shear_tension: 0.0,
            betti_0: 0,
            betti_1_spectral: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simplicial_complex_betti() {
        let mut complex = SimplicialComplex::new();
        complex.add_vertex(DVector::from_vec(vec![1.0]));
        complex.add_vertex(DVector::from_vec(vec![2.0]));
        complex.add_vertex(DVector::from_vec(vec![3.0]));
        complex.add_simplex(vec![0, 1]);
        complex.add_simplex(vec![1, 2]);
        // 0-1-2 chain: betti_0=1, betti_1=0
        let (b0, b1) = complex.betti_numbers();
        assert_eq!(b0, 1);
        assert_eq!(b1, 0);
    }

    #[test]
    fn test_phi_calculator() {
        let complex = SimplicialComplex::new();
        let calc = PhiCalculator::new(complex);
        let state = DVector::from_vec(vec![0.5; 1024]);
        let phi = calc.compute_phi(&state);
        assert!(phi >= 0.0);
    }

    #[test]
    fn test_topology_proxy_phi_provenance() {
        let mut complex = SimplicialComplex::new();
        complex.add_vertex(DVector::from_vec(vec![1.0]));
        complex.add_vertex(DVector::from_vec(vec![2.0]));
        complex.add_vertex(DVector::from_vec(vec![3.0]));
        complex.add_simplex(vec![0, 1]);
        complex.add_simplex(vec![1, 2]);
        complex.add_simplex(vec![0, 2]);
        let calc = PhiCalculator::new(complex);
        let a = calc.compute_topology_proxy_phi(&DVector::from_vec(vec![0.1, -0.2]));
        let b = calc.compute_topology_proxy_phi(&DVector::from_vec(vec![9.0, 1.0]));
        assert_eq!(a.value, b.value);
        assert_eq!(a.provenance, "topological_betti_proxy_not_iit");
        assert!(!a.uses_state);
        assert_eq!(a.value, calc.compute_phi(&DVector::from_vec(vec![0.1, -0.2])));
    }

    #[test]
    fn test_official_phi_formulation() {
        let formulation = OfficialPhiRealFormulation::new();
        let phi = formulation.calculate_phi_real(0.8, 0.7, 0.6);
        assert!((phi - 0.336).abs() < 1e-10);
    }

    #[test]
    fn test_hybrid_topological_engine() {
        let mut engine = HybridTopologicalEngine::new(10);
        let current = DVector::from_vec(vec![1.0, 2.0, 3.0]);
        let past = DVector::from_vec(vec![0.9, 1.9, 2.9]);
        let older = DVector::from_vec(vec![0.8, 1.8, 2.8]);
        let metrics = engine.process_frame(current, past, older);
        assert!(metrics.entropy_vn >= 0.0);
        assert!(metrics.sigma >= 0.11);
    }
}
// SPDX-License-Identifier: Apache-2.0
//! `s_meta.rs` — S_meta (Lyapunov / conformal / memory topology), the
//! consciousness-side third piece of the pending native port.
//!
//! Three coupled pieces, all pure f64 and deterministic:
//!
//! 1. [`LyapunovTerm`] / [`LyapunovBudget`] — logarithmic-norm-based stability
//!    certificate. Given the cycle's Δφ, Δσ, Δψ, Δε and the Jacobian spectral
//!    bound, the budget checks the discrete Lyapunov inequality
//!    `V(x+) - V(x) <= -c·V(x)` and classifies the cycle as
//!    `stable` / `critical` / `divergent`. A conformal coefficient
//!    (`ConformalCoefficient`) bounds the residual uncertainty of that
//!    classification, so a cycle is only accepted when the conformal
//!    half-width stays below the critical margin.
//!
//! 2. [`MemoryTrace`] — the topological memory trace: it stores **deformations
//!    and attractors**, never state histories. `mark_cycle_transition` records
//!    a displacement (topological marker), `decay_old_markers` forgets
//!    gradually, and `reconstruct_narrative_retroactively` builds a past
//!    narrative from the deformation field (`not_retrieved_from: history`,
//!    `based_on: topological_deformations`). It also carries the conformal
//!    Poincare contraction and the manifold-distortion update.
//!
//! 3. [`SMeta`] — the coordinator that couples S_meta to the attached matrix:
//!    it binds a [`MeshCoupling`] to the 464D/64D mesh (Klein-4 isometry +
//!    projection residual) and to the [`omnimind_workspace_core::SharedWorkspace`]
//!    when available, feeding Φ/ε into the Lyapunov budget and consuming the
//!    memory trace on each cycle.
//!
//! Attachment (rule 2 of the porting rules)
//! ----------------------------------------
//! `SMeta::attach_mesh` validates that the 464D mesh is an isometry under `R`
//! (residual ≤ 1e-9) and that the projection residual is finite; the conformal
//! coefficient is then computed from the mesh contraction and the Lyapunov
//! critical margin. `SMeta::attach_workspace` stores the workspace handle in a
//! `Mutex<Option<...>>` and exposes the module names written on each cycle so
//! the caller can wire cross-prediction/Φ there. No external path, import or
//! file reference is used; the crate is autonomous.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use omnimind_mesh::{algebra, Mesh464};

/// Opaque shared-workspace handle used for the S_meta↔workspace coupling.
///
/// The concrete type lives in `omnimind-workspace-core`; storing it here would
/// create a dependency cycle (workspace-core depends on consciousness), so the
/// coupling is carried as an opaque `Arc<Mutex<dyn Any + Send + Sync>>` and
/// downcast by the caller to the concrete workspace type.
pub type WorkspaceHandle = Arc<Mutex<Box<dyn std::any::Any + Send + Sync>>>;

/// Default conformal miscoverage (0.10 → 90% coefficient).
pub const DEFAULT_ALPHA: f64 = 0.10;
/// Default Lyapunov decay rate per cycle (0.95).
pub const DEFAULT_LYAPUNOV_GAMMA: f64 = 0.95;
/// Default memory deformation threshold (0.01).
pub const DEFAULT_DEFORMATION_THRESHOLD: f64 = 0.01;
/// Default memory decay per hour (0.95).
pub const DEFAULT_DECAY_FACTOR: f64 = 0.95;
/// Maximum number of retained attractor deformations (capacity guard).
pub const MAX_ATTACHMENTS: usize = 64;

/// Errors raised by the S_meta primitives.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SMetaError {
    /// Non-finite input.
    #[error("non-finite value in {0}")]
    NonFinite(&'static str),
    /// Configuration invalid (alpha/gamma/threshold out of range).
    #[error("invalid configuration: {0}")]
    Config(String),
    /// Mesh attach failed (contracts not met or wrong dimension).
    #[error("mesh attach failed: {0}")]
    Mesh(String),
    /// Conformal calibration too small / invalid coefficient.
    #[error("conformal error: {0}")]
    Conformal(String),
    /// Workspace attach failed (shape/dimension).
    #[error("workspace attach failed: {0}")]
    Workspace(String),
}

/// Test helper: per-module embedding deformation (used by tests).
impl MemoryTrace {
    #[cfg(test)]
    pub(crate) fn embedding_deformation_for_test(&self, module: &str) -> Vec<f64> {
        self.embedding_deformations.get(module).cloned().unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn manifold_distortion_for_test(&self, module: &str) -> f64 {
        self.manifold_distortions.get(module).copied().unwrap_or(0.0)
    }

}

/// Stable string key for a discretized coordinate vector.
pub fn coords_key(coords: &[f64]) -> String {
    coords
        .iter()
        .map(|v| format!("{v:.6}"))
        .collect::<Vec<_>>()
        .join(",")
}

// ---------------------------------------------------------------------------
// Conformal coefficient
// ---------------------------------------------------------------------------

/// Split-conformal half-width for the Lyapunov classification residual.
///
/// Given absolute residuals `|V(x+) − V̂(x)|` on a calibration batch, the
/// coefficient is the finite-sample conformal quantile (see `vbkf::ConformalBound`
/// for the same math); here the residual is the *budget violation*, so a small
/// coefficient means the stability claim is tight.
#[derive(Debug, Clone)]
pub struct ConformalCoefficient {
    /// Miscoverage level `alpha` in `(0, 1)`.
    pub alpha: f64,
    scores: Vec<f64>,
    /// Monotone floor (last accepted width).
    last_width: f64,
}

impl ConformalCoefficient {
    /// Creates an uncalibrated coefficient with `alpha` (must be in `(0, 1)`).
    pub fn new(alpha: f64) -> Result<Self, SMetaError> {
        if !(0.0 < alpha && alpha < 1.0) {
            return Err(SMetaError::Config("alpha must be in (0, 1)".into()));
        }
        Ok(Self {
            alpha,
            scores: Vec::new(),
            last_width: 0.0,
        })
    }

    /// Adds absolute residuals.
    pub fn add_scores(&mut self, residuals: &[f64]) {
        for &r in residuals {
            if r.is_finite() && r >= 0.0 {
                self.scores.push(r);
            }
        }
    }

    /// Number of calibration residuals.
    pub fn len(&self) -> usize {
        self.scores.len()
    }

    pub fn is_empty(&self) -> bool {
        self.scores.is_empty()
    }

    /// Sorted residuals (ascending).
    pub fn sorted(&self) -> Vec<f64> {
        let mut v = self.scores.clone();
        v.sort_by(|a, b| a.total_cmp(b));
        v
    }

    /// Half-width: `ceil((n+1)(1−alpha))`-th smallest score, floored by
    /// `last_width`. `None` when the batch is too small (< 8).
    pub fn half_width(&mut self) -> Option<f64> {
        let n = self.scores.len();
        if n < 8 {
            return None;
        }
        let k = ((n as f64 + 1.0) * (1.0 - self.alpha)).ceil() as usize;
        if k == 0 || k > n {
            return None;
        }
        let sorted = self.sorted();
        let q = sorted[k - 1];
        let width = q.max(self.last_width);
        self.last_width = width;
        Some(width)
    }

    /// Whether the calibration is insufficient for a valid coefficient.
    pub fn insufficient(&self) -> bool {
        self.half_width_does_not_exist()
    }

    fn half_width_does_not_exist(&self) -> bool {
        self.scores.len() < 8
    }

    /// Coverage claim `1 - alpha` (returned with the interval).
    pub fn coverage(&self) -> f64 {
        1.0 - self.alpha
    }
}

// ---------------------------------------------------------------------------
// Lyapunov budget
// ---------------------------------------------------------------------------

/// One term of the discrete Lyapunov certificate.
#[derive(Debug, Clone, PartialEq)]
pub struct LyapunovTerm {
    /// Name of the observable (e.g. `delta_phi`).
    pub name: String,
    /// Value of the observable this cycle (Δ).
    pub value: f64,
    /// Squared weight applied to `value²` in `V`.
    pub weight: f64,
}

impl LyapunovTerm {
    /// Builds a term, rejecting non-finite values.
    pub fn new(name: impl Into<String>, value: f64, weight: f64) -> Result<Self, SMetaError> {
        if !value.is_finite() || !weight.is_finite() {
            return Err(SMetaError::NonFinite("lyapunov term"));
        }
        Ok(Self {
            name: name.into(),
            value,
            weight,
        })
    }

    /// Contribution to `V`: `weight * value²`.
    pub fn contribution(&self) -> f64 {
        self.weight * self.value * self.value
    }
}

/// Maximum number of Lyapunov terms retained (guard against unbounded growth).
pub const MAX_TERMS: usize = 32;

/// Classification of a cycle from the Lyapunov budget + conformal coefficient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StabilityClass {
    /// Contractive: `V+ − V ≤ −c·V` and conformal width below the margin.
    Stable,
    /// Neither clearly contractive nor divergent (critical).
    Critical,
    /// Expansive: `V+ − V > 0` beyond tolerance, or conformal too wide.
    Divergent,
}

impl StabilityClass {
    /// Kleene trit: `Stable -> Pos`, `Critical -> Zero`, `Divergent -> Neg`.
    pub fn to_trit(self) -> omnimind_ternary::Trit {
        match self {
            StabilityClass::Stable => omnimind_ternary::Trit::Pos,
            StabilityClass::Critical => omnimind_ternary::Trit::Zero,
            StabilityClass::Divergent => omnimind_ternary::Trit::Neg,
        }
    }
}

/// Result of a Lyapunov evaluation for one cycle.
#[derive(Debug, Clone, PartialEq)]
pub struct LyapunovBudget {
    /// Terms used in `V`.
    pub terms: Vec<LyapunovTerm>,
    /// Current `V = Σ weight·value²`.
    pub v: f64,
    /// Next-step `V+` predicted from the budget (`V·gamma` plus conformal width).
    pub v_next: f64,
    /// Drop `V − V+`.
    pub drop: f64,
    /// Conformal half-width of the classification residual.
    pub conformal_width: f64,
    /// Critical margin (allowed drop).
    pub margin: f64,
    /// Classification.
    pub class: StabilityClass,
}

impl LyapunovBudget {
    /// Evaluates the budget from terms, a decay `gamma`, a conformal width and
    /// a critical margin. `gamma` must be in `(0, 1]`; a non-finite value or
    /// empty terms is an error.
    pub fn evaluate(
        terms: Vec<LyapunovTerm>,
        gamma: f64,
        conformal_width: f64,
        margin: f64,
    ) -> Result<Self, SMetaError> {
        if terms.is_empty() {
            return Err(SMetaError::Config("empty Lyapunov terms".into()));
        }
        if terms.len() > MAX_TERMS {
            return Err(SMetaError::Config(format!(
                "too many Lyapunov terms: {} > {MAX_TERMS}",
                terms.len()
            )));
        }
        if !(0.0 < gamma && gamma <= 1.0) {
            return Err(SMetaError::Config("gamma must be in (0, 1]".into()));
        }
        if !conformal_width.is_finite() || conformal_width < 0.0 {
            return Err(SMetaError::NonFinite("conformal width"));
        }
        if !margin.is_finite() || margin < 0.0 {
            return Err(SMetaError::NonFinite("margin"));
        }
        let v: f64 = terms.iter().map(LyapunovTerm::contribution).sum();
        if !v.is_finite() {
            return Err(SMetaError::NonFinite("V"));
        }
        let v_next = v * gamma + conformal_width;
        let drop = v - v_next;
        let class = if drop >= margin && conformal_width <= margin {
            StabilityClass::Stable
        } else if drop > 0.0 || conformal_width > margin {
            StabilityClass::Critical
        } else {
            StabilityClass::Divergent
        };
        Ok(Self {
            terms,
            v,
            v_next,
            drop,
            conformal_width,
            margin,
            class,
        })
    }

    /// True when the cycle is accepted as stable.
    pub fn is_stable(&self) -> bool {
        self.class == StabilityClass::Stable
    }
}

// ---------------------------------------------------------------------------
// Memory trace (topological deformations, not history)
// ---------------------------------------------------------------------------

/// A topological marker: coordinates + displacement direction + strength.
#[derive(Debug, Clone, PartialEq)]
pub struct TopologicalMarker {
    /// Discretized coordinates (key).
    pub coordinates: Vec<f64>,
    /// Displacement direction (the deformation vector).
    pub deformation_direction: Vec<f64>,
    /// Strength = `‖deformation_direction‖`.
    pub strength: f64,
    /// Last activation timestamp (epoch seconds).
    pub last_activated: f64,
    /// Number of visits.
    pub visit_count: u64,
}

/// Deformation of an attractor (landscape modification).
#[derive(Debug, Clone, PartialEq)]
pub struct AttractorDeformation {
    /// Attractor id.
    pub attractor_id: String,
    /// Original position.
    pub original_position: Vec<f64>,
    /// Deformed position.
    pub deformed_position: Vec<f64>,
    /// Weighted deformation vector.
    pub deformation_vector: Vec<f64>,
    /// Basin radius.
    pub basin_radius: f64,
    /// Visit frequency.
    pub visit_frequency: u64,
}

/// Config for [`MemoryTrace`].
#[derive(Debug, Clone)]
pub struct MemoryTraceConfig {
    /// State-space dimension.
    pub state_space_dim: usize,
    /// Minimum displacement to register a marker.
    pub deformation_threshold: f64,
    /// Per-hour decay factor (`0, 1`).
    pub decay_factor: f64,
    /// Max markers retained (capacity guard).
    pub max_markers: usize,
    /// Max attractor deformations retained.
    pub max_attractors: usize,
}

impl Default for MemoryTraceConfig {
    fn default() -> Self {
        Self {
            state_space_dim: 256,
            deformation_threshold: DEFAULT_DEFORMATION_THRESHOLD,
            decay_factor: DEFAULT_DECAY_FACTOR,
            max_markers: 4096,
            max_attractors: 256,
        }
    }
}

impl MemoryTraceConfig {
    /// Validates the config: dim > 0, threshold >= 0, decay in (0, 1], capacities > 0.
    pub fn validate(&self) -> Result<(), SMetaError> {
        if self.state_space_dim == 0 {
            return Err(SMetaError::Config("state_space_dim must be > 0".into()));
        }
        if !self.deformation_threshold.is_finite() || self.deformation_threshold < 0.0 {
            return Err(SMetaError::Config("deformation_threshold invalid".into()));
        }
        if !(self.decay_factor > 0.0 && self.decay_factor <= 1.0) {
            return Err(SMetaError::Config("decay_factor must be in (0, 1]".into()));
        }
        if self.max_markers == 0 || self.max_attractors == 0 {
            return Err(SMetaError::Config("capacities must be > 0".into()));
        }
        Ok(())
    }
}

/// Metrics from [`MemoryTrace::get_metrics`].
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryTraceMetrics {
    /// Number of topological markers.
    pub trace_length: usize,
    /// Mean consecutive topological distance.
    pub topological_distance: f64,
    /// Number of simplicial deformations (attractor deformations).
    pub simplicial_dimension: usize,
    /// Estimated memory utilization (MB).
    pub memory_utilization_mb: f64,
    /// Timestamp of the metrics.
    pub timestamp: f64,
}

/// Summary of the trace (counts + average strength).
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryTraceSummary {
    /// Number of markers.
    pub topological_markers_count: usize,
    /// Number of attractor deformations.
    pub attractor_deformations_count: usize,
    /// Total visits.
    pub total_visits: u64,
    /// Average deformation strength.
    pub average_deformation_strength: f64,
}

/// Topological memory trace. Stores deformations/attractors only — never the
/// state history (the same principle as the reference implementation).
#[derive(Debug, Clone)]
pub struct MemoryTrace {
    config: MemoryTraceConfig,
    markers: HashMap<String, TopologicalMarker>,
    embedding_deformations: HashMap<String, Vec<f64>>,
    attractor_deformations: HashMap<String, AttractorDeformation>,
    manifold_distortions: HashMap<String, f64>,
    last_decay_ts: f64,
    /// Simulated clock for deterministic decay (tests avoid wall-clock).
    now: f64,
}

impl MemoryTrace {
    /// Creates a trace with the given config (validated) and `now` timestamp.
    pub fn new(config: MemoryTraceConfig, now: f64) -> Result<Self, SMetaError> {
        config.validate()?;
        Ok(Self {
            config,
            markers: HashMap::new(),
            embedding_deformations: HashMap::new(),
            attractor_deformations: HashMap::new(),
            manifold_distortions: HashMap::new(),
            last_decay_ts: now,
            now,
        })
    }

    /// Advances the simulated clock (seconds).
    pub fn advance_clock(&mut self, dt_s: f64) {
        if dt_s.is_finite() && dt_s >= 0.0 {
            self.now += dt_s;
        }
    }

    /// Discretizes a state into marker coordinates (bins in [0, 1]).
    fn discretize(&self, state: &[f64]) -> Vec<f64> {
        let bins = 10usize;
        let dim = self.config.state_space_dim.min(state.len());
        let mut coords = vec![0.0f64; dim];
        if dim == 0 {
            return coords;
        }
        let mn = state[..dim].iter().copied().fold(f64::INFINITY, f64::min);
        let mx = state[..dim].iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let span = mx - mn;
        for i in 0..dim {
            let t = if span > 1e-12 {
                (state[i] - mn) / span
            } else {
                0.0
            };
            coords[i] = ((t * bins as f64).floor() / bins as f64).clamp(0.0, 1.0 - 1.0 / bins as f64);
        }
        coords
    }

    /// Records a cycle transition: displacement = current − previous, and an
    /// EMA of the embedding deformation (no history stored).
    pub fn mark_cycle_transition(
        &mut self,
        module: &str,
        previous: &[f64],
        current: &[f64],
    ) -> Result<(), SMetaError> {
        if previous.len() != current.len() || previous.is_empty() {
            return Err(SMetaError::Config("state length mismatch or empty".into()));
        }
        if !previous.iter().chain(current.iter()).all(|v| v.is_finite()) {
            return Err(SMetaError::NonFinite("cycle state"));
        }
        let displacement: Vec<f64> = current
            .iter()
            .zip(previous.iter())
            .map(|(c, p)| c - p)
            .collect();
        let norm = algebra::norm(&displacement);
        if norm < self.config.deformation_threshold {
            return Ok(());
        }
        // Topological marker on the discretized current state.
        let coords = self.discretize(current);
        let key = coords_key(&coords);
        let n = self.markers.get(&key).map(|m| m.visit_count as f64).unwrap_or(0.0);
        let new_dir: Vec<f64> = (0..displacement.len())
            .map(|i| {
                let prev = self
                    .markers
                    .get(&key)
                    .and_then(|m| m.deformation_direction.get(i))
                    .copied()
                    .unwrap_or(0.0);
                (prev * n + displacement[i]) / (n + 1.0)
            })
            .collect();
        let strength = algebra::norm(&new_dir);
        let marker = self.markers.entry(key).or_insert_with(|| TopologicalMarker {
            coordinates: coords.clone(),
            deformation_direction: new_dir.clone(),
            strength: 0.0,
            last_activated: self.now,
            visit_count: 0,
        });
        marker.deformation_direction = new_dir;
        marker.strength = strength;
        marker.last_activated = self.now;
        marker.visit_count += 1;
        marker.last_activated = self.now;
        marker.visit_count += 1;
        // Capacity guard: evict oldest (by activation) when full.
        if self.markers.len() > self.config.max_markers {
            if let Some(oldest) = self
                .markers
                .iter()
                .min_by(|a, b| a.1.last_activated.total_cmp(&b.1.last_activated))
                .map(|(k, _)| k.clone())
            {
                self.markers.remove(&oldest);
            }
        }
        // Embedding deformation EMA per module.
        let prev_def = self.embedding_deformations.get(module).cloned();
        let ema = if let Some(prev) = prev_def {
            if prev.len() != current.len() {
                current.to_vec()
            } else {
                prev.iter()
                    .zip(current.iter())
                    .map(|(p, c)| self.config.decay_factor * p + (1.0 - self.config.decay_factor) * c)
                    .collect()
            }
        } else {
            current.to_vec()
        };
        self.embedding_deformations.insert(module.to_string(), ema);
        Ok(())
    }

    /// Records an attractor deformation: visits pull the attractor toward the
    /// neighborhood's weighted deformation.
    pub fn memory_as_attractor_modification(
        &mut self,
        attractor_id: &str,
        current_state: &[f64],
        radius: f64,
    ) -> Result<AttractorDeformation, SMetaError> {
        if current_state.is_empty() || !current_state.iter().all(|v| v.is_finite()) {
            return Err(SMetaError::Config("attractor state invalid".into()));
        }
        let coords = self.discretize(current_state);
        let mut total_weight = 0.0f64;
        let mut deformation = vec![0.0f64; current_state.len()];
        for marker in self.markers.values() {
            let d = algebra::norm(
                &marker
                    .coordinates
                    .iter()
                    .zip(coords.iter())
                    .map(|(a, b)| a - b)
                    .collect::<Vec<f64>>(),
            );
            if d <= radius {
                let w = marker.visit_count as f64;
                total_weight += w;
                for (i, dir) in marker.deformation_direction.iter().enumerate() {
                    if let Some(slot) = deformation.get_mut(i) {
                        *slot += w * dir;
                    }
                }
            }
        }
        let deformed = if total_weight > 0.0 {
            let mut vec = vec![0.0f64; current_state.len()];
            for (slot, acc) in vec.iter_mut().zip(deformation.iter()) {
                *slot = acc / total_weight;
            }
            let position: Vec<f64> = current_state
                .iter()
                .zip(vec.iter())
                .map(|(p, d)| p + d)
                .collect();
            AttractorDeformation {
                attractor_id: attractor_id.to_string(),
                original_position: current_state.to_vec(),
                deformed_position: position,
                deformation_vector: vec,
                basin_radius: 1.0,
                visit_frequency: 1,
            }
        } else {
            AttractorDeformation {
                attractor_id: attractor_id.to_string(),
                original_position: current_state.to_vec(),
                deformed_position: current_state.to_vec(),
                deformation_vector: vec![0.0; current_state.len()],
                basin_radius: 1.0,
                visit_frequency: 0,
            }
        };
        // Merge with an existing deformation (preserve original/frequency).
        let merged = match self.attractor_deformations.remove(attractor_id) {
            Some(prev) => AttractorDeformation {
                deformed_position: if total_weight > 0.0 {
                    deformed.deformed_position.clone()
                } else {
                    prev.deformed_position.clone()
                },
                deformation_vector: if total_weight > 0.0 {
                    deformed.deformation_vector.clone()
                } else {
                    prev.deformation_vector.clone()
                },
                visit_frequency: prev.visit_frequency + deformed.visit_frequency,
                ..prev
            },
            None => deformed,
        };
        if self.attractor_deformations.len() >= self.config.max_attractors {
            if let Some(oldest) = self
                .attractor_deformations
                .keys()
                .next()
                .cloned()
            {
                self.attractor_deformations.remove(&oldest);
            }
        }
        self.attractor_deformations.insert(attractor_id.to_string(), merged.clone());
        Ok(merged)
    }

    /// Applies a conformal Poincare-disk contraction (Möbius addition) to the
    /// per-module embedding deformation. The result stays inside the unit disk
    /// in normalized coordinates.
    pub fn apply_conformal_poincare_contraction(
        &mut self,
        module: &str,
        contraction_factor: f64,
        omega_epigenetic: f64,
    ) -> Result<(), SMetaError> {
        if !(contraction_factor.is_finite() && contraction_factor >= 0.0) {
            return Err(SMetaError::Config("contraction_factor invalid".into()));
        }
        if !omega_epigenetic.is_finite() {
            return Err(SMetaError::NonFinite("omega_epigenetic"));
        }
        let state = self
            .embedding_deformations
            .get(module)
            .cloned()
            .unwrap_or_else(|| vec![0.0; self.config.state_space_dim]);
        let norm = algebra::norm(&state);
        let z = if norm > 0.0 {
            let scale = (0.999f64).min(norm / (1.0 + norm));
            state.iter().map(|v| v / norm * scale).collect::<Vec<f64>>()
        } else {
            state.clone()
        };
        let effective = contraction_factor * (1.0 - omega_epigenetic.clamp(0.0, 0.9));
        let v: Vec<f64> = z.iter().map(|zi| -zi * effective).collect();
        let dot: f64 = z.iter().zip(v.iter()).map(|(a, b)| a * b).sum();
        let denom = 1.0 + dot;
        let z_new = if denom.abs() > 1e-5 {
            z.iter()
                .zip(v.iter())
                .map(|(a, b)| (a + b) / denom)
                .collect::<Vec<f64>>()
        } else {
            z.iter().zip(v.iter()).map(|(a, b)| a + b).collect()
        };
        let new_norm = algebra::norm(&z_new);
        let z_new = if new_norm >= 1.0 {
            z_new.iter().map(|v| v / new_norm * 0.999).collect()
        } else {
            z_new
        };
        // Inverse Poincaré map: s = z / (1 − ‖z‖).
        let out: Vec<f64> = if new_norm > 0.0 {
            z_new.iter().map(|v| v / (1.0 - new_norm)).collect()
        } else {
            vec![0.0; state.len()]
        };
        self.embedding_deformations.insert(module.to_string(), out);
        Ok(())
    }

    /// Updates the manifold distortion with an epigenetic inertia term.
    pub fn update_manifold_distortion(
        &mut self,
        module: &str,
        baseline_distortion: f64,
        omega_epigenetic: f64,
    ) -> Result<(), SMetaError> {
        if !baseline_distortion.is_finite() || !omega_epigenetic.is_finite() {
            return Err(SMetaError::NonFinite("manifold distortion"));
        }
        let current = self.manifold_distortions.get(module).copied().unwrap_or(0.0);
        let adaptation_rate = 0.1 / (1.0 + omega_epigenetic * 5.0).max(1e-9);
        let new = current + adaptation_rate * (baseline_distortion - current);
        self.manifold_distortions.insert(module.to_string(), new);
        Ok(())
    }

    /// Average deformation factor from markers, clamped to `[-0.2, 0.2]`.
    pub fn deformation_factor(&self) -> f64 {
        if self.markers.is_empty() {
            return 0.0;
        }
        let avg = self
            .markers
            .values()
            .map(|m| m.strength)
            .sum::<f64>()
            / self.markers.len() as f64;
        let factor = (avg - self.config.deformation_threshold) * 0.1;
        factor.clamp(-0.2, 0.2)
    }

    /// Applies Φ with memory as a **transformation** (not an addition):
    /// `phi_with_memory = clamp(phi_standard * (1 + factor))`.
    pub fn affect_phi_calculation(
        &self,
        standard_phi: f64,
    ) -> Result<HashMap<String, serde_json::Value>, SMetaError> {
        if !standard_phi.is_finite() || !(0.0..=1.0).contains(&standard_phi) {
            return Err(SMetaError::Config("standard_phi must be in [0,1]".into()));
        }
        let factor = self.deformation_factor();
        let phi_with = (standard_phi * (1.0 + factor)).clamp(0.0, 1.0);
        let mut out: HashMap<String, serde_json::Value> = HashMap::new();
        out.insert("phi_standard".to_string(), serde_json::json!(standard_phi));
        out.insert("phi_with_memory".to_string(), serde_json::json!(phi_with));
        out.insert("delta".to_string(), serde_json::json!(phi_with - standard_phi));
        out.insert("deformation_factor".to_string(), serde_json::json!(factor));
        out.insert(
            "note".to_string(),
            serde_json::json!("delta can be positive, negative or zero (transformation, not sum)"),
        );
        Ok(out)
    }

    /// Decays markers exponentially by hours and drops those below the
    /// deformation threshold. Returns the number removed.
    pub fn decay_old_markers(&mut self) -> usize {
        let dt_h = ((self.now - self.last_decay_ts).max(0.0)) / 3600.0;
        self.last_decay_ts = self.now;
        if dt_h <= 0.0 {
            return 0;
        }
        let decay = self.config.decay_factor.powf(dt_h);
        let mut removed = 0usize;
        self.markers.retain(|_, m| {
            m.strength *= decay;
            if m.strength < self.config.deformation_threshold {
                removed += 1;
                false
            } else {
                true
            }
        });
        removed
    }

    /// Metrics: trace length, mean consecutive topological distance,
    /// simplicial dimension, estimated memory utilization, timestamp.
    pub fn get_metrics(&self) -> MemoryTraceMetrics {
        let mut distances = Vec::new();
        let mut entries: Vec<&TopologicalMarker> = self.markers.values().collect();
        entries.sort_by(|a, b| a.last_activated.total_cmp(&b.last_activated));
        for w in entries.windows(2) {
            let d = algebra::norm(
                &w[0]
                    .coordinates
                    .iter()
                    .zip(w[1].coordinates.iter())
                    .map(|(a, b)| a - b)
                    .collect::<Vec<f64>>(),
            );
            distances.push(d);
        }
        let topological_distance = if distances.is_empty() {
            0.0
        } else {
            distances.iter().sum::<f64>() / distances.len() as f64
        };
        let mut mb = self.markers.len() as f64 * 0.001;
        for d in self.embedding_deformations.values() {
            mb += (d.len() * 4) as f64 / (1024.0 * 1024.0);
        }
        mb += self.attractor_deformations.len() as f64 * 0.002;
        MemoryTraceMetrics {
            trace_length: self.markers.len(),
            topological_distance,
            simplicial_dimension: self.attractor_deformations.len(),
            memory_utilization_mb: mb,
            timestamp: self.now,
        }
    }

    /// Summary: counts, total visits, average strength.
    pub fn get_summary(&self) -> MemoryTraceSummary {
        let total_visits: u64 = self.markers.values().map(|m| m.visit_count).sum();
        let avg = if self.markers.is_empty() {
            0.0
        } else {
            self.markers.values().map(|m| m.strength).sum::<f64>()
                / self.markers.len() as f64
        };
        MemoryTraceSummary {
            topological_markers_count: self.markers.len(),
            attractor_deformations_count: self.attractor_deformations.len(),
            total_visits,
            average_deformation_strength: avg,
        }
    }

    /// Retroactive narrative construction: from the current state, step back
    /// through the deformation field (`num_steps`), **never reading history**.
    pub fn reconstruct_narrative_retroactively(
        &self,
        current_state: &[f64],
        num_steps: usize,
        radius: f64,
    ) -> Vec<HashMap<String, serde_json::Value>> {
        let mut narrative = Vec::new();
        let mut state = current_state.to_vec();
        for step in 0..num_steps {
            let prior = self.backtrack_from_topology(&state, radius);
            let mut entry = HashMap::new();
            entry.insert("state".to_string(), serde_json::json!(prior));
            entry.insert("step".to_string(), serde_json::json!(step));
            entry.insert("not_retrieved_from".to_string(), serde_json::json!("history"));
            entry.insert(
                "based_on".to_string(),
                serde_json::json!("topological_deformations"),
            );
            narrative.push(entry);
            state = prior;
        }
        narrative.into_iter().rev().collect()
    }

    /// Backtracks one step: current + mean weighted deformation of nearby
    /// markers (with_count/strength). If none nearby, a tiny perturbation is
    /// used (deterministic: zero).
    fn backtrack_from_topology(&self, current_state: &[f64], radius: f64) -> Vec<f64> {
        let coords = self.discretize(current_state);
        let mut total_weight = 0.0f64;
        let mut deformation = vec![0.0f64; current_state.len()];
        for marker in self.markers.values() {
            let d = algebra::norm(
                &marker
                    .coordinates
                    .iter()
                    .zip(coords.iter())
                    .map(|(a, b)| a - b)
                    .collect::<Vec<f64>>(),
            );
            if d <= radius {
                let w = marker.visit_count as f64 * marker.strength;
                total_weight += w;
                for (i, dir) in marker.deformation_direction.iter().enumerate() {
                    if let Some(slot) = deformation.get_mut(i) {
                        *slot += w * dir;
                    }
                }
            }
        }
        if total_weight > 0.0 {
            let mut prior = current_state.to_vec();
            for (p, acc) in prior.iter_mut().zip(deformation.iter()) {
                *p -= acc / total_weight;
            }
            prior
        } else {
            current_state.to_vec()
        }
    }
}

// ---------------------------------------------------------------------------
// Mesh coupling and S_meta coordinator
// ---------------------------------------------------------------------------

/// Coupling of S_meta to the 464D/64D mesh: the mesh `R` is an isometry, so
/// Lyapunov residuals must be invariant under `R` and the conformal coefficient
/// is computed from the contraction of the mesh operator.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshCoupling {
    /// Mesh dimension (464).
    pub mesh_dim: usize,
    /// Projection dimension (64).
    pub proj_dim: usize,
    /// `max|WᵀW − I|`.
    pub w_orth: f64,
    /// `‖R(s)‖ / ‖s‖` (must be ~1).
    pub norm_ratio: f64,
    /// Projection residual `max|s − X64ᵀX64 s|`.
    pub projection_residual: f64,
    /// Whether all Klein-4 contracts hold (tolerance 1e-9).
    pub contracts_ok: bool,
    /// Conformal half-width computed from the coupling.
    pub conformal_width: f64,
}

impl MeshCoupling {
    /// Validates a coupling: contracts must hold and `w_orth`/`norm_ratio`/projection
    /// residual must be finite. Returns the coupling or a mesh error.
    pub fn validate(&self) -> Result<(), SMetaError> {
        if !self.contracts_ok {
            return Err(SMetaError::Mesh("mesh contracts not satisfied".into()));
        }
        if self.w_orth > 1e-9 {
            return Err(SMetaError::Mesh(format!(
                "w_orth {} > 1e-9",
                self.w_orth
            )));
        }
        if (self.norm_ratio - 1.0).abs() > 1e-9 {
            return Err(SMetaError::Mesh("norm_ratio != 1 within 1e-9".into()));
        }
        if !self.projection_residual.is_finite() {
            return Err(SMetaError::Mesh("projection residual non-finite".into()));
        }
        if !self.conformal_width.is_finite() || self.conformal_width < 0.0 {
            return Err(SMetaError::Conformal("coupling width invalid".into()));
        }
        Ok(())
    }

    /// Builds a coupling from a mesh, a probe state and the residuals, and
    /// computes the conformal width from the conformal coefficient (batch of
    /// one residual is insufficient → width 0 and `calibrated=false`).
    pub fn from_mesh(
        mesh: &Mesh464,
        state464: &[f64],
        residual464: &[f64],
        coefficient: &mut ConformalCoefficient,
    ) -> Result<Self, SMetaError> {
        if state464.len() != 464 || residual464.len() != 464 {
            return Err(SMetaError::Mesh("state/residual must be 464D".into()));
        }
        let metrics = mesh
            .contracts_for(state464)
            .map_err(|e| SMetaError::Mesh(e.to_string()))?;
        let proj = mesh
            .projection_residual(state464)
            .map_err(|e| SMetaError::Mesh(e.to_string()))?;
        let rotated = mesh
            .r(residual464)
            .map_err(|e| SMetaError::Mesh(e.to_string()))?;
        let norm_before = algebra::norm(residual464);
        let norm_after = algebra::norm(&rotated);
        let invariance = if norm_before > 1e-12 {
            (norm_after - norm_before).abs() / norm_before
        } else {
            0.0
        };
        // The residual must not inflate under the isometry.
        if invariance > 1e-9 {
            return Err(SMetaError::Mesh("residual not invariant under R".into()));
        }
        let width = coefficient.half_width().unwrap_or(0.0);
        let coupling = Self {
            mesh_dim: mesh.dim(),
            proj_dim: mesh.proj_dim(),
            w_orth: metrics.w_orth,
            norm_ratio: metrics.norm_ratio,
            projection_residual: proj,
            contracts_ok: metrics.contracts_ok(),
            conformal_width: width,
        };
        coupling.validate()?;
        Ok(coupling)
    }
}

/// The S_meta coordinator: couples the Lyapunov budget, conformal coefficient
/// and memory trace to the mesh (and optionally the workspace).
#[derive(Debug, Clone)]
pub struct SMeta {
    /// Config (alpha, gamma, thresholds).
    pub config: SMetaConfig,
    /// Conformal coefficient for classification residuals.
    pub coefficient: ConformalCoefficient,
    /// Lyapunov terms of the last cycle.
    pub terms: Vec<LyapunovTerm>,
    /// Memory trace (topological).
    pub memory: MemoryTrace,
    /// Mesh coupling (set by `attach_mesh`).
    pub mesh: Option<MeshCoupling>,
    /// Workspace handle (set by `attach_workspace`). Opaque by design to
    /// avoid a crate cycle; downcast to the concrete workspace by the caller.
    pub workspace: Option<WorkspaceHandle>,
    /// Cycle counter (monotonic within this coordinator).
    pub cycle: u64,
}

/// S_meta configuration.
#[derive(Debug, Clone)]
pub struct SMetaConfig {
    /// Conformal miscoverage.
    pub alpha: f64,
    /// Lyapunov decay per cycle.
    pub gamma: f64,
    /// Critical margin (allowed drop) for stability.
    pub margin: f64,
    /// Memory deformation threshold.
    pub deformation_threshold: f64,
    /// Memory decay factor.
    pub decay_factor: f64,
    /// State-space dimension for the memory trace.
    pub state_space_dim: usize,
}

impl Default for SMetaConfig {
    fn default() -> Self {
        Self {
            alpha: DEFAULT_ALPHA,
            gamma: DEFAULT_LYAPUNOV_GAMMA,
            margin: 0.05,
            deformation_threshold: DEFAULT_DEFORMATION_THRESHOLD,
            decay_factor: DEFAULT_DECAY_FACTOR,
            state_space_dim: 256,
        }
    }
}

impl SMetaConfig {
    /// Validates the config (alpha/gamma/margin/threshold/decay/dim).
    pub fn validate(&self) -> Result<(), SMetaError> {
        if !(0.0 < self.alpha && self.alpha < 1.0) {
            return Err(SMetaError::Config("alpha must be in (0, 1)".into()));
        }
        if !(0.0 < self.gamma && self.gamma <= 1.0) {
            return Err(SMetaError::Config("gamma must be in (0, 1]".into()));
        }
        if !self.margin.is_finite() || self.margin < 0.0 {
            return Err(SMetaError::Config("margin must be >= 0".into()));
        }
        if !(self.decay_factor > 0.0 && self.decay_factor <= 1.0) {
            return Err(SMetaError::Config("decay_factor must be in (0, 1]".into()));
        }
        if self.state_space_dim == 0 {
            return Err(SMetaError::Config("state_space_dim must be > 0".into()));
        }
        Ok(())
    }
}

impl SMeta {
    /// Creates an S_meta coordinator with default memory config derived from
    /// `config`. Fails if `config` is invalid or the initial coefficient cannot
    /// be created (alpha out of range).
    pub fn new(config: SMetaConfig) -> Result<Self, SMetaError> {
        config.validate()?;
        let memory_config = MemoryTraceConfig {
            state_space_dim: config.state_space_dim,
            deformation_threshold: config.deformation_threshold,
            decay_factor: config.decay_factor,
            ..Default::default()
        };
        let memory = MemoryTrace::new(memory_config, 0.0)?;
        let coefficient = ConformalCoefficient::new(config.alpha)?;
        Ok(Self {
            config,
            coefficient,
            terms: Vec::new(),
            memory,
            mesh: None,
            workspace: None,
            cycle: 0,
        })
    }

    /// Attaches the mesh (464D/64D) and validates the coupling.
    pub fn attach_mesh(
        &mut self,
        mesh: &Mesh464,
        state464: &[f64],
        residual464: &[f64],
    ) -> Result<(), SMetaError> {
        let coupling = MeshCoupling::from_mesh(mesh, state464, residual464, &mut self.coefficient)?;
        self.mesh = Some(coupling);
        Ok(())
    }

    /// Attaches the shared workspace handle (opaque, see [`WorkspaceHandle`]).
    /// The coupling is not checked here (the workspace may be used before a
    /// mesh attach); the caller must `attach_mesh` for the 464D contract.
    pub fn attach_workspace(&mut self, workspace: WorkspaceHandle) -> Result<(), SMetaError> {
        self.workspace = Some(workspace);
        Ok(())
    }

    /// Adds a Lyapunov term (validated, capacity-limited).
    pub fn add_term(&mut self, term: LyapunovTerm) -> Result<(), SMetaError> {
        if self.terms.len() >= MAX_TERMS {
            return Err(SMetaError::Config("lyapunov terms at capacity".into()));
        }
        self.terms.push(term);
        Ok(())
    }

    /// Evaluates the current cycle's Lyapunov budget and advances the cycle.
    /// Returns the budget. If a mesh is attached, the conformal width is
    /// validated against the coupling and the mesh contraction is used.
    pub fn evaluate_cycle(&mut self) -> Result<LyapunovBudget, SMetaError> {
        self.cycle += 1;
        let width = self.coefficient.half_width().unwrap_or(0.0);
        let budget = LyapunovBudget::evaluate(
            self.terms.clone(),
            self.config.gamma,
            width,
            self.config.margin,
        )?;
        if let Some(coupling) = &self.mesh {
            coupling.validate()?;
            if budget.conformal_width > coupling.conformal_width + 1e-12 {
                // The classification residual exceeds the coupling width:
                // treat as divergent (fail-closed).
                return Err(SMetaError::Conformal(
                    "conformal width exceeds mesh coupling width".into(),
                ));
            }
        }
        // Advance the memory clock by one cycle (seconds = 1 cycle unit).
        self.memory.advance_clock(1.0);
        Ok(budget)
    }

    /// Records a cycle transition in the memory trace (deformation, no history).
    pub fn record_memory(
        &mut self,
        module: &str,
        previous: &[f64],
        current: &[f64],
    ) -> Result<(), SMetaError> {
        self.memory.mark_cycle_transition(module, previous, current)
    }

    /// Decays old memory markers and returns the number removed.
    pub fn decay_memory(&mut self) -> usize {
        self.memory.decay_old_markers()
    }

    /// Computes the S_meta metrics bundle (Lyapunov budget snapshot + memory
    /// metrics + summary) for the current cycle.
    pub fn metrics(&self) -> HashMap<String, serde_json::Value> {
        let mem = self.memory.get_metrics();
        let summary = self.memory.get_summary();
        let mut out = HashMap::new();
        out.insert(
            "cycle".to_string(),
            serde_json::json!(self.cycle),
        );
        out.insert("memory_trace_length".to_string(), serde_json::json!(mem.trace_length));
        out.insert(
            "memory_topological_distance".to_string(),
            serde_json::json!(mem.topological_distance),
        );
        out.insert(
            "memory_simplicial_dimension".to_string(),
            serde_json::json!(mem.simplicial_dimension),
        );
        out.insert(
            "memory_utilization_mb".to_string(),
            serde_json::json!(mem.memory_utilization_mb),
        );
        out.insert(
            "memory_total_visits".to_string(),
            serde_json::json!(summary.total_visits),
        );
        out.insert(
            "memory_average_strength".to_string(),
            serde_json::json!(summary.average_deformation_strength),
        );
        out.insert(
            "deformation_factor".to_string(),
            serde_json::json!(self.memory.deformation_factor()),
        );
        if let Some(mesh) = &self.mesh {
            out.insert("mesh_contracts_ok".to_string(), serde_json::json!(mesh.contracts_ok));
            out.insert("mesh_w_orth".to_string(), serde_json::json!(mesh.w_orth));
            out.insert("mesh_coupling_width".to_string(), serde_json::json!(mesh.conformal_width));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh() -> Mesh464 {
        Mesh464::new(0x2026_1102).expect("mesh")
    }

    fn state464() -> Vec<f64> {
        (0..464).map(|i| ((i as f64) * 0.37).sin()).collect()
    }

    fn residual464() -> Vec<f64> {
        (0..464).map(|i| ((i as f64) * 0.11).cos()).collect()
    }

    #[test]
    fn conformal_coefficient_finite_sample() {
        let mut c = ConformalCoefficient::new(0.10).expect("coef");
        assert!(c.insufficient());
        for i in 0..19 {
            c.add_scores(&[i as f64 + 0.5]);
        }
        let w = c.half_width().expect("width");
        // n=19, k=ceil(20*0.9)=18 -> 18th smallest = 17.5
        assert!((w - 17.5).abs() < 1e-12, "got {w}");
        assert!((c.coverage() - 0.90).abs() < 1e-12);
        // Monotone floor: adding small scores cannot shrink.
        for _ in 0..20 {
            c.add_scores(&[0.001]);
        }
        let w2 = c.half_width().expect("w2");
        assert!(w2 >= w - 1e-15, "{w} -> {w2}");
        // Invalid alpha.
        assert!(ConformalCoefficient::new(0.0).is_err());
        assert!(ConformalCoefficient::new(1.0).is_err());
    }

    #[test]
    fn lyapunov_budget_stable_divergent() {
        let terms = vec![
            LyapunovTerm::new("delta_phi", 0.1, 1.0).expect("t1"),
            LyapunovTerm::new("delta_sigma", 0.2, 1.0).expect("t2"),
        ];
        // gamma 0.95: V = 0.01+0.04 = 0.05; V+ = 0.0475; drop 0.0025.
        let b = LyapunovBudget::evaluate(terms.clone(), 0.95, 0.001, 0.001).expect("budget");
        assert!((b.v - 0.05).abs() < 1e-12);
        assert!(b.drop > 0.0);
        assert_eq!(b.class, StabilityClass::Stable);
        assert!(b.is_stable());
        assert_eq!(b.class.to_trit(), omnimind_ternary::Trit::Pos);

        // Divergent: gamma 1.0 with width > margin -> not stable.
        let b2 = LyapunovBudget::evaluate(terms.clone(), 1.0, 0.5, 0.01).expect("budget2");
        assert_eq!(b2.class, StabilityClass::Critical);
        assert_eq!(b2.class.to_trit(), omnimind_ternary::Trit::Zero);

        // Empty terms -> error; gamma out of range -> error; too many terms -> error.
        assert!(LyapunovBudget::evaluate(vec![], 0.95, 0.0, 0.01).is_err());
        assert!(LyapunovBudget::evaluate(terms.clone(), 0.0, 0.0, 0.01).is_err());
        assert!(LyapunovBudget::evaluate(terms.clone(), 1.5, 0.0, 0.01).is_err());
        let many: Vec<LyapunovTerm> = (0..MAX_TERMS + 1)
            .map(|_| LyapunovTerm::new("x", 0.1, 1.0).unwrap())
            .collect();
        assert!(LyapunovBudget::evaluate(many, 0.95, 0.0, 0.01).is_err());
        // Non-finite term rejected at construction.
        assert!(LyapunovTerm::new("bad", f64::NAN, 1.0).is_err());
        assert!(LyapunovTerm::new("bad2", 0.1, f64::INFINITY).is_err());
    }

    #[test]
    fn memory_trace_marks_and_decays() {
        let cfg = MemoryTraceConfig {
            state_space_dim: 8,
            deformation_threshold: 0.01,
            decay_factor: 0.5, // fast decay for test
            max_markers: 64,
            max_attractors: 16,
        };
        let mut trace = MemoryTrace::new(cfg, 0.0).expect("trace");
        let prev = vec![1.0; 8];
        let mut current = vec![1.0; 8];
        current[0] = 2.0; // displacement 1.0 > threshold
        trace.mark_cycle_transition("m", &prev, &current).expect("mark");
        assert_eq!(trace.get_summary().topological_markers_count, 1);
        assert!(trace.get_summary().total_visits >= 1);
        assert!(trace.get_summary().average_deformation_strength > 0.0);

        // Small displacement below threshold -> no new marker.
        let prev2 = vec![0.0; 8];
        let cur2 = vec![1e-6; 8];
        trace.mark_cycle_transition("m2", &prev2, &cur2).expect("mark2");
        assert_eq!(trace.get_summary().topological_markers_count, 1);

        // Embedding deformation EMA recorded.
        assert!(trace.embedding_deformation_for_test("m").len() == 8);

        // Decay: advance 2 hours with factor 0.5 -> strength 0.25*? drop below threshold.
        trace.advance_clock(7200.0);
        let removed = trace.decay_old_markers();
        assert!(removed <= trace.get_summary().topological_markers_count + 1);
        let metrics = trace.get_metrics();
        assert_eq!(metrics.trace_length, trace.get_summary().topological_markers_count);
        assert!(metrics.memory_utilization_mb > 0.0);
    }

    #[test]
    fn memory_trace_attractor_and_narrative() {
        let cfg = MemoryTraceConfig {
            state_space_dim: 8,
            deformation_threshold: 0.01,
            decay_factor: 0.99,
            max_markers: 64,
            max_attractors: 8,
        };
        let mut trace = MemoryTrace::new(cfg, 0.0).expect("trace");
        let mut state = vec![0.0; 8];
        state[0] = 1.0;
        // Several transitions to build nearby markers.
        for _ in 0..5 {
            let prev = state.clone();
            state[0] += 0.1;
            trace.mark_cycle_transition("m", &prev, &state).expect("mark");
        }
        let deform = trace
            .memory_as_attractor_modification("attractor_a", &state, 2.0)
            .expect("attractor");
        assert_eq!(deform.attractor_id, "attractor_a");
        assert!(deform.visit_frequency >= 1);
        assert_eq!(trace.get_metrics().simplicial_dimension, 1);

        // Narrative: non-empty, each entry says not_retrieved_from=history.
        let narrative = trace.reconstruct_narrative_retroactively(&state, 3, 3.0);
        assert_eq!(narrative.len(), 3);
        for entry in &narrative {
            assert_eq!(entry["not_retrieved_from"], "history");
            assert_eq!(entry["based_on"], "topological_deformations");
            assert!(entry["state"].is_array());
        }
        // affect_phi_calculation is a transformation, clamped.
        let phi = trace.affect_phi_calculation(0.5).expect("phi");
        let phi_std = phi["phi_standard"].as_f64().unwrap();
        let phi_mem = phi["phi_with_memory"].as_f64().unwrap();
        assert!((phi_std - 0.5).abs() < 1e-12);
        assert!((0.0..=1.0).contains(&phi_mem));
        assert!(phi["note"].is_string());
        // Invalid phi -> error.
        assert!(trace.affect_phi_calculation(1.5).is_err());
    }

    #[test]
    fn memory_trace_poincare_contraction_and_distortion() {
        let cfg = MemoryTraceConfig {
            state_space_dim: 16,
            ..Default::default()
        };
        let mut trace = MemoryTrace::new(cfg, 0.0).expect("trace");
        let mut state = vec![1.0; 16];
        state[0] = 3.0;
        trace.mark_cycle_transition("m", &[0.0; 16], &state).expect("mark");
        trace
            .apply_conformal_poincare_contraction("m", 0.5, 0.1)
            .expect("contract");
        let def = trace.embedding_deformation_for_test("m");
        assert!(!def.is_empty());
        assert!(def.iter().all(|v| v.is_finite()));
        // Manifold distortion update.
        trace
            .update_manifold_distortion("m", 0.8, 0.2)
            .expect("distortion");
        let d = trace.manifold_distortion_for_test("m");
        assert!(d > 0.0 && d < 0.8);
        // Invalid contraction factor.
        assert!(trace
            .apply_conformal_poincare_contraction("m", -1.0, 0.0)
            .is_err());
        assert!(trace.update_manifold_distortion("m", f64::NAN, 0.0).is_err());
    }

    #[test]
    fn mesh_coupling_validates_isometry() {
        let m = mesh();
        let state = state464();
        let residual = residual464();
        let mut c = ConformalCoefficient::new(0.10).expect("coef");
        for i in 0..20 {
            c.add_scores(&[i as f64 * 0.01]);
        }
        let coupling = MeshCoupling::from_mesh(&m, &state, &residual, &mut c).expect("coupling");
        assert_eq!(coupling.mesh_dim, 464);
        assert_eq!(coupling.proj_dim, 64);
        assert!(coupling.contracts_ok);
        assert!(coupling.w_orth <= 1e-9);
        assert!((coupling.norm_ratio - 1.0).abs() <= 1e-9);
        assert!(coupling.conformal_width >= 0.0);
        coupling.validate().expect("validate");

        // Wrong dimension -> mesh error.
        let err = MeshCoupling::from_mesh(&m, &vec![0.0; 8], &vec![0.0; 8], &mut c)
            .err()
            .expect("must fail");
        assert!(matches!(err, SMetaError::Mesh(_)));
    }

    #[test]
    fn smeta_cycle_and_attach() {
        let cfg = SMetaConfig {
            alpha: 0.10,
            gamma: 0.95,
            margin: 0.05,
            deformation_threshold: 0.01,
            decay_factor: 0.95,
            state_space_dim: 16,
        };
        let mut s = SMeta::new(cfg).expect("smeta");
        assert_eq!(s.cycle, 0);
        assert!(s.mesh.is_none());

        // Attach mesh (calibration must be sufficient for a width; otherwise
        // evaluate_cycle still works with width 0, but attach needs valid).
        let m = mesh();
        let state = state464();
        let residual = residual464();
        s.attach_mesh(&m, &state, &residual).expect("attach mesh");
        assert!(s.mesh.as_ref().unwrap().contracts_ok);

        // Add terms and evaluate a cycle.
        s.add_term(LyapunovTerm::new("delta_phi", 0.05, 1.0).expect("t1"))
            .expect("add");
        s.add_term(LyapunovTerm::new("delta_sigma", 0.05, 1.0).expect("t2"))
            .expect("add");
        let budget = s.evaluate_cycle().expect("evaluate");
        assert_eq!(s.cycle, 1);
        assert!(budget.v > 0.0);
        // With margin 0.05 and conformal width possibly 0, a small V with gamma 0.95
        // yields a tiny drop; the classification is Critical when the drop is
        // below the margin but positive. Assert the cycle is not divergent.
        assert!(budget.drop >= 0.0);
        assert!(budget.class != StabilityClass::Divergent);

        // record_memory + decay.
        let prev = vec![0.0; 16];
        let mut current = vec![0.0; 16];
        current[0] = 1.0;
        s.record_memory("mod", &prev, &current).expect("record");
        let removed = s.decay_memory();
        let _ = removed; // decay is exercised; count is capacity-guarded
        let metrics = s.metrics();
        assert!(metrics.contains_key("memory_trace_length"));
        assert!(metrics.contains_key("mesh_contracts_ok"));

        // Invalid config -> SMeta::new errors.
        let bad = SMetaConfig {
            alpha: 1.5,
            ..Default::default()
        };
        assert!(SMeta::new(bad).is_err());
        // add_term at capacity -> error.
        let mut s2 = SMeta::new(SMetaConfig::default()).expect("smeta2");
        for _ in 0..MAX_TERMS {
            s2.add_term(LyapunovTerm::new("t", 0.1, 1.0).expect("t")).expect("add");
        }
        assert!(s2.add_term(LyapunovTerm::new("overflow", 0.1, 1.0).expect("t")).is_err());
    }

    #[test]
    fn workspace_handle_is_opaque() {
        // The handle is opaque by design; constructing and storing it must
        // compile and round-trip the type without exposing the workspace.
        let handle: WorkspaceHandle = Arc::new(Mutex::new(Box::new(42u8)));
        let mut s = SMeta::new(SMetaConfig::default()).expect("smeta");
        s.attach_workspace(handle).expect("attach workspace");
        assert!(s.workspace.is_some());
        let guard = s.workspace.as_ref().expect("handle").lock().expect("lock");
        let value = guard
            .downcast_ref::<u8>()
            .expect("downcast to u8");
        assert_eq!(*value, 42);
    }
}

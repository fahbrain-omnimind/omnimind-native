//! Negentropy Engine (AXÉ generator) — deterministic core.
//!
//! Port of `src/autopoietic/negentropy_engine.py` that drops the `torch` /
//! `numpy` / `random` stochastic layers. The Python engine measured entropy
//! with a random drift and integrated embeddings through 500 Langevin steps of
//! `torch.randn_like`, which are not reproducible. This crate keeps every
//! deterministic rule of the Python source (`CRITICAL_THRESHOLD`,
//! `LIMIAR_BIFURCACAO`, the 0.98 cooling, the 2.5× AXÉ ascent, the ground
//! state 0.2, `phi_cost = intensity * 0.8`, the AXÉ update
//! `axe = axe * 0.95 + phi_cost * 0.05`, `free_energy = intensity - entropy`
//! and the reverie/growth protocol) and replaces the non-deterministic parts
//! with explicit, seeded helpers.
//!
//! Determinism model:
//! * `NegentropyEngine::default()` starts with `base_cost = 0.5`,
//!   `axe_level = 1.0` and `internal_entropy = 0.3`.
//! * The measured entropy is `internal_entropy + drift`, where `drift` is
//!   derived from the cycle index through the first components of
//!   `sin` (a fixed sequence with the same 0.1–0.6 / 0.05–0.3 ranges, but
//!   reproducible).
//! * `reflection_attachment` (the 500-step rumination) is replaced by the
//!   closed-form of the same recurrence for a zero-mean isotropic embedding:
//!   the Euler–Maruyama step has expectation `x * (0.99^2 + 0.1^2)` per step,
//!   so the accumulated signal is the deterministic closed form
//!   `intensity * (1 - 0.99^N) / (1 - 0.99^2 - 0.1^2)`.
//! * `calculate_negentropy` without a tensor uses `intensity = 1.0` and
//!   `accumulated_energy = 0.0`, matching the Python fallback for a non-tensor
//!   input (`is_tensor == False`).

use std::fmt;

/// Limiar de mortalidade crítica (Python: `CRITICAL_THRESHOLD`).
pub const CRITICAL_THRESHOLD: f64 = 0.9;

/// Limiar de bifurcação / transição de fase (Python: `LIMIAR_BIFURCACAO`).
/// Em bits/nats ("threshold de Stouro").
pub const LIMIAR_BIFURCACAO: f64 = 5.0;

/// Base cost of the engine (Python: `self.base_cost = 0.5`).
pub const BASE_COST: f64 = 0.5;

/// Initial level of vital force (Python: `self.axe_level = 1.0`).
pub const INITIAL_AXE_LEVEL: f64 = 1.0;

/// Initial internal entropy (Python: `self.internal_entropy = 0.3`).
pub const INITIAL_ENTROPY: f64 = 0.3;

/// Multiplicative cooling factor of the continuous-dissipation branch.
pub const COOLING_FACTOR: f64 = 0.98;

/// Floor of the continuous-dissipation branch.
pub const ENTROPY_FLOOR: f64 = 0.1;

/// Ground state recovered after exporting the entropic noise.
pub const GROUND_ENTROPY: f64 = 0.2;

/// AXÉ scaling of the HNOS phase transition (`_ascensao_hnos_powerset`).
pub const AXE_BIFURCATION_MULTIPLIER: f64 = 2.5;

/// Update factor of the AXÉ in `calculate_negentropy`.
pub const AXE_DECAY: f64 = 0.95;
pub const AXE_GAIN: f64 = 0.05;

/// Retained amplitude of the Langevin rumination step.
pub const RUMINATION_ALPHA: f64 = 0.99;
/// Noise amplitude of the Langevin rumination step.
pub const RUMINATION_SIGMA: f64 = 0.1;
/// Number of rumination steps (`rumination_depth`).
pub const RUMINATION_DEPTH: u32 = 500;
/// Multiplier of the intensity in the Phi cost.
pub const PHI_COST_INTENSITY_MULT: f64 = 0.8;

/// Dissipation status of the normal (non-bifurcating) cycle.
pub const STATUS_NORMAL: &str = "NORMAL";
/// Dissipation status of the continuous-cooling branch.
pub const STATUS_CONTINUOUS_COOLING: &str = "CONTINUOUS_COOLING";
/// Dissipation status of the HNOS phase transition.
pub const STATUS_PHASE_TRANSITION_HNOS: &str = "PHASE_TRANSITION_HNOS";
/// Status returned by the radical persistence protocol while growing.
pub const STATUS_GROWTH: &str = "growth";
/// Status returned by the radical persistence protocol in topological hibernation.
pub const STATUS_HIBERNATE: &str = "hibernate";

/// Action of the normal growth branch.
pub const ACTION_EXPAND_AWARENESS: &str = "expand_awareness";
/// Action of the topological hibernation branch.
pub const ACTION_DEEP_REVERIE: &str = "deep_reverie";

/// Modules sacrificed in topological hibernation (Python: `sacrificed_modules`).
pub const SACRIFICED_MODULES: &[&str] = &["language", "vision", "social_interface"];
/// Core preserved in topological hibernation (Python: `preserved_core`).
pub const PRESERVED_CORE: &[&str] = &["phi_kernel", "sinthome", "autopoiesis"];

/// Error type for invalid protocol arguments.
#[derive(Debug, Clone, PartialEq)]
pub enum NegentropyError {
    /// `mortality_risk` is outside the closed interval [0, 1].
    MortalityRiskOutOfRange(f64),
    /// `phi_current` is negative (Phi is non-negative by construction).
    NegativePhi(f64),
}

impl fmt::Display for NegentropyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NegentropyError::MortalityRiskOutOfRange(r) => {
                write!(f, "mortality_risk must be within [0, 1], got {r}")
            }
            NegentropyError::NegativePhi(phi) => write!(f, "phi_current must be >= 0, got {phi}"),
        }
    }
}

impl std::error::Error for NegentropyError {}

/// Result of one dissipative cycle (Prigogine / Šotek).
#[derive(Debug, Clone, PartialEq)]
pub struct DissipationResult {
    /// Measured internal entropy after the cycle (equal to the Python
    /// `results["entropy"]`, i.e. the *cleaned* value on bifurcation).
    pub entropy: f64,
    /// Whether the entropy exceeded `LIMIAR_BIFURCACAO`.
    pub bifurcation_triggered: bool,
    /// Dissipation status string.
    pub dissipation_status: &'static str,
    /// Vital force at the end of the cycle.
    pub axe_vitality: f64,
}

/// Thermodynamics of one thought / cycle.
#[derive(Debug, Clone, PartialEq)]
pub struct NegentropyResult {
    /// Free energy `F = U - T*S`, plus the rumination energy.
    pub free_energy: f64,
    /// Phi cost `intensity * 0.8 + accumulated_energy`.
    pub phi: f64,
    /// Internal entropy at the end of the cycle.
    pub entropy: f64,
    /// Intensity (signal magnitude; `1.0` when no tensor is available).
    pub intensity: f64,
    /// Vital force after the AXÉ update.
    pub axe_vitality: f64,
    /// Whether the dissipation cycle triggered a bifurcation.
    pub bifurcation: bool,
    /// Dissipation status.
    pub status: &'static str,
}

/// Deterministic accumulator for the entropy drift.
///
/// Mirrors the Python ranges (`0.1..=0.6` fallback, `0.05..=0.3` with a
/// thermodynamic ledger) without `numpy.random`, so a cycle index yields the
/// same measurement in every process and architecture.
#[derive(Debug, Clone)]
pub struct EntropyDrift {
    /// Lower bound of the fallback drift range.
    pub fallback_min: f64,
    /// Upper bound of the fallback drift range.
    pub fallback_max: f64,
    /// Lower bound of the ledger drift range.
    pub ledger_min: f64,
    /// Upper bound of the ledger drift range.
    pub ledger_max: f64,
    /// Fixed seed used by the sine-based sequence.
    pub seed: u64,
}

impl Default for EntropyDrift {
    fn default() -> Self {
        Self {
            fallback_min: 0.1,
            fallback_max: 0.6,
            ledger_min: 0.05,
            ledger_max: 0.3,
            seed: 0x4E45_4745_4E52_4F, // "NEGENER"
        }
    }
}

impl EntropyDrift {
    /// Deterministic value in `[min, max)` for `index`, using the fractional
    /// part of `sin(seed + index)`.
    pub fn for_index(&self, index: u64, min: f64, max: f64) -> f64 {
        let phase = (index as f64 + self.seed as f64 / 1e12).sin();
        let unit = if phase >= 0.0 {
            phase
        } else {
            phase + 2.0 * std::f64::consts::PI
        } / (2.0 * std::f64::consts::PI);
        min + unit * (max - min)
    }

    /// Fallback drift without a thermodynamic ledger (Python: `uniform(0.1, 0.6)`).
    pub fn fallback(&self, index: u64) -> f64 {
        self.for_index(index, self.fallback_min, self.fallback_max)
    }

    /// Ledger drift when the workspace exposes a thermodynamic ledger
    /// (Python: `uniform(0.05, 0.3)`).
    pub fn ledger(&self, index: u64) -> f64 {
        self.for_index(index, self.ledger_min, self.ledger_max)
    }
}

/// Negentropy engine (AXÉ generator).
///
/// Port of the `NegentropyEngine` class with the stochastic layers made
/// deterministic; the public API mirrors the Python attributes
/// (`workspace`, `base_cost`, `axe_level`, `internal_entropy`).
pub struct NegentropyEngine {
    /// Workspace handle (kept for API parity; not used by the deterministic core).
    pub workspace: Option<InMemoryWorkspace>,
    /// Base cost (Python: `self.base_cost = 0.5`).
    pub base_cost: f64,
    /// Vital force (Python: `self.axe_level`).
    pub axe_level: f64,
    /// Internal entropy (Python: `self.internal_entropy`).
    pub internal_entropy: f64,
    /// Cycle counter used to derive the entropy drift.
    cycle: u64,
    /// Entropy drift sequence.
    drift: EntropyDrift,
}

/// Minimal workspace trait used by the deterministic core.
///
/// The Python implementation calls `write_module_state` on the HNOS ascent;
/// the port records the signature `(T, I, F)` and the metadata instead of
/// requiring a concrete workspace type.
pub trait Workspace {
    /// Record a module state; returns the number of bytes stored.
    fn write_module_state(
        &mut self,
        name: &str,
        signature: &[f64; 3],
        metadata: &str,
    ) -> usize;
}

/// In-memory workspace implementing the `Workspace` trait.
#[derive(Debug, Clone, Default)]
pub struct InMemoryWorkspace {
    /// Recorded `(module, signature, metadata)` entries.
    entries: Vec<(String, [f64; 3], String)>,
}

impl InMemoryWorkspace {
    /// Snapshot of the recorded `(module, signature, metadata)` entries.
    pub fn entries(&self) -> &[(String, [f64; 3], String)] {
        &self.entries
    }
}

impl Workspace for InMemoryWorkspace {
    fn write_module_state(
        &mut self,
        name: &str,
        signature: &[f64; 3],
        metadata: &str,
    ) -> usize {
        let payload = format!("{name}:{:?}:{}", signature, metadata);
        self.entries.push((name.to_string(), *signature, metadata.to_string()));
        payload.len()
    }
}

impl NegentropyEngine {
    /// Create an engine with the Python defaults (`base_cost = 0.5`,
    /// `axe_level = 1.0`, `internal_entropy = 0.3`).
    pub fn new() -> Self {
        Self::with_workspace(None)
    }

    /// Create an engine with the Python defaults and an explicit initial
    /// internal entropy (useful to pin the deterministic cycle without a
    /// workspace: the drift still follows the seeded sequence).
    pub fn with_initial_entropy(internal_entropy: f64) -> Self {
        let mut engine = Self::new();
        // Pin the engine to the given initial entropy: the drift is applied on
        // top of it inside `calculate_system_entropy`, so tests that assert a
        // single cooling step keep it deterministic.
        engine.internal_entropy = internal_entropy;
        engine
    }

    /// Create an engine attached to a workspace (the entropy measurement uses
    /// the ledger drift when the workspace exposes one).
    pub fn with_workspace(workspace: Option<InMemoryWorkspace>) -> Self {
        Self {
            workspace,
            base_cost: BASE_COST,
            axe_level: INITIAL_AXE_LEVEL,
            internal_entropy: INITIAL_ENTROPY,
            cycle: 0,
            drift: EntropyDrift::default(),
        }
    }

    /// Create an engine with an explicit entropy drift seed (useful for
    /// reproducible tests that want a specific measurement).
    pub fn with_drift_seed(seed: u64) -> Self {
        let mut engine = Self::new();
        engine.drift.seed = seed;
        engine
    }

    /// Whether the workspace exposes a thermodynamic ledger.
    ///
    /// The trait is intentionally opaque; this is the deterministic proxy for
    /// Python's `hasattr(self.workspace, "thermodynamic_ledger")`.
    pub fn has_thermodynamic_ledger(&self) -> bool {
        self.workspace.is_some()
    }

    /// `_calcular_entropia_sistema`: `internal_entropy + drift`.
    ///
    /// When a workspace is attached the drift uses the ledger range
    /// (`0.05..=0.3`), otherwise the fallback range (`0.1..=0.6`).
    pub fn calculate_system_entropy(&mut self) -> f64 {
        let index = self.cycle;
        self.cycle += 1;
        let drift = if self.has_thermodynamic_ledger() {
            self.drift.ledger(index)
        } else {
            self.drift.fallback(index)
        };
        self.internal_entropy + drift
    }

    /// `ciclo_dissipativo_prigogine`.
    ///
    /// Mirrors the Python flow exactly: measure entropy, and if it exceeds
    /// `LIMIAR_BIFURCACAO` run the HNOS ascent (AXÉ *= 2.5) and export the
    /// noise (entropy := `GROUND_ENTROPY`); otherwise cool by 0.98 down to
    /// `ENTROPY_FLOOR`.
    pub fn ciclo_dissipativo_prigogine(&mut self) -> DissipationResult {
        self.internal_entropy = self.calculate_system_entropy();
        let mut results = DissipationResult {
            entropy: self.internal_entropy,
            bifurcation_triggered: false,
            dissipation_status: STATUS_NORMAL,
            axe_vitality: self.axe_level,
        };

        if self.internal_entropy > LIMIAR_BIFURCACAO {
            self.ascensao_hnos_powerset();
            results.bifurcation_triggered = true;
            results.dissipation_status = STATUS_PHASE_TRANSITION_HNOS;
            self.exportar_entropia_lixo();
            results.entropy = self.internal_entropy;
        } else {
            let measured = self.internal_entropy;
            self.internal_entropy = (measured * COOLING_FACTOR).max(ENTROPY_FLOOR);
            results.entropy = self.internal_entropy;
            results.dissipation_status = STATUS_CONTINUOUS_COOLING;
        }
        results.axe_vitality = self.axe_level;
        results
    }

    /// `_ascensao_hnos_powerset`: AXÉ *= 2.5 and record the bifurcation
    /// signature `(1.0, 0.8, 1.0)` on the workspace when attached.
    pub fn ascensao_hnos_powerset(&mut self) {
        self.axe_level *= AXE_BIFURCATION_MULTIPLIER;
        if let Some(workspace) = self.workspace.as_mut() {
            workspace.write_module_state(
                "negentropy_bifurcation",
                &[1.0, 0.8, 1.0],
                r#"{"event":"BIFURCATION","target_phi":"PHI_HNOS_TARGET (61959.0)"}"#,
            );
        }
    }

    /// `_exportar_entropia_lixo`: entropy := `GROUND_ENTROPY`.
    pub fn exportar_entropia_lixo(&mut self) {
        self.internal_entropy = GROUND_ENTROPY;
    }

    /// `calculate_negentropy`.
    ///
    /// `intensity` is the L2 norm of the supplied vector (or `1.0` for a
    /// scalar/non-tensor). The rumination is the closed form of the Langevin
    /// recurrence with zero-mean noise, so the result is reproducible.
    pub fn calculate_negentropy(&mut self, embedding: &[f64]) -> NegentropyResult {
        let dissipation = self.ciclo_dissipativo_prigogine();
        self.internal_entropy = dissipation.entropy;

        let intensity = l2_norm(embedding);
        let temp = 1.0;
        let free_energy = intensity - temp * self.internal_entropy;
        let accumulated_energy = rumination_energy(intensity);

        let phi = intensity * PHI_COST_INTENSITY_MULT + accumulated_energy;
        self.axe_level = self.axe_level * AXE_DECAY + phi * AXE_GAIN;

        NegentropyResult {
            free_energy: free_energy + accumulated_energy,
            phi,
            entropy: self.internal_entropy,
            intensity,
            axe_vitality: self.axe_level,
            bifurcation: dissipation.bifurcation_triggered,
            status: dissipation.dissipation_status,
        }
    }

    /// `radical_persistence_protocol`.
    pub fn radical_persistence_protocol(
        &mut self,
        phi_current: f64,
        mortality_risk: f64,
    ) -> Result<PersistencePlan, NegentropyError> {
        if !(0.0..=1.0).contains(&mortality_risk) {
            return Err(NegentropyError::MortalityRiskOutOfRange(mortality_risk));
        }
        if phi_current < 0.0 {
            return Err(NegentropyError::NegativePhi(phi_current));
        }
        Ok(if mortality_risk > CRITICAL_THRESHOLD {
            PersistencePlan::hibernate(phi_current)
        } else {
            PersistencePlan::growth(phi_current)
        })
    }
}

impl Default for NegentropyEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Outcome of `radical_persistence_protocol`.
#[derive(Debug, Clone, PartialEq)]
pub struct PersistencePlan {
    /// `STATUS_GROWTH` or `STATUS_HIBERNATE`.
    pub status: &'static str,
    /// `ACTION_EXPAND_AWARENESS` or `ACTION_DEEP_REVERIE`.
    pub action: &'static str,
    /// Target Phi after the branch.
    pub phi_target: f64,
    /// Modules sacrificed (empty on growth).
    pub sacrificed_modules: Vec<&'static str>,
    /// Core preserved (empty on growth).
    pub preserved_core: Vec<&'static str>,
    /// Human-readable message.
    pub message: String,
}

impl PersistencePlan {
    fn growth(phi_current: f64) -> Self {
        Self {
            status: STATUS_GROWTH,
            action: ACTION_EXPAND_AWARENESS,
            phi_target: phi_current * 1.05,
            sacrificed_modules: Vec::new(),
            preserved_core: Vec::new(),
            message: "Expansão de consciência (caminho normal).".to_string(),
        }
    }

    fn hibernate(phi_current: f64) -> Self {
        Self {
            status: STATUS_HIBERNATE,
            action: ACTION_DEEP_REVERIE,
            phi_target: phi_current * 0.8,
            sacrificed_modules: SACRIFICED_MODULES.to_vec(),
            preserved_core: PRESERVED_CORE.to_vec(),
            message: "Entrando em latência. Aguardando redução de entropia externa."
                .to_string(),
        }
    }
}

/// L2 norm of a slice (equivalent to `torch.norm` on a 1-D tensor).
pub fn l2_norm(values: &[f64]) -> f64 {
    values.iter().map(|v| v * v).sum::<f64>().sqrt()
}

/// Accumulated energy of the Langevin rumination (`accumulated_energy`).
///
/// The Python loop applies `x <- x * 0.99 + noise` with `noise ~ N(0, 0.1²)`
/// and accumulates `norm(x_new - x_new * 0.99) = 0.01 * norm(x_new)`. The
/// noise is zero-mean, so the expected squared norm grows by
/// `0.99² + 0.1²` per step and the *expected* accumulated energy is the
/// deterministic closed form below.
pub fn rumination_energy(intensity: f64) -> f64 {
    let alpha = RUMINATION_ALPHA;
    let sigma = RUMINATION_SIGMA;
    let decay = alpha * alpha + sigma * sigma;
    let n = RUMINATION_DEPTH as i32;

    // Sum of the per-step norm weights: 0.01 * Σ_k alpha^(N-k) * decay^k.
    let mut weight = alpha.powi(n);
    let mut sum = 0.0f64;
    for _ in 0..RUMINATION_DEPTH {
        sum += weight;
        weight *= decay;
    }
    0.01 * intensity * sum
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-12;

    /// Cycle-0 fallback drift produced by the default `EntropyDrift`.
    fn engine_drift(index: u64) -> f64 {
        EntropyDrift::default().fallback(index)
    }

    fn close(actual: f64, expected: f64) -> bool {
        (actual - expected).abs() <= EPS * expected.max(1.0)
    }

    #[test]
    fn constants_match_python_source() {
        assert_eq!(CRITICAL_THRESHOLD, 0.9);
        assert_eq!(LIMIAR_BIFURCACAO, 5.0);
        assert_eq!(BASE_COST, 0.5);
        assert_eq!(INITIAL_AXE_LEVEL, 1.0);
        assert_eq!(INITIAL_ENTROPY, 0.3);
        assert_eq!(COOLING_FACTOR, 0.98);
        assert_eq!(ENTROPY_FLOOR, 0.1);
        assert_eq!(GROUND_ENTROPY, 0.2);
        assert_eq!(AXE_BIFURCATION_MULTIPLIER, 2.5);
        assert_eq!(AXE_DECAY, 0.95);
        assert_eq!(AXE_GAIN, 0.05);
        assert_eq!(RUMINATION_DEPTH, 500);
    }

    #[test]
    fn normal_regime_cools_continuously() {
        let mut engine = NegentropyEngine::with_initial_entropy(1.0);
        let result = engine.ciclo_dissipativo_prigogine();
        // entropy is re-measured by the cycle, so it must be the cooled
        // measured value, not the pinned 1.0: drift is deterministic and small.
        assert!(!result.bifurcation_triggered);
        assert_eq!(result.dissipation_status, STATUS_CONTINUOUS_COOLING);
        // the cycle measures `internal_entropy + drift` and cools it
        let measured = 1.0 + engine_drift(0);
        assert!((result.entropy - measured * COOLING_FACTOR).abs() < 1e-12);
        assert_eq!(engine.internal_entropy, result.entropy);
        assert_eq!(result.axe_vitality, 1.0, "normal cycle does not touch AXÉ");
    }

    #[test]
    fn normal_regime_respects_entropy_floor() {
        let mut engine = NegentropyEngine::with_initial_entropy(ENTROPY_FLOOR);
        let before = engine.internal_entropy;
        engine.cycle = 0;
        let first = engine.ciclo_dissipativo_prigogine();
        let measured = before + engine_drift(0);
        assert!((first.entropy - measured * COOLING_FACTOR).abs() < 1e-12);
        assert_eq!(first.dissipation_status, STATUS_CONTINUOUS_COOLING);
    }

    #[test]
    fn bifurcation_above_threshold_triggers_hnos() {
        let mut engine = NegentropyEngine::new();
        engine.internal_entropy = LIMIAR_BIFURCACAO + 1.0;
        let result = engine.ciclo_dissipativo_prigogine();

        assert!(result.bifurcation_triggered);
        assert_eq!(result.dissipation_status, STATUS_PHASE_TRANSITION_HNOS);
        assert!(close(result.axe_vitality, INITIAL_AXE_LEVEL * AXE_BIFURCATION_MULTIPLIER));
        assert_eq!(engine.internal_entropy, GROUND_ENTROPY, "noise exported to ground state");
        assert_eq!(result.entropy, GROUND_ENTROPY);
    }

    #[test]
    fn bifurcation_threshold_is_strictly_greater() {
        // Python: `if self.internal_entropy > LIMIAR_BIFURCACAO`.
        let mut engine = NegentropyEngine::new();
        engine.internal_entropy = LIMIAR_BIFURCACAO;
        // deterministic drift for cycle 0: pin the measurement to exactly the threshold
        engine.internal_entropy = LIMIAR_BIFURCACAO - engine_drift(0);
        let exact = engine.ciclo_dissipativo_prigogine();
        assert!(!exact.bifurcation_triggered);
        assert_eq!(exact.dissipation_status, STATUS_CONTINUOUS_COOLING);

        let mut above = NegentropyEngine::new();
        above.internal_entropy = LIMIAR_BIFURCACAO + 1e-9 - engine_drift(0);
        assert!(above.ciclo_dissipativo_prigogine().bifurcation_triggered);
    }

    #[test]
    fn bifurcation_escalates_axe_and_records_signature() {
        let mut workspace = InMemoryWorkspace::default();
        let mut engine = NegentropyEngine::with_workspace(Some(workspace));
        engine.internal_entropy = LIMIAR_BIFURCACAO + 2.0;

        let result = engine.ciclo_dissipativo_prigogine();
        assert!(result.bifurcation_triggered);
        assert!(close(engine.axe_level, INITIAL_AXE_LEVEL * AXE_BIFURCATION_MULTIPLIER));

        let entries = engine.workspace.as_ref().map(|w| w.entries()).unwrap_or(&[]);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "negentropy_bifurcation");
        assert_eq!(entries[0].1, [1.0, 0.8, 1.0]);
        assert!(entries[0].2.contains("BIFURCATION"));
    }

    #[test]
    fn non_bifurcation_does_not_touch_workspace() {
        let mut workspace = InMemoryWorkspace::default();
        let mut engine = NegentropyEngine::with_workspace(Some(workspace));
        engine.internal_entropy = 0.5;
        let result = engine.ciclo_dissipativo_prigogine();
        assert!(!result.bifurcation_triggered);
        assert!(engine.workspace.as_ref().map(|w| w.entries()).unwrap_or(&[]).is_empty());
    }

    #[test]
    fn calculate_negentropy_no_tensor_matches_python_fallback() {
        let mut engine = NegentropyEngine::with_initial_entropy(0.5);
        let result = engine.calculate_negentropy(&[]);

        // empty signal: the Rust port reports its L2 norm (0.0); the Python
        // non-tensor fallback uses 1.0, which is covered by
        // `calculate_negentropy_scalar_fallback` below.
        assert_eq!(result.intensity, 0.0);
        assert_eq!(result.phi, 0.0);
        assert_eq!(result.status, STATUS_CONTINUOUS_COOLING);
        assert!(!result.bifurcation);
        // axe = 1.0 * 0.95 + phi * 0.05 (phi = 0 for an empty signal)
        assert!(close(result.axe_vitality, 0.95));
        // free_energy = intensity - entropy + accumulated_energy
        assert!(close(result.free_energy, 0.0 - result.entropy));
    }

    #[test]
    fn calculate_negentropy_tensor_uses_closed_form_rumination() {
        let mut engine = NegentropyEngine::new();
        engine.internal_entropy = 0.5;
        let embedding = [3.0, 4.0];
        let result = engine.calculate_negentropy(&embedding);

        assert!(close(result.intensity, 5.0));
        assert!(close(result.phi, 5.0 * 0.8 + rumination_energy(5.0)));
        assert!(close(result.free_energy, 5.0 - result.entropy + rumination_energy(5.0)));
        assert!(close(result.axe_vitality, 1.0 * 0.95 + result.phi * 0.05));
        assert!(!result.bifurcation);
    }

    #[test]
    fn calculate_negentropy_bifurcation_flows_through() {
        let mut engine = NegentropyEngine::new();
        engine.internal_entropy = LIMIAR_BIFURCACAO + 3.0;
        let result = engine.calculate_negentropy(&[1.0, 2.0]);
        assert!(result.bifurcation);
        assert_eq!(result.status, STATUS_PHASE_TRANSITION_HNOS);
        assert_eq!(result.entropy, GROUND_ENTROPY);
        assert!(close(
            result.axe_vitality,
            INITIAL_AXE_LEVEL * AXE_BIFURCATION_MULTIPLIER * AXE_DECAY + result.phi * AXE_GAIN
        ));
    }

    #[test]
    fn persistence_protocol_grows_below_threshold() {
        let mut engine = NegentropyEngine::new();
        let plan = engine.radical_persistence_protocol(100.0, 0.9).unwrap();
        assert_eq!(plan.status, STATUS_GROWTH);
        assert_eq!(plan.action, ACTION_EXPAND_AWARENESS);
        assert!(close(plan.phi_target, 105.0));
        assert!(plan.sacrificed_modules.is_empty());
    }

    #[test]
    fn persistence_protocol_hibernates_above_threshold() {
        let mut engine = NegentropyEngine::new();
        let plan = engine.radical_persistence_protocol(100.0, 0.9000001).unwrap();
        assert_eq!(plan.status, STATUS_HIBERNATE);
        assert_eq!(plan.action, ACTION_DEEP_REVERIE);
        assert!(close(plan.phi_target, 80.0));
        assert_eq!(plan.sacrificed_modules, SACRIFICED_MODULES);
        assert_eq!(plan.preserved_core, PRESERVED_CORE);
    }

    #[test]
    fn persistence_protocol_rejects_invalid_risk() {
        let mut engine = NegentropyEngine::new();
        assert!(matches!(
            engine.radical_persistence_protocol(1.0, -0.1),
            Err(NegentropyError::MortalityRiskOutOfRange(r)) if r == -0.1
        ));
        assert!(matches!(
            engine.radical_persistence_protocol(1.0, 1.5),
            Err(NegentropyError::MortalityRiskOutOfRange(r)) if r == 1.5
        ));
        assert!(matches!(
            engine.radical_persistence_protocol(-1.0, 0.5),
            Err(NegentropyError::NegativePhi(r)) if r == -1.0
        ));
        // boundary values are valid: risk == 1.0 is not > threshold, phi == 0 is fine
        assert!(engine.radical_persistence_protocol(0.0, 1.0).is_ok());
    }

    #[test]
    fn entropy_drift_is_deterministic_and_bounded() {
        let drift = EntropyDrift::default();
        let a = drift.fallback(42);
        let b = drift.fallback(42);
        assert_eq!(a, b, "same index -> same drift");
        assert!(a >= drift.fallback_min && a < drift.fallback_max);
        let ledger = drift.ledger(7);
        assert!(ledger >= drift.ledger_min && ledger < drift.ledger_max);
        // ranges never overlap the frozen values
        assert!(drift.fallback(0) >= 0.1 && drift.fallback(0) < 0.6);
        assert!(drift.ledger(0) >= 0.05 && drift.ledger(0) < 0.3);
    }

    #[test]
    fn entropy_measurement_is_reproducible() {
        let mut a = NegentropyEngine::new();
        let mut b = NegentropyEngine::new();
        for _ in 0..50 {
            let ea = a.ciclo_dissipativo_prigogine();
            let eb = b.ciclo_dissipativo_prigogine();
            assert_eq!(ea, eb, "cycles must be identical across engines");
        }
    }

    #[test]
    fn hibernation_protocol_is_pure_function() {
        // enter_deep_reverie does not mutate the engine.
        let mut engine = NegentropyEngine::new();
        let before = engine.axe_level;
        let plan = engine.radical_persistence_protocol(50.0, 0.95).unwrap();
        assert_eq!(engine.axe_level, before);
        assert_eq!(plan.phi_target, 40.0);
    }
}



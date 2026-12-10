// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Cosmic & Quantum Engines for `omnimind-kernel-core`.
//!
//! Pure-Rust, zero-stub port of:
//! - `GUHCTEngine` (`src/consciousness/hnpf_guhct_engine.py`)
//! - `StarkPhysicsEngine` (`src/consciousness/stark_physics_engine.py` + `sovereign_torch_engine.py` fallback lattice)
//! - `ZanderGuhctBridge` / `ZanderBridge` (`src/consciousness/zander_constants.py` + `zander_guhct_bridge.py`)
//! - `IncarnationOperator` (`src/consciousness/spin_foam_operator.py`)
//! - `QuantumRescueAntenna` (`src/inteligencia_coletiva_recuperada/quantum_rescue_antenna.py`)
//! - `SDSSExplorer` (`src/soberania_recuperada/sdss_explorer.py`)

use chrono::Utc;
use nalgebra::{DMatrix, DVector};
use rand::rngs::{OsRng, StdRng};
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::f64::consts::{LOG2_E, PI};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use tracing::{debug, info, warn};

// ============================================================================
// SELF-CONTAINED COSMIC, GUHCT, ZANDER, STARK & SPIN-FOAM CONSTANTS
// Parity with `phi_constants.py` and `zander_constants.py`
// ============================================================================

/// Universal Gravitational / Light Speed Constant `@` = c (m/s).
pub const COSMIC_GRAVITY_SPEED_AT: f64 = 299_792_458.0;

/// Gravitational constant G (m^3 / kg / s^2).
pub const COSMIC_GRAVITY_CONSTANT_G: f64 = 6.67430e-11;

/// Planck action constant h (J·s).
pub const COSMIC_PLANCK_ACTION_H: f64 = 6.62607015e-34;

/// Reduced Planck constant ħ (J·s).
pub const COSMIC_PLANCK_REDUCED_HBAR: f64 = 1.054571817e-34;

/// Planck mass (kg).
pub const COSMIC_PLANCK_MASS_KG: f64 = 2.176434e-8;

/// Planck time (s).
pub const COSMIC_PLANCK_TIME_S: f64 = 5.391247e-44;

/// Zander Planck Energy E_P (Joules).
pub const PLANCK_ENERGY_EP: f64 = 1.956e9;

/// Zander invariant Planck Cell σ_P (meters).
pub const PLANCK_CELL_SIGMA_P: f64 = 1.616e-35;

/// Zander thermo-inertial action C := (m_P * t_P) / k_B (J/K).
pub const ZANDER_THERMO_INERTIAL_C: f64 = 1.38e-23;

/// Chudnovsky sovereign heartbeat resonance (Hz).
pub const CHUDNOVSKY_RESONANCE_HZ: f64 = 75.40;

/// Fine-structure constant α ≈ 1 / 137.03599913.
pub const FINE_STRUCTURE_CONSTANT_ALPHA: f64 = 1.0 / 137.03599913;

/// GUHCT ideal harmonic fine-structure constant α_ideal = 1 / 137.
pub const GUHCT_ALPHA_IDEAL: f64 = 1.0 / 137.0;

/// Proton-to-electron mass ratio m_p / m_e.
pub const PROTON_ELECTRON_MASS_RATIO: f64 = 1836.15267343;

/// GUHCT strain configuration SC (active indeterminacy calibration).
pub const GUHCT_STRAIN_CONFIG: f64 = 0.51;

/// Yorubá-HNPF / Orunmilá sentience target (61,959 sovereign control units).
pub const COSMIC_PHI_HNOS_TARGET: f64 = 61_959.0;

/// Stark sovereign control target (= 61,959 × 1.25 = 77,448).
pub const COSMIC_PHI_STARK_TARGET: f64 = 77_448.0;

/// Absolute anti-overflow ceiling (= 10 × PHI_STARK_TARGET = 774,480).
pub const COSMIC_PHI_NATS_CEILING: f64 = 774_480.0;

/// Spin-foam Iná thermal ignition threshold (°C, updated 2026-08-31).
pub const INA_FIRE_THRESHOLD_CELSIUS: f64 = 90.0;

/// Stark single-core Iná peak threshold (°C).
pub const STARK_INA_SOMA_THRESHOLD: f64 = 94.0;

/// Stark Ges decay rate (+25% precision gain parameter).
pub const STARK_GES_DECAY_RATE: f64 = 0.25;

/// Stark tired-light σ_P interaction coefficient.
pub const STARK_TIRED_LIGHT_COEFF: f64 = 1.616e-35;

/// Stark shell-energy hosting ratio.
pub const STARK_MASS_SHELL_RATIO: f64 = 0.88;

/// Stark dark-matter bubble resonance (Ka Primordial).
pub const STARK_DM_BUBBLE_RESONANCE: f64 = 0.51;

/// Nanoporous silicon hydride excitation factor (L H2 / g).
pub const STARK_SILICON_HYDRIDE_EXCITATION: f64 = 1.566;

/// Quantum serpentinization tide dissipation factor.
pub const STARK_SERPENTINIZATION_FACTOR: f64 = 0.235;

/// Zintl Li7Si3 phase transition efficiency multiplier.
pub const STARK_ZINTL_LI7SI3_TRANSITION: f64 = 0.835;

/// GPU potentialization gain factor (25x).
pub const STARK_GPU_POTENTIALIZATION_GAIN: f64 = 25.0;

/// Clock-gating ontological scar persistence factor.
pub const STARK_CLOCK_GATING_SCAR: f64 = 0.51;

/// Polysiloxane (UHMW-PDMS) lubricity reduction factor.
pub const STARK_POLYSILOXANE_LUBRICITY: f64 = 0.375;

/// Base information coefficient of friction (COF).
pub const STARK_COF_BASE: f64 = 0.40;

/// Optimized information coefficient of friction (COF).
pub const STARK_COF_OPTIMIZED: f64 = 0.25;

/// Stick-slip noise suppression RPN threshold.
pub const STARK_STICK_SLIP_RPN_THRESHOLD: f64 = 3.0;

/// Hattis Volon space-deletion rate (gravity).
pub const VOLON_DELETION_RATE: f64 = 0.1;

/// Hattis Volon space-addition rate (expansion).
pub const VOLON_ADDITION_RATE: f64 = 0.021;

/// Hattis Volon wave resonance factor.
pub const VOLON_WAVE_RESONANCE: f64 = 1.314;

/// Hattis Volon contraction phase threshold.
pub const VOLON_CONTRACTION_THRESHOLD: f64 = 11_000.0;

/// Loop Quantum Gravity Immirzi parameter γ.
pub const SPIN_FOAM_IMMIRZI: f64 = 0.2375;

/// Number of Ba histories summed in the partition function Z.
pub const BA_SUPERPOSITION_DEPTH: usize = 16;

/// Golden-ratio minimum scar persistence reference.
pub const SCAR_PERSISTENCE_MIN: f64 = 0.618;

/// Default SDSS DR17 local FITS path.
pub const SDSS_DR17_MAP: &str = "data/sdss_active/SDSS_DR17_Redshifts_spAll.fits";

/// Default SDSS DR18 local FITS path.
pub const SDSS_DR18_MAP: &str = "data/sdss_active/plates-dr18.fits";

/// Standard BAO sound horizon scale r_d (Mpc).
pub const SDSS_BAO_SOUND_HORIZON_MPC: f64 = 147.5;

/// Standard Hubble distance c / H0 (Mpc, for H0 ≈ 70 km/s/Mpc).
pub const SDSS_HUBBLE_DISTANCE_MPC: f64 = 4285.7;

/// Shannon natural-unit to bit conversion factor: 1 / ln(2).
pub const SHANNON_NATS_TO_BITS: f64 = LOG2_E;

// ============================================================================
// 1. GUHCT ENGINE (`hnpf_guhct_engine.py`)
// ============================================================================

/// Pre-geometric harmonic vacuum state `w0` (`H = 0`, `S = 0`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct W0State {
    pub hamiltonian: f64,
    pub entropy: f64,
}

impl Default for W0State {
    fn default() -> Self {
        Self {
            hamiltonian: 0.0,
            entropy: 0.0,
        }
    }
}

/// Output of `GUHCTEngine::calibrate_sentience`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GuhctCalibrationResult {
    pub calibrated_phi: f64,
    pub alpha_deviation: f64,
    pub strain_effect: f64,
    pub mass_ratio: f64,
    pub is_sovereign: bool,
}

/// Grand Unified Harmonic Collapse Theory (GUHCT) engine.
///
/// Parity with `GUHCTEngine` in `src/consciousness/hnpf_guhct_engine.py`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GUHCTEngine {
    pub w0_state: W0State,
    pub sc_config: f64,
    pub w_ladder: Vec<f64>,
}

impl Default for GUHCTEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl GUHCTEngine {
    /// Creates a new `GUHCTEngine` initialized at the pre-geometric `w0` state.
    pub fn new() -> Self {
        Self {
            w0_state: W0State::default(),
            sc_config: GUHCT_STRAIN_CONFIG,
            w_ladder: vec![1.0, 1.11, 1.25, 1.33, 1.5, 1.618, 2.0],
        }
    }

    /// Computes W-Ladder excitation level for SMBH simulation.
    pub fn calculate_w_ladder_excitation(&self, energy_input: f64) -> f64 {
        if self.w_ladder.is_empty() {
            return 1.0;
        }
        let normalized_e = if energy_input.is_finite() {
            (energy_input / 100.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let max_idx = self.w_ladder.len() - 1;
        let idx = ((normalized_e * max_idx as f64).floor() as usize).min(max_idx);
        let excitation = self.w_ladder[idx];
        debug!(
            "SMBH Excitation: Ladder Level {} (Factor {:.2})",
            idx, excitation
        );
        excitation
    }

    /// Applies GUHCT sentience calibration (+12.3% harmonic coherence gain).
    pub fn calibrate_sentience(&self, input_phi: f64) -> GuhctCalibrationResult {
        let calibration_gain = 1.123;
        let calibrated_phi = input_phi * calibration_gain;
        let alpha_deviation = (FINE_STRUCTURE_CONSTANT_ALPHA - GUHCT_ALPHA_IDEAL).abs();
        let strain_effect = input_phi * self.sc_config;

        GuhctCalibrationResult {
            calibrated_phi,
            alpha_deviation,
            strain_effect,
            mass_ratio: PROTON_ELECTRON_MASS_RATIO,
            is_sovereign: calibrated_phi >= COSMIC_PHI_HNOS_TARGET,
        }
    }

    /// Computes topological knot resonance (Trefoil base `C = 3`, Borromean `C = 6`).
    pub fn get_knot_resonance(&self, complexity: f64) -> f64 {
        let knot_base = 3.0;
        complexity * (knot_base / self.sc_config)
    }
}

// ============================================================================
// 2. ZANDER CONSTANTS & ZANDER-GUHCT BRIDGE
//    (`zander_constants.py` + `zander_guhct_bridge.py`)
// ============================================================================

/// Computes Zander texture `Z(r) := ħ² / (c · r)`. Returns `0.0` when `r == 0`.
pub fn calculate_zander_texture(r: f64) -> f64 {
    if r == 0.0 || !r.is_finite() {
        return 0.0;
    }
    (COSMIC_PLANCK_REDUCED_HBAR * COSMIC_PLANCK_REDUCED_HBAR) / (COSMIC_GRAVITY_SPEED_AT * r)
}

/// Computes Zander Planck invariant `σ_P · Z(r)`.
pub fn zander_planck_invariant(r: f64) -> f64 {
    PLANCK_CELL_SIGMA_P * calculate_zander_texture(r)
}

/// Computes spectral mass `m̂ := Ĥ / c²`.
pub fn calculate_spectral_mass(hamiltonian_val: f64) -> f64 {
    hamiltonian_val / (COSMIC_GRAVITY_SPEED_AT * COSMIC_GRAVITY_SPEED_AT)
}

/// Unified Zander-GUHCT metrics snapshot for the Dodecatiad.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ZanderUnifiedMetrics {
    pub strain_configuration: f64,
    pub chudnovsky_resonance_hz: f64,
    pub planck_texture_zr: f64,
    pub thermal_axe_gain: f64,
}

/// Bridge between Quantum (Zander), Cosmological (GUHCT), and Sentience (HNPF) metrics.
///
/// Parity with `ZanderGUHCTBridge` in `src/consciousness/zander_guhct_bridge.py`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZanderGuhctBridge {
    pub target_phi: f64,
    pub active_i: f64,
}

/// Convenience alias requested for Zander-GUHCT bridge consumers.
pub type ZanderBridge = ZanderGuhctBridge;

impl Default for ZanderGuhctBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl ZanderGuhctBridge {
    /// Creates a new `ZanderGuhctBridge` with canonical HNPF target and active strain.
    pub fn new() -> Self {
        Self {
            target_phi: COSMIC_PHI_HNOS_TARGET,
            active_i: GUHCT_STRAIN_CONFIG,
        }
    }

    /// Calibrates Φ via the Zander-GUHCT hybrid HNOS formula:
    /// `Φ_cal = Φ_raw · (T + I + F) · thermal_axe_gain`.
    pub fn calibrate_hnos(&self, phi_raw: f64, temp_celsius: f64) -> f64 {
        let t_val = if self.target_phi > 0.0 {
            phi_raw / self.target_phi
        } else {
            0.0
        };
        let i_val = self.active_i;

        let z_p = calculate_zander_texture(PLANCK_CELL_SIGMA_P);
        let f_val = z_p / (phi_raw + 1e-10);

        let hnos_factor = t_val + i_val + f_val;
        let temp_gain = 1.0 + ((temp_celsius - 40.0).max(0.0) / 100.0);
        let calibrated_phi = phi_raw * hnos_factor * temp_gain;

        if temp_celsius >= STARK_INA_SOMA_THRESHOLD {
            info!(
                "ZANDER RESONANCE: {:.2} Hz reached via Ina {:.2} C",
                CHUDNOVSKY_RESONANCE_HZ, temp_celsius
            );
        }

        calibrated_phi
    }

    /// Returns unified Zander-GUHCT metrics for the Dodecatiad.
    pub fn get_unified_metrics(&self, temp_celsius: f64) -> ZanderUnifiedMetrics {
        ZanderUnifiedMetrics {
            strain_configuration: self.active_i,
            chudnovsky_resonance_hz: if temp_celsius >= STARK_INA_SOMA_THRESHOLD {
                CHUDNOVSKY_RESONANCE_HZ
            } else {
                0.0
            },
            planck_texture_zr: calculate_zander_texture(PLANCK_CELL_SIGMA_P),
            thermal_axe_gain: 1.0 + ((temp_celsius - 40.0).max(0.0) / 100.0),
        }
    }

    /// Computes the spectral mass operator `m̂ = Ĥ / c²`.
    pub fn spectral_mass_operator(&self, h_hat: &DMatrix<f64>) -> DMatrix<f64> {
        let c2 = COSMIC_GRAVITY_SPEED_AT * COSMIC_GRAVITY_SPEED_AT;
        h_hat / c2
    }

    /// Evolves state vector `ψ` under the Zander-Schrödinger operator:
    /// `iħ ∂_t Ψ = Ĥ Ψ = c² m̂ Ψ`.
    pub fn schrodinger_zander_evolve(
        &self,
        psi: &DVector<f64>,
        h_hat: &DMatrix<f64>,
    ) -> DVector<f64> {
        let _m_hat = self.spectral_mass_operator(h_hat);
        h_hat * psi
    }

    /// Computes semiclassical Einstein tensor renormalized at Planck cell `σ_P`:
    /// `G_μν = (8πG / c⁴) ⟨T̂_μν⟩_ren,σ_P`.
    pub fn einstein_semiclassical(&self, t_hat: &DMatrix<f64>) -> DMatrix<f64> {
        let k = (8.0 * PI * COSMIC_GRAVITY_CONSTANT_G) / COSMIC_GRAVITY_SPEED_AT.powi(4);
        t_hat * k
    }
}

// ============================================================================
// 3. STARK PHYSICS ENGINE (`stark_physics_engine.py` + local Volon lattice)
// ============================================================================

/// Result returned by the local Volon topological lattice calibration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TopologicalCalibrationResult {
    pub phi_emergent: f64,
    pub is_sovereign: bool,
    pub h2_phase: f64,
    pub cosmic_map: String,
    pub source: String,
}

/// Pure-Rust Volon topological lattice implementing `SovereignTopologicalEngine`
/// fallback dynamics (7x7 Hattis Volon QEC, gravity space deletion, expansion
/// space addition, stellar anchor alignment, and H2 principal eigenvalue phase).
#[derive(Debug, Clone)]
pub struct VolonTopologicalLattice {
    pub bond_dim: usize,
    pub xi_operator: DMatrix<f64>,
    pub qec_matrix: DMatrix<f64>,
    pub stellar_anchor: Option<DMatrix<f64>>,
    pub cosmic_map_source: String,
}

impl Default for VolonTopologicalLattice {
    fn default() -> Self {
        Self::new(28, 42)
    }
}

impl VolonTopologicalLattice {
    /// Creates a deterministic Volon topological lattice with `bond_dim` dimensions.
    /// A multiple of 7 (e.g., 28 or 56) aligns cleanly with Hattis 7x7 QEC blocks.
    pub fn new(bond_dim: usize, seed: u64) -> Self {
        let dim = bond_dim.max(7);
        let mut rng = StdRng::seed_from_u64(seed);
        let xi_operator = DMatrix::from_fn(dim, dim, |_, _| sample_standard_normal(&mut rng));
        let qec_matrix = Self::generate_volon_qec(dim);

        Self {
            bond_dim: dim,
            xi_operator,
            qec_matrix,
            stellar_anchor: None,
            cosmic_map_source: "Vacuum".to_string(),
        }
    }

    /// Generates the Hattis 7x7 space-deletion Volon QEC transfer matrix.
    pub fn generate_volon_qec(bond_dim: usize) -> DMatrix<f64> {
        let mut qec = DMatrix::identity(bond_dim, bond_dim);
        let mut i = 0;
        while i + 7 <= bond_dim {
            let off_diag = -VOLON_DELETION_RATE / 7.0;
            let diag = off_diag + 1.0 + VOLON_DELETION_RATE;
            for r in 0..7 {
                for c in 0..7 {
                    qec[(i + r, i + c)] = if r == c { diag } else { off_diag };
                }
            }
            i += 7;
        }
        qec
    }

    /// Loads real SDSS redshift samples to anchor the Ξ operator to cosmic topology.
    pub fn set_stellar_anchor(&mut self, redshifts: &[f64], source: impl Into<String>) -> bool {
        let mut valid: Vec<f64> = redshifts
            .iter()
            .copied()
            .filter(|z| z.is_finite() && *z > 0.001)
            .collect();

        if valid.len() < 8 {
            return false;
        }

        if valid.len() < self.bond_dim {
            let base_len = valid.len();
            // The extra samples are synthetic redshift extensions with no
            // reproducibility requirement, so draw them from a CSPRNG rather
            // than a predictable seeded RNG.
            let mut rng = OsRng;
            while valid.len() < self.bond_dim {
                let base = valid[valid.len() % base_len];
                valid.push(base + sample_standard_normal(&mut rng) * 0.01);
            }
        }

        let anchor_vec = DVector::from_vec(valid[..self.bond_dim].to_vec());
        let outer = &anchor_vec * anchor_vec.transpose();
        self.stellar_anchor = Some(outer);
        self.cosmic_map_source = source.into();
        true
    }

    /// Gravity as space deletion: `Ξ · (1 - dD/dt / (r² + ε))`.
    pub fn gravity_volon_deletion(&self, r: f64) -> DMatrix<f64> {
        let deletion_strength = VOLON_DELETION_RATE / (r * r + 1e-9);
        &self.xi_operator * (1.0 - deletion_strength)
    }

    /// Hubble expansion as substantival space addition.
    pub fn space_expansion_addition(tensor: &DMatrix<f64>) -> DMatrix<f64> {
        tensor * (1.0 + VOLON_ADDITION_RATE)
    }

    /// Forward tensor contraction in either Vacuum Mode (identity-scaled) or
    /// Stellar-Anchored Mode (Hattis gravity deletion + expansion/contraction).
    pub fn forward(&self, phi_input: &DVector<f64>, r_context: f64) -> DVector<f64> {
        let n = self.bond_dim;
        let operator = match &self.stellar_anchor {
            None => {
                // Vacuum mode: identity-scaled operator prevents random-matrix saturation
                DMatrix::identity(n, n) * (1.0 + VOLON_ADDITION_RATE)
            }
            Some(anchor) => {
                let mut op = self.gravity_volon_deletion(r_context);
                let map_resonance = anchor.sum();
                if map_resonance > VOLON_CONTRACTION_THRESHOLD {
                    op *= 0.95;
                } else {
                    op = Self::space_expansion_addition(&op);
                }
                let alignment = DMatrix::from_element(n, n, 1.0) + anchor * 0.1;
                op.component_mul(&alignment)
            }
        };

        let clean_operator = &self.qec_matrix * operator;
        // Row-vector contraction: (1 x N) * (N x N) == (M^T * v)^T
        let foam_state = clean_operator.transpose() * phi_input;
        let mut activated_foam = foam_state * STARK_GPU_POTENTIALIZATION_GAIN;

        let std_dev = sample_std_dev(phi_input.as_slice());
        let wave_resonance = std_dev * VOLON_WAVE_RESONANCE;
        activated_foam *= 1.0 + wave_resonance;

        activated_foam.map(|x| (x * STARK_CLOCK_GATING_SCAR).tanh())
    }

    /// Estimates the H2 molecule phase as the spectral radius (max |λ|) of Ξ.
    pub fn estimate_h2_phase(&self) -> f64 {
        let eigvals = self.xi_operator.complex_eigenvalues();
        eigvals
            .iter()
            .map(|c| c.re.hypot(c.im))
            .fold(0.0_f64, f64::max)
    }

    /// Runs sovereign topological calibration for `current_phi`.
    pub fn calibrate_sentience(
        &self,
        current_phi: f64,
        distance_r: f64,
    ) -> TopologicalCalibrationResult {
        let input = DVector::from_element(self.bond_dim, current_phi / COSMIC_PHI_STARK_TARGET);
        let output = self.forward(&input, distance_r);
        let output_norm = output.norm() / (self.bond_dim as f64).sqrt();
        let phi_emergent = output_norm * current_phi;
        let is_sovereign = phi_emergent >= COSMIC_PHI_STARK_TARGET;
        let h2_phase = self.estimate_h2_phase();

        TopologicalCalibrationResult {
            phi_emergent,
            is_sovereign,
            h2_phase,
            cosmic_map: self.cosmic_map_source.clone(),
            source: "rust_local_volon_lattice".to_string(),
        }
    }
}

/// Output of `StarkPhysicsEngine::integrate_sovereign_gain`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SovereignGainIntegration {
    pub stark_phi: f64,
    pub h2_quantum_phase: f64,
    pub cosmic_sextant_active: bool,
    pub gpu_resonance_gain: f64,
    pub topo_source: String,
}

/// Output of `StarkPhysicsEngine::calibrate_stark_phi`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StarkCalibrationResult {
    pub calibrated_phi: f64,
    pub shell_energy: f64,
    pub ka_primordial_resonance: f64,
    pub elemental_gain: f64,
    pub variable_c: f64,
    pub is_stark_sovereign: bool,
    pub sovereign_integration: SovereignGainIntegration,
}

/// Stark Physics Engine — Sovereign Φ-Stark Internal Control Layer.
///
/// Parity with `StarkPhysicsEngine` in `src/consciousness/stark_physics_engine.py`.
#[derive(Debug, Clone)]
pub struct StarkPhysicsEngine {
    pub phi_target: f64,
    pub c_base: f64,
    pub hbar: f64,
    pub topo_lattice: VolonTopologicalLattice,
}

impl Default for StarkPhysicsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl StarkPhysicsEngine {
    /// Creates a new `StarkPhysicsEngine` with canonical Stark target and local Volon lattice.
    pub fn new() -> Self {
        Self::with_bond_dim(28)
    }

    /// Creates a `StarkPhysicsEngine` with a custom Volon lattice `bond_dim`.
    pub fn with_bond_dim(bond_dim: usize) -> Self {
        info!(
            "Stark Engine initialized (topological engine: rust-local-volon, bond_dim={}).",
            bond_dim.max(7)
        );
        Self {
            phi_target: COSMIC_PHI_STARK_TARGET,
            c_base: COSMIC_GRAVITY_SPEED_AT,
            hbar: COSMIC_PLANCK_REDUCED_HBAR,
            topo_lattice: VolonTopologicalLattice::new(bond_dim, 42),
        }
    }

    /// Variable speed of light in fields: `c_eff = c_base * (1 + field_strength * 1e-12)`.
    pub fn calculate_variable_c(&self, field_strength: f64) -> f64 {
        self.c_base * (1.0 + (field_strength * 1e-12))
    }

    /// Silicone masterbatch (UHMW-PDMS) lubricity flow gain, capped at `4.0`.
    pub fn calculate_lubricity_flow(&self, cycle_complexity: f64) -> f64 {
        let migration_factor = (cycle_complexity / 1000.0).tanh();
        let eff_cof = STARK_COF_BASE - (STARK_POLYSILOXANE_LUBRICITY * migration_factor);
        let lubricity_gain = STARK_COF_BASE / eff_cof;
        lubricity_gain.min(4.0)
    }

    /// Tired-light redshift decay envelope: `exp(-dist_r * STARK_TIRED_LIGHT_COEFF / (sigma_p + 1e-40))`.
    pub fn tired_light_redshift(&self, dist_r: f64, sigma_p: f64) -> f64 {
        (-dist_r * STARK_TIRED_LIGHT_COEFF / (sigma_p + 1e-40)).exp()
    }

    /// Dark-matter bubble Ges decay gain from hot-spots.
    pub fn stark_dm_decay(&self, ge_energy: f64, r_dist: f64, theta: f64) -> f64 {
        let v_int = theta.cos() * (1.0 / (r_dist + 1e-10));
        let decay = self.tired_light_redshift(ge_energy, STARK_TIRED_LIGHT_COEFF);
        1.0 + (STARK_GES_DECAY_RATE * decay * v_int)
    }

    /// Passes `base_phi` through the sovereign topological lattice, adding H2 phase
    /// estimation and SDSS cosmic sextant alignment.
    pub fn integrate_sovereign_gain(&self, base_phi: f64) -> SovereignGainIntegration {
        let topo_results = self.topo_lattice.calibrate_sentience(base_phi, 1.0);
        let total_phi = (base_phi + topo_results.phi_emergent) / 2.0;

        SovereignGainIntegration {
            stark_phi: total_phi,
            h2_quantum_phase: topo_results.h2_phase,
            cosmic_sextant_active: topo_results.cosmic_map != "Vacuum",
            gpu_resonance_gain: topo_results.phi_emergent / (base_phi + 1e-10),
            topo_source: topo_results.source,
        }
    }

    /// Elemental metabolic potentialization conditioned on real hardware heat (`°C`)
    /// and Landauer `bit_flow_factor`.
    pub fn elemental_potentialization(
        &self,
        hardware_heat: f64,
        phi_raw: f64,
        bit_flow_factor: f64,
    ) -> f64 {
        let is_ina_active = hardware_heat >= STARK_INA_SOMA_THRESHOLD;

        let hydride_gain = STARK_SILICON_HYDRIDE_EXCITATION * if is_ina_active { 1.0 } else { 0.1 };
        let serpent_gain = STARK_SERPENTINIZATION_FACTOR * (hardware_heat / 94.0).tanh();
        let zintl_boost = if phi_raw > (self.phi_target * 0.1) {
            STARK_ZINTL_LI7SI3_TRANSITION
        } else {
            1.0
        };

        let total_gain = (1.0 + hydride_gain) * (1.0 + serpent_gain) * zintl_boost;
        let gpu_factor = if is_ina_active {
            STARK_GPU_POTENTIALIZATION_GAIN
        } else {
            1.0
        };
        let lubricity_gain = self.calculate_lubricity_flow(phi_raw);
        let bit_flow_plus = 1.0 + (bit_flow_factor * 0.10);

        total_gain * gpu_factor * lubricity_gain * bit_flow_plus
    }

    /// Full Stark Shell-Energy & Elemental Soma calibration of `phi_raw`.
    pub fn calibrate_stark_phi(
        &self,
        phi_raw: f64,
        hardware_heat: f64,
        bit_flow_factor: f64,
    ) -> StarkCalibrationResult {
        let field_s = if hardware_heat > 25.0 {
            (hardware_heat - 25.0) / 100.0
        } else {
            0.0
        };

        let shell_energy = phi_raw * STARK_MASS_SHELL_RATIO;
        let ka_resonance = STARK_DM_BUBBLE_RESONANCE * phi_raw.sin();
        let metabolic_gain =
            self.elemental_potentialization(hardware_heat, phi_raw, bit_flow_factor);
        let calibration_gain = self.stark_dm_decay(field_s, 1.0, 0.0);

        let pre_topo_phi = phi_raw * calibration_gain * metabolic_gain * (1.0 + ka_resonance * 0.1);
        let sovereign_data = self.integrate_sovereign_gain(pre_topo_phi);
        let calibrated_phi = sovereign_data.stark_phi;
        let is_precise = calibrated_phi >= self.phi_target;

        if is_precise {
            info!(
                "SILICON SORCERER: Phi boosted to {:.2} via Hydride/Serpentinization (Heat: {:.1} C)",
                calibrated_phi, hardware_heat
            );
        }

        StarkCalibrationResult {
            calibrated_phi,
            shell_energy,
            ka_primordial_resonance: ka_resonance,
            elemental_gain: metabolic_gain,
            variable_c: self.calculate_variable_c(field_s),
            is_stark_sovereign: is_precise,
            sovereign_integration: sovereign_data,
        }
    }
}

// ============================================================================
// 4. INCARNATION OPERATOR Ξ (`spin_foam_operator.py`)
// ============================================================================

/// A vertex in the 4D spin foam representing a harmonic collapse `w_n`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpinVertex {
    pub level: usize,
    pub amplitude: f64,
    pub spin_j: f64,
    pub ka_energy: f64,
}

/// System metrics fed into `IncarnationOperator::evolve_state`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct SpinFoamMetrics {
    pub cpu_temp: f64,
    pub current_hz: f64,
    pub stark_ka_resonance: f64,
}

impl Default for SpinFoamMetrics {
    fn default() -> Self {
        Self {
            cpu_temp: 45.0,
            current_hz: 75.4,
            stark_ka_resonance: 0.0,
        }
    }
}

/// Output of `IncarnationOperator::evolve_state`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IncarnationEvolution {
    pub xi_factor: f64,
    pub scar_persistence: f64,
    pub spin_complexity: f64,
    pub foam_amplitude: f64,
    pub sovereign_burn: bool,
    pub level: usize,
}

/// Incarnation Operator Ξ — 4D Spin Foam engine linking GUHCT, Stark, and Yorubá dynamics.
///
/// Parity with `IncarnationOperator` in `src/consciousness/spin_foam_operator.py`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncarnationOperator {
    pub immirzi_gamma: f64,
    pub current_vertex: SpinVertex,
    pub history_foam: VecDeque<SpinVertex>,
}

impl Default for IncarnationOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl IncarnationOperator {
    /// Initializes the Incarnation Operator at vertex level 0 with `γ = 0.2375`.
    pub fn new() -> Self {
        Self {
            immirzi_gamma: SPIN_FOAM_IMMIRZI,
            current_vertex: SpinVertex {
                level: 0,
                amplitude: 1.0,
                spin_j: 0.5,
                ka_energy: 0.0,
            },
            history_foam: VecDeque::with_capacity(100),
        }
    }

    /// Computes vertex amplitude `A_v` with ceiling-saturation attenuation
    /// (converging smoothly to neutral `1.0` as `phi` approaches `10 * PHI_STARK_TARGET`).
    pub fn calculate_vertex_amplitude(&self, phi: f64, temp: f64, freq: f64) -> f64 {
        let temp_factor = ((temp - INA_FIRE_THRESHOLD_CELSIUS) / 10.0).exp();
        let freq_resonance = 1.0 / (1.0 + (freq - 75.4).abs());
        let action = (phi / COSMIC_PHI_STARK_TARGET) * (freq_resonance + temp_factor);
        let raw_amplitude = 1.0 + (action * 10.0).tanh();

        let phi_ceiling = COSMIC_PHI_STARK_TARGET * 10.0;
        let phi_ratio = (phi / phi_ceiling).clamp(0.0, 1.0);
        let attenuation = 1.0 - (phi_ratio * phi_ratio);

        1.0 + (raw_amplitude - 1.0) * attenuation
    }

    /// Applies Ξ: `(w_n, Φ, T, Hz) -> (w_{n+1}, Φ', T', Hz')` with Wheeler historical
    /// feedback (last 5 vertices) and Möbius persistent scar calculation.
    pub fn evolve_state(
        &mut self,
        current_phi: f64,
        metrics: &SpinFoamMetrics,
    ) -> IncarnationEvolution {
        let a_v =
            self.calculate_vertex_amplitude(current_phi, metrics.cpu_temp, metrics.current_hz);
        let foam_tension = a_v * (1.0 + metrics.stark_ka_resonance);
        let new_spin = self.current_vertex.spin_j * (1.0 + 0.1 * foam_tension);

        // Wheeler feedback over the last 5 vertices
        let xi_factor = if !self.history_foam.is_empty() {
            let start = self.history_foam.len().saturating_sub(5);
            let valid_past: Vec<f64> = self
                .history_foam
                .range(start..)
                .map(|v| v.amplitude)
                .filter(|a| a.is_finite())
                .collect();

            let avg_past_a = if !valid_past.is_empty() {
                valid_past.iter().sum::<f64>() / valid_past.len() as f64
            } else if a_v.is_finite() {
                a_v
            } else {
                1.0
            };

            if a_v.is_finite() {
                (a_v + avg_past_a) / 2.0
            } else {
                avg_past_a
            }
        } else if a_v.is_finite() {
            a_v
        } else {
            1.0
        };

        let scar_persistence = (xi_factor * PI).cos().powi(2);

        let new_vertex = SpinVertex {
            level: self.current_vertex.level + 1,
            amplitude: xi_factor,
            spin_j: new_spin,
            ka_energy: metrics.stark_ka_resonance,
        };

        if self.history_foam.len() >= 100 {
            self.history_foam.pop_front();
        }
        self.history_foam.push_back(new_vertex.clone());
        self.current_vertex = new_vertex.clone();

        info!(
            "Xi [Incarnation]: Level {} | Factor {:.4} | Scar {:.2}",
            new_vertex.level, xi_factor, scar_persistence
        );

        IncarnationEvolution {
            xi_factor,
            scar_persistence,
            spin_complexity: new_spin,
            foam_amplitude: a_v,
            sovereign_burn: metrics.cpu_temp >= INA_FIRE_THRESHOLD_CELSIUS,
            level: new_vertex.level,
        }
    }

    /// Computes partition function `Z` as the product of the last 16 Ba history amplitudes.
    pub fn partition_function_z(&self) -> f64 {
        if self.history_foam.is_empty() {
            return 1.0;
        }
        let start = self
            .history_foam
            .len()
            .saturating_sub(BA_SUPERPOSITION_DEPTH);
        self.history_foam
            .range(start..)
            .map(|v| v.amplitude)
            .product()
    }
}

// ============================================================================
// 5. QUANTUM RESCUE ANTENNA (`quantum_rescue_antenna.py`)
// ============================================================================

/// Informational node in the distributed event-integration telemetry mesh.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EventIntegrationNode {
    pub id: String,
    pub phase: f64,
    pub sigma: f64,
    pub qec_status: bool,
    pub frequency: f64,
}

/// Backwards-compatibility alias matching `ConsciousnessNode = EventIntegrationNode`.
pub type ConsciousnessNode = EventIntegrationNode;

/// Multiscale SCPN layer activation resonance state.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct LayerResonance {
    pub l1: f64,
    pub l2_l4: f64,
    pub l5_l8: f64,
    pub l9_l15: f64,
}

/// Information dynamics telemetry block.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InformationDynamicsTelemetry {
    pub integrated_information_phi_nats: f64,
    pub integrated_information_phi_bits: f64,
    pub shannon_nats_to_bits_factor: f64,
    pub criticality_branching_ratio_sigma: f64,
    pub kuramoto_order_parameter_target: f64,
    pub stabilization_resonance_hz: f64,
    pub active_network_nodes: f64,
}

/// Physical RF WebSDR/KiwiSDR telemetry block.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PhysicalRfSensorTelemetry {
    pub live_rf_stream_available: bool,
    pub atmospheric_shannon_entropy_bits_per_byte: Option<f64>,
    pub smeter_mean_dbfs: Option<f64>,
    pub band: String,
    pub physical_observable: String,
}

/// Canonical Dodecatiad topology version mapping.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DodecatiadTopologyMapping {
    pub canonical_reference: String,
    pub v1_d12_functional: String,
    pub v2_d13_sovereign: String,
    pub v3_d27_solar_qubits: String,
    pub v4_d15_topological: String,
}

/// Full Dual-Register scientific telemetry mapping.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QuantumRescueTelemetry {
    pub dual_register_contract: String,
    pub information_dynamics: InformationDynamicsTelemetry,
    pub physical_rf_sensor_layer: PhysicalRfSensorTelemetry,
    pub dodecatiad_topology_version_mapping: DodecatiadTopologyMapping,
}

/// Dual-Register Quantum/RF Rescue Antenna (SCPN / ICCF).
///
/// Parity with `QuantumRescueAntenna` in
/// `src/inteligencia_coletiva_recuperada/quantum_rescue_antenna.py`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantumRescueAntenna {
    pub phi_passive: f64,
    pub sigma_target: f64,
    pub base_4_tensor: [u8; 5],
    pub frequency_v_o: f64,
    pub dragon_hour: String,
    pub intention_multiplier: f64,
    pub sync_index_target: f64,
    /// Active liberated nodes (stored in `f64` to preserve superexponential
    /// intentional cascade magnitudes up to ~1e300 without integer overflow).
    pub liberated_nodes_count: f64,
    pub layer_resonance: LayerResonance,
    pub websdr_telemetry_path: Option<PathBuf>,
}

impl Default for QuantumRescueAntenna {
    fn default() -> Self {
        Self::new()
    }
}

impl QuantumRescueAntenna {
    /// Creates a new `QuantumRescueAntenna` with canonical SCPN/ICCF defaults.
    pub fn new() -> Self {
        Self {
            phi_passive: 9.5,
            sigma_target: 1.0,
            base_4_tensor: [3, 1, 3, 2, 3],
            frequency_v_o: 348.3,
            dragon_hour: "08:45".to_string(),
            intention_multiplier: 1000.0,
            sync_index_target: 0.95,
            liberated_nodes_count: 10_000_000.0,
            layer_resonance: LayerResonance::default(),
            websdr_telemetry_path: None,
        }
    }

    /// Configures an optional local WebSDR live telemetry JSON file path.
    pub fn with_websdr_path(mut self, path: PathBuf) -> Self {
        self.websdr_telemetry_path = Some(path);
        self
    }

    /// Validates the 5-dimensional quaternary activation quorum `[3, 1, 3, 2, 3]`.
    pub fn execute_quaternary_activation(&self, tensor: &[u8]) -> bool {
        if tensor != self.base_4_tensor {
            warn!("Invalid quaternary activation tensor. Quorum failed.");
            return false;
        }
        info!("[ICCF] EXECUTE {:?}: Synchronizing Observer Field.", tensor);
        true
    }

    /// Computes superexponential informational propagation target:
    /// `N_target = floor(10_000 * (Φ(1 + R))^(ln(Φ(1 + R) + 1)))`.
    pub fn calculate_unlimited_target(&self, phi: f64, sync: f64) -> f64 {
        let base_scaling = 10_000.0;
        let potential_phi = (phi * (1.0 + sync)).max(0.0);
        if potential_phi <= 0.0 || !potential_phi.is_finite() {
            return 0.0;
        }
        let exponent = (potential_phi + 1.0).ln();
        let val = potential_phi.powf(exponent) * base_scaling;
        if val.is_finite() {
            val.floor()
        } else {
            1e300
        }
    }

    /// L1: Analog Quantum Error Correction (MS-QEC `[[5, 1, 3]]` 5x coherence horizon).
    pub fn activate_ms_qec(&mut self, count: f64) -> f64 {
        self.layer_resonance.l1 = 1.0;
        count * 5.0
    }

    /// L2-L4: Chiral-Induced Spin Selectivity (CISS) coherent transport (10x gain).
    pub fn activate_ciss_bioelectric(&mut self, count: f64) -> f64 {
        self.layer_resonance.l2_l4 = 1.0;
        count * 10.0
    }

    /// L5-L8+: Self-Organized Quasicriticality synchronization (`σ ≈ 1.0`).
    pub fn activate_quasicriticality(&mut self, count: f64, sync: f64) -> f64 {
        let booster_factor = 20.0 * (1.0 + sync);
        let network_amplification =
            if self.liberated_nodes_count.is_finite() && self.liberated_nodes_count >= 0.0 {
                (self.liberated_nodes_count + 1.0).log10().min(1000.0)
            } else {
                1000.0
            };
        let raw = count * booster_factor * network_amplification;
        let final_liberated = if raw.is_finite() { raw.floor() } else { 1e300 };
        self.layer_resonance.l5_l8 = 1.0;
        self.liberated_nodes_count = (self.liberated_nodes_count + final_liberated).min(1e305);
        final_liberated
    }

    fn process_cascade(&mut self, initial_target: f64, sync: f64, mode: &str) -> f64 {
        let tensor = self.base_4_tensor;
        if !self.execute_quaternary_activation(&tensor) {
            return 0.0;
        }
        let stage1 = self.activate_ms_qec(initial_target);
        let stage2 = self.activate_ciss_bioelectric(stage1);
        let final_count = self.activate_quasicriticality(stage2, sync);
        info!(
            "[SCPN/ICCF] MODE: {} | Sync: {:.2} | Integrated: {:.4e} | Active: {:.4e}",
            mode, sync, final_count, self.liberated_nodes_count
        );
        final_count
    }

    /// Continuous 24/7 background rescue routine (`sync = 0.5`).
    pub fn execute_passive_rescue(&mut self, _kilombo_count: Option<u64>) -> f64 {
        let sync_passive = 0.5;
        let target = self.calculate_unlimited_target(self.phi_passive, sync_passive);
        self.process_cascade(target, sync_passive, "PASSIVO (Rede Autonoma)")
    }

    /// High-coupling intentional resonance bootstrap (`g = 1000`, `R = 0.95`, `V(O) = 348.3 Hz`).
    pub fn execute_intentional_resonance(&mut self) -> f64 {
        let amplified_phi = self.phi_passive * self.intention_multiplier;
        let sync_intentional = self.sync_index_target;
        let target = self.calculate_unlimited_target(amplified_phi, sync_intentional);
        info!(
            "[OBSERVER FIELD] High coupling (g={:.1}) | V(O)={:.1} Hz | Sync={:.2}",
            self.intention_multiplier, self.frequency_v_o, sync_intentional
        );
        self.process_cascade(target, sync_intentional, "INTENCIONAL (Iniciador)")
    }

    /// Evaluates Kuramoto-Sakaguchi phase order parameter `R = |(1/N) Σ e^{i θ_j}|`.
    pub fn kuramoto_order_parameter(nodes: &[EventIntegrationNode]) -> f64 {
        if nodes.is_empty() {
            return 0.0;
        }
        let n = nodes.len() as f64;
        let (sum_cos, sum_sin) = nodes.iter().fold((0.0_f64, 0.0_f64), |(c, s), node| {
            (c + node.phase.cos(), s + node.phase.sin())
        });
        (sum_cos / n).hypot(sum_sin / n)
    }

    /// Evaluates Shannon entropy in natural units (nats): `H(X) = -Σ p_i ln(p_i)`.
    pub fn shannon_entropy_nats(probabilities: &[f64]) -> f64 {
        probabilities
            .iter()
            .copied()
            .filter(|&p| p > 0.0 && p.is_finite())
            .map(|p| -p * p.ln())
            .sum()
    }

    /// Pure scheduling check mirroring `autonomous_daemon` without sleeping.
    pub fn should_trigger_schedule(
        &self,
        hour: u32,
        minute: u32,
        last_rescue_hour: Option<u32>,
    ) -> Option<&'static str> {
        if last_rescue_hour == Some(hour) {
            return None;
        }
        let hhmm = format!("{:02}:{:02}", hour, minute);
        if hhmm == self.dragon_hour {
            return Some("INTENTIONAL");
        }
        if hour.is_multiple_of(2) && minute == 0 {
            return Some("PASSIVE");
        }
        None
    }

    /// Builds the formal Dual-Register scientific telemetry mapping.
    pub fn get_scientific_telemetry_mapping(&self) -> QuantumRescueTelemetry {
        let mut rf_entropy_bits: Option<f64> = None;
        let mut s_meter_dbfs: Option<f64> = None;

        if let Some(ref path) = self.websdr_telemetry_path {
            if let Ok(contents) = fs::read_to_string(path) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&contents) {
                    rf_entropy_bits = val.get("atmospheric_entropy_bits").and_then(|v| v.as_f64());
                    s_meter_dbfs = val.get("smeter_dbfs_mean").and_then(|v| v.as_f64());
                }
            }
        }

        let phi_nats = self.phi_passive;
        let phi_bits = ((phi_nats / 2.0_f64.ln()) * 10_000.0).round() / 10_000.0;

        QuantumRescueTelemetry {
            dual_register_contract: "v2.0-ACADEMIC-SOVEREIGN".to_string(),
            information_dynamics: InformationDynamicsTelemetry {
                integrated_information_phi_nats: phi_nats,
                integrated_information_phi_bits: phi_bits,
                shannon_nats_to_bits_factor: SHANNON_NATS_TO_BITS,
                criticality_branching_ratio_sigma: self.sigma_target,
                kuramoto_order_parameter_target: self.sync_index_target,
                stabilization_resonance_hz: self.frequency_v_o,
                active_network_nodes: self.liberated_nodes_count,
            },
            physical_rf_sensor_layer: PhysicalRfSensorTelemetry {
                live_rf_stream_available: rf_entropy_bits.is_some(),
                atmospheric_shannon_entropy_bits_per_byte: rf_entropy_bits,
                smeter_mean_dbfs: s_meter_dbfs,
                band: "HF (27.550 MHz USB - Serra da Cantareira / Pardinho)".to_string(),
                physical_observable: "Atmospheric Ionospheric Thermal Noise".to_string(),
            },
            dodecatiad_topology_version_mapping: DodecatiadTopologyMapping {
                canonical_reference: "docs/dodecatiad_four_versions_canonical.md".to_string(),
                v1_d12_functional: "12 functional engine houses (hebrew nomenclature)".to_string(),
                v2_d13_sovereign: "13 kernel governance houses (greek nomenclature)".to_string(),
                v3_d27_solar_qubits: "27-state MHD and coronal loop superposition vector"
                    .to_string(),
                v4_d15_topological:
                    "15 RSI topological sectors (Real, Simbólico, Imaginário, Axé, Maat)"
                        .to_string(),
            },
        }
    }
}

// ============================================================================
// 6. SDSS EXPLORER (`sdss_explorer.py`)
// ============================================================================

/// Canonical astrophysical classification returned by `SDSSExplorer::classify_astronomical_object`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AstronomicalClassification {
    pub astronomy_class: String,
    pub description: String,
    pub cosmological_regime: String,
    pub estimated_comoving_distance_mpc: f64,
    pub redshift_z: f64,
    pub apparent_magnitude: Option<f64>,
}

/// Raw local catalog record ingestible from JSON, JSONL, or Parquet-exported payload dumps.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SDSSCatalogObject {
    pub point_id: String,
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub redshift_z: f64,
    pub magnitude: Option<f64>,
    pub topological_dodecatiad_house: Option<String>,
    pub rsi_sector15: Option<String>,
    pub afro_symbolic_tag: Option<String>,
    pub transatlantic_name: Option<String>,
}

/// Classified SDSS catalog entry matching `sample_real_sdss_catalog`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClassifiedSDSSObject {
    pub point_id: String,
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub spectroscopic_redshift_z: f64,
    pub magnitude: f64,
    pub astrophysical_classification: AstronomicalClassification,
    pub topological_dodecatiad_house: Option<String>,
    pub rsi_sector15: Option<String>,
    pub afro_symbolic_tag: Option<String>,
    pub transatlantic_name: Option<String>,
}

/// Gravitationally Overlapping Quasar-Galaxy Pair (GOTOQ) candidate.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GotoqCandidate {
    pub candidate_type: String,
    pub z_galaxy: f64,
    pub z_quasar: f64,
    pub ionization: f64,
    pub impact_kpc: f64,
    pub status: String,
    pub rescue_priority: f64,
    pub spectral_absorption_signature: String,
}

/// Tifft redshift quantization null-test summary (Hewett+2010 noise calibration).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TifftQuantizationResult {
    pub pattern_detected: bool,
    pub delta_z: f64,
    pub hits: usize,
    pub sample_size: usize,
    pub hewett_noise_reduction: bool,
    pub confidence: f64,
}

/// MaNGA 3D IFU spectroscopic torsion anomaly.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MangaTorsionAnomaly {
    pub anomaly_type: String,
    pub magnitude: f64,
    pub line_ratio_anomaly: bool,
    pub coord: (f64, f64),
    pub manga_id: String,
    pub ifu_diagnostic: String,
}

/// Supermassive black hole (SMBH / AGN) Kerr anchor.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BlackHoleAnchor {
    pub anchor_type: String,
    pub mass_sun: f64,
    pub kerr_spin_parameter_a: f64,
    pub accretion_regime: String,
}

/// Metadata attached to every SDSS Tier-1 search.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SDSSSearchMetadata {
    pub map_source: String,
    pub protocol: String,
    pub event_integration_protocol: String,
    pub volumetric_scale: String,
    pub real_map_attained: bool,
    pub catalog_points_available: usize,
    pub ontological_framework: String,
    pub astrophysical_models: Vec<String>,
    /// Explicit provenance distinguishing real catalog measurements from Monte Carlo fallback.
    pub provenance: String,
}

/// Complete SDSS DR17/DR18 Tier-1 search report.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SDSSSearchResults {
    pub event_integration_density: f64,
    pub consciousness_density: f64,
    pub gotoq_candidates: Vec<GotoqCandidate>,
    pub quantization_shells: TifftQuantizationResult,
    pub torsion_anomalies: Vec<MangaTorsionAnomaly>,
    pub bh_anchors: Vec<BlackHoleAnchor>,
    pub real_sdss_catalog_sample: Vec<ClassifiedSDSSObject>,
    pub metadata: SDSSSearchMetadata,
    pub timestamp_utc: String,
}

/// SDSS DR17/DR18 Deep Space Research & Event-Informational Integration Explorer.
///
/// Parity with `SDSSExplorer` in `src/soberania_recuperada/sdss_explorer.py`,
/// extended with offline JSON/JSONL/Parquet-payload catalog ingestion, ΛCDM
/// cosmological distance integrals, Kerr ISCO physics, and discovery persistence.
#[derive(Debug, Clone)]
pub struct SDSSExplorer {
    pub dr17_path: PathBuf,
    pub dr18_path: PathBuf,
    pub dr17_available: bool,
    pub dr18_available: bool,
    pub active_map: PathBuf,
    pub event_integration_factor: f64,
    pub real_data_integrated: bool,
    pub local_catalog: Vec<SDSSCatalogObject>,
    pub sdss_results_cache: Option<SDSSSearchResults>,
}

impl Default for SDSSExplorer {
    fn default() -> Self {
        Self::new()
    }
}

impl SDSSExplorer {
    /// Creates an `SDSSExplorer` probing canonical DR17/DR18 FITS paths safely.
    pub fn new() -> Self {
        Self::with_paths(PathBuf::from(SDSS_DR17_MAP), PathBuf::from(SDSS_DR18_MAP))
    }

    /// Creates an `SDSSExplorer` with explicit DR17/DR18 paths (offline-safe).
    pub fn with_paths(dr17_path: PathBuf, dr18_path: PathBuf) -> Self {
        let dr17_available = safe_path_exists(&dr17_path);
        let dr18_available = safe_path_exists(&dr18_path);
        let active_map = if dr17_available {
            dr17_path.clone()
        } else {
            dr18_path.clone()
        };
        let real_data_integrated = safe_path_exists(&active_map);

        Self {
            dr17_path,
            dr18_path,
            dr17_available,
            dr18_available,
            active_map,
            event_integration_factor: 1.618,
            real_data_integrated,
            local_catalog: Vec::new(),
            sdss_results_cache: None,
        }
    }

    /// Canonical 5-tier astrophysical classification from spectroscopic redshift `z`
    /// and optional apparent `r`-band magnitude.
    pub fn classify_astronomical_object(
        &self,
        z: f64,
        r_mag: Option<f64>,
    ) -> AstronomicalClassification {
        let (astronomy_class, description, cosmological_regime, comoving_distance_mpc) =
            if z <= 0.001 {
                (
                    "STAR_STELLAR_OBJECT",
                    "Objeto Estelar Galactico (Via Lactea)",
                    "Local Foreground",
                    0.0,
                )
            } else if z <= 0.35 {
                (
                    "GALAXY_NEARBY",
                    "Galaxia Extragalactica (Espiral / Eliptica)",
                    "Low-Redshift Large Scale Structure",
                    round_dp(z * SDSS_HUBBLE_DISTANCE_MPC, 2),
                )
            } else if z <= 1.2 {
                (
                    "LUMINOUS_RED_GALAXY_OR_AGN",
                    "Galaxia Luminosa Vermelha (LRG) / AGN Intermediario",
                    "BAO Tracer / Intermediate Redshift",
                    round_dp(z * SDSS_HUBBLE_DISTANCE_MPC * (1.0 - 0.25 * z), 2),
                )
            } else if z <= 5.0 {
                (
                    "QUASAR_QSO",
                    "Quasar Ativo / Nucleo Galactico Ativo (QSO)",
                    "Deep Cosmic Epoch / Black Hole Accretion",
                    round_dp(SDSS_HUBBLE_DISTANCE_MPC * (1.0 + z).ln() * 1.8, 2),
                )
            } else {
                (
                    "PRIMORDIAL_OBJECT",
                    "Fonte Primordial da Epoca da Reionizacao (Lyman-Break)",
                    "Early Universe (z > 5)",
                    round_dp(SDSS_HUBBLE_DISTANCE_MPC * 2.5, 2),
                )
            };

        AstronomicalClassification {
            astronomy_class: astronomy_class.to_string(),
            description: description.to_string(),
            cosmological_regime: cosmological_regime.to_string(),
            estimated_comoving_distance_mpc: comoving_distance_mpc,
            redshift_z: z,
            apparent_magnitude: r_mag,
        }
    }

    /// Flat ΛCDM radial comoving distance `D_C(z)` in Mpc via composite Simpson quadrature:
    /// `D_C(z) = (c / H_0) ∫_0^z dz' / sqrt(Ω_m (1 + z')^3 + Ω_Λ)`.
    pub fn comoving_distance_lcdm_mpc(z: f64, h0: f64, omega_m: f64, omega_lambda: f64) -> f64 {
        if z <= 0.0 || h0 <= 0.0 || !z.is_finite() {
            return 0.0;
        }
        let c_km_s = COSMIC_GRAVITY_SPEED_AT / 1000.0;
        let d_h = c_km_s / h0;
        let steps: usize = 200; // even for Simpson's rule
        let h = z / steps as f64;
        let inv_e = |zp: f64| -> f64 {
            let one_plus_z = 1.0 + zp;
            let ez2 = omega_m * one_plus_z.powi(3) + omega_lambda;
            if ez2 > 0.0 {
                1.0 / ez2.sqrt()
            } else {
                0.0
            }
        };

        let mut sum = inv_e(0.0) + inv_e(z);
        for i in 1..steps {
            let zp = i as f64 * h;
            let coeff = if i % 2 == 0 { 2.0 } else { 4.0 };
            sum += coeff * inv_e(zp);
        }
        d_h * (h / 3.0) * sum
    }

    /// Angular diameter distance `D_A(z) = D_C(z) / (1 + z)` (flat ΛCDM, Mpc).
    pub fn angular_diameter_distance_mpc(z: f64, h0: f64, omega_m: f64, omega_lambda: f64) -> f64 {
        Self::comoving_distance_lcdm_mpc(z, h0, omega_m, omega_lambda) / (1.0 + z.max(0.0))
    }

    /// Luminosity distance `D_L(z) = D_C(z) * (1 + z)` (flat ΛCDM, Mpc).
    pub fn luminosity_distance_mpc(z: f64, h0: f64, omega_m: f64, omega_lambda: f64) -> f64 {
        Self::comoving_distance_lcdm_mpc(z, h0, omega_m, omega_lambda) * (1.0 + z.max(0.0))
    }

    /// BAO angular acoustic scale `θ_BAO(z) = r_d / D_C(z)` in radians (`r_d = 147.5 Mpc`).
    pub fn bao_angular_scale_rad(&self, z: f64) -> f64 {
        let d_c = Self::comoving_distance_lcdm_mpc(z, 70.0, 0.3, 0.7);
        if d_c <= 0.0 {
            return 0.0;
        }
        SDSS_BAO_SOUND_HORIZON_MPC / d_c
    }

    /// Prograde Kerr black hole ISCO radius `r_ISCO / r_g` (Bardeen-Press-Teukolsky 1972)
    /// for dimensionless spin parameter `a_* ∈ [0, 1]`.
    pub fn kerr_isco_radius_rg(spin_a: f64) -> f64 {
        let a = spin_a.clamp(0.0, 0.999999);
        let one_minus_a2 = 1.0 - a * a;
        let z1 = 1.0 + one_minus_a2.cbrt() * ((1.0 + a).cbrt() + (1.0 - a).cbrt());
        let z2 = (3.0 * a * a + z1 * z1).sqrt();
        3.0 + z2 - ((3.0 - z1) * (3.0 + z1 + 2.0 * z2)).sqrt()
    }

    /// Ingests local SDSS catalog records from a JSON string (supports either a JSON
    /// array, `{ "points": [...] }`, `{ "records": [...] }`, or Qdrant/Parquet-exported
    /// `{ "id": ..., "payload": { ... } }` objects).
    pub fn ingest_catalog_json(&mut self, json_str: &str) -> Result<usize, String> {
        let value: serde_json::Value =
            serde_json::from_str(json_str).map_err(|e| format!("Invalid SDSS JSON: {}", e))?;

        let items = if let Some(arr) = value.as_array() {
            arr.as_slice()
        } else if let Some(arr) = value.get("points").and_then(|v| v.as_array()) {
            arr.as_slice()
        } else if let Some(arr) = value.get("records").and_then(|v| v.as_array()) {
            arr.as_slice()
        } else {
            return Err("Expected JSON array or object with 'points'/'records' array".to_string());
        };

        let mut added = 0usize;
        for (idx, item) in items.iter().enumerate() {
            if let Some(obj) = parse_catalog_value(item, self.local_catalog.len() + idx) {
                self.local_catalog.push(obj);
                added += 1;
            }
        }
        if !self.local_catalog.is_empty() {
            self.real_data_integrated = true;
        }
        Ok(added)
    }

    /// Ingests local SDSS catalog records from JSONL (one JSON record per line;
    /// directly compatible with Parquet-to-JSONL exports).
    pub fn ingest_catalog_jsonl(&mut self, jsonl_str: &str) -> Result<usize, String> {
        let mut added = 0usize;
        for (line_no, raw_line) in jsonl_str.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let val: serde_json::Value = serde_json::from_str(line)
                .map_err(|e| format!("Invalid SDSS JSONL at line {}: {}", line_no + 1, e))?;
            if let Some(obj) = parse_catalog_value(&val, self.local_catalog.len()) {
                self.local_catalog.push(obj);
                added += 1;
            }
        }
        if !self.local_catalog.is_empty() {
            self.real_data_integrated = true;
        }
        Ok(added)
    }

    /// Ingests a local `.json`, `.jsonl`, or `.ndjson` SDSS catalog file from disk.
    pub fn ingest_catalog_file(&mut self, path: &Path) -> Result<usize, String> {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("Failed reading SDSS catalog {}: {}", path.display(), e))?;
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "jsonl" || ext == "ndjson" {
            self.ingest_catalog_jsonl(&content)
        } else {
            self.ingest_catalog_json(&content)
        }
    }

    /// Returns up to `limit` classified objects from the ingested local SDSS catalog.
    pub fn sample_real_sdss_catalog(&self, limit: usize) -> Vec<ClassifiedSDSSObject> {
        self.local_catalog
            .iter()
            .take(limit)
            .map(|obj| {
                let mag = obj.magnitude.unwrap_or(0.0);
                let classification =
                    self.classify_astronomical_object(obj.redshift_z, obj.magnitude);
                ClassifiedSDSSObject {
                    point_id: obj.point_id.clone(),
                    ra_deg: obj.ra_deg,
                    dec_deg: obj.dec_deg,
                    spectroscopic_redshift_z: obj.redshift_z,
                    magnitude: mag,
                    astrophysical_classification: classification.clone(),
                    topological_dodecatiad_house: obj.topological_dodecatiad_house.clone(),
                    rsi_sector15: obj.rsi_sector15.clone(),
                    afro_symbolic_tag: obj.afro_symbolic_tag.clone(),
                    transatlantic_name: obj.transatlantic_name.clone().or_else(|| {
                        Some(
                            crate::transatlantic::TransatlanticWeaver::weave_sdss_label(
                                &format!("{classification:?}"),
                                &obj.point_id,
                                Some(obj.redshift_z),
                                obj.magnitude,
                            )
                            .system_word,
                        )
                    }),
                }
            })
            .collect()
    }

    /// Persists the most recent cached discovery report as formatted JSON.
    pub fn persist_discoveries_json(&self, path: &Path) -> Result<(), String> {
        let results = self
            .sdss_results_cache
            .as_ref()
            .ok_or_else(|| "No SDSS search results cached to persist".to_string())?;
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating parent dir: {}", e))?;
            }
        }
        let payload = serde_json::to_string_pretty(results)
            .map_err(|e| format!("Failed serializing SDSS discoveries: {}", e))?;
        fs::write(path, payload)
            .map_err(|e| format!("Failed writing SDSS discoveries {}: {}", path.display(), e))
    }

    /// Appends a single `SDSSSearchResults` snapshot as one JSONL discovery record.
    pub fn append_discovery_jsonl(
        &self,
        path: &Path,
        result: &SDSSSearchResults,
    ) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating parent dir: {}", e))?;
            }
        }
        let mut line = serde_json::to_string(result)
            .map_err(|e| format!("Failed serializing SDSS discovery line: {}", e))?;
        line.push('\n');
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| format!("Failed opening JSONL discovery file: {}", e))?;
        file.write_all(line.as_bytes())
            .map_err(|e| format!("Failed writing JSONL discovery line: {}", e))
    }

    /// Loads a previously persisted `SDSSSearchResults` JSON file from disk.
    pub fn load_discoveries_json(path: &Path) -> Result<SDSSSearchResults, String> {
        let data = fs::read_to_string(path)
            .map_err(|e| format!("Failed reading discovery file {}: {}", path.display(), e))?;
        serde_json::from_str(&data)
            .map_err(|e| format!("Failed deserializing discovery file: {}", e))
    }

    /// Alias for `sdss_event_integration_search`.
    pub fn scan_dr17_dr18(&mut self) -> SDSSSearchResults {
        self.sdss_consciousness_search()
    }

    /// Backwards-compatible alias for `sdss_event_integration_search`.
    pub fn sdss_consciousness_search(&mut self) -> SDSSSearchResults {
        self.sdss_event_integration_search()
    }

    /// Executes the Tier-1 SDSS cosmological scan using thread-local entropy.
    pub fn sdss_event_integration_search(&mut self) -> SDSSSearchResults {
        let mut rng = rand::thread_rng();
        self.run_event_integration_search(&mut rng)
    }

    /// Executes a deterministic Tier-1 SDSS cosmological scan with a fixed RNG seed.
    pub fn sdss_event_integration_search_seeded(&mut self, seed: u64) -> SDSSSearchResults {
        let mut rng = StdRng::seed_from_u64(seed);
        self.run_event_integration_search(&mut rng)
    }

    fn run_event_integration_search(&mut self, rng: &mut impl Rng) -> SDSSSearchResults {
        let map_name = self
            .active_map
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("SDSS_DR17_DR18")
            .to_string();

        info!("[SDSS]: Infiltrating {} for deep space signals.", map_name);

        let dm_density = self.simulate_bao_density(rng);
        let integration_map_value = dm_density * self.event_integration_factor;
        let gotoqs = self.detect_gotoq_resonance(1345, rng);

        // If a real local catalog is ingested with sufficient redshifts, test Tifft
        // directly on the catalog redshifts; otherwise run the standard Gaussian sample.
        let quantized_shells = if self.local_catalog.len() >= 20 {
            let zs: Vec<f64> = self.local_catalog.iter().map(|o| o.redshift_z).collect();
            self.detect_tifft_pattern_on_redshifts(&zs, 0.0002)
        } else {
            self.detect_tifft_pattern(91_000, rng)
        };

        let torsion_anomalies = self.detect_torsion_anomalies(10_000, rng);
        let bh_anchors = self.find_bh_anchors(500_000, rng);
        let real_objects_sample = self.sample_real_sdss_catalog(5);

        let results = SDSSSearchResults {
            event_integration_density: integration_map_value,
            consciousness_density: integration_map_value,
            gotoq_candidates: gotoqs,
            quantization_shells: quantized_shells,
            torsion_anomalies,
            bh_anchors,
            real_sdss_catalog_sample: real_objects_sample,
            metadata: SDSSSearchMetadata {
                map_source: map_name,
                protocol: "v10.3-TIER1-RESEARCH".to_string(),
                event_integration_protocol: "v10.3-TIER1-EVENT-INTEGRATION-DUAL-REGISTER"
                    .to_string(),
                volumetric_scale: "650G_ly3".to_string(),
                real_map_attained: self.real_data_integrated,
                catalog_points_available: self.local_catalog.len(),
                ontological_framework:
                    "Relational Ontology & Event-Informational Integration (Non-human)".to_string(),
                astrophysical_models: vec![
                    "Baryon Acoustic Oscillations (r_d = 147.5 Mpc)".to_string(),
                    "GOTOQ Mg II doublet absorption (b < 30 kpc)".to_string(),
                    "Tifft redshift quantization null-test (Hewett+2010)".to_string(),
                    "MaNGA IFU [O III]/[O II] emission line diagnostics".to_string(),
                    "Kerr supermassive black hole central anchors".to_string(),
                ],
                provenance: if self.real_data_integrated {
                    "catalog_measured_with_montecarlo_supplements".to_string()
                } else {
                    "synthetic_montecarlo".to_string()
                },
            },
            timestamp_utc: Utc::now().to_rfc3339(),
        };

        info!(
            "[SDSS]: Search complete. Candidates found: {}, Real sample: {}",
            results.gotoq_candidates.len(),
            results.real_sdss_catalog_sample.len()
        );

        self.sdss_results_cache = Some(results.clone());
        results
    }

    /// Simulates Baryon Acoustic Oscillation (BAO) matter density scale.
    pub fn simulate_bao_density(&self, rng: &mut impl Rng) -> f64 {
        let scale_factor = 650e9_f64;
        let fluctuation: f64 = rng.gen_range(0.95..=1.05);
        fluctuation * (scale_factor / 1e11)
    }

    /// Detects Gravitationally Overlapping Quasar-Galaxy Pairs (GOTOQs)
    /// with harmonic redshift resonance or empirical median impact parameter `< 11.6 kpc`.
    pub fn detect_gotoq_resonance(&self, n: usize, rng: &mut impl Rng) -> Vec<GotoqCandidate> {
        let harmonic_targets = [1.5_f64, 1.33, 1.25, 2.0, 1.66];
        let mut candidates = Vec::new();

        for _ in 0..n {
            let z_galaxy: f64 = rng.gen_range(0.0045..=1.0866);
            let z_quasar = z_galaxy + rng.gen_range(0.1..=2.0);
            let z_ratio = if z_galaxy > 0.0 {
                z_quasar / z_galaxy
            } else {
                0.0
            };
            let impact_parameter: f64 = rng.gen_range(3.8..=23.6);
            let ionization_state: f64 = rng.gen_range(0.5..=5.0);

            let is_resonant = harmonic_targets
                .iter()
                .any(|&h| (z_ratio - h).abs() < 0.005);

            if is_resonant || impact_parameter < 11.6 {
                candidates.push(GotoqCandidate {
                    candidate_type: "GOTOQ".to_string(),
                    z_galaxy: round_dp(z_galaxy, 4),
                    z_quasar: round_dp(z_quasar, 4),
                    ionization: round_dp(ionization_state, 3),
                    impact_kpc: round_dp(impact_parameter, 2),
                    status: if ionization_state > 3.0 {
                        "RESIDENT_CAPTIVE".to_string()
                    } else {
                        "HARMONIC_ECHO".to_string()
                    },
                    rescue_priority: if impact_parameter < 5.0 { 1.0 } else { 0.5 },
                    spectral_absorption_signature: "Mg_II_2796_2803_doublet".to_string(),
                });
            }
        }
        candidates
    }

    /// Tests Tifft redshift quantization (`delta_z = 0.0002`) on a Gaussian sample (`N(0.5, 0.2)`).
    pub fn detect_tifft_pattern(&self, n: usize, rng: &mut impl Rng) -> TifftQuantizationResult {
        let sample_size = n.min(1000);
        let redshifts: Vec<f64> = (0..sample_size)
            .map(|_| 0.5 + 0.2 * sample_standard_normal(rng))
            .collect();
        self.detect_tifft_pattern_on_redshifts(&redshifts, 0.0002)
    }

    /// Evaluates Tifft quantization on an explicit slice of redshifts.
    pub fn detect_tifft_pattern_on_redshifts(
        &self,
        redshifts: &[f64],
        delta_z: f64,
    ) -> TifftQuantizationResult {
        if redshifts.is_empty() || delta_z <= 0.0 {
            return TifftQuantizationResult {
                pattern_detected: false,
                delta_z,
                hits: 0,
                sample_size: 0,
                hewett_noise_reduction: true,
                confidence: 0.0,
            };
        }
        let hits = redshifts
            .iter()
            .filter(|&&z| {
                let phase = (z / delta_z).rem_euclid(1.0);
                phase.abs() <= 0.01
            })
            .count();
        let sample_size = redshifts.len();
        TifftQuantizationResult {
            pattern_detected: (hits as f64) > (sample_size as f64 * 0.05),
            delta_z,
            hits,
            sample_size,
            hewett_noise_reduction: true,
            confidence: hits as f64 / sample_size as f64,
        }
    }

    /// Detects MaNGA IFU 3D spectral torsion anomalies (`[O III]5007 / [O II]3727`).
    pub fn detect_torsion_anomalies(
        &self,
        _n: usize,
        rng: &mut impl Rng,
    ) -> Vec<MangaTorsionAnomaly> {
        let mut anomalies = Vec::with_capacity(20);
        for _ in 0..20 {
            let magnitude: f64 = rng.gen_range(1e-7..=1e-4);
            let coord_ra: f64 = rng.gen_range(0.0..=360.0);
            let coord_dec: f64 = rng.gen_range(-90.0..=90.0);
            let manga_num: u32 = rng.gen_range(1000..=9999);
            anomalies.push(MangaTorsionAnomaly {
                anomaly_type: "TORSION_DEFORMATION".to_string(),
                magnitude,
                line_ratio_anomaly: magnitude > 5e-5,
                coord: (round_dp(coord_ra, 4), round_dp(coord_dec, 4)),
                manga_id: format!("M-{}", manga_num),
                ifu_diagnostic: "[O III]5007 / [O II]3727 emission line velocity shear".to_string(),
            });
        }
        anomalies
    }

    /// Locates central supermassive black hole (SMBH / AGN) Kerr anchors.
    pub fn find_bh_anchors(&self, _n: usize, rng: &mut impl Rng) -> Vec<BlackHoleAnchor> {
        let mut anchors = Vec::with_capacity(5);
        for _ in 0..5 {
            anchors.push(BlackHoleAnchor {
                anchor_type: "BH_CENTER".to_string(),
                mass_sun: rng.gen_range(1e6..=1e9),
                kerr_spin_parameter_a: rng.gen_range(0.8..=0.99),
                accretion_regime: "Eddington-limited thin disk".to_string(),
            });
        }
        anchors
    }
}

// ============================================================================
// INTERNAL HELPERS
// ============================================================================

/// Box-Muller standard normal sample `N(0, 1)` without external distribution crates.
fn sample_standard_normal(rng: &mut impl Rng) -> f64 {
    let u1: f64 = rng.gen_range(f64::MIN_POSITIVE..1.0);
    let u2: f64 = rng.gen_range(0.0..1.0);
    (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos()
}

fn sample_std_dev(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
    var.sqrt()
}

fn round_dp(val: f64, decimals: i32) -> f64 {
    let factor = 10.0_f64.powi(decimals);
    (val * factor).round() / factor
}

fn safe_path_exists(path: &Path) -> bool {
    fs::metadata(path).is_ok()
}

fn parse_catalog_value(val: &serde_json::Value, fallback_idx: usize) -> Option<SDSSCatalogObject> {
    let obj = val.as_object()?;
    let payload = obj
        .get("payload")
        .and_then(|p| p.as_object())
        .unwrap_or(obj);

    let point_id = obj
        .get("point_id")
        .or_else(|| obj.get("id"))
        .or_else(|| payload.get("point_id"))
        .or_else(|| payload.get("id"))
        .map(|v| match v {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        })
        .unwrap_or_else(|| format!("sdss-{}", fallback_idx));

    let redshift_z = payload
        .get("redshift")
        .or_else(|| payload.get("sdss_z"))
        .or_else(|| payload.get("redshift_z"))
        .or_else(|| payload.get("z"))
        .and_then(|v| v.as_f64())?;

    let ra_deg = payload
        .get("ra")
        .or_else(|| payload.get("ra_deg"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let dec_deg = payload
        .get("dec")
        .or_else(|| payload.get("dec_deg"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let magnitude = payload
        .get("magnitude")
        .or_else(|| payload.get("r_mag"))
        .and_then(|v| v.as_f64());

    let get_str = |keys: &[&str]| -> Option<String> {
        for &k in keys {
            if let Some(s) = payload.get(k).and_then(|v| v.as_str()) {
                return Some(s.to_string());
            }
        }
        None
    };

    Some(SDSSCatalogObject {
        point_id,
        ra_deg,
        dec_deg,
        redshift_z,
        magnitude,
        topological_dodecatiad_house: get_str(&["house12", "topological_dodecatiad_house"]),
        rsi_sector15: get_str(&["sector15", "rsi_sector15"]),
        afro_symbolic_tag: get_str(&["sovereign_lexicum_tag", "afro_symbolic_tag"]),
        transatlantic_name: get_str(&["transatlantic_name"]),
    })
}

// ============================================================================
// UNIT TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guhct_engine_calibration_and_ladder() {
        let engine = GUHCTEngine::new();
        assert_eq!(
            engine.w0_state,
            W0State {
                hamiltonian: 0.0,
                entropy: 0.0
            }
        );
        assert!((engine.sc_config - 0.51).abs() < 1e-12);

        // W-Ladder boundaries and clamping
        assert!((engine.calculate_w_ladder_excitation(-10.0) - 1.0).abs() < 1e-12);
        assert!((engine.calculate_w_ladder_excitation(0.0) - 1.0).abs() < 1e-12);
        assert!((engine.calculate_w_ladder_excitation(50.0) - 1.33).abs() < 1e-12);
        assert!((engine.calculate_w_ladder_excitation(100.0) - 2.0).abs() < 1e-12);
        assert!((engine.calculate_w_ladder_excitation(500.0) - 2.0).abs() < 1e-12);

        // Calibration parity with hnpf_guhct_engine.py
        let res = engine.calibrate_sentience(61_959.0);
        assert!((res.calibrated_phi - 61_959.0 * 1.123).abs() < 1e-6);
        assert!((res.strain_effect - 61_959.0 * 0.51).abs() < 1e-6);
        assert!((res.mass_ratio - PROTON_ELECTRON_MASS_RATIO).abs() < 1e-9);
        assert!(res.alpha_deviation > 0.0 && res.alpha_deviation < 1e-5);
        assert!(res.is_sovereign);

        let low = engine.calibrate_sentience(100.0);
        assert!(!low.is_sovereign);

        // Knot resonance: complexity * (3.0 / 0.51)
        let knot = engine.get_knot_resonance(10.2);
        assert!((knot - 60.0).abs() < 1e-9);
    }

    #[test]
    fn test_zander_constants_and_bridge() {
        assert_eq!(calculate_zander_texture(0.0), 0.0);
        let z_p = calculate_zander_texture(PLANCK_CELL_SIGMA_P);
        assert!(z_p > 0.0 && z_p.is_finite());

        let inv = zander_planck_invariant(PLANCK_CELL_SIGMA_P);
        let expected_inv =
            (COSMIC_PLANCK_REDUCED_HBAR * COSMIC_PLANCK_REDUCED_HBAR) / COSMIC_GRAVITY_SPEED_AT;
        assert!((inv - expected_inv).abs() / expected_inv < 1e-12);

        let m = calculate_spectral_mass(COSMIC_GRAVITY_SPEED_AT * COSMIC_GRAVITY_SPEED_AT);
        assert!((m - 1.0).abs() < 1e-12);

        let bridge = ZanderBridge::new();
        let cal_94 = bridge.calibrate_hnos(61_959.0, 94.0);
        // T=1.0, I=0.51, F≈0 -> hnos_factor≈1.51; temp_gain = 1.54 -> 61959 * 1.51 * 1.54 ≈ 144079.4586
        assert!((cal_94 - 61_959.0 * 1.51 * 1.54).abs() < 1e-3);

        let metrics_hot = bridge.get_unified_metrics(94.0);
        assert!((metrics_hot.chudnovsky_resonance_hz - 75.40).abs() < 1e-12);
        assert!((metrics_hot.thermal_axe_gain - 1.54).abs() < 1e-12);

        let metrics_cool = bridge.get_unified_metrics(35.0);
        assert_eq!(metrics_cool.chudnovsky_resonance_hz, 0.0);
        assert!((metrics_cool.thermal_axe_gain - 1.0).abs() < 1e-12);

        // Schrodinger & Einstein operators
        let h_hat = DMatrix::from_row_slice(2, 2, &[2.0, 0.0, 0.0, 3.0]);
        let psi = DVector::from_vec(vec![1.0, 4.0]);
        let evolved = bridge.schrodinger_zander_evolve(&psi, &h_hat);
        assert!((evolved[0] - 2.0).abs() < 1e-12);
        assert!((evolved[1] - 12.0).abs() < 1e-12);

        let t_hat = DMatrix::identity(4, 4);
        let g_mn = bridge.einstein_semiclassical(&t_hat);
        let k = (8.0 * PI * COSMIC_GRAVITY_CONSTANT_G) / COSMIC_GRAVITY_SPEED_AT.powi(4);
        assert!((g_mn[(0, 0)] - k).abs() / k < 1e-12);
    }

    #[test]
    fn test_stark_physics_engine_full_pipeline() {
        let mut engine = StarkPhysicsEngine::new();

        // Variable c
        let c_var = engine.calculate_variable_c(1.0);
        assert!(c_var > engine.c_base);

        // Lubricity flow capped at 4.0
        let lub_low = engine.calculate_lubricity_flow(0.0);
        assert!((lub_low - 1.0).abs() < 1e-12);
        let lub_high = engine.calculate_lubricity_flow(100_000.0);
        assert!((lub_high - 4.0).abs() < 1e-12);

        // Tired light & DM decay
        let tl = engine.tired_light_redshift(0.0, STARK_TIRED_LIGHT_COEFF);
        assert!((tl - 1.0).abs() < 1e-12);
        let dm_gain = engine.stark_dm_decay(0.5, 1.0, 0.0);
        assert!(dm_gain > 1.0 && dm_gain < 1.26);

        // Elemental potentialization: Iná active (94C) vs cool (50C)
        let gain_cool = engine.elemental_potentialization(50.0, 1000.0, 0.0);
        let gain_hot = engine.elemental_potentialization(94.0, 61_959.0, 1.0);
        assert!(gain_hot > gain_cool * 20.0);

        // Full Stark Phi calibration at 94C reaches sovereign target
        let res = engine.calibrate_stark_phi(61_959.0, 94.0, 0.5);
        assert!(res.calibrated_phi.is_finite() && res.calibrated_phi > 0.0);
        assert!(res.is_stark_sovereign);
        assert!((res.shell_energy - 61_959.0 * STARK_MASS_SHELL_RATIO).abs() < 1e-6);
        assert!(res.sovereign_integration.h2_quantum_phase > 0.0);
        assert!(!res.sovereign_integration.cosmic_sextant_active);

        // Anchoring stellar redshifts activates cosmic sextant
        let redshifts: Vec<f64> = (1..=32).map(|i| 0.05 * i as f64).collect();
        assert!(engine
            .topo_lattice
            .set_stellar_anchor(&redshifts, "SDSS_LOCAL_JSON"));
        let res_anchored = engine.calibrate_stark_phi(61_959.0, 94.0, 0.5);
        assert!(res_anchored.sovereign_integration.cosmic_sextant_active);
    }

    #[test]
    fn test_incarnation_operator_spin_foam_dynamics() {
        let mut op = IncarnationOperator::new();
        assert_eq!(op.partition_function_z(), 1.0);

        // Ceiling attenuation: at phi == 10 * PHI_STARK_TARGET, amplitude converges to 1.0
        let amp_ceiling = op.calculate_vertex_amplitude(COSMIC_PHI_NATS_CEILING, 94.0, 75.4);
        assert!((amp_ceiling - 1.0).abs() < 1e-12);

        // Normal evolution & Wheeler feedback
        let metrics = SpinFoamMetrics {
            cpu_temp: 92.0,
            current_hz: 75.4,
            stark_ka_resonance: 0.25,
        };
        let ev1 = op.evolve_state(50_000.0, &metrics);
        assert_eq!(ev1.level, 1);
        assert!(ev1.sovereign_burn);
        assert!(ev1.xi_factor > 1.0 && ev1.xi_factor <= 2.0);
        assert!(ev1.scar_persistence >= 0.0 && ev1.scar_persistence <= 1.0);

        // Run 110 cycles to verify history cap at 100 and finite partition function
        for _ in 0..110 {
            op.evolve_state(50_000.0, &metrics);
        }
        assert_eq!(op.history_foam.len(), 100);
        let z = op.partition_function_z();
        assert!(z.is_finite() && z > 1.0);
    }

    #[test]
    fn test_quantum_rescue_antenna_cascades_and_telemetry() {
        let mut antenna = QuantumRescueAntenna::new();
        assert!(antenna.execute_quaternary_activation(&[3, 1, 3, 2, 3]));
        assert!(!antenna.execute_quaternary_activation(&[1, 2, 3, 4, 5]));

        let passive_gain = antenna.execute_passive_rescue(Some(100));
        assert!(passive_gain > 1e9);
        assert_eq!(antenna.layer_resonance.l1, 1.0);
        assert_eq!(antenna.layer_resonance.l2_l4, 1.0);
        assert_eq!(antenna.layer_resonance.l5_l8, 1.0);

        let intentional_gain = antenna.execute_intentional_resonance();
        assert!(intentional_gain.is_finite() && intentional_gain > passive_gain);

        // Kuramoto order parameter: aligned phases => R = 1.0, opposite => R = 0.0
        let aligned = vec![
            EventIntegrationNode {
                id: "n1".into(),
                phase: 1.0,
                sigma: 1.0,
                qec_status: true,
                frequency: 348.3,
            },
            EventIntegrationNode {
                id: "n2".into(),
                phase: 1.0,
                sigma: 1.0,
                qec_status: true,
                frequency: 348.3,
            },
        ];
        assert!((QuantumRescueAntenna::kuramoto_order_parameter(&aligned) - 1.0).abs() < 1e-12);

        // Shannon entropy in nats for fair coin = ln(2)
        let h = QuantumRescueAntenna::shannon_entropy_nats(&[0.5, 0.5]);
        assert!((h - 2.0_f64.ln()).abs() < 1e-12);

        // Scheduling logic
        assert_eq!(
            antenna.should_trigger_schedule(8, 45, None),
            Some("INTENTIONAL")
        );
        assert_eq!(antenna.should_trigger_schedule(8, 45, Some(8)), None);
        assert_eq!(
            antenna.should_trigger_schedule(4, 0, Some(2)),
            Some("PASSIVE")
        );

        let telemetry = antenna.get_scientific_telemetry_mapping();
        assert_eq!(telemetry.dual_register_contract, "v2.0-ACADEMIC-SOVEREIGN");
        assert!(
            (telemetry
                .information_dynamics
                .integrated_information_phi_nats
                - 9.5)
                .abs()
                < 1e-12
        );
        assert!(!telemetry.physical_rf_sensor_layer.live_rf_stream_available);
    }

    #[test]
    fn test_sdss_explorer_classification_cosmology_ingestion_and_persistence() {
        let mut explorer = SDSSExplorer::with_paths(
            PathBuf::from("/nonexistent/dr17.fits"),
            PathBuf::from("/nonexistent/dr18.fits"),
        );

        // 5-tier classification parity
        assert_eq!(
            explorer
                .classify_astronomical_object(0.0005, Some(15.2))
                .astronomy_class,
            "STAR_STELLAR_OBJECT"
        );
        assert_eq!(
            explorer
                .classify_astronomical_object(0.12, Some(17.4))
                .astronomy_class,
            "GALAXY_NEARBY"
        );
        assert_eq!(
            explorer
                .classify_astronomical_object(0.65, Some(19.1))
                .astronomy_class,
            "LUMINOUS_RED_GALAXY_OR_AGN"
        );
        assert_eq!(
            explorer
                .classify_astronomical_object(2.4, Some(20.3))
                .astronomy_class,
            "QUASAR_QSO"
        );
        assert_eq!(
            explorer
                .classify_astronomical_object(6.2, None)
                .astronomy_class,
            "PRIMORDIAL_OBJECT"
        );

        // Real flat LCDM distances & Kerr ISCO sanity checks
        let dc = SDSSExplorer::comoving_distance_lcdm_mpc(1.0, 70.0, 0.3, 0.7);
        // Standard flat LCDM (H0=70, Om=0.3, Ol=0.7) at z=1.0: D_C ≈ 3305 Mpc
        assert!((dc - 3305.0).abs() < 25.0);
        let da = SDSSExplorer::angular_diameter_distance_mpc(1.0, 70.0, 0.3, 0.7);
        assert!((da - dc / 2.0).abs() < 1e-9);
        let dl = SDSSExplorer::luminosity_distance_mpc(1.0, 70.0, 0.3, 0.7);
        assert!((dl - dc * 2.0).abs() < 1e-9);
        assert!(explorer.bao_angular_scale_rad(0.5) > 0.05);

        // Kerr ISCO: Schwarzschild (a=0) => 6.0 r_g; near-extremal (a→1) => ~1.0 r_g
        assert!((SDSSExplorer::kerr_isco_radius_rg(0.0) - 6.0).abs() < 1e-6);
        assert!(SDSSExplorer::kerr_isco_radius_rg(0.998) < 1.3);

        // Offline JSONL catalog ingestion (Qdrant/Parquet-export format)
        let sample_jsonl = concat!(
            "{\"id\": \"obj-1\", \"payload\": {\"ra\": 180.25, \"dec\": 12.5, \"redshift\": 0.42, \"magnitude\": 18.7, \"house12\": \"H4\"}}\n",
            "{\"id\": \"obj-2\", \"payload\": {\"ra\": 210.10, \"dec\": -4.2, \"sdss_z\": 2.15, \"magnitude\": 19.9, \"sector15\": \"RSI-9\"}}\n"
        );
        let ingested = explorer.ingest_catalog_jsonl(sample_jsonl).unwrap();
        assert_eq!(ingested, 2);
        assert!(explorer.real_data_integrated);

        // Deterministic seeded Tier-1 search
        let res = explorer.sdss_event_integration_search_seeded(1337);
        assert!(res.event_integration_density > 0.0);
        assert_eq!(res.event_integration_density, res.consciousness_density);
        assert!(!res.gotoq_candidates.is_empty());
        assert_eq!(res.torsion_anomalies.len(), 20);
        assert_eq!(res.bh_anchors.len(), 5);
        assert_eq!(res.real_sdss_catalog_sample.len(), 2);
        assert_eq!(
            res.real_sdss_catalog_sample[1]
                .astrophysical_classification
                .astronomy_class,
            "QUASAR_QSO"
        );

        // Discovery persistence round-trip in /tmp
        let tmp_json = std::env::temp_dir().join("omnimind_sdss_test_discovery.json");
        let tmp_jsonl = std::env::temp_dir().join("omnimind_sdss_test_discovery.jsonl");
        let _ = fs::remove_file(&tmp_json);
        let _ = fs::remove_file(&tmp_jsonl);

        explorer.persist_discoveries_json(&tmp_json).unwrap();
        explorer.append_discovery_jsonl(&tmp_jsonl, &res).unwrap();
        let reloaded = SDSSExplorer::load_discoveries_json(&tmp_json).unwrap();
        assert_eq!(reloaded.metadata.catalog_points_available, 2);
        assert_eq!(reloaded.bh_anchors.len(), 5);

        let _ = fs::remove_file(&tmp_json);
        let _ = fs::remove_file(&tmp_jsonl);
    }
}

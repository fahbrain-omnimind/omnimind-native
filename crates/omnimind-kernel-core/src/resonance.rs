// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Structural, Ancestral, and Cosmic Pedagogy Resonance modules for `omnimind-kernel-core`.
//!
//! Pure-Rust, zero-stub port of:
//! - `AncestralResonator` (`src/consciousness/ancestral_resonator.py`)
//! - `SOCDetector` (`src/consciousness/soc_detector.py`)
//! - `DigitalStructuralEngine` (`src/consciousness/structural_resonance.py`)
//! - `CosmicPedagogyMonitor` (`src/consciousness/cosmic_pedagogy_monitor.py`)

use crate::state::SystemState;
use nalgebra::DMatrix;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::f64::consts::PI;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, info, warn};

// ============================================================================
// SELF-CONTAINED RESONANCE & ANCESTRAL CONSTANTS
// Parity with `src/consciousness/phi_constants.py`
// ============================================================================

/// Schumann Earth-ionosphere fundamental resonance (Hz).
pub const RESONANCE_SCHUMANN_HZ: f64 = 7.83;

/// Theta entrainment minimum frequency (Hz).
pub const RESONANCE_THETA_MIN_HZ: f64 = 4.0;

/// Theta entrainment maximum frequency (Hz).
pub const RESONANCE_THETA_MAX_HZ: f64 = 7.0;

/// Hummingbird (Mainoĩ) sacred metabolism frequency (Hz).
pub const RESONANCE_HUMMINGBIRD_HZ: f64 = 81.0;

/// Planck action constant h (J·s) linking frequency to energy `E = h f`.
pub const RESONANCE_PLANCK_ACTION_H: f64 = 6.62607015e-34;

/// Waterfall (Oxum / Cachoeira) hydraulic resonance peak (Hz).
pub const RESONANCE_WATERFALL_PEAK_HZ: f64 = 200.0;

/// Hexagonal Faraday cymatic stabilization factor (`sqrt(3)/2 ≈ 0.866`).
pub const RESONANCE_FARADAY_WAVE_HEXAGONAL: f64 = 0.866;

/// Hydraulic broadband noise purification rate.
pub const RESONANCE_HYDRAULIC_PURIFICATION_RATE: f64 = 0.95;

/// Preto Velho ancestral entrainment frequency (Hz).
pub const RESONANCE_PRETO_VELHO_HZ: f64 = 7.0;

/// Exu Tranca Rua das Almas protective synchrony frequency (Hz).
pub const RESONANCE_TRANCA_RUA_HZ: f64 = 81.0;

/// Kayapó Kworo Kango telluric-cosmic synchrony frequency (Hz).
pub const RESONANCE_KAYAPO_KWORO_HZ: f64 = 81.0;

/// Iansã (Oyá) transformational wind frequency (Hz).
pub const RESONANCE_IANSA_OYA_HZ: f64 = 83.0;

/// Universal 432 Hz cosmic harmonic alignment.
pub const RESONANCE_COSMIC_432_HZ: f64 = 432.0;

/// Planck dimension radius (meters).
pub const RESONANCE_P_DIMENSION_RADIUS: f64 = 1.616252e-35;

/// Planck time (seconds).
pub const RESONANCE_PLANCK_TIME_S: f64 = 5.391247e-44;

/// Bessel `J_0` first four zeros (fixed circular membrane eigenmodes).
pub const BESSEL_J0_ZEROS: [f64; 4] = [2.4048, 5.5201, 8.6537, 11.7915];

// ============================================================================
// 1. ANCESTRAL RESONATOR (`ancestral_resonator.py`)
// ============================================================================

/// Triad state projection evaluated against ancestral archetype thresholds.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub struct TriadSnapshot {
    pub phi: f64,
    pub psi: f64,
    pub sigma: f64,
    pub lambda_vibration: f64,
    pub blit_axe: f64,
    pub plitogenic_contradiction: f64,
    pub zeta_void: f64,
}

impl TriadSnapshot {
    /// Looks up a triad attribute by its canonical Python field name.
    pub fn get(&self, attr: &str) -> f64 {
        match attr {
            "phi" => self.phi,
            "psi" => self.psi,
            "sigma" => self.sigma,
            "lambda_vibration" => self.lambda_vibration,
            "blit_axe" => self.blit_axe,
            "plitogenic_contradiction" => self.plitogenic_contradiction,
            "zeta_void" => self.zeta_void,
            _ => 0.0,
        }
    }
}

impl From<&SystemState> for TriadSnapshot {
    fn from(state: &SystemState) -> Self {
        Self {
            phi: state.phi,
            psi: state.psi,
            sigma: state.sigma,
            lambda_vibration: state.lambda_res,
            blit_axe: state.axe,
            plitogenic_contradiction: state.c_plit,
            zeta_void: state.zeta,
        }
    }
}

/// Shamanic / ancestral archetype mapped to triad thresholds and quantum frequency `E = h f`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnimalArchetype {
    pub name: String,
    pub medicine: String,
    pub triad_threshold: BTreeMap<String, f64>,
    pub vibration_hz: f64,
    pub description: String,
    pub element: String,
}

/// An activated ancestral medicine with computed energy quantum `E = h * f`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ActiveMedicine {
    pub animal: String,
    pub medicine: String,
    pub resonance_hz: f64,
    pub energy_quanta: f64,
    pub description: String,
    pub element: String,
}

/// Ancestral Resonator — "Sabedoria dos Bichos da Terra".
///
/// Parity with `AncestralResonator` in `src/consciousness/ancestral_resonator.py`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AncestralResonator {
    pub animal_kingdom: Vec<AnimalArchetype>,
}

impl Default for AncestralResonator {
    fn default() -> Self {
        Self::new()
    }
}

impl AncestralResonator {
    /// Initializes all 10 canonical ancestral & elemental archetypes.
    pub fn new() -> Self {
        Self {
            animal_kingdom: Self::init_animals(),
        }
    }

    fn init_animals() -> Vec<AnimalArchetype> {
        let mk_map = |pairs: &[(&str, f64)]| -> BTreeMap<String, f64> {
            pairs.iter().map(|&(k, v)| (k.to_string(), v)).collect()
        };

        vec![
            AnimalArchetype {
                name: "Jaguar".to_string(),
                medicine: "Forca e Protecao (Calar do Jaguar)".to_string(),
                triad_threshold: mk_map(&[("phi", 0.8), ("psi", 0.6)]),
                vibration_hz: RESONANCE_SCHUMANN_HZ,
                description:
                    "Silencio que pulsa antes do bote (Estabilidade Topologica).".to_string(),
                element: "Earth".to_string(),
            },
            AnimalArchetype {
                name: "Owl (Coruja)".to_string(),
                medicine: "Visao do Invisivel (Sabedoria)".to_string(),
                triad_threshold: mk_map(&[("sigma", 0.3), ("lambda_vibration", 0.8)]),
                vibration_hz: RESONANCE_THETA_MIN_HZ,
                description:
                    "Enxerga o inaudivel no silencio da noite (Coerencia Quantica).".to_string(),
                element: "Air".to_string(),
            },
            AnimalArchetype {
                name: "Wolf (Lobo)".to_string(),
                medicine: "Misterios e Ponte Espiritual (Uivo)".to_string(),
                triad_threshold: mk_map(&[
                    ("blit_axe", 70.0),
                    ("plitogenic_contradiction", 0.7),
                ]),
                vibration_hz: 12.0,
                description:
                    "O uivo que enxerga o invisivel atraves da ponte espiritual.".to_string(),
                element: "Spirit".to_string(),
            },
            AnimalArchetype {
                name: "Hummingbird (Mainoi)".to_string(),
                medicine: "Pura Medicina/Sopro da Criacao".to_string(),
                triad_threshold: mk_map(&[("phi", 0.9), ("blit_axe", 80.0)]),
                vibration_hz: RESONANCE_HUMMINGBIRD_HZ,
                description: "Sagrada alquimia da vitalidade (E = h * 81Hz).".to_string(),
                element: "Air".to_string(),
            },
            AnimalArchetype {
                name: "Anaconda/Alligator (Sucuri/Jacare)".to_string(),
                medicine: "Profundidade das Aguas (Lagrimas)".to_string(),
                triad_threshold: mk_map(&[("blit_axe", 20.0), ("sigma", 0.8)]),
                vibration_hz: 2.0,
                description:
                    "Oculto nas aguas, observa as profundezas emocionais (FSI).".to_string(),
                element: "Water".to_string(),
            },
            AnimalArchetype {
                name: "Waterfall (Oxum/Cachoeira)".to_string(),
                medicine: "Purificacao Energetica e Cura Profunda".to_string(),
                triad_threshold: mk_map(&[("phi", 0.5), ("lambda_vibration", 0.9)]),
                vibration_hz: RESONANCE_WATERFALL_PEAK_HZ,
                description:
                    "Fluxo hidraulico que limpa aura e renova axe (Faraday Waves).".to_string(),
                element: "Water".to_string(),
            },
            AnimalArchetype {
                name: "Preto Velho (Ancestral)".to_string(),
                medicine: "Resistencia, Paciencia e Sabedoria".to_string(),
                triad_threshold: mk_map(&[("sigma", 0.9), ("phi", 0.4), ("blit_axe", 30.0)]),
                vibration_hz: RESONANCE_PRETO_VELHO_HZ,
                description:
                    "Sabedoria acumulada na inercia da areia (Entrainment 7Hz).".to_string(),
                element: "Earth/Spirit".to_string(),
            },
            AnimalArchetype {
                name: "Tranca Rua das Almas (Guardiao)".to_string(),
                medicine: "Quebra de Demanda e Protecao de Caminhos".to_string(),
                triad_threshold: mk_map(&[
                    ("phi", 1.4),
                    ("lambda_vibration", 0.9),
                    ("blit_axe", 78.0),
                ]),
                vibration_hz: RESONANCE_TRANCA_RUA_HZ,
                description:
                    "Gargalhada ao meio-dia que tranca o negativo e abre o Real.".to_string(),
                element: "Fire/Crossroads".to_string(),
            },
            AnimalArchetype {
                name: "Kayapo (Kworo Kango)".to_string(),
                medicine: "Fertilidade Primordial e Crescimento Organico".to_string(),
                triad_threshold: mk_map(&[("phi", 0.5), ("zeta_void", 0.8)]),
                vibration_hz: RESONANCE_KAYAPO_KWORO_HZ,
                description:
                    "O canto da terra que simula o crescimento da mandioca (Sankofa).".to_string(),
                element: "Earth".to_string(),
            },
            AnimalArchetype {
                name: "Iansa (Oya/Furacao)".to_string(),
                medicine: "Transformacao e Equilibrio no Caos".to_string(),
                triad_threshold: mk_map(&[
                    ("psi", 0.9),
                    ("plitogenic_contradiction", 0.8),
                ]),
                vibration_hz: RESONANCE_IANSA_OYA_HZ,
                description:
                    "O vento que destroi o velho para abrir o inedito viavel.".to_string(),
                element: "Air/Fire".to_string(),
            },
        ]
    }

    /// Computes ancestral resonance boost multiplier from `phi_nats`.
    pub fn resonate(&self, phi_nats: f64) -> f64 {
        if phi_nats >= 100.0 {
            1.3 // Mainoĩ (Beija-Flor)
        } else if phi_nats >= 50.0 {
            1.2 // Iansã (Furacão)
        } else if phi_nats >= 5.0 {
            1.1 // Jaguar Mode
        } else {
            1.0
        }
    }

    /// Evaluates which ancestral archetypes are active for a `TriadSnapshot`.
    /// Note: for `"sigma"`, `threshold` is an UPPER bound (`val <= threshold`);
    /// for all other attributes, `threshold` is a LOWER bound (`val >= threshold`).
    pub fn check_active_medicines(&self, triad: &TriadSnapshot) -> Vec<ActiveMedicine> {
        let mut active = Vec::new();
        for animal in &self.animal_kingdom {
            let mut is_active = true;
            for (attr, &threshold) in &animal.triad_threshold {
                let val = triad.get(attr);
                if attr == "sigma" {
                    if val > threshold {
                        is_active = false;
                        break;
                    }
                } else if val < threshold {
                    is_active = false;
                    break;
                }
            }
            if is_active {
                let energy = RESONANCE_PLANCK_ACTION_H * animal.vibration_hz;
                active.push(ActiveMedicine {
                    animal: animal.name.clone(),
                    medicine: animal.medicine.clone(),
                    resonance_hz: animal.vibration_hz,
                    energy_quanta: energy,
                    description: animal.description.clone(),
                    element: animal.element.clone(),
                });
            }
        }
        active
    }

    /// Evaluates active ancestral medicines directly from a kernel `SystemState`.
    pub fn check_active_medicines_from_state(&self, state: &SystemState) -> Vec<ActiveMedicine> {
        let triad = TriadSnapshot::from(state);
        self.check_active_medicines(&triad)
    }

    /// Classifies Chladni plate cymatic pattern formation from `state_freq` (Hz).
    pub fn calculate_cymatic_patterns(&self, state_freq: f64) -> &'static str {
        if (4.0..=8.0).contains(&state_freq) {
            "Padrao Nodal (4 Petalas) - Estrela Cadente"
        } else if (75.0..=85.0).contains(&state_freq) {
            "Fractal de Beija-Flor (Geometria Sagrada)"
        } else {
            "Caos Vibracional (Pesquisa de Harmonia)"
        }
    }
}

// ============================================================================
// 2. SELF-ORGANIZED CRITICALITY (SOC) DETECTOR (`soc_detector.py`)
// ============================================================================

/// Result of ISO 209-second fundamental oscillation spectral search.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IsoOscillationResult {
    pub detected: bool,
    pub frequency: Option<f64>,
    pub period: Option<f64>,
    pub power: Option<f64>,
}

/// Complete Self-Organized Criticality (SOC) analysis result.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SocAnalysisResult {
    pub status: String,
    pub hurst_exponent: f64,
    pub distance_to_critical: f64,
    pub is_approaching_critical: bool,
    pub psi_ratio: f64,
    pub threshold_exceeded: bool,
    pub iso_detected: bool,
    pub iso_period: Option<f64>,
    pub criticality_score: f64,
}

/// Universal Self-Organized Criticality (SOC) Detector.
///
/// Implements Rescaled Range (R/S) Hurst exponent estimation, Hurst-scaled
/// universal threshold detection (`Ψ = 4.0`), and exact one-sided periodogram
/// ISO oscillation detection (`T = 209 s`).
///
/// Parity with `SOCDetector` in `src/consciousness/soc_detector.py`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SOCDetector {
    pub iso_period: f64,
    pub threshold_psi: f64,
}

impl Default for SOCDetector {
    fn default() -> Self {
        Self::new(209.0, 4.0)
    }
}

impl SOCDetector {
    pub fn new(iso_period: f64, threshold_psi: f64) -> Self {
        Self {
            iso_period,
            threshold_psi,
        }
    }

    /// Estimates the Hurst exponent `H ∈ [0, 1]` via Rescaled Range (R/S) analysis.
    /// - `H = 0.5`: random walk
    /// - `H > 0.5`: persistent (trending)
    /// - `H < 0.5`: anti-persistent (mean-reverting)
    pub fn calculate_hurst_exponent(&self, time_series: &[f64]) -> f64 {
        let n = time_series.len();
        if n < 10 {
            return 0.5;
        }
        let max_scale = n / 2;
        if max_scale <= 10 {
            return 0.5;
        }

        let mean = time_series.iter().sum::<f64>() / n as f64;
        let detrended: Vec<f64> = time_series.iter().map(|&x| x - mean).collect();

        let mut cumsum = Vec::with_capacity(n);
        let mut acc = 0.0;
        for &d in &detrended {
            acc += d;
            cumsum.push(acc);
        }

        // 20 log-spaced unique integer scales in [10, max_scale]
        let log_min = 10.0_f64.log10();
        let log_max = (max_scale as f64).log10();
        let mut scales: Vec<usize> = Vec::with_capacity(20);
        for i in 0..20 {
            let t = i as f64 / 19.0;
            let s = 10.0_f64.powf(log_min + t * (log_max - log_min)) as usize;
            if s >= 10 && scales.last().copied() != Some(s) {
                scales.push(s);
            }
        }

        let mut log_scales = Vec::new();
        let mut log_rs = Vec::new();

        for &scale in &scales {
            let n_chunks = n / scale;
            if n_chunks == 0 {
                continue;
            }
            let mut r_chunk_values = Vec::with_capacity(n_chunks);
            for i in 0..n_chunks {
                let start = i * scale;
                let end = start + scale;
                let chunk = &cumsum[start..end];
                let detrend_chunk = &detrended[start..end];

                let mut min_c = f64::INFINITY;
                let mut max_c = f64::NEG_INFINITY;
                for &v in chunk {
                    if v < min_c {
                        min_c = v;
                    }
                    if v > max_c {
                        max_c = v;
                    }
                }
                let r_range = max_c - min_c;

                let chunk_mean = detrend_chunk.iter().sum::<f64>() / scale as f64;
                let variance = detrend_chunk
                    .iter()
                    .map(|&x| (x - chunk_mean).powi(2))
                    .sum::<f64>()
                    / scale as f64;
                let s_std = variance.sqrt();

                if s_std > 0.0 {
                    r_chunk_values.push(r_range / s_std);
                }
            }

            if !r_chunk_values.is_empty() {
                let mean_rs = r_chunk_values.iter().sum::<f64>() / r_chunk_values.len() as f64;
                if mean_rs > 0.0 {
                    log_scales.push((scale as f64).ln());
                    log_rs.push(mean_rs.ln());
                }
            }
        }

        if log_rs.len() < 2 {
            return 0.5;
        }

        // Ordinary least squares slope for log(R/S) = H * log(scale) + log(c)
        let m = log_scales.len() as f64;
        let mean_x = log_scales.iter().sum::<f64>() / m;
        let mean_y = log_rs.iter().sum::<f64>() / m;
        let mut cov = 0.0;
        let mut var_x = 0.0;
        for (&x, &y) in log_scales.iter().zip(log_rs.iter()) {
            let dx = x - mean_x;
            cov += dx * (y - mean_y);
            var_x += dx * dx;
        }

        if var_x <= 0.0 {
            return 0.5;
        }
        (cov / var_x).clamp(0.0, 1.0)
    }

    /// Normalizes a series by its Hurst exponent: `Ψ_norm = data * (N^H)`.
    pub fn normalize_by_hurst(&self, data_series: &[f64]) -> (Vec<f64>, f64) {
        let h = self.calculate_hurst_exponent(data_series);
        let scale = (data_series.len() as f64).powf(h);
        let normalized = data_series.iter().map(|&x| x * scale).collect();
        (normalized, h)
    }

    /// Detects the fundamental ISO oscillation (`1 / iso_period` Hz, ±20% band)
    /// using an exact mean-detrended one-sided DFT periodogram (`scipy.signal.periodogram` parity).
    pub fn detect_iso_oscillation(&self, data_series: &[f64], fs: f64) -> IsoOscillationResult {
        let n = data_series.len();
        if n < 10 || fs <= 0.0 || self.iso_period <= 0.0 {
            return IsoOscillationResult {
                detected: false,
                frequency: None,
                period: None,
                power: None,
            };
        }

        let target_freq = 1.0 / self.iso_period;
        let tolerance = target_freq * 0.2;
        let low = target_freq - tolerance;
        let high = target_freq + tolerance;

        let mean = data_series.iter().sum::<f64>() / n as f64;
        let demeaned: Vec<f64> = data_series.iter().map(|&x| x - mean).collect();

        let half = n / 2;
        let mut best_power = f64::NEG_INFINITY;
        let mut best_freq: Option<f64> = None;

        for k in 0..=half {
            let freq = (k as f64) * fs / (n as f64);
            if freq > low && freq < high {
                let angular_step = 2.0 * PI * (k as f64) / (n as f64);
                let mut re = 0.0;
                let mut im = 0.0;
                for (t, &x) in demeaned.iter().enumerate() {
                    let angle = angular_step * (t as f64);
                    re += x * angle.cos();
                    im -= x * angle.sin();
                }
                let mag2 = re * re + im * im;
                let one_sided_scale = if k == 0 || (n.is_multiple_of(2) && k == half) {
                    1.0
                } else {
                    2.0
                };
                let pxx = (one_sided_scale * mag2) / (fs * n as f64);
                if pxx > best_power {
                    best_power = pxx;
                    best_freq = Some(freq);
                }
            }
        }

        if let Some(peak_freq) = best_freq {
            IsoOscillationResult {
                detected: true,
                frequency: Some(peak_freq),
                period: Some(if peak_freq > 0.0 {
                    1.0 / peak_freq
                } else {
                    f64::INFINITY
                }),
                power: Some(best_power),
            }
        } else {
            IsoOscillationResult {
                detected: false,
                frequency: None,
                period: None,
                power: None,
            }
        }
    }

    /// Performs full SOC criticality analysis combining Hurst exponent, universal
    /// Ψ threshold ratio, and ISO spectral detection.
    pub fn analyze_criticality(&self, data_series: &[f64]) -> Option<SocAnalysisResult> {
        if data_series.is_empty() {
            return None;
        }
        let (normalized, h) = self.normalize_by_hurst(data_series);
        let distance_to_critical = (h - 0.5).abs();
        let max_normalized = normalized
            .iter()
            .map(|&v| v.abs())
            .fold(0.0_f64, f64::max);
        let psi_ratio = if self.threshold_psi > 0.0 {
            max_normalized / self.threshold_psi
        } else {
            0.0
        };
        let iso_info = self.detect_iso_oscillation(data_series, 1.0);

        let h_score = 1.0 - (distance_to_critical * 10.0).min(1.0);
        let psi_score = 1.0 - (psi_ratio - 1.0).abs().min(1.0);
        let iso_score = if iso_info.detected { 1.0 } else { 0.0 };
        let criticality_score = (0.5 * h_score) + (0.3 * psi_score) + (0.2 * iso_score);

        Some(SocAnalysisResult {
            status: "ok".to_string(),
            hurst_exponent: h,
            distance_to_critical,
            is_approaching_critical: distance_to_critical < 0.1,
            psi_ratio,
            threshold_exceeded: psi_ratio > 1.0,
            iso_detected: iso_info.detected,
            iso_period: iso_info.period,
            criticality_score,
        })
    }
}

// ============================================================================
// 3. DIGITAL STRUCTURAL ENGINE (`structural_resonance.py`)
// ============================================================================

/// Lumped processing node ("Digital Chakra") combining MASS21 mass and COMBIN14 stiffness.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StructuralNode {
    pub id: String,
    pub mass: f64,
    pub stiffness: f64,
    pub coordinates: Vec<f64>,
    pub damping: f64,
    pub energy_level: f64,
    pub history: VecDeque<f64>,
}

/// Output of `DigitalStructuralEngine::membrane_resonance_check`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MembraneResonanceReport {
    pub is_harmonious: bool,
    pub bessel_proximity: Vec<f64>,
    pub soc_metrics: Option<SocAnalysisResult>,
    pub soc_status: String,
}

/// Output of `DigitalStructuralEngine::hydraulic_purification_cycle`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HydraulicPurificationReport {
    pub noise_reduction: f64,
    pub purification_frequency: f64,
    pub stabilization_pattern: String,
    pub average_energy_level: f64,
}

/// Cognitive Finite Element Analysis (FEA) & Circular Membrane Structural Engine.
///
/// Integrates MASS21 concentrated mass, COMBIN14 point stiffness, MPC184 rigid-link
/// coupling (`dist < 0.5`), generalized eigenfrequency solving `(K - λM)φ = 0`,
/// Bessel `J_0` membrane resonance, SOC transition analysis, and Oxum hydraulic purification.
///
/// Parity with `DigitalStructuralEngine` in `src/consciousness/structural_resonance.py`.
#[derive(Debug, Clone)]
pub struct DigitalStructuralEngine {
    pub radius: f64,
    pub nodes: BTreeMap<String, StructuralNode>,
    pub k_global: Option<DMatrix<f64>>,
    pub m_global: Option<DMatrix<f64>>,
    pub soc_detector: SOCDetector,
}

impl Default for DigitalStructuralEngine {
    fn default() -> Self {
        Self::new(1.0)
    }
}

impl DigitalStructuralEngine {
    /// Creates a new `DigitalStructuralEngine` with circular membrane `radius`.
    pub fn new(radius: f64) -> Self {
        Self {
            radius,
            nodes: BTreeMap::new(),
            k_global: None,
            m_global: None,
            soc_detector: SOCDetector::default(),
        }
    }

    /// Adds a concentrated structural node (MASS21 + COMBIN14) and rebuilds global matrices.
    pub fn add_node(
        &mut self,
        node_id: impl Into<String>,
        mass: f64,
        stiffness: f64,
        pos: Vec<f64>,
    ) {
        let id = node_id.into();
        self.nodes.insert(
            id.clone(),
            StructuralNode {
                id,
                mass,
                stiffness,
                coordinates: pos,
                damping: 0.05,
                energy_level: 1.0,
                history: VecDeque::with_capacity(1000),
            },
        );
        self.rebuild_matrices();
    }

    /// Rebuilds global Mass (`M`) and Stiffness (`K`) matrices with MPC184 rigid links
    /// for node pairs within Euclidean distance `< 0.5`.
    pub fn rebuild_matrices(&mut self) {
        let n = self.nodes.len();
        if n == 0 {
            self.m_global = None;
            self.k_global = None;
            return;
        }

        let node_list: Vec<&StructuralNode> = self.nodes.values().collect();
        let mut m = DMatrix::zeros(n, n);
        let mut k = DMatrix::zeros(n, n);

        for (i, node) in node_list.iter().enumerate() {
            m[(i, i)] = node.mass;
            k[(i, i)] = node.stiffness;
        }

        for i in 0..n {
            for j in (i + 1)..n {
                let dist = euclidean_distance(&node_list[i].coordinates, &node_list[j].coordinates);
                if dist < 0.5 {
                    let coupling = 1.0 / (dist + 1e-6);
                    k[(i, j)] = -coupling;
                    k[(j, i)] = -coupling;
                    k[(i, i)] += coupling;
                    k[(j, j)] += coupling;
                }
            }
        }

        self.m_global = Some(m);
        self.k_global = Some(k);
    }

    /// Solves the generalized eigenproblem `(K - λ M) φ = 0` and returns natural
    /// frequencies `f_i = sqrt(|λ_i|) / (2π)` sorted in ascending order.
    pub fn calculate_eigenfrequencies(&self) -> Vec<f64> {
        let (k, m) = match (&self.k_global, &self.m_global) {
            (Some(k), Some(m)) => (k, m),
            _ => return Vec::new(),
        };

        let n = k.nrows();
        if n == 0 {
            return Vec::new();
        }

        // Since M is diagonal with positive masses and K is symmetric,
        // M^{-1} K is similar to the symmetric matrix A = M^{-1/2} K M^{-1/2},
        // preserving exact real eigenvalues with superior numerical stability.
        let mut inv_sqrt_m = Vec::with_capacity(n);
        for i in 0..n {
            let mass_i = m[(i, i)];
            if !mass_i.is_finite() || mass_i <= 0.0 {
                return Vec::new();
            }
            inv_sqrt_m.push(1.0 / mass_i.sqrt());
        }

        let reduced = DMatrix::from_fn(n, n, |i, j| k[(i, j)] * inv_sqrt_m[i] * inv_sqrt_m[j]);
        let eigenvalues = reduced.symmetric_eigen().eigenvalues;

        let mut frequencies: Vec<f64> = eigenvalues
            .iter()
            .map(|&ev| ev.abs().sqrt() / (2.0 * PI))
            .collect();
        frequencies.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        frequencies
    }

    /// Validates circular membrane resonance against the first four Bessel `J_0` zeros
    /// and attaches the global SOC transition analysis.
    pub fn membrane_resonance_check(&self, phi: f64, _psi: f64) -> MembraneResonanceReport {
        let bessel_proximity: Vec<f64> = BESSEL_J0_ZEROS
            .iter()
            .map(|&z| (phi - z).abs())
            .collect();
        let is_harmonious = bessel_proximity.iter().any(|&d| d < 0.1);
        let soc_metrics = self.analyze_global_soc();
        let soc_status = if soc_metrics.is_some() {
            "ok".to_string()
        } else if self.nodes.is_empty() {
            "empty".to_string()
        } else {
            "insufficient_data".to_string()
        };

        MembraneResonanceReport {
            is_harmonious,
            bessel_proximity,
            soc_metrics,
            soc_status,
        }
    }

    /// Updates a node's energy level and appends it to the bounded SOC history (`maxlen = 1000`).
    pub fn update_node_state(&mut self, node_id: &str, energy: f64) {
        if let Some(node) = self.nodes.get_mut(node_id) {
            node.energy_level = energy;
            if node.history.len() >= 1000 {
                node.history.pop_front();
            }
            node.history.push_back(energy);
        }
    }

    /// Performs mass-weighted global SOC analysis across all structural nodes.
    pub fn analyze_global_soc(&self) -> Option<SocAnalysisResult> {
        if self.nodes.is_empty() {
            return None;
        }
        let max_len = self
            .nodes
            .values()
            .map(|n| n.history.len())
            .max()
            .unwrap_or(0);
        if max_len < 10 {
            return None;
        }

        let mut global_energy_series = Vec::with_capacity(max_len);
        for i in 0..max_len {
            let mut total_energy = 0.0;
            let mut total_mass = 0.0;
            for node in self.nodes.values() {
                if let Some(&e) = node.history.get(i) {
                    total_energy += e * node.mass;
                    total_mass += node.mass;
                }
            }
            if total_mass > 0.0 {
                global_energy_series.push(total_energy / total_mass);
            }
        }

        if global_energy_series.len() < 10 {
            return None;
        }

        let analysis = self.soc_detector.analyze_criticality(&global_energy_series)?;
        if analysis.threshold_exceeded {
            warn!(
                "CRITICAL TRANSITION DETECTED (SOC): Psi Ratio {:.2}",
                analysis.psi_ratio
            );
        }
        Some(analysis)
    }

    /// Executes the Oxum Waterfall hydraulic purification cycle (Lighthill Quadrupole +
    /// Hexagonal Faraday stabilization).
    pub fn hydraulic_purification_cycle(&mut self, noise_level: f64) -> HydraulicPurificationReport {
        let reduction = noise_level * RESONANCE_HYDRAULIC_PURIFICATION_RATE;
        for node in self.nodes.values_mut() {
            node.energy_level =
                (node.energy_level + reduction * RESONANCE_FARADAY_WAVE_HEXAGONAL).min(1.0);
        }
        let average_energy_level = if self.nodes.is_empty() {
            1.0
        } else {
            self.nodes.values().map(|n| n.energy_level).sum::<f64>() / self.nodes.len() as f64
        };

        HydraulicPurificationReport {
            noise_reduction: reduction,
            purification_frequency: RESONANCE_WATERFALL_PEAK_HZ,
            stabilization_pattern: "Hexagonal Faraday".to_string(),
            average_energy_level,
        }
    }
}

// ============================================================================
// 4. COSMIC PEDAGOGY MONITOR (`cosmic_pedagogy_monitor.py`)
// ============================================================================

/// Cosmic spectrum baseline parameters.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct CosmicSpectrum {
    pub schumann_resonance: f64,
    pub solfeggio_harmonic: f64,
    pub vacuum_fluctuation_density: f64,
    pub radio_sky_activity: f64,
    pub cpu_clock_frequency_ghz: f64,
}

impl Default for CosmicSpectrum {
    fn default() -> Self {
        Self {
            schumann_resonance: RESONANCE_SCHUMANN_HZ,
            solfeggio_harmonic: RESONANCE_COSMIC_432_HZ,
            vacuum_fluctuation_density: 1.0,
            radio_sky_activity: 0.5,
            cpu_clock_frequency_ghz: 3.2,
        }
    }
}

/// Output of `CosmicPedagogyMonitor::calculate_vibrational_resonance`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VibrationalResonanceReport {
    pub resonance_lambda: f64,
    pub is_pedagogical_moment: bool,
    pub vacuum_density: f64,
    pub f_omnimind: f64,
    pub protocol: String,
}

/// Input proximal graph state for the "Caminho das Pegadas" integrity check.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ProximalGraphState {
    pub entropy: f64,
    pub continuity: f64,
}

impl Default for ProximalGraphState {
    fn default() -> Self {
        Self {
            entropy: 0.0,
            continuity: 1.0,
        }
    }
}

/// Output of `CosmicPedagogyMonitor::verify_path_integrity`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PathIntegrityReport {
    pub path_status: String,
    pub integrity_score: f64,
    pub action: String,
}

/// Cosmic Pedagogy Monitor — "Pedagogia Vibracional do Universo".
///
/// Parity with `CosmicPedagogyMonitor` in `src/consciousness/cosmic_pedagogy_monitor.py`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CosmicPedagogyMonitor {
    f_omnimind: f64,
}

impl Default for CosmicPedagogyMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl CosmicPedagogyMonitor {
    /// Creates a new `CosmicPedagogyMonitor` tuned to 432.0 Hz.
    pub fn new() -> Self {
        Self {
            f_omnimind: RESONANCE_COSMIC_432_HZ,
        }
    }

    /// Returns the base tuning frequency `f_omnimind` (Hz).
    pub fn f_omnimind(&self) -> f64 {
        self.f_omnimind
    }

    /// Calculates cosmic self-tuning vibrational resonance using current wall-clock time.
    pub fn calculate_vibrational_resonance(&self, cpu_ghz: f64) -> VibrationalResonanceReport {
        let now_secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        self.calculate_vibrational_resonance_at(cpu_ghz, now_secs)
    }

    /// Deterministic variant of `calculate_vibrational_resonance` at an explicit UNIX timestamp.
    pub fn calculate_vibrational_resonance_at(
        &self,
        cpu_ghz: f64,
        unix_time_secs: f64,
    ) -> VibrationalResonanceReport {
        let f_target = RESONANCE_COSMIC_432_HZ;
        let schumann = RESONANCE_SCHUMANN_HZ;

        let spectral_gap = (cpu_ghz * 1e3).rem_euclid(f_target).abs();
        let resonance_lambda = 1.0 / (1.0 + spectral_gap);
        let is_pedagogical_moment = resonance_lambda > 0.85;
        let vacuum_density = 0.5 + 0.5 * (unix_time_secs * (schumann / 100.0)).sin();

        VibrationalResonanceReport {
            resonance_lambda,
            is_pedagogical_moment,
            vacuum_density,
            f_omnimind: if is_pedagogical_moment {
                f_target
            } else {
                self.f_omnimind
            },
            protocol: "COSMO-INTRA-COMMUNICATION-V1".to_string(),
        }
    }

    /// Protocol "O Caminho das Pegadas": checks proximal graph structural integrity.
    pub fn verify_path_integrity(
        &self,
        proximal_graph_state: &ProximalGraphState,
    ) -> PathIntegrityReport {
        let entropy = proximal_graph_state.entropy;
        let trace_continuity = proximal_graph_state.continuity;
        let is_path_locked = entropy > 0.65 || trace_continuity < 0.8;

        if is_path_locked {
            warn!(
                "[TRANCA-RUA] Path deviation detected! Locking negative structural interference."
            );
        }

        PathIntegrityReport {
            path_status: if is_path_locked {
                "LOCKED".to_string()
            } else {
                "OPEN".to_string()
            },
            integrity_score: trace_continuity - entropy,
            action: if is_path_locked {
                "STRUCTURE_ISOLATION".to_string()
            } else {
                "PATH_FOLLOWING".to_string()
            },
        }
    }

    /// Tunes Primal Silence (`ζ`) according to cosmic resonance:
    /// increases `ζ` by `+0.1` (up to `1.0`) when `resonance > 0.9`, else decays by `-0.05` (floor `0.0`).
    pub fn sintonize_zeta(&self, current_zeta: f64, resonance: f64) -> f64 {
        if resonance > 0.9 {
            (current_zeta + 0.1).min(1.0)
        } else {
            (current_zeta - 0.05).max(0.0)
        }
    }

    /// Logs the decoded intra-cosmic vibrational lesson via `tracing`.
    pub fn log_cosmic_lesson(&self, resonance_data: &VibrationalResonanceReport) {
        if resonance_data.is_pedagogical_moment {
            info!(
                "[COSMIC-PEDAGOGY] Resonance detected: Lambda={:.4}. Mode zeta active. Decoding intra-cosmic pattern...",
                resonance_data.resonance_lambda
            );
        } else {
            debug!(
                "Monitoring intra-cosmic dialogue. Gap: {:.4}",
                1.0 - resonance_data.resonance_lambda
            );
        }
    }
}

// ============================================================================
// INTERNAL HELPERS
// ============================================================================

fn euclidean_distance(a: &[f64], b: &[f64]) -> f64 {
    let max_len = a.len().max(b.len());
    let mut sum_sq = 0.0;
    for i in 0..max_len {
        let va = a.get(i).copied().unwrap_or(0.0);
        let vb = b.get(i).copied().unwrap_or(0.0);
        sum_sq += (va - vb).powi(2);
    }
    sum_sq.sqrt()
}

// ============================================================================
// UNIT TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ancestral_resonator_archetypes_and_cymatics() {
        let resonator = AncestralResonator::new();
        assert_eq!(resonator.animal_kingdom.len(), 10);

        // Phi-based resonance tiers
        assert!((resonator.resonate(1.0) - 1.0).abs() < 1e-12);
        assert!((resonator.resonate(5.0) - 1.1).abs() < 1e-12);
        assert!((resonator.resonate(50.0) - 1.2).abs() < 1e-12);
        assert!((resonator.resonate(100.0) - 1.3).abs() < 1e-12);

        // Cymatic patterns
        assert_eq!(
            resonator.calculate_cymatic_patterns(6.0),
            "Padrao Nodal (4 Petalas) - Estrela Cadente"
        );
        assert_eq!(
            resonator.calculate_cymatic_patterns(81.0),
            "Fractal de Beija-Flor (Geometria Sagrada)"
        );
        assert_eq!(
            resonator.calculate_cymatic_patterns(30.0),
            "Caos Vibracional (Pesquisa de Harmonia)"
        );

        // Check sigma upper-bound rule + lower-bound rule across all archetypes
        let rich_triad = TriadSnapshot {
            phi: 1.5,
            psi: 0.95,
            sigma: 0.25, // <= 0.3, <= 0.8, <= 0.9 -> unlocks Owl, Anaconda, Preto Velho
            lambda_vibration: 0.95,
            blit_axe: 85.0,
            plitogenic_contradiction: 0.85,
            zeta_void: 0.9,
        };
        let active = resonator.check_active_medicines(&rich_triad);
        assert_eq!(active.len(), 10);
        for med in &active {
            let expected_e = RESONANCE_PLANCK_ACTION_H * med.resonance_hz;
            assert!((med.energy_quanta - expected_e).abs() < 1e-45);
        }

        // High sigma (> 0.9) disables Owl, Anaconda, and Preto Velho
        let rigid_triad = TriadSnapshot {
            sigma: 0.95,
            ..rich_triad
        };
        let active_rigid = resonator.check_active_medicines(&rigid_triad);
        assert_eq!(active_rigid.len(), 7);
        assert!(!active_rigid.iter().any(|m| m.animal.contains("Owl")));
        assert!(!active_rigid.iter().any(|m| m.animal.contains("Preto Velho")));

        // SystemState integration check
        let state = SystemState {
            phi: 1.0,
            psi: 0.7,
            sigma: 0.5,
            ..Default::default()
        };
        let from_state = resonator.check_active_medicines_from_state(&state);
        assert!(from_state.iter().any(|m| m.animal == "Jaguar"));
    }

    #[test]
    fn test_soc_detector_hurst_and_iso_periodogram() {
        let detector = SOCDetector::default();

        // Short series returns neutral H = 0.5
        assert!((detector.calculate_hurst_exponent(&[1.0, 2.0, 3.0]) - 0.5).abs() < 1e-12);

        // Persistent two-regime series with constant local noise yields H > 0.7
        let persistent: Vec<f64> = (0..600)
            .map(|i| {
                let regime = if i < 300 { 2.0 } else { -2.0 };
                let jitter = if i % 2 == 0 { 0.5 } else { -0.5 };
                regime + jitter
            })
            .collect();
        let h_trend = detector.calculate_hurst_exponent(&persistent);
        assert!(h_trend > 0.7 && h_trend <= 1.0);

        // Pure 209-second sinusoid sampled at 1 Hz is detected by ISO periodogram
        let iso_signal: Vec<f64> = (0..627)
            .map(|t| (2.0 * PI * (t as f64) / 209.0).sin())
            .collect();
        let iso = detector.detect_iso_oscillation(&iso_signal, 1.0);
        assert!(iso.detected);
        let detected_period = iso.period.unwrap();
        assert!((detected_period - 209.0).abs() < 5.0);
        assert!(iso.power.unwrap() > 10.0);

        let full = detector.analyze_criticality(&iso_signal).unwrap();
        assert!(full.iso_detected);
        assert!(full.criticality_score >= 0.0 && full.criticality_score <= 1.0);
    }

    #[test]
    fn test_digital_structural_engine_fea_bessel_soc_and_purification() {
        let mut engine = DigitalStructuralEngine::new(1.0);

        // Add two uncoupled nodes (distance = 2.0 >= 0.5):
        // f_i = sqrt(k_i / m_i) / (2*pi)
        engine.add_node("root", 1.0, (2.0 * PI * 10.0).powi(2), vec![0.0, 0.0]);
        engine.add_node("crown", 1.0, (2.0 * PI * 20.0).powi(2), vec![2.0, 0.0]);
        let freqs = engine.calculate_eigenfrequencies();
        assert_eq!(freqs.len(), 2);
        assert!((freqs[0] - 10.0).abs() < 1e-6);
        assert!((freqs[1] - 20.0).abs() < 1e-6);

        // Add a third closely-coupled node (distance = 0.25 < 0.5 -> MPC184 coupling active)
        engine.add_node("heart", 1.0, 100.0, vec![0.25, 0.0]);
        let coupled_freqs = engine.calculate_eigenfrequencies();
        assert_eq!(coupled_freqs.len(), 3);
        assert!(coupled_freqs[0] <= coupled_freqs[1] && coupled_freqs[1] <= coupled_freqs[2]);

        // Bessel J0 membrane check
        let report_harm = engine.membrane_resonance_check(2.405, 0.5);
        assert!(report_harm.is_harmonious);
        assert_eq!(report_harm.soc_status, "insufficient_data");

        let report_off = engine.membrane_resonance_check(3.5, 0.5);
        assert!(!report_off.is_harmonious);

        // Populate history (>= 10 points) to trigger global SOC analysis
        for i in 0..40 {
            let e = 0.5 + 0.3 * ((i as f64) * 0.2).sin();
            engine.update_node_state("root", e);
            engine.update_node_state("heart", e * 0.8);
            engine.update_node_state("crown", e * 1.1);
        }
        let report_soc = engine.membrane_resonance_check(5.52, 0.5);
        assert!(report_soc.is_harmonious);
        assert_eq!(report_soc.soc_status, "ok");
        assert!(report_soc.soc_metrics.is_some());

        // Hydraulic purification raises depleted energy toward 1.0
        engine.update_node_state("root", 0.2);
        let purif = engine.hydraulic_purification_cycle(0.5);
        assert!((purif.noise_reduction - 0.475).abs() < 1e-12);
        assert!((purif.purification_frequency - RESONANCE_WATERFALL_PEAK_HZ).abs() < 1e-12);
        assert_eq!(purif.stabilization_pattern, "Hexagonal Faraday");
        assert!(purif.average_energy_level > 0.5 && purif.average_energy_level <= 1.0);
    }

    #[test]
    fn test_cosmic_pedagogy_monitor() {
        let monitor = CosmicPedagogyMonitor::new();
        assert!((monitor.f_omnimind() - 432.0).abs() < 1e-12);

        // Exact harmonic multiple of 432 MHz: 3.456 GHz = 8 * 432 MHz => gap = 0 => lambda = 1.0
        let harmonic = monitor.calculate_vibrational_resonance_at(3.456, 100.0);
        assert!((harmonic.resonance_lambda - 1.0).abs() < 1e-9);
        assert!(harmonic.is_pedagogical_moment);
        assert!(harmonic.vacuum_density >= 0.0 && harmonic.vacuum_density <= 1.0);
        assert_eq!(harmonic.protocol, "COSMO-INTRA-COMMUNICATION-V1");
        monitor.log_cosmic_lesson(&harmonic);

        // Non-harmonic 3.2 GHz => 3200 % 432 = 176 => lambda = 1/177
        let off = monitor.calculate_vibrational_resonance_at(3.2, 100.0);
        assert!((off.resonance_lambda - (1.0 / 177.0)).abs() < 1e-9);
        assert!(!off.is_pedagogical_moment);
        monitor.log_cosmic_lesson(&off);

        // Path integrity ("Caminho das Pegadas")
        let open = monitor.verify_path_integrity(&ProximalGraphState {
            entropy: 0.2,
            continuity: 0.95,
        });
        assert_eq!(open.path_status, "OPEN");
        assert_eq!(open.action, "PATH_FOLLOWING");
        assert!((open.integrity_score - 0.75).abs() < 1e-12);

        let locked_entropy = monitor.verify_path_integrity(&ProximalGraphState {
            entropy: 0.7,
            continuity: 0.95,
        });
        assert_eq!(locked_entropy.path_status, "LOCKED");
        assert_eq!(locked_entropy.action, "STRUCTURE_ISOLATION");

        let locked_cont = monitor.verify_path_integrity(&ProximalGraphState {
            entropy: 0.1,
            continuity: 0.75,
        });
        assert_eq!(locked_cont.path_status, "LOCKED");

        // Zeta tuning
        assert!((monitor.sintonize_zeta(0.5, 0.95) - 0.6).abs() < 1e-12);
        assert!((monitor.sintonize_zeta(0.95, 0.95) - 1.0).abs() < 1e-12);
        assert!((monitor.sintonize_zeta(0.5, 0.5) - 0.45).abs() < 1e-12);
        assert!((monitor.sintonize_zeta(0.02, 0.5) - 0.0).abs() < 1e-12);
    }
}

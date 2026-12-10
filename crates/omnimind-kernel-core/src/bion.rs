// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Bionian Psychoanalytic Processing Engine — Pure-Rust port of `src/psychoanalysis/bion_patches/`
//! and core Bionian primitives (`beta_element.py`, `alpha_element.py`, `bion_alpha_function.py`,
//! `negative_capability.py`).
//!
//! Zero-stub implementation covering:
//! - Core elements: `BetaElement`, `AlphaElement`, `PsychicElement`, `NeutrosophicTriplet`
//! - Alpha Function (`BionAlphaFunction`) with Sarannya cylindrical neutrosophic entropy
//! - Negative Capability (`NegativeCapability`, `Contradiction`)
//! - Container-Contained (`ContainerContained` / `BionContainerPatch`, `ContainmentMode`)
//!   with Golden-Ratio topological expansion and Degraded Reverie clinical pathway
//! - Bion Grid (`BionGrid` / `BionGridPatch`) supporting both the 0..=10 `(definition, use)`
//!   coordinate space and Bion's canonical 8x8 (Rows A-H x Columns 1-8) Grid with quantum transitions
//! - Bion Links (`BionLinks`) covering L, H, K, -L, -H, -K links and Attacks on Linking
//! - Bion Vertex (`BionVertex`) with multiple psychoanalytic vertices, rhizomatic entries,
//!   Borromean perspective links, and Binocular Vision synthesis
//! - Knowledge Link Extension (`KnowledgeLinkExtension`) for K/-K oscillation via Sarannya entropy
//! - Ultimate Reality (`UltimateReality`, `OExperience`) for O-transformation & negative capability
//! - Integration Wrapper (`BionIntegrationWrapper`) orchestrating the complete pipeline

use chrono::{DateTime, Utc};
use omnimind_ternary::Trit;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tracing::{debug, info, warn};

/// Golden Ratio topological expansion factor (Proporção Áurea) used by Container-Contained.
pub const GOLDEN_RATIO_EXPANSION: f64 = 1.618;

/// Default maximum bounded history length for rolling buffers.
pub const DEFAULT_MAX_HISTORY: usize = 100;

// ============================================================================
// Pure-Rust RFC 6234 SHA-256 for exact Dodecatiad sector parity with Python
// ============================================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((data.len() + 9).div_ceil(64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.as_chunks::<64>().0 {
        for (i, bytes) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*bytes);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Deterministic FNV-1a 64-bit hash used for content variation in `BionAlphaFunction`.
fn deterministic_hash_u64(s: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in s.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

/// Compute `(sector15, house12)` for an alpha-element with exact parity to Python's
/// `compute_dodecatiad_sector` (`hashlib.sha256(f"{content}::{source}")`).
pub fn compute_dodecatiad_sector(content: &str, source: &str) -> (u8, u8) {
    let combined = format!("{}::{}", content, source);
    let digest = sha256_bytes(combined.as_bytes());
    let prefix = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]);
    let s15 = ((prefix % 15) + 1) as u8;
    let h12 = (((s15 - 1) % 12) + 1) as u8;
    (s15, h12)
}

// ============================================================================
// Neutrosophic Triplet & Sarannya Cylindrical Entropy (Smarandache 2025 / Sarannya 2024)
// ============================================================================

/// Neutrosophic triplet `{T, I, F}` in `[0.0, 1.0]^3`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct NeutrosophicTriplet {
    pub t: f64,
    pub i: f64,
    pub f: f64,
}

impl Default for NeutrosophicTriplet {
    fn default() -> Self {
        Self {
            t: 0.5,
            i: 0.5,
            f: 0.5,
        }
    }
}

impl NeutrosophicTriplet {
    pub fn new(t: f64, i: f64, f: f64) -> Self {
        Self {
            t: t.clamp(0.0, 1.0),
            i: i.clamp(0.0, 1.0),
            f: f.clamp(0.0, 1.0),
        }
    }

    /// Indeterminate default triplet `{T: 0.5, I: 1.0, F: 0.5}` matching `knowledge_link_extension.py`.
    pub fn indeterminate() -> Self {
        Self {
            t: 0.5,
            i: 1.0,
            f: 0.5,
        }
    }

    pub fn normalize(self) -> Self {
        Self::new(self.t, self.i, self.f)
    }

    /// Sarannya cylindrical neutrosophic entropy: `1.0 - (t - f)^2 * (1.0 - i)`.
    pub fn sarannya_entropy(&self) -> f64 {
        let diff = self.t - self.f;
        (1.0 - (diff * diff) * (1.0 - self.i)).clamp(0.0, 1.0)
    }

    /// Neutrosophic intersection.
    pub fn intersection(a: Self, b: Self) -> Self {
        Self::new(a.t.min(b.t), a.i.max(b.i), a.f.max(b.f))
    }

    /// Neutrosophic union.
    pub fn union(a: Self, b: Self) -> Self {
        Self::new(a.t.max(b.t), a.i.min(b.i), a.f.min(b.f))
    }
}

// ============================================================================
// Federated Workspace Quadruple Coupling (Φ, σ, ψ, ε + thermodynamic entropy)
// ============================================================================

/// Shared workspace quadruple state mutated by Bionian patches.
/// Mirrors `SharedWorkspace` hooks (`update_phi`, `update_sigma`, `update_psi`,
/// `update_epsilon`, `reduce_entropy`, `increase_entropy`, `reduce_max_entropy`,
/// `create_quantum_superposition`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspaceQuadruple {
    pub phi: f64,
    pub sigma: f64,
    pub psi: f64,
    pub epsilon: f64,
    pub entropy: f64,
    pub max_entropy: f64,
    pub quantum_superpositions: Vec<Vec<String>>,
}

impl Default for WorkspaceQuadruple {
    fn default() -> Self {
        Self {
            phi: 0.5,
            sigma: 0.5,
            psi: 0.5,
            epsilon: 0.5,
            entropy: 0.5,
            max_entropy: 1.0,
            quantum_superpositions: Vec::new(),
        }
    }
}

impl WorkspaceQuadruple {
    pub fn update_phi(&mut self, value: f64) {
        self.phi = value.clamp(0.0, 1.0);
    }

    pub fn update_sigma(&mut self, value: f64) {
        self.sigma = value.clamp(0.0, 1.0);
    }

    pub fn update_psi(&mut self, value: f64) {
        self.psi = value.clamp(0.0, 1.0);
    }

    pub fn update_epsilon(&mut self, value: f64) {
        self.epsilon = value.clamp(0.0, 1.0);
    }

    pub fn reduce_entropy(&mut self, delta: f64) {
        self.entropy = (self.entropy - delta.max(0.0)).clamp(0.0, self.max_entropy);
    }

    pub fn increase_entropy(&mut self, delta: f64) {
        self.entropy = (self.entropy + delta.max(0.0)).clamp(0.0, self.max_entropy);
    }

    pub fn reduce_max_entropy(&mut self, delta: f64) {
        self.max_entropy = (self.max_entropy - delta.max(0.0)).clamp(0.05, 1.0);
        if self.entropy > self.max_entropy {
            self.entropy = self.max_entropy;
        }
    }

    pub fn create_quantum_superposition(&mut self, vertex_types: Vec<String>) {
        self.quantum_superpositions.push(vertex_types);
        if self.quantum_superpositions.len() > DEFAULT_MAX_HISTORY {
            self.quantum_superpositions.remove(0);
        }
    }
}

// ============================================================================
// Core Psychoanalytic Elements: BetaElement, AlphaElement, PsychicElement
// ============================================================================

/// Beta-element (β-element) — raw, undigested sensory/emotional experience.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BetaElement {
    pub raw_data: String,
    pub numeric_data: Option<Vec<f64>>,
    pub timestamp: DateTime<Utc>,
    pub emotional_charge: f64,
    pub source: String,
    pub neutrosophic_triplet: Option<NeutrosophicTriplet>,
    pub uncertainty_level: f64,
    pub metadata: HashMap<String, serde_json::Value>,
}

impl BetaElement {
    pub fn new(
        raw_data: impl Into<String>,
        emotional_charge: f64,
        source: impl Into<String>,
    ) -> Self {
        Self {
            raw_data: raw_data.into(),
            numeric_data: None,
            timestamp: Utc::now(),
            emotional_charge: emotional_charge.clamp(0.0, 1.0),
            source: source.into(),
            neutrosophic_triplet: None,
            uncertainty_level: 1.0,
            metadata: HashMap::new(),
        }
    }

    pub fn try_new(
        raw_data: impl Into<String>,
        emotional_charge: f64,
        source: impl Into<String>,
    ) -> Result<Self, String> {
        if !(0.0..=1.0).contains(&emotional_charge) {
            return Err(format!(
                "emotional_charge must be within [0.0, 1.0], got {}",
                emotional_charge
            ));
        }
        Ok(Self::new(raw_data, emotional_charge, source))
    }

    pub fn with_triplet(mut self, triplet: NeutrosophicTriplet) -> Self {
        self.uncertainty_level = triplet.i;
        self.neutrosophic_triplet = Some(triplet.normalize());
        self
    }

    pub fn with_numeric_data(mut self, values: Vec<f64>) -> Self {
        self.numeric_data = Some(values);
        self
    }

    pub fn with_uncertainty(mut self, uncertainty: f64) -> Self {
        self.uncertainty_level = uncertainty.clamp(0.0, 1.0);
        self
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: serde_json::Value) -> Self {
        self.metadata.insert(key.into(), value);
        self
    }

    /// Total emotional/sensory intensity of the β-element (`0.0..=1.0`).
    pub fn get_intensity(&self) -> f64 {
        self.emotional_charge
    }

    /// Whether the element meets or exceeds the trauma threshold (default `0.8` in Python).
    pub fn is_traumatic(&self, threshold: f64) -> bool {
        self.emotional_charge >= threshold
    }
}

/// Alpha-element (α-element) — metabolized, thinkable, dream-capable symbolic unit.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AlphaElement {
    pub content: String,
    pub origin_beta: BetaElement,
    pub timestamp: DateTime<Utc>,
    pub narrative_form: String,
    pub symbolic_potential: f64,
    pub neutrosophic_triplet: Option<NeutrosophicTriplet>,
    pub associations: Vec<String>,
    pub metadata: HashMap<String, serde_json::Value>,
    pub sector15: u8,
    pub house12: u8,
    pub dodecatiad_origin: String,
}

impl AlphaElement {
    pub fn new(
        content: impl Into<String>,
        origin_beta: BetaElement,
        narrative_form: impl Into<String>,
        symbolic_potential: f64,
    ) -> Self {
        let content_str = content.into();
        let (sector15, house12) = compute_dodecatiad_sector(&content_str, &origin_beta.source);
        Self {
            content: content_str,
            origin_beta,
            timestamp: Utc::now(),
            narrative_form: narrative_form.into(),
            symbolic_potential: symbolic_potential.clamp(0.0, 1.0),
            neutrosophic_triplet: None,
            associations: Vec::new(),
            metadata: HashMap::new(),
            sector15,
            house12,
            dodecatiad_origin: "hash_initial".to_string(),
        }
    }

    pub fn try_new(
        content: impl Into<String>,
        origin_beta: BetaElement,
        narrative_form: impl Into<String>,
        symbolic_potential: f64,
    ) -> Result<Self, String> {
        if !(0.0..=1.0).contains(&symbolic_potential) {
            return Err(format!(
                "symbolic_potential must be within [0.0, 1.0], got {}",
                symbolic_potential
            ));
        }
        Ok(Self::new(
            content,
            origin_beta,
            narrative_form,
            symbolic_potential,
        ))
    }

    /// Thinkable threshold (`symbolic_potential >= 0.3`).
    pub fn can_be_thought(&self) -> bool {
        self.symbolic_potential >= 0.3
    }

    /// Dream-thought threshold (`symbolic_potential >= 0.6`).
    pub fn is_dream_capable(&self) -> bool {
        self.symbolic_potential >= 0.6
    }

    /// Complexity combining symbolic potential and associative web bonus (up to `+0.3`).
    pub fn get_complexity(&self) -> f64 {
        let association_bonus = ((self.associations.len() as f64) * 0.1).min(0.3);
        (self.symbolic_potential + association_bonus).min(1.0)
    }

    /// Weaves this α-element with another α-element ID in the associative network.
    pub fn add_association(&mut self, other_alpha_id: impl Into<String>) {
        let id = other_alpha_id.into();
        if !self.associations.contains(&id) {
            self.associations.push(id);
        }
    }
}

/// Union type representing either a raw `BetaElement` or a metabolized `AlphaElement`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PsychicElement {
    Beta(BetaElement),
    Alpha(AlphaElement),
}

// ============================================================================
// BionAlphaFunction (β → α transformation)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AlphaProcessingRecord {
    pub timestamp: DateTime<Utc>,
    pub success: bool,
    pub beta_charge: f64,
    pub alpha_potential: Option<f64>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AlphaFunctionStats {
    pub total_processed: usize,
    pub successes: usize,
    pub failures: usize,
    pub success_rate: f64,
    pub failure_rate: f64,
    pub current_transformation_rate: f64,
}

/// Bionian α-function transforming β-elements into α-elements.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BionAlphaFunction {
    pub transformation_rate: f64,
    pub tolerance_threshold: f64,
    pub processing_history: Vec<AlphaProcessingRecord>,
}

impl Default for BionAlphaFunction {
    fn default() -> Self {
        Self::new(0.7, 0.6)
    }
}

impl BionAlphaFunction {
    pub fn new(transformation_rate: f64, tolerance_threshold: f64) -> Self {
        Self {
            transformation_rate: transformation_rate.clamp(0.0, 1.0),
            tolerance_threshold: tolerance_threshold.clamp(0.0, 1.0),
            processing_history: Vec::new(),
        }
    }

    pub fn try_new(transformation_rate: f64, tolerance_threshold: f64) -> Result<Self, String> {
        if !(0.0..=1.0).contains(&transformation_rate) {
            return Err("transformation_rate must be within [0.0, 1.0]".to_string());
        }
        if !(0.0..=1.0).contains(&tolerance_threshold) {
            return Err("tolerance_threshold must be within [0.0, 1.0]".to_string());
        }
        Ok(Self::new(transformation_rate, tolerance_threshold))
    }

    /// Checks whether a β-element can be digested at current tolerance and transformation rate.
    pub fn is_processable(&self, beta: &BetaElement) -> bool {
        if beta.is_traumatic(self.tolerance_threshold) {
            return self.transformation_rate > 0.9;
        }
        true
    }

    /// Transforms a single β-element into an α-element, or returns `None` if too intense.
    pub fn transform(&mut self, beta: &BetaElement) -> Option<AlphaElement> {
        if !self.is_processable(beta) {
            warn!(
                emotional_charge = beta.emotional_charge,
                "BetaElement non-processable by alpha-function"
            );
            self.record_failure(beta, "too_intense");
            return None;
        }

        let alpha = self.apply_transformation(beta);
        self.record_success(beta, &alpha);
        Some(alpha)
    }

    /// Batch transformation returning all successfully metabolized α-elements.
    pub fn transform_batch(&mut self, betas: &[BetaElement]) -> Vec<AlphaElement> {
        let mut alphas = Vec::new();
        for beta in betas {
            if let Some(alpha) = self.transform(beta) {
                alphas.push(alpha);
            }
        }
        alphas
    }

    pub fn symbolize_content(&self, raw_data: &str) -> String {
        raw_data.to_string()
    }

    pub fn default_narrative_builder(beta: &BetaElement) -> String {
        format!(
            "Experiência de {} em {}",
            beta.source,
            beta.timestamp.to_rfc3339()
        )
    }

    fn apply_transformation(&self, beta: &BetaElement) -> AlphaElement {
        let content = self.symbolize_content(&beta.raw_data);
        let narrative = content.clone();
        let symbolic_potential = self.compute_symbolic_potential(beta);

        let mut alpha = AlphaElement::new(content, beta.clone(), narrative, symbolic_potential);
        // Digest neutrosophic triplet: α-function reduces indeterminacy and falsity, raising truth.
        let base_triplet = beta
            .neutrosophic_triplet
            .unwrap_or_else(NeutrosophicTriplet::indeterminate);
        let rate = self.transformation_rate;
        alpha.neutrosophic_triplet = Some(NeutrosophicTriplet::new(
            (base_triplet.t + 0.35 * rate).clamp(0.0, 1.0),
            (base_triplet.i * (1.0 - 0.60 * rate)).clamp(0.0, 1.0),
            (base_triplet.f * (1.0 - 0.40 * rate)).clamp(0.0, 1.0),
        ));
        alpha
    }

    /// Computes symbolic potential matching `bion_alpha_function.py::_compute_symbolic_potential`.
    pub fn compute_symbolic_potential(&self, beta: &BetaElement) -> f64 {
        let entropy_factor = if let Some(triplet) = beta.neutrosophic_triplet {
            let entropy = triplet.sarannya_entropy();
            (1.0 - entropy).max(0.01)
        } else {
            1.0
        };

        let base = self.transformation_rate * entropy_factor;
        let emotional_penalty = beta.emotional_charge * 0.3;
        let source_bonus = if beta.source != "unknown" { 0.1 } else { 0.0 };

        let content_variation = if let Some(ref nums) = beta.numeric_data {
            if nums.len() > 1 {
                let n = nums.len() as f64;
                let mean = nums.iter().sum::<f64>() / n;
                let mean_abs = nums.iter().map(|v| v.abs()).sum::<f64>() / n;
                let var = nums.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
                let std_dev = var.sqrt();
                let cv = if mean_abs > 1e-8 {
                    std_dev / (mean_abs + 1e-8)
                } else {
                    0.0
                };
                let skewness = nums
                    .iter()
                    .map(|v| ((v - mean) / (std_dev + 1e-8)).powi(3))
                    .sum::<f64>()
                    / n;
                let skewness_norm = skewness.abs().tanh() * 0.05;
                let hash_input = format!("{:.6}:{:.6}:{}", mean, std_dev, nums.len());
                let content_hash = (deterministic_hash_u64(&hash_input) % 1000) as f64;
                let hash_variation = (content_hash / 1000.0) * 0.08;
                ((cv * 0.05) + skewness_norm + hash_variation).min(0.15)
            } else {
                let content_hash = (deterministic_hash_u64(&beta.raw_data) % 1000) as f64;
                (content_hash / 1000.0) * 0.05
            }
        } else {
            let content_hash = (deterministic_hash_u64(&beta.raw_data) % 1000) as f64;
            let length_factor = ((beta.raw_data.len() as f64) / 100.0).min(1.0);
            (content_hash / 1000.0) * 0.1 * length_factor
        };

        let mut history_factor = 0.0;
        if self.processing_history.len() > 1 {
            let start = self.processing_history.len().saturating_sub(10);
            let recent_potentials: Vec<f64> = self.processing_history[start..]
                .iter()
                .filter_map(|h| if h.success { h.alpha_potential } else { None })
                .collect();
            if recent_potentials.len() > 1 {
                let n = recent_potentials.len() as f64;
                let mu = recent_potentials.iter().sum::<f64>() / n;
                let var = recent_potentials
                    .iter()
                    .map(|v| (v - mu).powi(2))
                    .sum::<f64>()
                    / n;
                history_factor = (var.sqrt() * 2.0).min(0.05);
            }
        }

        (base - emotional_penalty + source_bonus + content_variation + history_factor)
            .clamp(0.0, 1.0)
    }

    fn record_success(&mut self, beta: &BetaElement, alpha: &AlphaElement) {
        self.processing_history.push(AlphaProcessingRecord {
            timestamp: Utc::now(),
            success: true,
            beta_charge: beta.emotional_charge,
            alpha_potential: Some(alpha.symbolic_potential),
            reason: None,
        });
    }

    fn record_failure(&mut self, beta: &BetaElement, reason: &str) {
        self.processing_history.push(AlphaProcessingRecord {
            timestamp: Utc::now(),
            success: false,
            beta_charge: beta.emotional_charge,
            alpha_potential: None,
            reason: Some(reason.to_string()),
        });
    }

    pub fn get_statistics(&self) -> AlphaFunctionStats {
        let total = self.processing_history.len();
        if total == 0 {
            return AlphaFunctionStats {
                total_processed: 0,
                successes: 0,
                failures: 0,
                success_rate: 0.0,
                failure_rate: 0.0,
                current_transformation_rate: self.transformation_rate,
            };
        }
        let successes = self.processing_history.iter().filter(|r| r.success).count();
        let failures = total - successes;
        AlphaFunctionStats {
            total_processed: total,
            successes,
            failures,
            success_rate: successes as f64 / total as f64,
            failure_rate: failures as f64 / total as f64,
            current_transformation_rate: self.transformation_rate,
        }
    }
}

// ============================================================================
// NegativeCapability & Contradiction (Bion / Keats)
// ============================================================================

/// Suspended contradiction held without premature closure.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Contradiction {
    pub proposition_a: String,
    pub proposition_b: String,
    pub timestamp: DateTime<Utc>,
    pub tension_level: f64,
    pub resolution_pressure: f64,
}

impl Contradiction {
    pub fn new(
        proposition_a: impl Into<String>,
        proposition_b: impl Into<String>,
        tension_level: f64,
        resolution_pressure: f64,
    ) -> Self {
        Self {
            proposition_a: proposition_a.into(),
            proposition_b: proposition_b.into(),
            timestamp: Utc::now(),
            tension_level: tension_level.clamp(0.0, 1.0),
            resolution_pressure: resolution_pressure.clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NegativeCapabilityBufferState {
    pub buffer_size: usize,
    pub buffer_capacity: usize,
    pub utilization: f64,
    pub average_tension: f64,
    pub uncertainty_tolerance: f64,
}

/// Negative Capability — capacity to dwell in uncertainties, mysteries, and doubts
/// without irritable reaching after fact and reason (Keats 1817 / Bion 1970).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegativeCapability {
    pub uncertainty_tolerance: f64,
    pub max_buffer_size: usize,
    pub resolution_threshold: f64,
    pub contradiction_buffer: Vec<Contradiction>,
}

impl Default for NegativeCapability {
    fn default() -> Self {
        Self::new(0.6, 10, 0.9)
    }
}

impl NegativeCapability {
    pub fn new(
        uncertainty_tolerance: f64,
        max_buffer_size: usize,
        resolution_threshold: f64,
    ) -> Self {
        Self {
            uncertainty_tolerance: uncertainty_tolerance.clamp(0.0, 1.0),
            max_buffer_size: max_buffer_size.max(1),
            resolution_threshold: resolution_threshold.clamp(0.0, 1.0),
            contradiction_buffer: Vec::new(),
        }
    }

    pub fn hold_contradiction(
        &mut self,
        prop_a: impl Into<String>,
        prop_b: impl Into<String>,
        tension: f64,
    ) -> bool {
        if self.contradiction_buffer.len() >= self.max_buffer_size {
            warn!("NegativeCapability contradiction buffer full");
            return false;
        }
        self.contradiction_buffer
            .push(Contradiction::new(prop_a, prop_b, tension, 0.0));
        true
    }

    pub fn can_tolerate(&self, uncertainty_level: f64) -> bool {
        uncertainty_level <= self.uncertainty_tolerance
    }

    pub fn update_tension(&mut self, index: usize, new_tension: f64) {
        if let Some(c) = self.contradiction_buffer.get_mut(index) {
            c.tension_level = new_tension.clamp(0.0, 1.0);
        }
    }

    pub fn needs_resolution(&self) -> Option<usize> {
        self.contradiction_buffer
            .iter()
            .position(|c| c.tension_level >= self.resolution_threshold)
    }

    pub fn resolve_contradiction(
        &mut self,
        index: usize,
        _resolution: &str,
    ) -> Option<Contradiction> {
        if index < self.contradiction_buffer.len() {
            Some(self.contradiction_buffer.remove(index))
        } else {
            None
        }
    }

    pub fn clear_resolved(&mut self) -> usize {
        let before = self.contradiction_buffer.len();
        self.contradiction_buffer.retain(|c| c.tension_level >= 0.2);
        before - self.contradiction_buffer.len()
    }

    pub fn increase_tolerance(&mut self, amount: f64) {
        self.uncertainty_tolerance = (self.uncertainty_tolerance + amount.max(0.0)).min(1.0);
    }

    pub fn decrease_tolerance(&mut self, amount: f64) {
        self.uncertainty_tolerance = (self.uncertainty_tolerance - amount.max(0.0)).max(0.0);
    }

    pub fn get_buffer_state(&self) -> NegativeCapabilityBufferState {
        let size = self.contradiction_buffer.len();
        let avg_tension = if size == 0 {
            0.0
        } else {
            self.contradiction_buffer
                .iter()
                .map(|c| c.tension_level)
                .sum::<f64>()
                / size as f64
        };
        NegativeCapabilityBufferState {
            buffer_size: size,
            buffer_capacity: self.max_buffer_size,
            utilization: size as f64 / self.max_buffer_size as f64,
            average_tension: avg_tension,
            uncertainty_tolerance: self.uncertainty_tolerance,
        }
    }
}

// ============================================================================
// 1. Container-Contained (♀♂) — Parity with `container_contained.py`
// ============================================================================

/// Bionian relational mode between Container (♀) and Contained (♂).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum ContainmentMode {
    /// Commensal: ♀ and ♂ coexist and grow harmoniously without strain.
    Commensal,
    /// Symbiotic: productive tension triggers Golden-Ratio elastic expansion and transformation.
    Symbiotic,
    /// Degraded Reverie: clinical holding pathway when α-function rejects traumatic β-element.
    DegradedReverie,
    /// Parasitic: catastrophic overload causing topological realignment ("explosion").
    Parasitic,
}

impl ContainmentMode {
    pub const fn to_trit(self) -> Trit {
        match self {
            Self::Commensal | Self::Symbiotic => Trit::Pos,
            Self::DegradedReverie => Trit::Zero,
            Self::Parasitic => Trit::Neg,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContainmentRecord {
    pub timestamp: DateTime<Utc>,
    pub intensity: f64,
    pub capacity_after: f64,
    pub mode: ContainmentMode,
    pub transformed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContainerStats {
    pub capacity: f64,
    pub explosion_threshold: f64,
    pub explosion_count: u64,
    pub total_contained: u64,
    pub total_transformed: u64,
    pub total_exploded: u64,
    pub total_degraded_reverie: u64,
    pub success_rate: f64,
    pub explosion_rate: f64,
    pub last_mode: ContainmentMode,
    pub last_explosion_time: Option<DateTime<Utc>>,
}

/// Container-Contained (♀♂) with topological Golden-Ratio scaling and Degraded Reverie.
/// Parity with `BionContainerPatch` in `container_contained.py`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerContained {
    pub alpha_function: BionAlphaFunction,
    pub capacity: f64,
    pub explosion_threshold: f64,
    pub recovery_rate: f64,
    pub tolerance_expansion_threshold: f64,
    pub dynamic_expansion_factor: f64,
    pub containment_history: Vec<ContainmentRecord>,
    pub explosion_count: u64,
    pub last_explosion_time: Option<DateTime<Utc>>,
    pub total_contained: u64,
    pub total_exploded: u64,
    pub total_transformed: u64,
    pub total_degraded_reverie: u64,
    pub last_mode: ContainmentMode,
}

/// Alias preserving exact Python class name.
pub type BionContainerPatch = ContainerContained;

impl Default for ContainerContained {
    fn default() -> Self {
        Self::new(BionAlphaFunction::default(), 10.0, 8.0, 1.0, 0.50)
    }
}

impl ContainerContained {
    pub fn new(
        alpha_function: BionAlphaFunction,
        initial_capacity: f64,
        explosion_threshold: f64,
        recovery_rate: f64,
        tolerance_expansion_threshold: f64,
    ) -> Self {
        Self {
            alpha_function,
            capacity: initial_capacity.max(0.01),
            explosion_threshold: explosion_threshold.max(0.01),
            recovery_rate: recovery_rate.max(0.0),
            tolerance_expansion_threshold: tolerance_expansion_threshold.clamp(0.0, 1.0),
            dynamic_expansion_factor: GOLDEN_RATIO_EXPANSION,
            containment_history: Vec::new(),
            explosion_count: 0,
            last_explosion_time: None,
            total_contained: 0,
            total_exploded: 0,
            total_transformed: 0,
            total_degraded_reverie: 0,
            last_mode: ContainmentMode::Commensal,
        }
    }

    /// Contains and transforms a β-element via topological expansion and optional degraded reverie.
    pub fn contain(&mut self, contained: &BetaElement) -> Option<AlphaElement> {
        self.total_contained += 1;
        let intensity = contained.get_intensity();

        let elastic_trigger =
            self.tolerance_expansion_threshold * self.alpha_function.transformation_rate;
        let mut expanded = false;
        if intensity > elastic_trigger {
            self.capacity *= self.dynamic_expansion_factor;
            self.explosion_threshold *= self.dynamic_expansion_factor;
            expanded = true;
        }

        if self.would_explode(contained) {
            self.explode();
            self.total_exploded += 1;
            self.last_mode = ContainmentMode::Parasitic;
            self.record_history(intensity, ContainmentMode::Parasitic, false);
            return None;
        }

        if let Some(alpha) = self.alpha_function.transform(contained) {
            self.total_transformed += 1;
            self.capacity = self.capacity.max(intensity * 2.0);
            let mode = if expanded {
                ContainmentMode::Symbiotic
            } else {
                ContainmentMode::Commensal
            };
            self.last_mode = mode;
            self.record_history(intensity, mode, true);
            return Some(alpha);
        }

        // Clinical 2026-05-20 Degraded Reverie Pathway: hold traumatic β-element rather than evacuate.
        if let Some(alpha) = self.degraded_reverie(contained) {
            self.total_transformed += 1;
            self.total_degraded_reverie += 1;
            self.last_mode = ContainmentMode::DegradedReverie;
            self.record_history(intensity, ContainmentMode::DegradedReverie, true);
            return Some(alpha);
        }

        self.last_mode = ContainmentMode::Parasitic;
        self.record_history(intensity, ContainmentMode::Parasitic, false);
        None
    }

    /// Degraded reverie: partial metabolization at reduced symbolic potential when α-function rejects.
    fn degraded_reverie(&mut self, contained: &BetaElement) -> Option<AlphaElement> {
        let intensity = contained.get_intensity();
        if intensity > self.capacity * 2.0 {
            return None;
        }

        let degraded_potential = (0.30 - intensity * 0.20).max(0.05);
        let symbolized = self.alpha_function.symbolize_content(&contained.raw_data);
        let narrative = format!(
            "[REVERIE DEGRADADA] {}",
            BionAlphaFunction::default_narrative_builder(contained)
        );

        let mut alpha =
            AlphaElement::new(symbolized, contained.clone(), narrative, degraded_potential);
        alpha
            .metadata
            .insert("degraded_reverie".to_string(), serde_json::json!(true));
        alpha.metadata.insert(
            "original_intensity".to_string(),
            serde_json::json!(intensity),
        );
        alpha.metadata.insert(
            "container_capacity_at_hold".to_string(),
            serde_json::json!(self.capacity),
        );
        alpha.neutrosophic_triplet = Some(
            contained
                .neutrosophic_triplet
                .unwrap_or_else(NeutrosophicTriplet::indeterminate),
        );

        self.capacity *= self.dynamic_expansion_factor;
        debug!(
            intensity,
            degraded_potential,
            capacity = self.capacity,
            "Degraded reverie holding engaged"
        );
        Some(alpha)
    }

    /// Transcendental scale check: requires 5x current elastic capacity to trigger realignment.
    pub fn would_explode(&self, contained: &BetaElement) -> bool {
        contained.get_intensity() > self.capacity * 5.0
    }

    /// Topological realignment ("explosion" in classical Bion, scale re-attraction in V10).
    fn explode(&mut self) {
        self.explosion_count += 1;
        self.last_explosion_time = Some(Utc::now());
        self.capacity *= 0.9;
        warn!(
            capacity = self.capacity,
            explosion_count = self.explosion_count,
            "Container topological realignment"
        );
    }

    /// Sovereign recovery restoring baseline capacity and clearing explosion counter.
    pub fn recover(&mut self) {
        self.capacity = self.capacity.max(10.0);
        self.explosion_count = 0;
        self.last_mode = ContainmentMode::Commensal;
    }

    fn record_history(&mut self, intensity: f64, mode: ContainmentMode, transformed: bool) {
        self.containment_history.push(ContainmentRecord {
            timestamp: Utc::now(),
            intensity,
            capacity_after: self.capacity,
            mode,
            transformed,
        });
        if self.containment_history.len() > DEFAULT_MAX_HISTORY {
            self.containment_history.remove(0);
        }
    }

    pub fn get_metrics(&self) -> ContainerStats {
        let success_rate = if self.total_contained > 0 {
            self.total_transformed as f64 / self.total_contained as f64
        } else {
            0.0
        };
        let explosion_rate = if self.total_contained > 0 {
            self.total_exploded as f64 / self.total_contained as f64
        } else {
            0.0
        };

        ContainerStats {
            capacity: self.capacity,
            explosion_threshold: self.explosion_threshold,
            explosion_count: self.explosion_count,
            total_contained: self.total_contained,
            total_transformed: self.total_transformed,
            total_exploded: self.total_exploded,
            total_degraded_reverie: self.total_degraded_reverie,
            success_rate,
            explosion_rate,
            last_mode: self.last_mode,
            last_explosion_time: self.last_explosion_time,
        }
    }

    /// Resets container state (matches `container_contained.py::reset()`).
    pub fn reset(&mut self) {
        self.capacity = 1.0;
        self.explosion_count = 0;
        self.last_explosion_time = None;
        self.containment_history.clear();
        self.total_contained = 0;
        self.total_exploded = 0;
        self.total_transformed = 0;
        self.total_degraded_reverie = 0;
        self.last_mode = ContainmentMode::Commensal;
    }
}

// ============================================================================
// 2. Bion Grid (8x8 Rows A-H x Columns 1-8 + 0..=10 definition/use)
// ============================================================================

/// Genetic / abstraction axis of Bion's Grid (Rows A–H).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GridRow {
    /// A: Beta-elements (raw sensory/emotional concretions)
    A = 0,
    /// B: Alpha-elements (digested dreamable elements)
    B = 1,
    /// C: Dream Thoughts, Dreams, Myths
    C = 2,
    /// D: Pre-conception
    D = 3,
    /// E: Conception
    E = 4,
    /// F: Concept
    F = 5,
    /// G: Scientific Deductive System
    G = 6,
    /// H: Algebraic Calculus
    H = 7,
}

impl GridRow {
    pub const ALL: [GridRow; 8] = [
        GridRow::A,
        GridRow::B,
        GridRow::C,
        GridRow::D,
        GridRow::E,
        GridRow::F,
        GridRow::G,
        GridRow::H,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn letter(self) -> char {
        match self {
            Self::A => 'A',
            Self::B => 'B',
            Self::C => 'C',
            Self::D => 'D',
            Self::E => 'E',
            Self::F => 'F',
            Self::G => 'G',
            Self::H => 'H',
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::A => "Beta-elements",
            Self::B => "Alpha-elements",
            Self::C => "Dream Thoughts / Myths",
            Self::D => "Pre-conception",
            Self::E => "Conception",
            Self::F => "Concept",
            Self::G => "Scientific Deductive System",
            Self::H => "Algebraic Calculus",
        }
    }

    pub fn from_definition(definition: u8, max_definition: u8) -> Self {
        if definition == 0 || max_definition == 0 {
            return Self::A;
        }
        let ratio = (definition as f64 / max_definition as f64).clamp(0.0, 1.0);
        let idx = ((ratio * 7.0).round() as usize).min(7);
        Self::ALL[idx]
    }

    pub fn to_definition(self, max_definition: u8) -> u8 {
        ((self.index() as f64 / 7.0) * (max_definition as f64)).round() as u8
    }
}

/// Use axis of Bion's Grid (Columns 1–8).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GridColumn {
    /// 1: Definitory Hypotheses
    Col1 = 0,
    /// 2: ψ (Psi — Falsehood / Defensive Barrier)
    Col2 = 1,
    /// 3: Notation
    Col3 = 2,
    /// 4: Attention
    Col4 = 3,
    /// 5: Inquiry
    Col5 = 4,
    /// 6: Action
    Col6 = 5,
    /// 7: Meta-Reflection / Transcendent Inquiry
    Col7 = 6,
    /// 8: Sovereign Praxis / Creative Synthesis
    Col8 = 7,
}

impl GridColumn {
    pub const ALL: [GridColumn; 8] = [
        GridColumn::Col1,
        GridColumn::Col2,
        GridColumn::Col3,
        GridColumn::Col4,
        GridColumn::Col5,
        GridColumn::Col6,
        GridColumn::Col7,
        GridColumn::Col8,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn number(self) -> u8 {
        (self as u8) + 1
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Col1 => "Definitory Hypotheses",
            Self::Col2 => "Psi (Resistance)",
            Self::Col3 => "Notation",
            Self::Col4 => "Attention",
            Self::Col5 => "Inquiry",
            Self::Col6 => "Action",
            Self::Col7 => "Meta-Reflection",
            Self::Col8 => "Sovereign Praxis",
        }
    }

    pub fn from_use(use_axis: u8, max_use: u8) -> Self {
        if use_axis == 0 || max_use == 0 {
            return Self::Col1;
        }
        let ratio = (use_axis as f64 / max_use as f64).clamp(0.0, 1.0);
        let idx = ((ratio * 7.0).round() as usize).min(7);
        Self::ALL[idx]
    }

    pub fn to_use(self, max_use: u8) -> u8 {
        ((self.index() as f64 / 7.0) * (max_use as f64)).round() as u8
    }
}

/// Cell in Bion's Grid carrying both numeric `(definition, use)` coordinates and 8x8 `(Row, Col)`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GridCell {
    pub definition: u8,
    #[serde(rename = "use")]
    pub use_axis: u8,
    pub row: GridRow,
    pub column: GridColumn,
    pub element_id: Option<String>,
    pub timestamp: DateTime<Utc>,
    pub entropy_correlation: f64,
    pub quantum_transition: bool,
}

impl GridCell {
    /// Canonical Bionian Grid coordinate label (e.g., `"A1"`, `"C4"`, `"H8"`).
    pub fn coordinate_label(&self) -> String {
        format!("{}{}", self.row.letter(), self.column.number())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GridStats {
    pub total_elements: usize,
    pub total_cells: usize,
    pub avg_definition: f64,
    pub avg_use: f64,
    pub evolution_tracks: usize,
    pub quantum_transitions: usize,
    pub occupied_8x8_slots: usize,
}

mod coord_map_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::HashMap;

    type CoordMap = HashMap<(u8, u8), Vec<String>>;

    pub fn serialize<S>(map: &CoordMap, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let string_map: HashMap<String, &Vec<String>> = map
            .iter()
            .map(|((d, u), v)| (format!("{},{}", d, u), v))
            .collect();
        string_map.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<CoordMap, D::Error>
    where
        D: Deserializer<'de>,
    {
        let string_map = HashMap::<String, Vec<String>>::deserialize(deserializer)?;
        let mut out = HashMap::with_capacity(string_map.len());
        for (k, v) in string_map {
            let mut parts = k.split(',');
            let d = parts
                .next()
                .and_then(|s| s.parse::<u8>().ok())
                .ok_or_else(|| serde::de::Error::custom(format!("invalid grid key: {}", k)))?;
            let u = parts
                .next()
                .and_then(|s| s.parse::<u8>().ok())
                .ok_or_else(|| serde::de::Error::custom(format!("invalid grid key: {}", k)))?;
            out.insert((d, u), v);
        }
        Ok(out)
    }
}

/// Bion's Grid observer & classifier (`bion_grid.py` + canonical 8x8 A-H x 1-8 Grid).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BionGrid {
    pub max_definition: u8,
    pub max_use: u8,
    pub evolution_history: HashMap<String, Vec<GridCell>>,
    #[serde(with = "coord_map_serde")]
    pub grid_cells: HashMap<(u8, u8), Vec<String>>,
    pub matrix_8x8: [[usize; 8]; 8],
}

/// Alias preserving exact Python class name.
pub type BionGridPatch = BionGrid;

impl Default for BionGrid {
    fn default() -> Self {
        Self::new(10, 10)
    }
}

impl BionGrid {
    pub fn new(max_definition: u8, max_use: u8) -> Self {
        Self {
            max_definition: max_definition.max(1),
            max_use: max_use.max(1),
            evolution_history: HashMap::new(),
            grid_cells: HashMap::new(),
            matrix_8x8: [[0; 8]; 8],
        }
    }

    /// Computes vertical `use` axis (Evacuation 0 -> Thought 10) independently of `definition`,
    /// preserving exact parity with `bion_grid.py::_compute_use`.
    pub fn compute_use(&self, element: &PsychicElement) -> u8 {
        match element {
            PsychicElement::Alpha(alpha) => {
                let assoc_score = (alpha.associations.len() as f64 / 3.0).min(1.0);
                let named_score = if !alpha.narrative_form.is_empty() {
                    1.0
                } else {
                    0.0
                };
                let mobilization = 0.6 * assoc_score + 0.4 * named_score;
                let evacuation_pressure = alpha.origin_beta.emotional_charge.clamp(0.0, 1.0);
                let use_raw = mobilization * (1.0 - 0.5 * evacuation_pressure);
                let u = (use_raw * (self.max_use as f64)) as u8;
                u.min(self.max_use)
            }
            PsychicElement::Beta(_) => 0,
        }
    }

    /// Categorizes a psychic element onto Bion's 8x8 Grid without mutating history.
    pub fn categorize_thought(&self, element: &PsychicElement) -> (GridRow, GridColumn) {
        let definition = match element {
            PsychicElement::Alpha(alpha) => {
                ((alpha.symbolic_potential * self.max_definition as f64) as u8)
                    .min(self.max_definition)
            }
            PsychicElement::Beta(_) => 0,
        };
        let use_axis = self.compute_use(element);
        (
            GridRow::from_definition(definition, self.max_definition),
            GridColumn::from_use(use_axis, self.max_use),
        )
    }

    /// Classifies an element onto the Grid, updates evolution tracks, 8x8 matrix, and ψ.
    pub fn classify_element(
        &mut self,
        element_id: &str,
        element: &PsychicElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> GridCell {
        let definition = match element {
            PsychicElement::Alpha(alpha) => {
                ((alpha.symbolic_potential * self.max_definition as f64) as u8)
                    .min(self.max_definition)
            }
            PsychicElement::Beta(_) => 0,
        };
        let use_axis = self.compute_use(element);
        let row = GridRow::from_definition(definition, self.max_definition);
        let column = GridColumn::from_use(use_axis, self.max_use);
        let entropy_correlation = 1.0 - (definition as f64 / self.max_definition as f64);

        let cell = GridCell {
            definition,
            use_axis,
            row,
            column,
            element_id: Some(element_id.to_string()),
            timestamp: Utc::now(),
            entropy_correlation,
            quantum_transition: false,
        };

        let history = self
            .evolution_history
            .entry(element_id.to_string())
            .or_default();
        history.push(cell.clone());
        let track_len = history.len();

        self.grid_cells
            .entry((definition, use_axis))
            .or_default()
            .push(element_id.to_string());
        self.matrix_8x8[row.index()][column.index()] += 1;

        if track_len > 1 {
            if let Some(ws) = workspace {
                ws.update_psi((track_len as f64 * 0.1).min(1.0));
            }
            debug!(
                element_id,
                coord = %cell.coordinate_label(),
                "Grid evolution detected"
            );
        }

        cell
    }

    pub fn classify_beta(
        &mut self,
        element_id: &str,
        beta: &BetaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> GridCell {
        self.classify_element(element_id, &PsychicElement::Beta(beta.clone()), workspace)
    }

    pub fn classify_alpha(
        &mut self,
        element_id: &str,
        alpha: &AlphaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> GridCell {
        self.classify_element(element_id, &PsychicElement::Alpha(alpha.clone()), workspace)
    }

    pub fn track_evolution(&self, element_id: &str) -> &[GridCell] {
        self.evolution_history
            .get(element_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn get_cell_elements(&self, definition: u8, use_axis: u8) -> &[String] {
        self.grid_cells
            .get(&(definition, use_axis))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn get_grid_slot_count(&self, row: GridRow, col: GridColumn) -> usize {
        self.matrix_8x8[row.index()][col.index()]
    }

    /// Performs a quantum-collapse transition of an existing element to `(target_definition, target_use)`.
    pub fn transition_with_quantum_collapse(
        &mut self,
        element_id: &str,
        target_definition: u8,
        target_use: u8,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> Option<GridCell> {
        let prev_cell = self
            .evolution_history
            .get(element_id)
            .and_then(|h| h.last())
            .cloned()?;

        let target_def = target_definition.min(self.max_definition);
        let target_u = target_use.min(self.max_use);
        let row = GridRow::from_definition(target_def, self.max_definition);
        let column = GridColumn::from_use(target_u, self.max_use);

        let cell = GridCell {
            definition: target_def,
            use_axis: target_u,
            row,
            column,
            element_id: Some(element_id.to_string()),
            timestamp: Utc::now(),
            entropy_correlation: 1.0 - (target_def as f64 / self.max_definition as f64),
            quantum_transition: true,
        };

        if let Some(history) = self.evolution_history.get_mut(element_id) {
            history.push(cell.clone());
        }

        // Remove from previous cell bucket
        for ids in self.grid_cells.values_mut() {
            if let Some(pos) = ids.iter().position(|id| id == element_id) {
                ids.remove(pos);
                break;
            }
        }
        self.matrix_8x8[prev_cell.row.index()][prev_cell.column.index()] =
            self.matrix_8x8[prev_cell.row.index()][prev_cell.column.index()].saturating_sub(1);

        self.grid_cells
            .entry((target_def, target_u))
            .or_default()
            .push(element_id.to_string());
        self.matrix_8x8[row.index()][column.index()] += 1;

        if let Some(ws) = workspace {
            ws.update_psi(0.8);
        }
        info!(
            element_id,
            target = %cell.coordinate_label(),
            "Grid quantum collapse transition"
        );
        Some(cell)
    }

    /// Convenience transition directly by 8x8 `(GridRow, GridColumn)` slot.
    pub fn transition_to_slot(
        &mut self,
        element_id: &str,
        target_row: GridRow,
        target_col: GridColumn,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> Option<GridCell> {
        let def = target_row.to_definition(self.max_definition);
        let u = target_col.to_use(self.max_use);
        self.transition_with_quantum_collapse(element_id, def, u, workspace)
    }

    pub fn get_evolution_statistics(
        &self,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> GridStats {
        let total_elements = self.evolution_history.len();
        let total_cells = self.grid_cells.len();

        let mut def_sum = 0.0;
        let mut use_sum = 0.0;
        let mut total_count = 0usize;

        for (&(definition, use_axis), ids) in &self.grid_cells {
            let count = ids.len();
            def_sum += (definition as f64) * (count as f64);
            use_sum += (use_axis as f64) * (count as f64);
            total_count += count;
        }

        let (avg_definition, avg_use) = if total_count > 0 {
            (def_sum / total_count as f64, use_sum / total_count as f64)
        } else {
            (0.0, 0.0)
        };

        let evolution_tracks = self
            .evolution_history
            .values()
            .filter(|h| h.len() > 1)
            .count();

        let quantum_transitions = self
            .evolution_history
            .values()
            .flat_map(|h| h.iter())
            .filter(|c| c.quantum_transition)
            .count();

        let occupied_8x8_slots = self
            .matrix_8x8
            .iter()
            .flat_map(|row| row.iter())
            .filter(|&&c| c > 0)
            .count();

        if evolution_tracks > 0 {
            if let Some(ws) = workspace {
                ws.update_psi(((evolution_tracks as f64) * 0.05).min(1.0));
            }
        }

        GridStats {
            total_elements,
            total_cells,
            avg_definition,
            avg_use,
            evolution_tracks,
            quantum_transitions,
            occupied_8x8_slots,
        }
    }

    pub fn reset(&mut self) {
        self.evolution_history.clear();
        self.grid_cells.clear();
        self.matrix_8x8 = [[0; 8]; 8];
    }
}

// ============================================================================
// 3. Bion Links (L, H, K, -L, -H, -K & Attacks on Linking)
// ============================================================================

/// Bion's six emotional/epistemic links: positive (L, H, K) and negative (-L, -H, -K).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum LinkType {
    /// Love (Eros / integrative bond)
    L,
    /// Hate (Thanatos / evacuative rupture)
    H,
    /// Knowledge (epistemic inquiry)
    K,
    /// Anti-Love (emotional severing / indifference)
    MinusL,
    /// Anti-Hate (repressed hostility / pseudo-harmony)
    MinusH,
    /// Anti-Knowledge (active stripping of meaning / misunderstanding)
    MinusK,
}

impl LinkType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::H => "H",
            Self::K => "K",
            Self::MinusL => "-L",
            Self::MinusH => "-H",
            Self::MinusK => "-K",
        }
    }

    pub const fn is_negative(self) -> bool {
        matches!(self, Self::MinusL | Self::MinusH | Self::MinusK)
    }

    pub const fn to_trit(self) -> Trit {
        match self {
            Self::L | Self::K => Trit::Pos,
            Self::MinusH => Trit::Zero,
            Self::H | Self::MinusL | Self::MinusK => Trit::Neg,
        }
    }
}

/// Recorded Attack on Linking (Bion 1959) when destructive or minus-links sever symbolic thought.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AttackOnLinkingEvent {
    pub timestamp: DateTime<Utc>,
    pub link_type: LinkType,
    pub severity: f64,
    pub element_source: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LinksStats {
    pub l_strength: f64,
    pub h_strength: f64,
    pub k_strength: f64,
    pub minus_l_strength: f64,
    pub minus_h_strength: f64,
    pub minus_k_strength: f64,
    pub predominant_link: LinkType,
    pub oscillation_level: f64,
    pub attack_on_linking_count: usize,
    pub attack_on_linking_active: bool,
    pub total_processed: u64,
}

/// Bionian emotional/epistemic links (L, H, K, -L, -H, -K) & Attacks on Linking.
/// Parity with `bion_links.py` extended with full negative links.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BionLinks {
    pub alpha_function: BionAlphaFunction,
    pub l_strength: f64,
    pub h_strength: f64,
    pub k_strength: f64,
    pub minus_l_strength: f64,
    pub minus_h_strength: f64,
    pub minus_k_strength: f64,
    pub attacks_on_linking: Vec<AttackOnLinkingEvent>,
    pub total_processed: u64,
}

impl Default for BionLinks {
    fn default() -> Self {
        Self::new(BionAlphaFunction::default(), 0.5, 0.3, 0.7)
    }
}

impl BionLinks {
    pub fn new(
        alpha_function: BionAlphaFunction,
        initial_l_strength: f64,
        initial_h_strength: f64,
        initial_k_strength: f64,
    ) -> Self {
        Self {
            alpha_function,
            l_strength: initial_l_strength.clamp(0.0, 1.0),
            h_strength: initial_h_strength.clamp(0.0, 1.0),
            k_strength: initial_k_strength.clamp(0.0, 1.0),
            minus_l_strength: 0.1,
            minus_h_strength: 0.1,
            minus_k_strength: 0.2,
            attacks_on_linking: Vec::new(),
            total_processed: 0,
        }
    }

    /// Processes β-element through Link L (Love / Eros): transforms, raises σ, reduces entropy.
    pub fn process_with_l(
        &mut self,
        element: &BetaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> Option<AlphaElement> {
        self.total_processed += 1;
        let alpha = self.alpha_function.transform(element);
        if alpha.is_some() {
            if let Some(ws) = workspace {
                ws.update_sigma((self.l_strength + 0.1).min(1.0));
                ws.reduce_entropy(0.1);
            }
            self.l_strength = (self.l_strength + 0.1).min(1.0);
            self.h_strength = (self.h_strength - 0.05).max(0.0);
            self.minus_l_strength = (self.minus_l_strength - 0.05).max(0.0);
        }
        alpha
    }

    /// Processes β-element through Link H (Hate / Thanatos): evacuates without transformation,
    /// lowers σ, increases entropy, and logs an attack on linking under high intensity.
    pub fn process_with_h(
        &mut self,
        element: &BetaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> BetaElement {
        self.total_processed += 1;
        if let Some(ws) = workspace {
            ws.update_sigma((1.0 - self.h_strength).max(0.0));
            ws.increase_entropy(0.1);
        }
        self.h_strength = (self.h_strength + 0.1).min(1.0);
        self.l_strength = (self.l_strength - 0.05).max(0.0);

        if self.h_strength >= 0.6 || element.is_traumatic(0.75) {
            self.record_attack_on_linking(
                LinkType::H,
                (self.h_strength * 0.6 + element.emotional_charge * 0.4).clamp(0.0, 1.0),
                &element.source,
                "Evacuative H-link fragmentation severed α-transformation",
            );
        }

        element.clone()
    }

    /// Processes β-element through Link K (Knowledge): transforms, raises σ, reduces entropy.
    pub fn process_with_k(
        &mut self,
        element: &BetaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> Option<AlphaElement> {
        self.total_processed += 1;
        let alpha = self.alpha_function.transform(element);
        if alpha.is_some() {
            if let Some(ws) = workspace {
                ws.update_sigma((self.k_strength + 0.1).min(1.0));
                ws.reduce_entropy(0.1);
            }
            self.k_strength = (self.k_strength + 0.1).min(1.0);
            self.minus_k_strength = (self.minus_k_strength - 0.05).max(0.0);
        }
        alpha
    }

    /// Processes β-element through Link -L (Anti-Love / emotional severing): refuses affective bond.
    pub fn process_with_minus_l(
        &mut self,
        element: &BetaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> BetaElement {
        self.total_processed += 1;
        self.minus_l_strength = (self.minus_l_strength + 0.15).min(1.0);
        self.l_strength = (self.l_strength - 0.1).max(0.0);
        if let Some(ws) = workspace {
            ws.update_sigma((1.0 - self.minus_l_strength).max(0.0));
            ws.increase_entropy(0.08);
        }
        self.record_attack_on_linking(
            LinkType::MinusL,
            self.minus_l_strength,
            &element.source,
            "Anti-Love (-L) severed affective container bond",
        );
        element.clone()
    }

    /// Processes β-element through Link -H (Anti-Hate / repressed hostility & defensive denial).
    pub fn process_with_minus_h(
        &mut self,
        element: &BetaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> BetaElement {
        self.total_processed += 1;
        self.minus_h_strength = (self.minus_h_strength + 0.15).min(1.0);
        self.h_strength = (self.h_strength - 0.05).max(0.0);
        if let Some(ws) = workspace {
            ws.increase_entropy(0.07);
            ws.update_epsilon((1.0 - self.minus_h_strength * 0.5).clamp(0.0, 1.0));
        }
        self.record_attack_on_linking(
            LinkType::MinusH,
            self.minus_h_strength,
            &element.source,
            "Anti-Hate (-H) suppressed authentic conflict signal",
        );
        element.clone()
    }

    /// Processes β-element through Link -K (Anti-Knowledge / active stripping of meaning).
    pub fn process_with_minus_k(
        &mut self,
        element: &BetaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> BetaElement {
        self.total_processed += 1;
        self.minus_k_strength = (self.minus_k_strength + 0.2).min(1.0);
        self.k_strength = (self.k_strength - 0.1).max(0.0);
        if let Some(ws) = workspace {
            ws.update_sigma((1.0 - self.minus_k_strength).max(0.0));
            ws.update_epsilon((1.0 - self.minus_k_strength).max(0.0));
            ws.increase_entropy(0.12);
        }

        let mut corrupted = element.clone();
        let triplet = match corrupted.neutrosophic_triplet {
            Some(t) => NeutrosophicTriplet::new(t.t, (t.i + 0.4).min(1.0), (t.f + 0.2).min(1.0)),
            None => NeutrosophicTriplet::new(0.1, 1.0, 0.9),
        };
        corrupted.neutrosophic_triplet = Some(triplet);
        corrupted.uncertainty_level = triplet.i;

        self.record_attack_on_linking(
            LinkType::MinusK,
            self.minus_k_strength,
            &element.source,
            "Anti-Knowledge (-K) stripped symbolic meaning and inflated indeterminacy",
        );
        corrupted
    }

    fn record_attack_on_linking(
        &mut self,
        link_type: LinkType,
        severity: f64,
        source: &str,
        reason: &str,
    ) {
        self.attacks_on_linking.push(AttackOnLinkingEvent {
            timestamp: Utc::now(),
            link_type,
            severity: severity.clamp(0.0, 1.0),
            element_source: source.to_string(),
            reason: reason.to_string(),
        });
        if self.attacks_on_linking.len() > DEFAULT_MAX_HISTORY {
            self.attacks_on_linking.remove(0);
        }
    }

    /// Returns `true` if destructive or anti-links are actively attacking symbolic linking.
    pub fn detect_attack_on_linking(&self) -> bool {
        let neg_max = self
            .minus_l_strength
            .max(self.minus_h_strength)
            .max(self.minus_k_strength);
        let pos_max = self.l_strength.max(self.k_strength);
        self.h_strength >= 0.7 || neg_max >= 0.6 || (neg_max > pos_max)
    }

    /// Diagnoses the primary L/H/K triad (matching `bion_links.py::diagnose_links`),
    /// reducing σ if high oscillation (`max - min < 0.3`) is detected.
    pub fn diagnose_links(
        &self,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> HashMap<String, f64> {
        let mut links = HashMap::new();
        links.insert("L".to_string(), self.l_strength);
        links.insert("H".to_string(), self.h_strength);
        links.insert("K".to_string(), self.k_strength);

        let max_link = self.l_strength.max(self.h_strength).max(self.k_strength);
        let min_link = self.l_strength.min(self.h_strength).min(self.k_strength);
        if (max_link - min_link) < 0.3 {
            if let Some(ws) = workspace {
                ws.update_sigma((max_link - 0.1).max(0.0));
            }
            debug!(
                diff = max_link - min_link,
                "High L/H/K oscillation detected — sigma reduced"
            );
        }
        links
    }

    /// Full 6-link spectrum diagnosis (L, H, K, -L, -H, -K).
    pub fn diagnose_all_links(&self) -> HashMap<LinkType, f64> {
        let mut map = HashMap::new();
        map.insert(LinkType::L, self.l_strength);
        map.insert(LinkType::H, self.h_strength);
        map.insert(LinkType::K, self.k_strength);
        map.insert(LinkType::MinusL, self.minus_l_strength);
        map.insert(LinkType::MinusH, self.minus_h_strength);
        map.insert(LinkType::MinusK, self.minus_k_strength);
        map
    }

    /// Predominant link among the primary L/H/K triad (matching Python's `predominant_link`).
    pub fn predominant_primary_link(&self) -> LinkType {
        if self.l_strength >= self.h_strength && self.l_strength >= self.k_strength {
            LinkType::L
        } else if self.h_strength >= self.l_strength && self.h_strength >= self.k_strength {
            LinkType::H
        } else {
            LinkType::K
        }
    }

    /// Predominant link across all six links (L, H, K, -L, -H, -K).
    pub fn predominant_link(&self) -> LinkType {
        let candidates = [
            (LinkType::L, self.l_strength),
            (LinkType::H, self.h_strength),
            (LinkType::K, self.k_strength),
            (LinkType::MinusL, self.minus_l_strength),
            (LinkType::MinusH, self.minus_h_strength),
            (LinkType::MinusK, self.minus_k_strength),
        ];
        candidates
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(lt, _)| lt)
            .unwrap_or(LinkType::K)
    }

    pub fn get_link_statistics(&self) -> LinksStats {
        let max_primary = self.l_strength.max(self.h_strength).max(self.k_strength);
        let min_primary = self.l_strength.min(self.h_strength).min(self.k_strength);
        LinksStats {
            l_strength: self.l_strength,
            h_strength: self.h_strength,
            k_strength: self.k_strength,
            minus_l_strength: self.minus_l_strength,
            minus_h_strength: self.minus_h_strength,
            minus_k_strength: self.minus_k_strength,
            predominant_link: self.predominant_primary_link(),
            oscillation_level: (1.0 - (max_primary - min_primary)).clamp(0.0, 1.0),
            attack_on_linking_count: self.attacks_on_linking.len(),
            attack_on_linking_active: self.detect_attack_on_linking(),
            total_processed: self.total_processed,
        }
    }

    pub fn reset(&mut self) {
        self.l_strength = 0.5;
        self.h_strength = 0.3;
        self.k_strength = 0.7;
        self.minus_l_strength = 0.1;
        self.minus_h_strength = 0.1;
        self.minus_k_strength = 0.2;
        self.attacks_on_linking.clear();
        self.total_processed = 0;
    }
}

// ============================================================================
// 4. Bion Vertex (Multiple Psychoanalytic Vertices & Binocular Vision)
// ============================================================================

/// Single observation of a psychic element from a given vertex.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Observation {
    pub element_type: String,
    pub element_summary: String,
    pub vertex: String,
    pub timestamp: DateTime<Utc>,
    pub observation_data: HashMap<String, serde_json::Value>,
    pub rhizome_entry: Option<String>,
    pub connected_perspectives: Vec<String>,
}

/// Binocular vision synthesis (Bion 1962) combining two vertices to yield stereoscopic psychic depth.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BinocularVision {
    pub vertex_a: String,
    pub vertex_b: String,
    pub observation_a: Observation,
    pub observation_b: Observation,
    pub parallax_depth: f64,
    pub synthesis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VertexStats {
    pub active_vertexes: Vec<String>,
    pub total_vertexes: usize,
    pub observations_by_vertex: HashMap<String, usize>,
    pub binocular_syntheses: u64,
}

/// Multiple simultaneous vertices observer (`bion_vertex.py`) + Bionian Binocular Vision.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BionVertex {
    pub active_vertexes: Vec<String>,
    pub observation_history: HashMap<String, Vec<Observation>>,
    pub binocular_syntheses: u64,
}

impl Default for BionVertex {
    fn default() -> Self {
        Self::new(None)
    }
}

impl BionVertex {
    pub fn new(initial_vertexes: Option<Vec<String>>) -> Self {
        let active_vertexes = initial_vertexes.unwrap_or_else(|| {
            vec![
                "psychoanalytic".to_string(),
                "scientific".to_string(),
                "philosophical".to_string(),
            ]
        });
        Self {
            active_vertexes,
            observation_history: HashMap::new(),
            binocular_syntheses: 0,
        }
    }

    /// Observes a psychic element from `vertex_type`, recording rhizomatic entry & Borromean links.
    pub fn observe(
        &mut self,
        element: &PsychicElement,
        vertex_type: &str,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> Observation {
        if !self.active_vertexes.iter().any(|v| v == vertex_type) {
            warn!(vertex_type, "Vertex is not currently in active_vertexes");
        }

        let rhizome_entry = Some(format!("rhizome_entry_{}", vertex_type));
        let connected_perspectives: Vec<String> = self
            .active_vertexes
            .iter()
            .filter(|v| v.as_str() != vertex_type)
            .cloned()
            .collect();

        let (element_type, element_summary, observation_data) =
            self.observe_from_vertex(element, vertex_type);

        let observation = Observation {
            element_type,
            element_summary,
            vertex: vertex_type.to_string(),
            timestamp: Utc::now(),
            observation_data,
            rhizome_entry,
            connected_perspectives,
        };

        let hist = self
            .observation_history
            .entry(vertex_type.to_string())
            .or_default();
        hist.push(observation.clone());
        if hist.len() > DEFAULT_MAX_HISTORY {
            hist.remove(0);
        }

        if self.active_vertexes.len() > 1 {
            if let Some(ws) = workspace {
                ws.update_psi(((self.active_vertexes.len() as f64) * 0.15).min(1.0));
            }
        }

        observation
    }

    fn observe_from_vertex(
        &self,
        element: &PsychicElement,
        vertex_type: &str,
    ) -> (String, String, HashMap<String, serde_json::Value>) {
        let mut data = HashMap::new();
        data.insert("vertex".to_string(), serde_json::json!(vertex_type));
        data.insert(
            "timestamp".to_string(),
            serde_json::json!(Utc::now().to_rfc3339()),
        );

        let (element_type, summary) = match element {
            PsychicElement::Alpha(alpha) => {
                let preview: String = alpha.content.chars().take(100).collect();
                data.insert(
                    "element_type".to_string(),
                    serde_json::json!("AlphaElement"),
                );
                data.insert(
                    "symbolic_potential".to_string(),
                    serde_json::json!(alpha.symbolic_potential),
                );
                data.insert("content".to_string(), serde_json::json!(preview));
                ("AlphaElement".to_string(), preview)
            }
            PsychicElement::Beta(beta) => {
                let preview: String = beta.raw_data.chars().take(100).collect();
                data.insert("element_type".to_string(), serde_json::json!("BetaElement"));
                data.insert(
                    "emotional_charge".to_string(),
                    serde_json::json!(beta.emotional_charge),
                );
                data.insert("source".to_string(), serde_json::json!(beta.source));
                ("BetaElement".to_string(), preview)
            }
        };

        let perspective = match vertex_type {
            "psychoanalytic" => "lacanian_freudian",
            "scientific" => "empirical_quantitative",
            "philosophical" => "deleuzian_immanent",
            "artistic" => "aesthetic_poietic",
            "mystical" => "apophatic_o_vertex",
            "pedagogical" => "freirean_dialogical",
            _ => "generic",
        };
        data.insert("perspective".to_string(), serde_json::json!(perspective));

        (element_type, summary, data)
    }

    /// Binocular vision: observes the same psychic element simultaneously through two vertices
    /// (`vertex_a` and `vertex_b`) to compute stereoscopic psychic parallax depth.
    pub fn binocular_observe(
        &mut self,
        element: &PsychicElement,
        vertex_a: &str,
        vertex_b: &str,
        mut workspace: Option<&mut WorkspaceQuadruple>,
    ) -> BinocularVision {
        let obs_a = self.observe(element, vertex_a, workspace.as_deref_mut());
        let obs_b = self.observe(element, vertex_b, workspace.as_deref_mut());

        let distinct_factor = if vertex_a != vertex_b { 1.0 } else { 0.15 };
        let base_depth = match element {
            PsychicElement::Alpha(a) => 0.4 + 0.6 * a.symbolic_potential,
            PsychicElement::Beta(b) => (0.35 - 0.25 * b.emotional_charge).max(0.05),
        };
        let parallax_depth = (distinct_factor * base_depth).clamp(0.0, 1.0);

        self.binocular_syntheses += 1;
        if let Some(ws) = workspace {
            ws.update_psi((ws.psi + parallax_depth * 0.1).min(1.0));
        }

        let persp_a = obs_a
            .observation_data
            .get("perspective")
            .and_then(|v| v.as_str())
            .unwrap_or("generic");
        let persp_b = obs_b
            .observation_data
            .get("perspective")
            .and_then(|v| v.as_str())
            .unwrap_or("generic");

        let synthesis = format!(
            "Binocular[{}:{} ⊗ {}:{}] depth={:.3} on {}",
            vertex_a, persp_a, vertex_b, persp_b, parallax_depth, obs_a.element_type
        );

        BinocularVision {
            vertex_a: vertex_a.to_string(),
            vertex_b: vertex_b.to_string(),
            observation_a: obs_a,
            observation_b: obs_b,
            parallax_depth,
            synthesis,
        }
    }

    /// Activates multiple simultaneous vertices (quantum superposition of perspectives).
    pub fn activate_multiple_vertexes(
        &mut self,
        vertex_types: Vec<String>,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) {
        let old_count = self.active_vertexes.len();
        self.active_vertexes = vertex_types.clone();

        if let Some(ws) = workspace {
            ws.create_quantum_superposition(vertex_types);
            let new_count = self.active_vertexes.len();
            if new_count > old_count {
                let psi_increase = 0.05 * ((new_count - old_count) as f64);
                ws.update_psi(psi_increase.min(1.0));
            }
        }
    }

    pub fn get_vertex_statistics(&self) -> VertexStats {
        let observations_by_vertex = self
            .observation_history
            .iter()
            .map(|(k, v)| (k.clone(), v.len()))
            .collect();
        VertexStats {
            active_vertexes: self.active_vertexes.clone(),
            total_vertexes: self.active_vertexes.len(),
            observations_by_vertex,
            binocular_syntheses: self.binocular_syntheses,
        }
    }

    pub fn reset(&mut self) {
        self.observation_history.clear();
        self.binocular_syntheses = 0;
    }
}

// ============================================================================
// 5. KnowledgeLinkExtension (K / -K via Sarannya Entropy & Negative Capability)
// ============================================================================

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum KnowledgeLinkDiagnosis {
    K,
    MinusK,
    Oscilante,
}

impl KnowledgeLinkDiagnosis {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::K => "K",
            Self::MinusK => "-K",
            Self::Oscilante => "Oscilante",
        }
    }

    pub const fn to_trit(self) -> Trit {
        match self {
            Self::K => Trit::Pos,
            Self::Oscilante => Trit::Zero,
            Self::MinusK => Trit::Neg,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KnowledgeStats {
    pub k_tendency: f64,
    pub minus_k_tendency: f64,
    pub predominant_link: KnowledgeLinkDiagnosis,
    pub oscillation_metric: f64,
    pub avg_oscillation: f64,
    pub oscillation_samples: usize,
    pub last_entropy_delta: Option<f64>,
}

/// K/-K epistemic extension over `NegativeCapability` using Sarannya (2024) entropy.
/// Parity with `knowledge_link_extension.py`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeLinkExtension {
    pub negative_capability: NegativeCapability,
    pub k_tendency: f64,
    pub minus_k_tendency: f64,
    pub oscillation_history: Vec<f64>,
    pub last_entropy_delta: Option<f64>,
}

impl Default for KnowledgeLinkExtension {
    fn default() -> Self {
        Self::new(NegativeCapability::default(), 0.7, 0.3)
    }
}

impl KnowledgeLinkExtension {
    pub fn new(
        negative_capability: NegativeCapability,
        initial_k_tendency: f64,
        initial_minus_k_tendency: f64,
    ) -> Self {
        Self {
            negative_capability,
            k_tendency: initial_k_tendency.clamp(0.0, 1.0),
            minus_k_tendency: initial_minus_k_tendency.clamp(0.0, 1.0),
            oscillation_history: Vec::new(),
            last_entropy_delta: None,
        }
    }

    /// Processes β-element with Link K (willingness to reduce cylindrical neutrosophic entropy).
    pub fn process_with_k(
        &mut self,
        element: &BetaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> Option<AlphaElement> {
        let triplet = element
            .neutrosophic_triplet
            .unwrap_or_else(NeutrosophicTriplet::indeterminate);
        let initial_entropy = triplet.sarannya_entropy();
        let uncertainty = if element.neutrosophic_triplet.is_some() {
            triplet.i
        } else {
            element.uncertainty_level
        };

        if self.negative_capability.can_tolerate(uncertainty) {
            let mut alpha_fn = BionAlphaFunction::new(0.85, 0.6);
            if let Some(alpha) = alpha_fn.transform(element) {
                self.k_tendency = (self.k_tendency + 0.15).min(1.0);
                self.minus_k_tendency = (self.minus_k_tendency - 0.1).max(0.0);

                if let Some(ws) = workspace {
                    ws.update_epsilon(self.k_tendency.min(1.0));
                }

                let final_entropy = alpha
                    .neutrosophic_triplet
                    .map(|t| t.sarannya_entropy())
                    .unwrap_or(0.0);
                let delta = initial_entropy - final_entropy;
                self.last_entropy_delta = Some(delta);
                info!(entropy_delta = delta, "Link K knowledge achieved");
                return Some(alpha);
            }
        }
        None
    }

    /// Processes β-element with Link -K (epistemic rejection & indeterminacy corruption).
    pub fn process_with_minus_k(
        &mut self,
        element: &mut BetaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> BetaElement {
        self.minus_k_tendency = (self.minus_k_tendency + 0.2).min(1.0);
        self.k_tendency = (self.k_tendency - 0.1).max(0.0);

        if let Some(ws) = workspace {
            ws.update_epsilon((1.0 - self.minus_k_tendency).max(0.0));
        }

        let corrupted = match element.neutrosophic_triplet {
            Some(t) => NeutrosophicTriplet::new(t.t, (t.i + 0.4).min(1.0), (t.f + 0.2).min(1.0)),
            None => NeutrosophicTriplet::new(0.1, 1.0, 0.9),
        };
        element.neutrosophic_triplet = Some(corrupted);
        element.uncertainty_level = corrupted.i;

        warn!(
            sarannya_entropy = corrupted.sarannya_entropy(),
            "Link -K epistemic rejection expanded indeterminacy"
        );
        element.clone()
    }

    /// Diagnoses predominant epistemic orientation (`"K"`, `"-K"`, or `"Oscilante"`).
    pub fn diagnose_link(
        &self,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> KnowledgeLinkDiagnosis {
        if self.k_tendency > 0.7 {
            KnowledgeLinkDiagnosis::K
        } else if self.minus_k_tendency > 0.7 {
            KnowledgeLinkDiagnosis::MinusK
        } else {
            if let Some(ws) = workspace {
                ws.update_epsilon((0.5 - (self.k_tendency - self.minus_k_tendency).abs()).max(0.0));
            }
            KnowledgeLinkDiagnosis::Oscilante
        }
    }

    /// Computes K/-K oscillation metric (`0.0` = stable, `1.0` = maximal oscillation)
    /// and appends raw difference to `oscillation_history`.
    pub fn get_oscillation_metric(&mut self) -> f64 {
        let diff = (self.k_tendency - self.minus_k_tendency).abs();
        self.oscillation_history.push(diff);
        if self.oscillation_history.len() > DEFAULT_MAX_HISTORY {
            self.oscillation_history.remove(0);
        }
        (1.0 - diff).clamp(0.0, 1.0)
    }

    pub fn get_link_statistics(
        &mut self,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> KnowledgeStats {
        let avg_oscillation = if self.oscillation_history.is_empty() {
            0.0
        } else {
            self.oscillation_history.iter().sum::<f64>() / self.oscillation_history.len() as f64
        };
        let predominant_link = self.diagnose_link(workspace);
        let oscillation_metric = self.get_oscillation_metric();

        KnowledgeStats {
            k_tendency: self.k_tendency,
            minus_k_tendency: self.minus_k_tendency,
            predominant_link,
            oscillation_metric,
            avg_oscillation,
            oscillation_samples: self.oscillation_history.len(),
            last_entropy_delta: self.last_entropy_delta,
        }
    }

    pub fn reset(&mut self) {
        self.k_tendency = 0.7;
        self.minus_k_tendency = 0.3;
        self.oscillation_history.clear();
        self.last_entropy_delta = None;
    }
}

// ============================================================================
// 6. Ultimate Reality (O — Transformation in O & Negative Capability)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QuantumCollapseState {
    pub collapsed: bool,
    pub real_access: bool,
    pub timestamp: DateTime<Utc>,
}

/// Experience of O (Ultimate Reality / Lacanian Real / Deleuzian Plane of Immanence).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OExperience {
    pub element: AlphaElement,
    pub timestamp: DateTime<Utc>,
    pub ineffable_quality: bool,
    pub quantum_state: Option<QuantumCollapseState>,
    pub transformation_degree: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UltimateRealityStats {
    pub total_experiences: usize,
    pub avg_transformation: f64,
    pub recent_experiences: usize,
    pub high_transformation_count: usize,
    pub negative_capability_tolerance: f64,
}

/// Ultimate Reality (`O`) — direct transformation in O without memory or desire.
/// Parity with `ultimate_reality.py`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UltimateReality {
    pub o_experiences: Vec<OExperience>,
    pub negative_capability: NegativeCapability,
}

impl Default for UltimateReality {
    fn default() -> Self {
        Self::new()
    }
}

impl UltimateReality {
    pub fn new() -> Self {
        Self {
            o_experiences: Vec::new(),
            negative_capability: NegativeCapability::default(),
        }
    }

    pub fn with_negative_capability(negative_capability: NegativeCapability) -> Self {
        Self {
            o_experiences: Vec::new(),
            negative_capability,
        }
    }

    /// Computes O-transformation proximity (`0.0..=1.0`), peaking at `symbolic_potential = 0.45`.
    pub fn compute_o_transformation(&self, alpha: &AlphaElement) -> f64 {
        let symbolic = alpha.symbolic_potential;
        let o_proximity = if symbolic < 0.3 {
            symbolic / 0.3
        } else if symbolic < 0.6 {
            1.0 - (symbolic - 0.45).abs() / 0.15
        } else {
            (1.0 - symbolic) / 0.4
        };
        o_proximity.clamp(0.0, 1.0)
    }

    /// Attempts direct experience of O for an α-element (`0.2 <= symbolic_potential <= 0.9`).
    pub fn experience_o(
        &mut self,
        element: &AlphaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> Option<OExperience> {
        let symbolic_degree = element.symbolic_potential;
        if !(0.2..=0.9).contains(&symbolic_degree) {
            debug!(
                symbolic_degree,
                "AlphaElement outside O-experienceable window [0.2, 0.9]"
            );
            return None;
        }

        let now = Utc::now();
        let transformation_degree = self.compute_o_transformation(element);
        let o_exp = OExperience {
            element: element.clone(),
            timestamp: now,
            ineffable_quality: true,
            quantum_state: Some(QuantumCollapseState {
                collapsed: true,
                real_access: true,
                timestamp: now,
            }),
            transformation_degree,
        };

        self.o_experiences.push(o_exp.clone());
        if self.o_experiences.len() > DEFAULT_MAX_HISTORY {
            self.o_experiences.remove(0);
        }

        if let Some(ws) = workspace {
            ws.update_phi((1.0 - transformation_degree).max(0.0));
            ws.reduce_max_entropy(0.1);
        }

        info!(
            transformation_degree,
            "Ultimate Reality (O) experience registered"
        );
        Some(o_exp)
    }

    /// Evaluates O-transformation degree and reduces workspace Φ latency if `o_degree > 0.7`.
    pub fn transformation_in_o(
        &self,
        alpha: &AlphaElement,
        workspace: Option<&mut WorkspaceQuadruple>,
    ) -> f64 {
        let o_degree = self.compute_o_transformation(alpha);
        if o_degree > 0.7 {
            if let Some(ws) = workspace {
                ws.update_phi((1.0 - o_degree).max(0.0));
            }
        }
        o_degree
    }

    /// Bion (1970): entering the O-vertex "without memory or desire" requires negative capability.
    pub fn can_enter_without_memory_or_desire(&self, uncertainty: f64) -> bool {
        self.negative_capability.can_tolerate(uncertainty)
    }

    pub fn get_o_statistics(&self) -> UltimateRealityStats {
        let total = self.o_experiences.len();
        if total == 0 {
            return UltimateRealityStats {
                total_experiences: 0,
                avg_transformation: 0.0,
                recent_experiences: 0,
                high_transformation_count: 0,
                negative_capability_tolerance: self.negative_capability.uncertainty_tolerance,
            };
        }

        let avg_transformation = self
            .o_experiences
            .iter()
            .map(|e| e.transformation_degree)
            .sum::<f64>()
            / total as f64;
        let recent_experiences = total.min(10);
        let high_transformation_count = self
            .o_experiences
            .iter()
            .filter(|e| e.transformation_degree > 0.7)
            .count();

        UltimateRealityStats {
            total_experiences: total,
            avg_transformation,
            recent_experiences,
            high_transformation_count,
            negative_capability_tolerance: self.negative_capability.uncertainty_tolerance,
        }
    }

    pub fn reset(&mut self) {
        self.o_experiences.clear();
    }
}

// ============================================================================
// 7. BionIntegrationWrapper — Full Pipeline Orchestration
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BionCycleResult {
    pub element_id: String,
    pub alpha: Option<AlphaElement>,
    pub grid_cell: Option<GridCell>,
    pub containment_mode: ContainmentMode,
    pub predominant_link: LinkType,
    pub knowledge_diagnosis: KnowledgeLinkDiagnosis,
    pub binocular_vision: Option<BinocularVision>,
    pub o_experience: Option<OExperience>,
    /// Computed α-metabolism capacity boost factor for `SystemState.alpha_capacity`.
    pub alpha_capacity_boost: f64,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PatchesActiveFlags {
    pub container_contained: bool,
    pub grid: bool,
    pub knowledge_link: bool,
    pub ultimate_reality: bool,
    pub vertex: bool,
    pub links: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BionSystemDiagnosis {
    pub timestamp: DateTime<Utc>,
    pub patches_active: PatchesActiveFlags,
    pub container: Option<ContainerStats>,
    pub grid: Option<GridStats>,
    pub knowledge_link: Option<KnowledgeStats>,
    pub ultimate_reality: Option<UltimateRealityStats>,
    pub vertex: Option<VertexStats>,
    pub links: Option<LinksStats>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BionMetricsSummary {
    pub timestamp: DateTime<Utc>,
    pub cycles_processed: u64,
    pub quadruple_impact: WorkspaceQuadruple,
    pub patches: BionSystemDiagnosis,
}

/// Complete Bionian Integration Wrapper orchestrating all six psychoanalytic patches.
/// Parity with `integration_wrapper.py` plus ergonomic cycle, metabolize, and stats methods.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BionIntegrationWrapper {
    pub workspace: WorkspaceQuadruple,
    pub container_patch: Option<ContainerContained>,
    pub grid_patch: Option<BionGrid>,
    pub knowledge_link: Option<KnowledgeLinkExtension>,
    pub ultimate_reality: Option<UltimateReality>,
    pub vertex: Option<BionVertex>,
    pub links: Option<BionLinks>,
    pub cycles_processed: u64,
}

impl Default for BionIntegrationWrapper {
    fn default() -> Self {
        Self::new(true)
    }
}

impl BionIntegrationWrapper {
    pub fn new(enable_all: bool) -> Self {
        Self::with_components(
            WorkspaceQuadruple::default(),
            BionAlphaFunction::default(),
            NegativeCapability::default(),
            enable_all,
        )
    }

    pub fn with_components(
        workspace: WorkspaceQuadruple,
        alpha_function: BionAlphaFunction,
        negative_capability: NegativeCapability,
        enable_all: bool,
    ) -> Self {
        if !enable_all {
            return Self {
                workspace,
                container_patch: None,
                grid_patch: None,
                knowledge_link: None,
                ultimate_reality: None,
                vertex: None,
                links: None,
                cycles_processed: 0,
            };
        }

        Self {
            workspace,
            container_patch: Some(ContainerContained::new(
                alpha_function.clone(),
                10.0,
                8.0,
                1.0,
                0.50,
            )),
            grid_patch: Some(BionGrid::default()),
            knowledge_link: Some(KnowledgeLinkExtension::new(
                negative_capability.clone(),
                0.7,
                0.3,
            )),
            ultimate_reality: Some(UltimateReality::with_negative_capability(
                negative_capability,
            )),
            vertex: Some(BionVertex::default()),
            links: Some(BionLinks::new(alpha_function, 0.5, 0.3, 0.7)),
            cycles_processed: 0,
        }
    }

    /// Processes a β-element through Container-Contained -> Grid -> Links L/H/K.
    /// Exact parity with `integration_wrapper.py::process_beta_element`.
    pub fn process_beta_element(
        &mut self,
        beta: &BetaElement,
        element_id: &str,
        use_container: bool,
        use_links: bool,
    ) -> Option<AlphaElement> {
        let container = self.container_patch.as_mut()?;
        let mut alpha = if use_container {
            match container.contain(beta) {
                Some(a) => a,
                None => {
                    info!(
                        element_id,
                        "Container topological expansion — element deferred"
                    );
                    return None;
                }
            }
        } else {
            container.alpha_function.transform(beta)?
        };

        if let Some(ref mut grid) = self.grid_patch {
            grid.classify_alpha(element_id, &alpha, Some(&mut self.workspace));
        }

        if use_links {
            if let Some(ref mut links) = self.links {
                let _diag = links.diagnose_links(Some(&mut self.workspace));
                match links.predominant_primary_link() {
                    LinkType::L => {
                        if let Some(linked) = links.process_with_l(beta, Some(&mut self.workspace))
                        {
                            alpha = linked;
                        }
                    }
                    LinkType::H => {
                        links.process_with_h(beta, Some(&mut self.workspace));
                        warn!(element_id, "Predominant H-link evacuated β-element");
                        return None;
                    }
                    LinkType::K => {
                        if let Some(linked) = links.process_with_k(beta, Some(&mut self.workspace))
                        {
                            alpha = linked;
                        }
                    }
                    _ => {}
                }
            }
        }

        Some(alpha)
    }

    /// Processes an α-element through Vertex (all active perspectives) and Ultimate Reality (O).
    /// Exact parity with `integration_wrapper.py::process_alpha_element`.
    pub fn process_alpha_element(
        &mut self,
        alpha: AlphaElement,
        element_id: &str,
        use_vertex: bool,
        use_o: bool,
    ) -> AlphaElement {
        if use_vertex {
            if let Some(ref mut vertex) = self.vertex {
                let active = vertex.active_vertexes.clone();
                let elem = PsychicElement::Alpha(alpha.clone());
                for v in active {
                    vertex.observe(&elem, &v, Some(&mut self.workspace));
                }
            }
        }

        if use_o {
            if let Some(ref mut ur) = self.ultimate_reality {
                if ur.experience_o(&alpha, Some(&mut self.workspace)).is_some() {
                    info!(element_id, "O-experience recorded for alpha-element");
                }
            }
        }

        alpha
    }

    /// Full Bionian metabolization of a `BetaElement` across all six patches,
    /// returning a structured `BionCycleResult`.
    pub fn metabolize(&mut self, beta: &BetaElement, element_id: &str) -> BionCycleResult {
        self.cycles_processed += 1;

        let alpha_opt = self.process_beta_element(beta, element_id, true, true);
        let containment_mode = self
            .container_patch
            .as_ref()
            .map(|c| c.last_mode)
            .unwrap_or(ContainmentMode::Commensal);

        let predominant_link = self
            .links
            .as_ref()
            .map(|l| l.predominant_link())
            .unwrap_or(LinkType::K);

        let knowledge_diagnosis = if let Some(ref mut kl) = self.knowledge_link {
            let _ = kl.process_with_k(beta, Some(&mut self.workspace));
            kl.diagnose_link(Some(&mut self.workspace))
        } else {
            KnowledgeLinkDiagnosis::K
        };

        let mut grid_cell = self
            .grid_patch
            .as_ref()
            .and_then(|g| g.track_evolution(element_id).last().cloned());

        let mut binocular_vision = None;
        let mut o_experience = None;

        let processed_alpha = if let Some(alpha) = alpha_opt {
            let alpha = self.process_alpha_element(alpha, element_id, true, true);

            if let Some(ref mut vertex) = self.vertex {
                if vertex.active_vertexes.len() >= 2 {
                    let va = vertex.active_vertexes[0].clone();
                    let vb = vertex.active_vertexes[1].clone();
                    let elem = PsychicElement::Alpha(alpha.clone());
                    binocular_vision =
                        Some(vertex.binocular_observe(&elem, &va, &vb, Some(&mut self.workspace)));
                }
            }

            o_experience = self
                .ultimate_reality
                .as_ref()
                .and_then(|ur| ur.o_experiences.last().cloned())
                .filter(|exp| exp.element.content == alpha.content);

            Some(alpha)
        } else {
            // Classify un-digested β-element at A1 on the Grid for traceability
            if let Some(ref mut grid) = self.grid_patch {
                grid_cell = Some(grid.classify_beta(element_id, beta, Some(&mut self.workspace)));
            }
            None
        };

        let alpha_capacity_boost = match (&processed_alpha, containment_mode) {
            (Some(a), ContainmentMode::Commensal) => 1.0 + 0.25 * a.symbolic_potential,
            (Some(a), ContainmentMode::Symbiotic) => 1.0 + 0.35 * a.symbolic_potential,
            (Some(a), ContainmentMode::DegradedReverie) => 1.0 + 0.10 * a.symbolic_potential,
            _ => 0.85,
        };

        BionCycleResult {
            element_id: element_id.to_string(),
            alpha: processed_alpha,
            grid_cell,
            containment_mode,
            predominant_link,
            knowledge_diagnosis,
            binocular_vision,
            o_experience,
            alpha_capacity_boost,
            timestamp: Utc::now(),
        }
    }

    /// Convenience cycle entry point: constructs a `BetaElement` and executes full `metabolize`.
    pub fn process_cycle(
        &mut self,
        raw_data: &str,
        emotional_charge: f64,
        source: &str,
        element_id: &str,
    ) -> BionCycleResult {
        let beta = BetaElement::new(raw_data, emotional_charge, source);
        self.metabolize(&beta, element_id)
    }

    /// Music / Afro resonance hook — exact parity with `integration_wrapper.py::process_music_track`.
    pub fn process_music_track(
        &mut self,
        title: &str,
        artist: &str,
        phi_delta: f64,
        domain: &str,
        orixa: &str,
    ) -> Option<AlphaElement> {
        let charge = if domain == "unknown" {
            0.65
        } else {
            (0.55 - phi_delta * 0.3).max(0.20)
        }
        .min(1.0);

        let source = if domain != "unknown" {
            format!("music_bridge:{}", domain)
        } else {
            "music_bridge:unresolved".to_string()
        };

        let beta = BetaElement::new(format!("{} — {}", title, artist), charge, source)
            .with_metadata("title", serde_json::json!(title))
            .with_metadata("artist", serde_json::json!(artist))
            .with_metadata("domain", serde_json::json!(domain))
            .with_metadata("orixá", serde_json::json!(orixa))
            .with_metadata("phi_delta", serde_json::json!(phi_delta));

        let sanitized_title: String = title
            .chars()
            .take(24)
            .map(|c| if c == ' ' { '_' } else { c })
            .collect();
        let element_id = format!("music_{}_{}", sanitized_title, Utc::now().format("%H%M%S"));

        let alpha = self.process_beta_element(&beta, &element_id, true, true)?;
        let mut alpha = self.process_alpha_element(alpha, &element_id, true, true);
        if !orixa.is_empty() {
            alpha.dodecatiad_origin = format!("music:{}", orixa);
        }
        Some(alpha)
    }

    pub fn container_stats(&self) -> Option<ContainerStats> {
        self.container_patch.as_ref().map(|c| c.get_metrics())
    }

    pub fn grid_stats(&mut self) -> Option<GridStats> {
        let ws = &mut self.workspace;
        self.grid_patch
            .as_ref()
            .map(|g| g.get_evolution_statistics(Some(ws)))
    }

    pub fn knowledge_stats(&mut self) -> Option<KnowledgeStats> {
        let ws = &mut self.workspace;
        self.knowledge_link
            .as_mut()
            .map(|kl| kl.get_link_statistics(Some(ws)))
    }

    pub fn links_stats(&self) -> Option<LinksStats> {
        self.links.as_ref().map(|l| l.get_link_statistics())
    }

    pub fn vertex_stats(&self) -> Option<VertexStats> {
        self.vertex.as_ref().map(|v| v.get_vertex_statistics())
    }

    pub fn ultimate_reality_stats(&self) -> Option<UltimateRealityStats> {
        self.ultimate_reality.as_ref().map(|u| u.get_o_statistics())
    }

    /// Complete diagnostic snapshot across all active Bionian patches.
    pub fn diagnose_system_state(&mut self) -> BionSystemDiagnosis {
        let patches_active = PatchesActiveFlags {
            container_contained: self.container_patch.is_some(),
            grid: self.grid_patch.is_some(),
            knowledge_link: self.knowledge_link.is_some(),
            ultimate_reality: self.ultimate_reality.is_some(),
            vertex: self.vertex.is_some(),
            links: self.links.is_some(),
        };
        let container = self.container_stats();
        let grid = self.grid_stats();
        let knowledge_link = self.knowledge_stats();
        let ultimate_reality = self.ultimate_reality_stats();
        let vertex = self.vertex_stats();
        let links = self.links_stats();

        BionSystemDiagnosis {
            timestamp: Utc::now(),
            patches_active,
            container,
            grid,
            knowledge_link,
            ultimate_reality,
            vertex,
            links,
        }
    }

    /// Shorthand alias for `diagnose_system_state`.
    pub fn diagnose(&mut self) -> BionSystemDiagnosis {
        self.diagnose_system_state()
    }

    /// Summary of quadruple impact and all patch statistics.
    pub fn get_metrics_summary(&mut self) -> BionMetricsSummary {
        let patches = self.diagnose_system_state();
        BionMetricsSummary {
            timestamp: Utc::now(),
            cycles_processed: self.cycles_processed,
            quadruple_impact: self.workspace.clone(),
            patches,
        }
    }

    /// Resets all active patches and workspace quadruple.
    pub fn reset_all(&mut self) {
        if let Some(ref mut c) = self.container_patch {
            c.reset();
        }
        if let Some(ref mut g) = self.grid_patch {
            g.reset();
        }
        if let Some(ref mut kl) = self.knowledge_link {
            kl.reset();
        }
        if let Some(ref mut ur) = self.ultimate_reality {
            ur.reset();
        }
        if let Some(ref mut v) = self.vertex {
            v.reset();
        }
        if let Some(ref mut l) = self.links {
            l.reset();
        }
        self.workspace = WorkspaceQuadruple::default();
        self.cycles_processed = 0;
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_rfc6234_and_dodecatiad_sector() {
        // Known RFC 6234 SHA-256("abc") = ba7816bf8f01cfea414140de5dae2223...
        let digest = sha256_bytes(b"abc");
        assert_eq!(digest[0], 0xba);
        assert_eq!(digest[1], 0x78);
        assert_eq!(digest[2], 0x16);
        assert_eq!(digest[3], 0xbf);

        let (s15, h12) = compute_dodecatiad_sector("sovereign_thought", "sensor");
        assert!((1..=15).contains(&s15));
        assert!((1..=12).contains(&h12));
        assert_eq!(h12, ((s15 - 1) % 12) + 1);
        // Determinism check
        assert_eq!(
            compute_dodecatiad_sector("sovereign_thought", "sensor"),
            (s15, h12)
        );
    }

    #[test]
    fn test_neutrosophic_sarannya_entropy() {
        let certain_true = NeutrosophicTriplet::new(1.0, 0.0, 0.0);
        assert!((certain_true.sarannya_entropy() - 0.0).abs() < 1e-12);

        let fully_indeterminate = NeutrosophicTriplet::indeterminate();
        assert!((fully_indeterminate.sarannya_entropy() - 1.0).abs() < 1e-12);

        let mixed = NeutrosophicTriplet::new(0.8, 0.2, 0.2);
        // 1 - (0.6)^2 * 0.8 = 1 - 0.288 = 0.712
        assert!((mixed.sarannya_entropy() - 0.712).abs() < 1e-12);
    }

    #[test]
    fn test_alpha_function_normal_and_traumatic_rejection() {
        let mut af = BionAlphaFunction::new(0.7, 0.6);
        let calm = BetaElement::new("calm sensory stream", 0.2, "soma_sensor");
        let alpha = af.transform(&calm).expect("calm beta should transform");
        assert!(alpha.can_be_thought());
        assert!((1..=15).contains(&alpha.sector15));

        let traumatic = BetaElement::new("acute shock", 0.85, "alert");
        assert!(af.transform(&traumatic).is_none());

        let stats = af.get_statistics();
        assert_eq!(stats.total_processed, 2);
        assert_eq!(stats.successes, 1);
        assert_eq!(stats.failures, 1);
    }

    #[test]
    fn test_container_contained_golden_expansion_and_degraded_reverie() {
        let mut container = ContainerContained::default();
        let initial_cap = container.capacity;

        // Low intensity -> commensal transformation
        let mild = BetaElement::new("mild perception", 0.1, "sensor");
        let alpha_mild = container.contain(&mild).expect("mild should be contained");
        assert!(alpha_mild.can_be_thought());
        assert_eq!(container.last_mode, ContainmentMode::Commensal);

        // Traumatic intensity (0.85 >= tolerance 0.6) -> α-function rejects,
        // Container invokes Golden-Ratio expansion + Degraded Reverie instead of evacuating!
        let trauma = BetaElement::new("intense grief", 0.85, "memory");
        let alpha_rev = container
            .contain(&trauma)
            .expect("degraded reverie must hold traumatic beta");
        assert_eq!(container.last_mode, ContainmentMode::DegradedReverie);
        assert_eq!(container.total_degraded_reverie, 1);
        assert!(alpha_rev.narrative_form.starts_with("[REVERIE DEGRADADA]"));
        assert_eq!(
            alpha_rev.metadata.get("degraded_reverie"),
            Some(&serde_json::json!(true))
        );
        assert!(container.capacity > initial_cap);
        assert!(alpha_rev.symbolic_potential >= 0.05 && alpha_rev.symbolic_potential <= 0.30);

        // Catastrophic overload (forced tiny capacity) -> Parasitic realignment
        container.capacity = 0.05;
        let overload = BetaElement::new("catastrophe", 0.99, "shock");
        assert!(container.contain(&overload).is_none());
        assert_eq!(container.explosion_count, 1);
        assert_eq!(container.last_mode, ContainmentMode::Parasitic);

        container.recover();
        assert_eq!(container.explosion_count, 0);
        assert!(container.capacity >= 10.0);
    }

    #[test]
    fn test_bion_grid_8x8_and_off_diagonal_use_axis() {
        let mut grid = BionGrid::default();
        let mut ws = WorkspaceQuadruple::default();

        let beta = BetaElement::new("raw feeling", 0.2, "body");
        let beta_cell = grid.classify_beta("elem_1", &beta, Some(&mut ws));
        assert_eq!(beta_cell.definition, 0);
        assert_eq!(beta_cell.use_axis, 0);
        assert_eq!(beta_cell.row, GridRow::A);
        assert_eq!(beta_cell.column, GridColumn::Col1);
        assert_eq!(beta_cell.coordinate_label(), "A1");

        // Abstract alpha-element with NO narrative and NO associations -> high definition, use = 0 (off-diagonal!)
        let mut unmobilized = AlphaElement::new("abstract_form", beta.clone(), "", 0.9);
        let c1 = grid.classify_alpha("elem_1", &unmobilized, Some(&mut ws));
        assert_eq!(c1.definition, 9);
        assert_eq!(c1.use_axis, 0);
        assert_eq!(c1.row, GridRow::G);

        // Mobilize with narrative + 3 associations -> high use
        unmobilized.narrative_form = "named concept".to_string();
        unmobilized.add_association("a1");
        unmobilized.add_association("a2");
        unmobilized.add_association("a3");
        let c2 = grid.classify_alpha("elem_1", &unmobilized, Some(&mut ws));
        assert!(c2.use_axis >= 7);

        // Quantum collapse to H8
        let q = grid
            .transition_to_slot("elem_1", GridRow::H, GridColumn::Col8, Some(&mut ws))
            .expect("quantum transition should succeed");
        assert!(q.quantum_transition);
        assert_eq!(q.coordinate_label(), "H8");
        assert_eq!(ws.psi, 0.8);

        let stats = grid.get_evolution_statistics(None);
        assert_eq!(stats.evolution_tracks, 1);
        assert_eq!(stats.quantum_transitions, 1);
        assert!(grid.get_grid_slot_count(GridRow::H, GridColumn::Col8) >= 1);
    }

    #[test]
    fn test_bion_links_positive_negative_and_attacks_on_linking() {
        let mut links = BionLinks::default();
        let mut ws = WorkspaceQuadruple::default();
        let beta = BetaElement::new("relational signal", 0.25, "dialogue");

        assert!(links.process_with_l(&beta, Some(&mut ws)).is_some());
        assert!(links.l_strength > 0.5);
        assert!(ws.entropy < 0.5);

        assert!(links.process_with_k(&beta, Some(&mut ws)).is_some());
        assert!(links.k_strength > 0.7);

        // Trigger -K and -L attacks on linking
        let corrupted = links.process_with_minus_k(&beta, Some(&mut ws));
        assert!(corrupted.neutrosophic_triplet.is_some());
        links.process_with_minus_l(&beta, Some(&mut ws));
        links.process_with_minus_h(&beta, Some(&mut ws));

        // Repeated H evacuations raise H and trigger attack detection
        let shock = BetaElement::new("hostile rupture", 0.9, "conflict");
        for _ in 0..5 {
            links.process_with_h(&shock, Some(&mut ws));
        }
        assert!(links.detect_attack_on_linking());
        let stats = links.get_link_statistics();
        assert!(stats.attack_on_linking_count >= 4);
        assert!(stats.attack_on_linking_active);
    }

    #[test]
    fn test_bion_vertex_and_binocular_vision() {
        let mut vertex = BionVertex::default();
        let mut ws = WorkspaceQuadruple::default();
        let beta = BetaElement::new("dream fragment", 0.3, "dream");
        let alpha = AlphaElement::new("river of fire", beta, "poetic dream", 0.75);
        let elem = PsychicElement::Alpha(alpha);

        let obs = vertex.observe(&elem, "psychoanalytic", Some(&mut ws));
        assert_eq!(obs.vertex, "psychoanalytic");
        assert_eq!(
            obs.observation_data.get("perspective"),
            Some(&serde_json::json!("lacanian_freudian"))
        );
        assert_eq!(obs.connected_perspectives.len(), 2);

        let bino = vertex.binocular_observe(&elem, "psychoanalytic", "scientific", Some(&mut ws));
        assert!(bino.parallax_depth > 0.7);
        assert!(bino.synthesis.contains("lacanian_freudian"));
        assert!(bino.synthesis.contains("empirical_quantitative"));

        vertex.activate_multiple_vertexes(
            vec![
                "psychoanalytic".into(),
                "scientific".into(),
                "philosophical".into(),
                "mystical".into(),
            ],
            Some(&mut ws),
        );
        assert_eq!(ws.quantum_superpositions.len(), 1);
        assert_eq!(vertex.get_vertex_statistics().total_vertexes, 4);
    }

    #[test]
    fn test_knowledge_link_extension_and_negative_capability() {
        let mut nc = NegativeCapability::new(0.7, 3, 0.85);
        assert!(nc.hold_contradiction("freedom", "determinism", 0.5));
        assert!(nc.hold_contradiction("self", "other", 0.9));
        assert_eq!(nc.needs_resolution(), Some(1));
        assert!(nc
            .resolve_contradiction(1, "dialectical synthesis")
            .is_some());
        assert_eq!(nc.needs_resolution(), None);

        let mut kl = KnowledgeLinkExtension::new(nc, 0.7, 0.3);
        let mut ws = WorkspaceQuadruple::default();

        let beta = BetaElement::new("epistemic puzzle", 0.25, "inquiry")
            .with_triplet(NeutrosophicTriplet::new(0.5, 0.5, 0.3));
        let alpha = kl
            .process_with_k(&beta, Some(&mut ws))
            .expect("uncertainty 0.5 <= tolerance 0.7 should succeed under K");
        assert!(alpha.neutrosophic_triplet.is_some());
        assert!(kl.last_entropy_delta.unwrap_or(-1.0) > 0.0);
        assert_eq!(kl.diagnose_link(None), KnowledgeLinkDiagnosis::K);

        let mut reject_beta = beta.clone();
        for _ in 0..3 {
            kl.process_with_minus_k(&mut reject_beta, Some(&mut ws));
        }
        assert_eq!(kl.diagnose_link(None), KnowledgeLinkDiagnosis::MinusK);
        let stats = kl.get_link_statistics(None);
        assert_eq!(stats.predominant_link, KnowledgeLinkDiagnosis::MinusK);
        assert_eq!(stats.oscillation_samples, 1);
    }

    #[test]
    fn test_ultimate_reality_o_transformation() {
        let mut ur = UltimateReality::new();
        let mut ws = WorkspaceQuadruple::default();
        let beta = BetaElement::new("quiet presence", 0.15, "meditation");

        // Ideal O-window peak at 0.45
        let ideal_alpha = AlphaElement::new("immanent insight", beta.clone(), "direct", 0.45);
        let o_exp = ur
            .experience_o(&ideal_alpha, Some(&mut ws))
            .expect("0.45 symbolic potential is optimal for O");
        assert!((o_exp.transformation_degree - 1.0).abs() < 1e-12);
        assert!(o_exp.ineffable_quality);
        assert!((ws.phi - 0.0).abs() < 1e-12); // Φ latency minimized
        assert!(ws.max_entropy < 1.0);

        // Outside [0.2, 0.9] -> not experienceable
        let too_concrete = AlphaElement::new("concrete", beta.clone(), "raw", 0.1);
        assert!(ur.experience_o(&too_concrete, None).is_none());
        let too_abstract = AlphaElement::new("pure formal", beta, "formal", 0.95);
        assert!(ur.experience_o(&too_abstract, None).is_none());

        let stats = ur.get_o_statistics();
        assert_eq!(stats.total_experiences, 1);
        assert_eq!(stats.high_transformation_count, 1);
    }

    #[test]
    fn test_bion_integration_wrapper_full_cycle_and_music_hook() {
        let mut wrapper = BionIntegrationWrapper::default();

        let res = wrapper.process_cycle(
            "polyphonic resonance across sovereign nodes",
            0.30,
            "soma_telemetry",
            "cycle_001",
        );
        assert!(res.alpha.is_some());
        assert!(res.binocular_vision.is_some());
        assert!(res.alpha_capacity_boost > 1.0);
        assert_eq!(wrapper.cycles_processed, 1);

        let music_alpha = wrapper
            .process_music_track("Canto de Xangô", "Baden Powell", 0.4, "Xangô", "Xangô")
            .expect("music track should metabolize into alpha-element");
        assert_eq!(music_alpha.dodecatiad_origin, "music:Xangô");
        assert!((1..=15).contains(&music_alpha.sector15));
        assert!((1..=12).contains(&music_alpha.house12));

        let summary = wrapper.get_metrics_summary();
        assert!(summary.patches.patches_active.container_contained);
        assert!(summary.patches.patches_active.grid);
        assert!(summary.patches.patches_active.knowledge_link);
        assert!(summary.patches.patches_active.ultimate_reality);
        assert!(summary.patches.patches_active.vertex);
        assert!(summary.patches.patches_active.links);
        assert!(summary.patches.container.as_ref().unwrap().total_contained >= 2);

        // JSON serialization round-trip check (both summary and full wrapper)
        let serialized = serde_json::to_string(&summary).expect("summary must serialize");
        assert!(serialized.contains("quadruple_impact"));
        let wrapper_json = serde_json::to_string(&wrapper).expect("wrapper must serialize");
        let restored: BionIntegrationWrapper =
            serde_json::from_str(&wrapper_json).expect("wrapper must deserialize");
        assert_eq!(restored.cycles_processed, wrapper.cycles_processed);
    }
}

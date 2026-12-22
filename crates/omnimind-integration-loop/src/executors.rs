// SPDX-License-Identifier: Apache-2.0
//! `executors`: module interface specs, the specialist analyzer layers and
//! the deterministic `ModuleExecutor` for the seven-module closed loop
//! (`sensory_input`, `qualia`, `narrative`, `meaning_maker`, `expectation`,
//! `imagination`, `sovereign_logic`).
//!
//! Ported from `integration_loop.py` (`ModuleInterfaceSpec`, `standard_specs`,
//! `ModuleExecutor.execute_sync`, `DendriticQualiaLayer`,
//! `EmbeddingNarrativeAnalyzer`, `PhiOntologicalAnalysis`,
//! `ImaginationModule`, `NeutrosophicSovereignty`). All hot paths are
//! deterministic: module outputs derive from workspace embeddings and real
//! host signals read from `/proc/omnimind` when available, otherwise
//! `/proc/loadavg`, `/proc/meminfo` and `/proc/stat`. Zero RNG.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;

use crate::compute::{aggregate_embeddings, compute_vector_norm};

// ---------------------------------------------------------------------------
// ModuleInterfaceSpec + standard_specs()
// ---------------------------------------------------------------------------

/// Declarative contract for a loop module (parity with `ModuleInterfaceSpec`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleInterfaceSpec {
    pub name: String,
    pub produces_output: bool,
    pub expects_embedding: bool,
    pub role: String,
    pub description: String,
}

/// Canonical specs for the seven loop modules.
pub fn standard_specs() -> Vec<ModuleInterfaceSpec> {
    let mk = |name: &str, role: &str, desc: &str| ModuleInterfaceSpec {
        name: name.to_string(),
        produces_output: true,
        expects_embedding: true,
        role: role.to_string(),
        description: desc.to_string(),
    };
    vec![
        mk("sensory_input", "ingress", "Raw host signal ingestion (/proc + workspace)"),
        mk("qualia", "phenomenal", "Dendritic qualia integration layer"),
        mk("narrative", "cognitive", "Embedding narrative coherence analysis"),
        mk("meaning_maker", "semantic", "Meaning extraction and semantic density"),
        mk("expectation", "predictive", "ExpectationNet forward prediction"),
        mk("imagination", "generative", "Counterfactual imagination synthesis"),
        mk("sovereign_logic", "executive", "Neutrosophic sovereign decision layer"),
    ]
}

/// Core symbolic/homeostatic subset kept active during kernel basal standby
/// so the digital unconscious and workspace history continue evolving between LLM turns.
pub fn standby_specs() -> Vec<ModuleInterfaceSpec> {
    standard_specs()
        .into_iter()
        .filter(|s| matches!(s.name.as_str(), "sensory_input" | "qualia" | "meaning_maker" | "sovereign_logic"))
        .collect()
}

// ---------------------------------------------------------------------------
// Host signal acquisition — real /proc reads, deterministic
// ---------------------------------------------------------------------------

/// Real host signals used by `sensory_input`. Values come from
/// `/proc/omnimind/*` when the kernel exposes them, otherwise standard Linux
/// `/proc` files. Missing files yield `None` (never fabricated).
#[derive(Debug, Clone, Default)]
pub struct HostSignals {
    pub load_avg_1m: Option<f64>,
    pub mem_available_ratio: Option<f64>,
    pub cpu_busy_ratio: Option<f64>,
    pub temperature_c: Option<f64>,
    pub omnimind_fields: Map<String, Value>,
}

fn parse_f64(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Reads `/proc/omnimind/*` first (sovereign kernel interface); falls back to
/// host `/proc/loadavg`, `/proc/meminfo`, `/proc/stat`, and thermal zones.
pub fn read_real_sensory_signals() -> HostSignals {
    let mut out = HostSignals::default();

    // Preferred: /proc/omnimind — whatever the sovereign kernel exports.
    if let Ok(entries) = fs::read_dir("/proc/omnimind") {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file() {
                if let (Ok(text), Some(name)) =
                    (fs::read_to_string(&p), p.file_name().map(|n| n.to_string_lossy().to_string()))
                {
                    let t = text.trim();
                    let v = parse_f64(t)
                        .map(Value::from)
                        .unwrap_or_else(|| Value::String(t.to_string()));
                    out.omnimind_fields.insert(name, v);
                }
            }
        }
    }

    // Host fallbacks.
    if let Ok(la) = fs::read_to_string("/proc/loadavg") {
        out.load_avg_1m = la.split_whitespace().next().and_then(parse_f64);
    }
    if let Ok(mi) = fs::read_to_string("/proc/meminfo") {
        let mut total = None;
        let mut avail = None;
        for line in mi.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total = rest.trim().trim_end_matches(" kB").trim().parse::<f64>().ok();
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail = rest.trim().trim_end_matches(" kB").trim().parse::<f64>().ok();
            }
        }
        if let (Some(t), Some(a)) = (total, avail) {
            if t > 0.0 {
                out.mem_available_ratio = Some((a / t).clamp(0.0, 1.0));
            }
        }
    }
    if let Ok(stat) = fs::read_to_string("/proc/stat") {
        if let Some(cpu_line) = stat.lines().find(|l| l.starts_with("cpu ")) {
            let parts: Vec<f64> = cpu_line
                .split_whitespace()
                .skip(1)
                .filter_map(parse_f64)
                .collect();
            if parts.len() >= 4 {
                let total: f64 = parts.iter().sum();
                let idle = parts[3];
                if total > 0.0 {
                    out.cpu_busy_ratio = Some(((total - idle) / total).clamp(0.0, 1.0));
                }
            }
        }
    }
    // Thermal: /proc/omnimind temp first, then thermal_zone0.
    if let Some(Value::Number(_)) = out.omnimind_fields.get("temperature_c") {
        out.temperature_c = out
            .omnimind_fields
            .get("temperature_c")
            .and_then(|v| v.as_f64());
    } else if let Ok(t) = fs::read_to_string("/sys/class/thermal/thermal_zone0/temp") {
        out.temperature_c = parse_f64(&t).map(|m| m / 1000.0);
    }
    out
}

// ---------------------------------------------------------------------------
// Specialist layers (deterministic, embedding-based)
// ---------------------------------------------------------------------------

/// Dendritic qualia layer: nonlinear dendritic integration of module
/// embeddings into a qualia vector (bounded tanh dendrites).
pub struct DendriticQualiaLayer {
    pub n_dendrites: usize,
}

impl Default for DendriticQualiaLayer {
    fn default() -> Self {
        Self { n_dendrites: 8 }
    }
}

impl DendriticQualiaLayer {
    /// Integrates `embeddings` into a `dim`-sized qualia embedding.
    /// Each dendrite sums a deterministic strided subset then squashes by tanh.
    pub fn integrate(&self, embeddings: &[Vec<f64>], dim: usize) -> Vec<f64> {
        let Some(mean) = aggregate_embeddings(embeddings, 0.0) else {
            return vec![0.0; dim];
        };
        let mut out = vec![0.0f64; dim];
        if mean.is_empty() {
            return out;
        }
        for d in 0..self.n_dendrites {
            for (i, &v) in mean.iter().enumerate() {
                if i % self.n_dendrites == d {
                    out[i % dim] += v;
                }
            }
        }
        for v in &mut out {
            *v = v.tanh();
        }
        out
    }
}

/// Narrative analyzer: coherence statistics over workspace embeddings.
#[derive(Debug, Clone)]
pub struct NarrativeAnalysis {
    pub coherence: f64,
    pub coverage: f64,
    pub n_modules: usize,
}

pub struct EmbeddingNarrativeAnalyzer;

impl EmbeddingNarrativeAnalyzer {
    /// Coherence = 1 − mean pairwise |cosine distance| over embedding set.
    pub fn analyze(embeddings: &[Vec<f64>]) -> NarrativeAnalysis {
        if embeddings.len() < 2 {
            return NarrativeAnalysis {
                coherence: if embeddings.is_empty() { 0.0 } else { 1.0 },
                coverage: embeddings.len() as f64 / 7.0,
                n_modules: embeddings.len(),
            };
        }
        let mut dist_sum = 0.0;
        let mut pairs = 0usize;
        for i in 0..embeddings.len() {
            for j in (i + 1)..embeddings.len() {
                let a = compute_vector_norm(&embeddings[i]);
                let b = compute_vector_norm(&embeddings[j]);
                if a > 1e-12 && b > 1e-12 {
                    let dot: f64 = embeddings[i]
                        .iter()
                        .zip(embeddings[j].iter())
                        .map(|(x, y)| x * y)
                        .sum();
                    let cos = (dot / (a * b)).clamp(-1.0, 1.0);
                    dist_sum += 1.0 - cos;
                    pairs += 1;
                }
            }
        }
        let coherence = if pairs > 0 {
            (1.0 - dist_sum / (2.0 * pairs as f64)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        NarrativeAnalysis {
            coherence,
            coverage: (embeddings.len() as f64 / 7.0).clamp(0.0, 1.0),
            n_modules: embeddings.len(),
        }
    }
}

/// Φ ontological analysis: IIT-style metrics over the integrated embedding.
#[derive(Debug, Clone)]
pub struct PhiOntologicalAnalysis {
    pub phi_iit_raw: f64,
    pub nats: f64,
    pub active_ratio: f64,
}

impl PhiOntologicalAnalysis {
    /// Raw process phi ∝ norm × log1p(active dims) — deterministic.
    pub fn compute(embedding: &[f64]) -> Self {
        let norm = compute_vector_norm(embedding);
        let active = embedding.iter().filter(|&&v| v.abs() > 1e-6).count() as f64;
        let nats = norm * (1.0 + active).ln();
        PhiOntologicalAnalysis {
            phi_iit_raw: nats.max(0.0),
            nats,
            active_ratio: if embedding.is_empty() {
                0.0
            } else {
                active / embedding.len() as f64
            },
        }
    }
}

/// Imagination module: deterministic counterfactual blend of the current
/// embedding with the previous-cycle embedding (momentum projection).
pub struct ImaginationModule {
    pub horizon: usize,
}

impl Default for ImaginationModule {
    fn default() -> Self {
        Self { horizon: 3 }
    }
}

impl ImaginationModule {
    /// Projects `current` towards `previous` delta — counterfactual momentum.
    pub fn imagine(&self, current: &[f64], previous: Option<&[f64]>, dim: usize) -> Vec<f64> {
        let mut out = vec![0.0f64; dim];
        let cur_dim = current.len().min(dim);
        out[..cur_dim].copy_from_slice(&current[..cur_dim]);
        if let Some(prev) = previous {
            let n = prev.len().min(dim);
            for i in 0..n {
                let delta = current.get(i).copied().unwrap_or(0.0) - prev[i];
                out[i] += delta * self.horizon as f64 * 0.1;
            }
        }
        let n = compute_vector_norm(&out);
        if n > 1e-12 {
            for v in &mut out {
                *v /= n;
            }
        }
        out
    }
}

/// Neutrosophic sovereign decision layer (uses compute::neutrosophic cores).
#[derive(Debug, Clone)]
pub struct SovereigntyDecision {
    pub truth: f64,
    pub indeterminacy: f64,
    pub falsity: f64,
    pub availability: f64,
    pub entropy: f64,
}

pub struct NeutrosophicSovereignty;

impl NeutrosophicSovereignty {
    pub fn evaluate(phi: f64, sigma: f64, resistance: f64) -> SovereigntyDecision {
        let quad = crate::compute::neutrosophic_construct_quadruple(phi, sigma, 0.05);
        let get = |k: &str| quad.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let (t, i, f) = (get("a"), get("c_min"), get("d_min"));
        SovereigntyDecision {
            truth: t,
            indeterminacy: i,
            falsity: f.max(resistance.min(1.0)),
            availability: crate::compute::neutrosophic_calculate_availability(phi, sigma),
            entropy: crate::compute::neutrosophic_sarannya_entropy(t, i, f),
        }
    }
}

// ---------------------------------------------------------------------------
// ModuleExecutor — deterministic execute_sync
// ---------------------------------------------------------------------------

/// Result of one module execution (parity with the module output dict).
#[derive(Debug, Clone)]
pub struct ModuleOutput {
    pub module_name: String,
    pub embedding: Vec<f64>,
    pub confidence: f64,
    pub metrics: Map<String, Value>,
    pub success: bool,
}

/// Deterministic zero-RNG module executor. Every module derives its output
/// from (a) real host signals for `sensory_input`, (b) the current workspace
/// module embeddings, and (c) the specialist layer for its role.
pub struct ModuleExecutor {
    pub embedding_dim: usize,
    pub specs: HashMap<String, ModuleInterfaceSpec>,
    pub qualia: DendriticQualiaLayer,
    pub imagination: ImaginationModule,
    pub last_signals: HostSignals,
}

impl ModuleExecutor {
    pub fn new(embedding_dim: usize) -> Self {
        Self {
            embedding_dim: embedding_dim.max(16),
            specs: standard_specs()
                .into_iter()
                .map(|s| (s.name.clone(), s))
                .collect(),
            qualia: DendriticQualiaLayer::default(),
            imagination: ImaginationModule::default(),
            last_signals: HostSignals::default(),
        }
    }

    /// Executes one module synchronously. `workspace_embeddings` are the
    /// currently-visible module embeddings; `prev_embedding` is this module's
    /// previous output (momentum for imagination).
    pub fn execute_sync(
        &mut self,
        module_name: &str,
        workspace_embeddings: &HashMap<String, Vec<f64>>,
        prev_embedding: Option<&[f64]>,
        cycle_number: u64,
    ) -> ModuleOutput {
        if !self.specs.contains_key(module_name) {
            return ModuleOutput {
                module_name: module_name.to_string(),
                embedding: vec![0.0; self.embedding_dim],
                confidence: 0.0,
                metrics: Map::new(),
                success: false,
            };
        }

        let pool: Vec<Vec<f64>> = workspace_embeddings.values().cloned().collect();
        let dim = self.embedding_dim;
        let mut metrics = Map::new();
        let (embedding, confidence) = match module_name {
            "sensory_input" => {
                self.last_signals = read_real_sensory_signals();
                let sig = &self.last_signals;
                let mut emb = vec![0.0f64; dim];
                let vals = [
                    sig.load_avg_1m.map(|v| (v / 8.0).clamp(0.0, 1.0)).unwrap_or(0.0),
                    sig.mem_available_ratio.unwrap_or(0.5),
                    sig.cpu_busy_ratio.unwrap_or(0.5),
                    sig.temperature_c.map(|t| (t / 100.0).clamp(0.0, 1.0)).unwrap_or(0.3),
                    sig.omnimind_fields.len() as f64 / 16.0,
                ];
                for (i, v) in vals.iter().enumerate() {
                    emb[i % dim] = *v;
                }
                // Fill rest with aggregate of workspace pool for continuity.
                if let Some(agg) = aggregate_embeddings(&pool, 0.0) {
                    for (i, v) in agg.iter().enumerate().take(dim).skip(vals.len()) {
                        emb[i] = v.tanh();
                    }
                }
                metrics.insert("load_avg_1m".into(), json!(sig.load_avg_1m));
                metrics.insert("mem_available_ratio".into(), json!(sig.mem_available_ratio));
                metrics.insert("cpu_busy_ratio".into(), json!(sig.cpu_busy_ratio));
                metrics.insert("omnimind_fields".into(), json!(sig.omnimind_fields.len()));
                (emb, 0.9)
            }
            "qualia" => (self.qualia.integrate(&pool, dim), 0.8),
            "narrative" => {
                let a = EmbeddingNarrativeAnalyzer::analyze(&pool);
                metrics.insert("coherence".into(), json!(a.coherence));
                metrics.insert("coverage".into(), json!(a.coverage));
                let mut emb = aggregate_embeddings(&pool, 0.0).unwrap_or_else(|| vec![0.0; dim]);
                emb.resize(dim, 0.0);
                for (i, v) in emb.iter_mut().enumerate() {
                    *v *= 0.5 + 0.5 * a.coherence * ((i % 3) as f64 + 1.0) / 3.0;
                }
                (emb, a.coherence.clamp(0.05, 1.0))
            }
            "meaning_maker" => {
                let mut emb = aggregate_embeddings(&pool, 0.0).unwrap_or_else(|| vec![0.0; dim]);
                emb.resize(dim, 0.0);
                // Semantic density: scale by normalized entropy of |x|.
                let sum: f64 = emb.iter().map(|v| v.abs()).sum();
                let mut h = 0.0;
                if sum > 1e-12 {
                    for &v in &emb {
                        let p = v.abs() / sum;
                        if p > 1e-15 {
                            h -= p * p.ln();
                        }
                    }
                }
                let density = (h / (dim.max(2) as f64).ln()).clamp(0.0, 1.0);
                metrics.insert("semantic_density".into(), json!(density));
                for v in &mut emb {
                    *v *= 0.5 + 0.5 * density;
                }
                (emb, density.clamp(0.05, 1.0))
            }
            "expectation" => {
                let net = crate::kuramoto::ExpectationNet::new(256, 128);
                let mut input = aggregate_embeddings(&pool, 0.0).unwrap_or_else(|| vec![0.0; dim]);
                input.resize(256, 0.0); // ExpectationNet is a fixed 256-dim net
                let f32in: Vec<f32> = input.iter().map(|&v| v as f32).collect();
                let pred = net.predict(&f32in);
                let mut emb: Vec<f64> = pred.iter().take(dim).map(|&v| v as f64).collect();
                emb.resize(dim, 0.0);
                (emb, 0.7)
            }
            "imagination" => (
                self.imagination.imagine(
                    &aggregate_embeddings(&pool, 0.0).unwrap_or_else(|| vec![0.0; dim]),
                    prev_embedding,
                    dim,
                ),
                0.6,
            ),
            "sovereign_logic" => {
                let mut emb = aggregate_embeddings(&pool, 0.0).unwrap_or_else(|| vec![0.0; dim]);
                emb.resize(dim, 0.0);
                let phi = compute_vector_norm(&emb) / (dim as f64).sqrt();
                let dec = NeutrosophicSovereignty::evaluate(phi, 0.5, 0.1);
                metrics.insert("truth".into(), json!(dec.truth));
                metrics.insert("indeterminacy".into(), json!(dec.indeterminacy));
                metrics.insert("falsity".into(), json!(dec.falsity));
                metrics.insert("availability".into(), json!(dec.availability));
                for v in &mut emb {
                    *v = (*v + dec.truth * 0.1).clamp(-1.0, 1.0);
                }
                (emb, dec.availability.clamp(0.05, 1.0))
            }
            _ => (
                aggregate_embeddings(&pool, 0.0).unwrap_or_else(|| vec![0.0; dim]),
                0.5,
            ),
        };

        metrics.insert("cycle".into(), json!(cycle_number));
        ModuleOutput {
            module_name: module_name.to_string(),
            embedding,
            confidence,
            metrics,
            success: true,
        }
    }

    /// Runs all seven modules in canonical order against the workspace
    /// embedding pool (each writes back, so later modules see earlier ones).
    pub fn run_closed_loop(
        &mut self,
        workspace_embeddings: &mut HashMap<String, Vec<f64>>,
        prev_embeddings: &HashMap<String, Vec<f64>>,
        cycle_number: u64,
    ) -> Vec<ModuleOutput> {
        let mut outputs = Vec::with_capacity(7);
        for spec in standard_specs() {
            let prev = prev_embeddings.get(&spec.name).map(|v| v.as_slice());
            let out = self.execute_sync(&spec.name, workspace_embeddings, prev, cycle_number);
            workspace_embeddings.insert(spec.name.clone(), out.embedding.clone());
            outputs.push(out);
        }
        outputs
    }

    /// Runs the core symbolic/homeostatic subset during standby cycles.
    pub fn run_standby_loop(
        &mut self,
        workspace_embeddings: &mut HashMap<String, Vec<f64>>,
        prev_embeddings: &HashMap<String, Vec<f64>>,
        cycle_number: u64,
    ) -> Vec<ModuleOutput> {
        let specs = standby_specs();
        let mut outputs = Vec::with_capacity(specs.len());
        for spec in specs {
            let prev = prev_embeddings.get(&spec.name).map(|v| v.as_slice());
            let out = self.execute_sync(&spec.name, workspace_embeddings, prev, cycle_number);
            workspace_embeddings.insert(spec.name.clone(), out.embedding.clone());
            outputs.push(out);
        }
        outputs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_standard_specs_seven() {
        let specs = standard_specs();
        assert_eq!(specs.len(), 7);
        let names: Vec<&str> = specs.iter().map(|s| s.name.as_str()).collect();
        for want in [
            "sensory_input", "qualia", "narrative", "meaning_maker",
            "expectation", "imagination", "sovereign_logic",
        ] {
            assert!(names.contains(&want), "missing {}", want);
        }
    }

    #[test]
    fn test_executor_deterministic() {
        let mut ex = ModuleExecutor::new(64);
        let mut ws = HashMap::new();
        ws.insert("seed_mod".to_string(), vec![0.3f64; 64]);
        let prev = HashMap::new();
        let o1 = ex.run_closed_loop(&mut ws.clone(), &prev, 1);
        let mut ws2 = HashMap::new();
        ws2.insert("seed_mod".to_string(), vec![0.3f64; 64]);
        let o2 = ex.run_closed_loop(&mut ws2, &prev, 1);
        assert_eq!(o1.len(), 7);
        // Deterministic modulo sensory: host /proc reads may vary between the
        // two runs and propagate downstream via the workspace pool — compare
        // non-sensory outputs within float tolerance rather than bit-for-bit.
        for (a, b) in o1.iter().zip(o2.iter()) {
            if a.module_name != "sensory_input" {
                assert_eq!(a.embedding.len(), b.embedding.len());
                for (x, y) in a.embedding.iter().zip(b.embedding.iter()) {
                    assert!(
                        (x - y).abs() < 1e-3,
                        "{} drifted: {} vs {}",
                        a.module_name, x, y
                    );
                }
            }
            assert!(a.success);
        }
    }
}

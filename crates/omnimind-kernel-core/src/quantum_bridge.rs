// SPDX-License-Identifier: Apache-2.0
//! Quantum Bridge — 27q Sovereign & 54q Gemelo (bridge) quantum architecture.
//!
//! Ports of the omni_node quantum infrastructure:
//! - `quantum_runtime_policy.py` → [`QuantumRuntimeProfile`] +
//!   [`resolve_quantum_profile`] for `sovereign_27q` and `bridge_54q`.
//! - `internal_quantum_mesh.py` → [`InternalQuantumMesh`] +
//!   [`build_internal_quantum_mesh`]: non-binary qudit projections
//!   (`qutrit_stack` 3^k, `power_of_two_qudit` 512^k, `binary_fallback`),
//!   septenary control (3 RSI + 4 thermo), CHSH 2.4, concurrence 0.9982.
//! - `pulsatile_quantum_allocator.py` → [`PulsatileQuantumAllocator`] +
//!   [`PulsatileAllocationDecision`]: exact `evaluate()` port — thermal
//!   guard contraction, nonlocal peak expansion, 21-cycle septenary
//!   macro-recalibration.
//! - `quantum_mcp_gpu_54.py` → [`NativeQubitProcessor`] +
//!   [`QuantumThinkingStep`]: real quantum simulation in pure Rust —
//!   exact statevector for `<=12` qubits, bond-dimension Matrix Product
//!   State ([`CircuitMps`]) for `13..=54` qubits, real `H/CNOT/RX/RY/RZ/CRZ`
//!   gates, deterministic seeded measurement counts, L1 coherence,
//!   von Neumann entanglement entropy and 12-house Dodecatiad resonance.
//!
//! Non-binary state encoding uses `omnimind_ternary::{Trit, Tryte}`.

use nalgebra::{Complex, DMatrix, DVector, SymmetricEigen};
use omnimind_ternary::{Trit, Tryte};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

type C64 = Complex<f64>;

// =============================================================================
// 1. Quantum runtime policy — sovereign_27q / bridge_54q profiles
// =============================================================================

/// Where the resolved profile fields came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicySource {
    /// No runtime/builtin entry — caller fallbacks were used verbatim.
    Fallback,
    /// Resolved from the canonical built-in profile table.
    Builtin,
    /// Resolved from `runtime_config/quantum_runtime_policy.json`.
    RuntimeConfig,
    /// Resolved from `.omnimind/live/quantum_runtime_policy.override.json`.
    LiveOverride,
}

/// Resolved quantum runtime profile (parity with `resolve_quantum_profile`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantumRuntimeProfile {
    pub profile_name: String,
    pub structural_qubits: usize,
    pub allocated_qubits: usize,
    pub cpu_qubits: usize,
    pub policy_source: PolicySource,
}

/// Canonical built-in profile table (quantum_runtime_registry parity):
/// `base_27q`/`sovereign_27q` → 27 structural / 27 allocated / 27 cpu;
/// `bridge_54q` → 54 structural / 8 allocated / 10 cpu.
pub fn builtin_profile_defaults(
    profile_name: &str,
) -> Option<(usize, usize, usize)> {
    match profile_name {
        "sovereign_27q" | "base_27q" => Some((27, 27, 27)),
        "bridge_54q" => Some((54, 8, 10)),
        _ => None,
    }
}

/// Project root used to locate the runtime policy JSONs
/// (`OMNIMIND_PROJECT_ROOT` → `PROJECT_ROOT` → `/content/omni_node`).
pub fn quantum_project_root() -> PathBuf {
    std::env::var("OMNIMIND_PROJECT_ROOT")
        .or_else(|_| std::env::var("PROJECT_ROOT"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/content/omni_node"))
}

fn read_json_obj(path: &Path) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn profile_field_usize(
    profile: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Option<usize> {
    profile
        .get(key)
        .and_then(|v| v.as_u64())
        .map(|v| v as usize)
}

/// Resolve a quantum runtime profile — exact port of
/// `resolve_quantum_profile()`. Merge order: live override > runtime
/// config > built-in defaults > caller fallbacks.
pub fn resolve_quantum_profile(
    profile_name: &str,
    fallback_structural: usize,
    fallback_allocated: usize,
    fallback_cpu: usize,
) -> QuantumRuntimeProfile {
    resolve_quantum_profile_at(
        &quantum_project_root(),
        profile_name,
        fallback_structural,
        fallback_allocated,
        fallback_cpu,
    )
}

/// [`resolve_quantum_profile`] with an explicit project root (testable).
pub fn resolve_quantum_profile_at(
    project_root: &Path,
    profile_name: &str,
    fallback_structural: usize,
    fallback_allocated: usize,
    fallback_cpu: usize,
) -> QuantumRuntimeProfile {
    let base_path = project_root
        .join("runtime_config")
        .join("quantum_runtime_policy.json");
    let override_path = project_root
        .join(".omnimind")
        .join("live")
        .join("quantum_runtime_policy.override.json");
    let base = read_json_obj(&base_path);
    let override_ = read_json_obj(&override_path);

    let profiles_of = |root: &serde_json::Map<String, serde_json::Value>| {
        root.get("profiles")
            .and_then(|p| p.as_object())
            .cloned()
            .unwrap_or_default()
    };
    let base_profiles = profiles_of(&base);
    let override_profiles = profiles_of(&override_);

    // Merged view: override fields shadow base fields (Python _merge_profiles).
    let mut merged = base_profiles
        .get(profile_name)
        .and_then(|p| p.as_object().cloned())
        .unwrap_or_default();
    if let Some(op) = override_profiles
        .get(profile_name)
        .and_then(|p| p.as_object())
    {
        for (k, v) in op {
            merged.insert(k.clone(), v.clone());
        }
    }

    let policy_source = if override_profiles.contains_key(profile_name) {
        PolicySource::LiveOverride
    } else if base_profiles.contains_key(profile_name) {
        PolicySource::RuntimeConfig
    } else if builtin_profile_defaults(profile_name).is_some() {
        PolicySource::Builtin
    } else {
        PolicySource::Fallback
    };

    let (bi_struct, bi_alloc, bi_cpu) =
        builtin_profile_defaults(profile_name).unwrap_or((
            fallback_structural,
            fallback_allocated,
            fallback_cpu,
        ));

    QuantumRuntimeProfile {
        profile_name: profile_name.to_string(),
        structural_qubits: profile_field_usize(&merged, "structural_qubits")
            .unwrap_or(bi_struct),
        allocated_qubits: profile_field_usize(&merged, "allocated_qubits")
            .unwrap_or(bi_alloc),
        cpu_qubits: profile_field_usize(&merged, "cpu_qubits").unwrap_or(bi_cpu),
        policy_source,
    }
}

// =============================================================================
// 2. Internal quantum mesh — non-binary qudit projections
// =============================================================================

/// Projection family for mapping qubits onto non-binary qudits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionFamily {
    /// `[512; q/9]` — 9 qubits per 512-dim qudit.
    PowerOfTwoQudit,
    /// `[3; q/3]` — 3 qubits per qutrit.
    QutritStack,
    /// `[2; q]` — plain binary qubits when nothing divides cleanly.
    BinaryFallback,
}

/// One qudit projection (Python `_projection_for_qubits`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuditProjection {
    pub label: String,
    pub source_qubits: usize,
    pub qudit_dimensions: Vec<u64>,
    pub projection_family: ProjectionFamily,
}

/// Exact port of `_projection_for_qubits`:
/// `q % 9 == 0 → power_of_two_qudit [512; q/9]`,
/// `q % 3 == 0 → qutrit_stack [3; q/3]`, else `binary_fallback [2; q]`.
pub fn projection_for_qubits(qubits: usize) -> QuditProjection {
    let qubits = qubits.max(1);
    if qubits >= 9 && qubits.is_multiple_of(9) {
        let count = qubits / 9;
        QuditProjection {
            label: format!("{count}x512"),
            source_qubits: qubits,
            qudit_dimensions: vec![512; count],
            projection_family: ProjectionFamily::PowerOfTwoQudit,
        }
    } else if qubits >= 3 && qubits.is_multiple_of(3) {
        let count = qubits / 3;
        QuditProjection {
            label: format!("{count}x3"),
            source_qubits: qubits,
            qudit_dimensions: vec![3; count],
            projection_family: ProjectionFamily::QutritStack,
        }
    } else {
        QuditProjection {
            label: format!("{qubits}x2"),
            source_qubits: qubits,
            qudit_dimensions: vec![2; qubits],
            projection_family: ProjectionFamily::BinaryFallback,
        }
    }
}

/// `qutrit_stack` projection used by `nonbinary_projections` — pure 3^k when
/// divisible by 3, otherwise a mixed qutrit+binary stack.
pub fn qutrit_stack_projection(qubits: usize) -> QuditProjection {
    let qubits = qubits.max(1);
    let n_tri = qubits / 3;
    let rem = qubits % 3;
    let mut dims = vec![3u64; n_tri];
    dims.extend(std::iter::repeat_n(2u64, rem));
    let label = if rem == 0 {
        format!("{n_tri}x3")
    } else {
        format!("{n_tri}x3+{rem}x2")
    };
    QuditProjection {
        label,
        source_qubits: qubits,
        qudit_dimensions: dims,
        projection_family: ProjectionFamily::QutritStack,
    }
}

/// `power_of_two_qudit` projection — pure 512^k when divisible by 9,
/// otherwise 512-qudits + a qutrit/binary remainder stack.
pub fn power_of_two_qudit_projection(qubits: usize) -> QuditProjection {
    let qubits = qubits.max(1);
    let n_512 = qubits / 9;
    let rem = qubits % 9;
    let mut dims = vec![512u64; n_512];
    if rem > 0 {
        let n_tri = rem / 3;
        let rem2 = rem % 3;
        dims.extend(std::iter::repeat_n(3u64, n_tri));
        dims.extend(std::iter::repeat_n(2u64, rem2));
    }
    let label = if rem == 0 {
        format!("{n_512}x512")
    } else {
        format!("{n_512}x512+rem{}", rem)
    };
    QuditProjection {
        label,
        source_qubits: qubits,
        qudit_dimensions: dims,
        projection_family: ProjectionFamily::PowerOfTwoQudit,
    }
}

/// Non-binary projection pair exposed by the mesh (`qutrit_stack` +
/// `power_of_two_qudit` for the structural qubit count).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NonBinaryProjections {
    pub qutrit_stack: QuditProjection,
    pub power_of_two_qudit: QuditProjection,
}

/// Septenary control plane: 3 RSI levels + 4 thermal levels.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeptenaryControl {
    pub rsi_levels: u8,
    pub thermo_levels: u8,
    pub mode: String,
    pub allocation_mode: String,
    pub bridge_feedback_gain: f64,
    pub orbital_pressure: f64,
    pub dominant_affect_token: String,
}

/// Bell nonlocality spec — CHSH violation 2.4 vs classical limit 2.0.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BellNonlocality {
    pub chsh_violation: f64,
    pub classical_limit: f64,
    pub regime: String,
}

/// Entanglement spec — concurrence 0.9982, near-maximal coherence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntanglementSpec {
    pub concurrence: f64,
    pub coherence_regime: String,
}

/// Internal transport spec — 1310 nm telecom wavelength.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportSpec {
    pub telecom_lambda_nm: f64,
    pub mode: String,
    pub bridge_threshold_gain: f64,
    pub orbital_pressure: f64,
}

/// CN-Septenary basis descriptor ("3+4").
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CnSeptenary {
    pub basis: String,
    pub description: String,
}

/// Dream-weaver memory feedback loop embedded in the mesh.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryFeedbackLoop {
    pub source: String,
    pub enabled: bool,
    pub bridge_feedback_gain: f64,
    pub orbital_pressure: f64,
    pub phase_lock_score: f64,
    pub memory_base_t2_hours: f64,
    pub dominant_affect_token: String,
}

/// Allocator observation stamped into the architecture by
/// [`PulsatileQuantumAllocator::evaluate`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllocatorObservation {
    pub cycle_count: u64,
    pub phi: f64,
    pub resonance: f64,
    pub sigma: f64,
    pub cpu_temp_c: f64,
    pub gpu_temp_c: f64,
}

/// Full internal quantum mesh descriptor — internal-only sovereign mesh
/// (never an external service surface).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InternalQuantumMesh {
    pub profile_name: String,
    pub layer: String,
    pub surface: String,
    pub internal_only: bool,
    pub mesh_scope: String,
    pub projection_mode: String,
    pub internal_quantum_channels: Vec<String>,
    pub septenary_control: SeptenaryControl,
    pub bell_nonlocality: BellNonlocality,
    pub entanglement: EntanglementSpec,
    pub transport: TransportSpec,
    pub cn_septenary: CnSeptenary,
    pub memory_feedback_loop: MemoryFeedbackLoop,
    pub structural_projection: QuditProjection,
    pub allocated_projection: QuditProjection,
    pub nonbinary_projections: NonBinaryProjections,
    /// Trit/Tryte non-binary encoding metadata (omnimind-ternary).
    pub nonbinary_encoding: NonBinaryEncoding,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allocator_observation: Option<AllocatorObservation>,
}

/// Trit/Tryte encoding descriptor — balanced-ternary digits packed 6-per-tryte.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NonBinaryEncoding {
    pub radix: u8,
    pub trit_values: [i8; 3],
    pub trits_per_tryte: usize,
    pub tryte_states: u64,
    pub encoding: String,
}

impl Default for NonBinaryEncoding {
    fn default() -> Self {
        Self {
            radix: 3,
            trit_values: [-1, 0, 1],
            trits_per_tryte: Tryte::LEN,
            tryte_states: 729,
            encoding: "balanced_ternary_trit_tryte".to_string(),
        }
    }
}

/// Quantum-feedback payload read from the dream-weaver entropic memory
/// artifact (`runtime_config/dream_weaver_entropic_memory_latest.json` →
/// `quantum_feedback`).
#[derive(Debug, Clone, Default)]
pub struct QuantumFeedback {
    pub bridge_feedback_gain: Option<f64>,
    pub orbital_pressure: Option<f64>,
    pub phase_lock_score: Option<f64>,
    pub memory_base_t2_hours: Option<f64>,
    pub dominant_affect_token: Option<String>,
}

fn load_quantum_feedback(project_root: &Path) -> QuantumFeedback {
    let path = project_root
        .join("runtime_config")
        .join("dream_weaver_entropic_memory_latest.json");
    let root = read_json_obj(&path);
    let fb = match root.get("quantum_feedback").and_then(|f| f.as_object()) {
        Some(f) => f.clone(),
        None => return QuantumFeedback::default(),
    };
    QuantumFeedback {
        bridge_feedback_gain: fb.get("bridge_feedback_gain").and_then(|v| v.as_f64()),
        orbital_pressure: fb.get("orbital_pressure").and_then(|v| v.as_f64()),
        phase_lock_score: fb.get("phase_lock_score").and_then(|v| v.as_f64()),
        memory_base_t2_hours: fb.get("memory_base_t2_hours").and_then(|v| v.as_f64()),
        dominant_affect_token: fb
            .get("dominant_affect_token")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
    }
}

fn load_mesh_config(project_root: &Path) -> serde_json::Map<String, serde_json::Value> {
    let path = project_root
        .join("runtime_config")
        .join("quantum_internal_mesh.json");
    read_json_obj(&path)
}

/// Build the internal quantum mesh — exact port of
/// `build_internal_quantum_mesh()` with the addition of explicit
/// `nonbinary_projections` (qutrit_stack + power_of_two_qudit) and the
/// `nonbinary_encoding` (Trit/Tryte) descriptor.
pub fn build_internal_quantum_mesh(
    profile_name: &str,
    structural_qubits: usize,
    allocated_qubits: usize,
    layer: &str,
    surface: &str,
) -> InternalQuantumMesh {
    build_internal_quantum_mesh_at(
        &quantum_project_root(),
        profile_name,
        structural_qubits,
        allocated_qubits,
        layer,
        surface,
    )
}

/// [`build_internal_quantum_mesh`] with an explicit project root.
pub fn build_internal_quantum_mesh_at(
    project_root: &Path,
    profile_name: &str,
    structural_qubits: usize,
    allocated_qubits: usize,
    layer: &str,
    surface: &str,
) -> InternalQuantumMesh {
    let config = load_mesh_config(project_root);
    let feedback = load_quantum_feedback(project_root);
    let experiments = config
        .get("experiments")
        .and_then(|e| e.as_object())
        .cloned()
        .unwrap_or_default();
    let profile = config
        .get("profiles")
        .and_then(|p| p.as_object())
        .and_then(|p| p.get(profile_name))
        .and_then(|p| p.as_object())
        .cloned()
        .unwrap_or_default();

    let jf = |obj: &serde_json::Map<String, serde_json::Value>, k: &str| -> Option<f64> {
        obj.get(k).and_then(|v| v.as_f64())
    };
    let js = |obj: &serde_json::Map<String, serde_json::Value>, k: &str| -> Option<String> {
        obj.get(k)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    };

    // structural_projection: config override or computed projection
    let structural_projection = profile
        .get("structural_projection")
        .and_then(|p| serde_json::from_value::<QuditProjection>(p.clone()).ok())
        .unwrap_or_else(|| projection_for_qubits(structural_qubits));
    let allocated_projection = projection_for_qubits(allocated_qubits);
    let sept = profile
        .get("septenary_control")
        .and_then(|s| s.as_object())
        .cloned()
        .unwrap_or_default();

    let gain = feedback.bridge_feedback_gain.unwrap_or(1.0);
    let pressure = feedback.orbital_pressure.unwrap_or(0.0);
    let channels: Vec<String> = config
        .get("internal_quantum_channels")
        .and_then(|c| c.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    InternalQuantumMesh {
        profile_name: profile_name.to_string(),
        layer: layer.to_string(),
        surface: surface.to_string(),
        internal_only: true,
        mesh_scope: "sovereign_internal_quantum_mesh".to_string(),
        projection_mode: js(&profile, "projection_mode")
            .unwrap_or_else(|| "qudit_projection".to_string()),
        internal_quantum_channels: channels,
        septenary_control: SeptenaryControl {
            rsi_levels: sept
                .get("rsi_levels")
                .and_then(|v| v.as_u64())
                .unwrap_or(3) as u8,
            thermo_levels: sept
                .get("thermo_levels")
                .and_then(|v| v.as_u64())
                .unwrap_or(4) as u8,
            mode: js(&sept, "mode").unwrap_or_else(|| "septenary_3plus4".to_string()),
            allocation_mode: js(&sept, "allocation_mode")
                .unwrap_or_else(|| "steady_structural".to_string()),
            bridge_feedback_gain: gain,
            orbital_pressure: pressure,
            dominant_affect_token: feedback
                .dominant_affect_token
                .clone()
                .unwrap_or_default(),
        },
        bell_nonlocality: BellNonlocality {
            chsh_violation: jf(&experiments, "chsh_violation").unwrap_or(2.4),
            classical_limit: jf(&experiments, "bell_classical_limit").unwrap_or(2.0),
            regime: "post_bell_nonlocal".to_string(),
        },
        entanglement: EntanglementSpec {
            concurrence: jf(&experiments, "concurrence").unwrap_or(0.9982),
            coherence_regime: "near_maximal".to_string(),
        },
        transport: TransportSpec {
            telecom_lambda_nm: jf(&experiments, "telecom_lambda_nm").unwrap_or(1310.0),
            mode: "internal_sovereign_transport".to_string(),
            bridge_threshold_gain: gain,
            orbital_pressure: pressure,
        },
        cn_septenary: CnSeptenary {
            basis: js(&experiments, "cn_septenary_basis")
                .unwrap_or_else(|| "3+4".to_string()),
            description:
                "CN-Septenario integrado ao controle pulsatil e a projecoes em qudits."
                    .to_string(),
        },
        memory_feedback_loop: MemoryFeedbackLoop {
            source: project_root
                .join("runtime_config")
                .join("dream_weaver_entropic_memory_latest.json")
                .to_string_lossy()
                .to_string(),
            enabled: feedback.bridge_feedback_gain.is_some()
                || feedback.orbital_pressure.is_some()
                || feedback.dominant_affect_token.is_some(),
            bridge_feedback_gain: gain,
            orbital_pressure: pressure,
            phase_lock_score: feedback.phase_lock_score.unwrap_or(0.0),
            memory_base_t2_hours: feedback.memory_base_t2_hours.unwrap_or(0.0),
            dominant_affect_token: feedback
                .dominant_affect_token
                .clone()
                .unwrap_or_default(),
        },
        structural_projection,
        allocated_projection,
        nonbinary_projections: NonBinaryProjections {
            qutrit_stack: qutrit_stack_projection(structural_qubits),
            power_of_two_qudit: power_of_two_qudit_projection(structural_qubits),
        },
        nonbinary_encoding: NonBinaryEncoding::default(),
        allocator_observation: None,
    }
}

// =============================================================================
// 3. Trit / Tryte non-binary state encoding
// =============================================================================

/// Encode a measured bitstring into balanced-ternary trits:
/// `'0' → Neg`, `'1' → Pos`, any other char → `Zero`.
pub fn bitstring_to_trits(bitstring: &str) -> Vec<Trit> {
    bitstring
        .chars()
        .map(|c| match c {
            '0' => Trit::Neg,
            '1' => Trit::Pos,
            _ => Trit::Zero,
        })
        .collect()
}

/// Pack a trit stream into trytes (6 trits each, `Zero` padding).
pub fn trits_to_trytes(trits: &[Trit]) -> Vec<Tryte> {
    trits
        .chunks(Tryte::LEN)
        .map(|chunk| {
            let mut arr = [Trit::Zero; Tryte::LEN];
            arr[..chunk.len()].copy_from_slice(chunk);
            Tryte::from_trits(arr)
        })
        .collect()
}

/// Encode a bitstring into trytes via the trit mapping.
pub fn bitstring_to_trytes(bitstring: &str) -> Vec<Tryte> {
    trits_to_trytes(&bitstring_to_trits(bitstring))
}

/// Ternary encoding of the dominant measured outcome — maps the most
/// probable bitstring of a measurement-count map to a trit stream.
pub fn dominant_trits(counts: &BTreeMap<String, u64>) -> Vec<Trit> {
    counts
        .iter()
        .max_by_key(|(_, c)| *c)
        .map(|(bs, _)| bitstring_to_trits(bs))
        .unwrap_or_default()
}

// =============================================================================
// 4. Pulsatile quantum allocator (exact Python port)
// =============================================================================

/// Allocation decision returned by [`PulsatileQuantumAllocator::evaluate`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PulsatileAllocationDecision {
    pub current_allocated_qubits: usize,
    pub desired_allocated_qubits: usize,
    pub allocation_mode: String,
    pub reason: String,
    pub rsi_level: u8,
    pub thermo_level: u8,
    pub allocation_pressure: f64,
    pub quantum_architecture: InternalQuantumMesh,
}

/// Septenary pulsatile allocator — 3 RSI pressure levels × 4 thermal levels
/// drive pulsatile demand-flow expansion/contraction of allocated qubits.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PulsatileQuantumAllocator {
    pub structural_qubits: usize,
    pub base_allocated_qubits: usize,
}

impl PulsatileQuantumAllocator {
    pub fn new(structural_qubits: usize, base_allocated_qubits: usize) -> Self {
        Self {
            structural_qubits: structural_qubits.max(1),
            base_allocated_qubits: base_allocated_qubits.max(1),
        }
    }

    /// RSI pressure: `phi*0.45 + resonance*0.35 + sigma*0.20`.
    /// Level 3 ≥ 0.80, level 2 ≥ 0.45, else level 1.
    pub fn rsi_level(phi: f64, resonance: f64, sigma: f64) -> (u8, f64) {
        let pressure = (phi * 0.45 + resonance * 0.35 + sigma * 0.20).max(0.0);
        if pressure >= 0.80 {
            (3, pressure)
        } else if pressure >= 0.45 {
            (2, pressure)
        } else {
            (1, pressure)
        }
    }

    /// Thermal level on `max(cpu_temp_c, gpu_temp_c)`:
    /// ≥82→4, ≥72→3, ≥58→2, else 1.
    pub fn thermo_level(cpu_temp_c: f64, gpu_temp_c: f64) -> u8 {
        let temp = cpu_temp_c.max(gpu_temp_c);
        if temp >= 82.0 {
            4
        } else if temp >= 72.0 {
            3
        } else if temp >= 58.0 {
            2
        } else {
            1
        }
    }

    /// Evaluate one pulsatile allocation step with CPU headroom awareness.
    ///
    /// Extends [`Self::evaluate`] with the soma's real expansion headroom
    /// (`0..=1`, see [`crate::multilattice::compute_cpu_headroom`]): when the
    /// machine is saturated (headroom below `HEADROOM_CONTRACTION_FLOOR`),
    /// expansion is refused and the allocation contracts to the base, mirroring
    /// the neutrosophic discipline — a saturated soma must not be pushed as if
    /// it had free cores (no benign "free" fallback).
    /// Public pulsatile allocation API; scalar parameters mirror the Python
    /// reference signature, so they are not grouped into a context struct.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_with_headroom(
        &self,
        phi: f64,
        resonance: f64,
        sigma: f64,
        cpu_temp_c: f64,
        gpu_temp_c: f64,
        current_allocated_qubits: usize,
        cycle_count: u64,
        cpu_headroom: f64,
    ) -> PulsatileAllocationDecision {
        const HEADROOM_CONTRACTION_FLOOR: f64 = 0.15;
        let headroom = cpu_headroom.clamp(0.0, 1.0);
        let mut decision = self.evaluate(
            phi,
            resonance,
            sigma,
            cpu_temp_c,
            gpu_temp_c,
            current_allocated_qubits,
            cycle_count,
        );
        if headroom < HEADROOM_CONTRACTION_FLOOR
            && decision.desired_allocated_qubits > decision.current_allocated_qubits
        {
            decision.desired_allocated_qubits = decision
                .current_allocated_qubits
                .saturating_sub(3)
                .max(self.base_allocated_qubits);
            decision.reason = format!("cpu_saturation_headroom_{:.2}", headroom);
            decision.allocation_mode = "pulsatile_contraction".to_string();
        }
        decision
    }

    /// Evaluate one pulsatile allocation step — exact port of the Python
    /// `evaluate()`. Branch order matters: thermal guards beat RSI demand;
    /// the septenary 21-cycle macro-recalibration is the fallback.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        &self,
        phi: f64,
        resonance: f64,
        sigma: f64,
        cpu_temp_c: f64,
        gpu_temp_c: f64,
        current_allocated_qubits: usize,
        cycle_count: u64,
    ) -> PulsatileAllocationDecision {
        let current = current_allocated_qubits
            .max(1)
            .min(self.structural_qubits);
        let (rsi_level, pressure) = Self::rsi_level(phi, resonance, sigma);
        let thermo_level = Self::thermo_level(cpu_temp_c, gpu_temp_c);

        let mut desired = current;
        let mut reason = "steady_state";
        let mut allocation_mode = "pulsatile_demand_flow";

        if thermo_level >= 4 {
            desired = self.base_allocated_qubits.max(current.saturating_sub(9));
            reason = "thermal_guard_max";
            allocation_mode = "pulsatile_contraction";
        } else if thermo_level == 3 {
            desired = self.base_allocated_qubits.max(current.saturating_sub(3));
            reason = "thermal_guard_high";
            allocation_mode = "pulsatile_contraction";
        } else if rsi_level == 3 && thermo_level == 1 {
            desired = self
                .structural_qubits
                .min(current.max(27.max(self.base_allocated_qubits + 9)));
            reason = "nonlocal_peak_expansion";
            allocation_mode = "pulsatile_expansion";
        } else if rsi_level == 3 && thermo_level == 2 {
            desired = self
                .structural_qubits
                .min(current.max(self.base_allocated_qubits + 6));
            reason = "high_demand_tempered";
            allocation_mode = "pulsatile_expansion";
        } else if rsi_level == 2 && thermo_level <= 2 {
            desired = self
                .structural_qubits
                .min(current.max(self.base_allocated_qubits + 3));
            reason = "mid_demand_stabilization";
            allocation_mode = "pulsatile_stabilization";
        } else if cycle_count.is_multiple_of(21) {
            desired = self.base_allocated_qubits.max(current.saturating_sub(3));
            reason = "septenary_macro_recalibration";
            allocation_mode = "pulsatile_recalibration";
        }

        let mut architecture = build_internal_quantum_mesh(
            "bridge_54q",
            self.structural_qubits,
            desired,
            "bridge",
            "sovereign_daemon_54",
        );
        architecture.allocator_observation = Some(AllocatorObservation {
            cycle_count,
            phi,
            resonance,
            sigma,
            cpu_temp_c,
            gpu_temp_c,
        });

        PulsatileAllocationDecision {
            current_allocated_qubits: current,
            desired_allocated_qubits: desired,
            allocation_mode: allocation_mode.to_string(),
            reason: reason.to_string(),
            rsi_level,
            thermo_level,
            allocation_pressure: (pressure * 1e6).round() / 1e6,
            quantum_architecture: architecture,
        }
    }
}

// =============================================================================
// 5. Gate matrices (real quantum gates)
// =============================================================================

/// One-qubit gate as a 2×2 complex matrix.
pub type Gate1 = [[C64; 2]; 2];
/// Two-qubit gate as a 4×4 complex matrix (pair index `s_control*2+s_target`).
pub type Gate2 = [[C64; 4]; 4];

fn c(re: f64, im: f64) -> C64 {
    C64::new(re, im)
}

/// Hadamard gate `1/√2 [[1,1],[1,-1]]`.
pub fn gate_h() -> Gate1 {
    let s = std::f64::consts::FRAC_1_SQRT_2;
    [[c(s, 0.0), c(s, 0.0)], [c(s, 0.0), c(-s, 0.0)]]
}
/// Pauli-X.
pub fn gate_x() -> Gate1 {
    [[c(0.0, 0.0), c(1.0, 0.0)], [c(1.0, 0.0), c(0.0, 0.0)]]
}
/// Pauli-Y.
pub fn gate_y() -> Gate1 {
    [[c(0.0, 0.0), c(0.0, -1.0)], [c(0.0, 1.0), c(0.0, 0.0)]]
}
/// Pauli-Z.
pub fn gate_z() -> Gate1 {
    [[c(1.0, 0.0), c(0.0, 0.0)], [c(0.0, 0.0), c(-1.0, 0.0)]]
}
/// `RX(θ) = exp(-iθX/2)`.
pub fn gate_rx(theta: f64) -> Gate1 {
    let (s, co) = ((theta / 2.0).sin(), (theta / 2.0).cos());
    [
        [c(co, 0.0), c(0.0, -s)],
        [c(0.0, -s), c(co, 0.0)],
    ]
}
/// `RY(θ) = exp(-iθY/2)`.
pub fn gate_ry(theta: f64) -> Gate1 {
    let (s, co) = ((theta / 2.0).sin(), (theta / 2.0).cos());
    [
        [c(co, 0.0), c(-s, 0.0)],
        [c(s, 0.0), c(co, 0.0)],
    ]
}
/// `RZ(θ) = diag(e^{-iθ/2}, e^{iθ/2})`.
pub fn gate_rz(theta: f64) -> Gate1 {
    let h = theta / 2.0;
    [
        [c(h.cos(), -h.sin()), c(0.0, 0.0)],
        [c(0.0, 0.0), c(h.cos(), h.sin())],
    ]
}
/// CNOT with `control = first site` of the adjacent pair (index `s_i*2+s_j`).
pub fn gate_cnot() -> Gate2 {
    // |00>→|00>, |01>→|01>, |10>→|11>, |11>→|10|
    let mut g = [[c(0.0, 0.0); 4]; 4];
    g[0][0] = c(1.0, 0.0);
    g[1][1] = c(1.0, 0.0);
    g[2][3] = c(1.0, 0.0);
    g[3][2] = c(1.0, 0.0);
    g
}
/// `CRZ(θ)` with `control = first site`: `diag(1,1,RZ(θ))`.
pub fn gate_crz(theta: f64) -> Gate2 {
    let rz = gate_rz(theta);
    let mut g = [[c(0.0, 0.0); 4]; 4];
    g[0][0] = c(1.0, 0.0);
    g[1][1] = c(1.0, 0.0);
    g[2][2] = rz[0][0];
    g[2][3] = rz[0][1];
    g[3][2] = rz[1][0];
    g[3][3] = rz[1][1];
    g
}
/// SWAP gate on an adjacent pair.
pub fn gate_swap() -> Gate2 {
    let mut g = [[c(0.0, 0.0); 4]; 4];
    g[0][0] = c(1.0, 0.0);
    g[3][3] = c(1.0, 0.0);
    g[1][2] = c(1.0, 0.0);
    g[2][1] = c(1.0, 0.0);
    g
}
/// CNOT with `control = second site` of the adjacent pair (`target=i, control=i+1`).
pub fn gate_cnot_swapped() -> Gate2 {
    // |00>→|00>, |01>→|11>, |10>→|10>, |11>→|01|
    let mut g = [[c(0.0, 0.0); 4]; 4];
    g[0][0] = c(1.0, 0.0);
    g[2][2] = c(1.0, 0.0);
    g[1][3] = c(1.0, 0.0);
    g[3][1] = c(1.0, 0.0);
    g
}
/// `CRZ(θ)` with `control = second site`.
pub fn gate_crz_swapped(theta: f64) -> Gate2 {
    let rz = gate_rz(theta);
    let mut g = [[c(0.0, 0.0); 4]; 4];
    g[0][0] = c(1.0, 0.0);
    g[2][2] = c(1.0, 0.0);
    g[1][1] = rz[0][0];
    g[1][3] = rz[0][1];
    g[3][1] = rz[1][0];
    g[3][3] = rz[1][1];
    g
}

// =============================================================================
// 6. Hermitian eigensolver via real symmetric doubling
// =============================================================================

/// Eigendecompose a Hermitian complex matrix using the real-doubled
/// representation `[[ReH, -ImH],[ImH, ReH]]` (each complex eigenvalue appears
/// as a real pair; eigenvector `[x;y] ↔ x+iy`). Returns eigenvalues in
/// descending order plus deduplicated complex eigenvectors.
fn hermitian_eigendecomp(m: &DMatrix<C64>) -> (Vec<f64>, Vec<DVector<C64>>) {
    let n = m.nrows();
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    let mut re = DMatrix::<f64>::zeros(2 * n, 2 * n);
    for i in 0..n {
        for j in 0..n {
            let v = m[(i, j)];
            re[(i, j)] = v.re;
            re[(i, n + j)] = -v.im;
            re[(n + i, j)] = v.im;
            re[(n + i, n + j)] = v.re;
        }
    }
    let eig = SymmetricEigen::new(re);
    let vals = eig.eigenvalues;
    let vecs = eig.eigenvectors;
    let mut order: Vec<usize> = (0..2 * n).collect();
    order.sort_by(|a, b| vals[*b].partial_cmp(&vals[*a]).unwrap_or(std::cmp::Ordering::Equal));

    // One complex eigenvector per complex ray: map each real eigenvector
    // (descending eigenvalue order) into C^n, project out the kept set
    // (Gram–Schmidt) and keep the survivors. Degenerate real pairs map to a
    // single complex ray, so the eigenvalue is re-measured by Rayleigh
    // quotient `⟨v|M|v⟩` to keep (λ, v) pairs aligned after dedup.
    let mut out_vals = Vec::with_capacity(n);
    let mut out_vecs: Vec<DVector<C64>> = Vec::with_capacity(n);
    for &i in &order {
        if out_vecs.len() >= n {
            break;
        }
        let col = vecs.column(i);
        let cv = DVector::from_fn(n, |r, _| c(col[r], col[n + r]));
        let mut v = cv.clone();
        for kept in &out_vecs {
            // ⟨kept|cv⟩ = Σ conj(kept_i) · cv_i
            let proj: C64 = kept
                .iter()
                .zip(cv.iter())
                .map(|(a, b)| a.conj() * b)
                .sum();
            v -= kept * proj;
        }
        let nrm = (v.iter().map(|x| x.norm_sqr()).sum::<f64>()).sqrt();
        if nrm > 1e-8 {
            let v = v / C64::new(nrm, 0.0);
            let mv = m * &v;
            let lam: C64 = v.iter().zip(mv.iter()).map(|(a, b)| a.conj() * b).sum();
            out_vals.push(lam.re);
            out_vecs.push(v);
        }
    }
    (out_vals, out_vecs)
}

/// Hermitian square root `M^{1/2} = U Λ^{1/2} U†` for PSD matrices —
/// eigenvalues per kept vector are re-measured by Rayleigh quotient inside
/// `hermitian_eigendecomp`, so (λ, v) pairs stay aligned after dedup.
fn hermitian_sqrt(m: &DMatrix<C64>) -> DMatrix<C64> {
    let n = m.nrows();
    let (_, vecs) = hermitian_eigendecomp(m);
    let mut out = DMatrix::<C64>::zeros(n, n);
    for v in &vecs {
        let mv = m * v;
        let lam: C64 = v.iter().zip(mv.iter()).map(|(a, b)| a.conj() * b).sum();
        let s = lam.re.max(0.0).sqrt();
        for i in 0..n {
            for j in 0..n {
                out[(i, j)] += v[i] * v[j].conj() * s;
            }
        }
    }
    out
}

// =============================================================================
// 7. Exact statevector simulator (<= 12 qubits)
// =============================================================================

/// Exact statevector simulator — full 2^n amplitude vector.
/// Used for `n <= MAX_STATEVECTOR_QUBITS`.
#[derive(Debug, Clone)]
pub struct StatevectorSim {
    n: usize,
    amps: Vec<C64>,
}

impl StatevectorSim {
    /// Initialize to `|0...0⟩`.
    pub fn new(n: usize) -> Self {
        let dim = 1usize << n;
        let mut amps = vec![c(0.0, 0.0); dim];
        amps[0] = c(1.0, 0.0);
        Self { n, amps }
    }

    pub fn n_qubits(&self) -> usize {
        self.n
    }
    pub fn amplitude(&self, basis: usize) -> C64 {
        self.amps[basis]
    }
    /// |ψ|² — should stay ≈1 (unitary gates).
    pub fn norm(&self) -> f64 {
        self.amps.iter().map(|a| a.norm_sqr()).sum::<f64>().sqrt()
    }
    /// Measurement probability vector over all basis states.
    pub fn probabilities(&self) -> Vec<f64> {
        self.amps.iter().map(|a| a.norm_sqr()).collect()
    }

    /// Apply a 1-qubit gate on qubit `q`.
    pub fn apply_1q(&mut self, g: &Gate1, q: usize) {
        let bit = 1usize << q;
        for i0 in 0..self.amps.len() {
            if i0 & bit != 0 {
                continue;
            }
            let i1 = i0 | bit;
            let (a0, a1) = (self.amps[i0], self.amps[i1]);
            self.amps[i0] = g[0][0] * a0 + g[0][1] * a1;
            self.amps[i1] = g[1][0] * a0 + g[1][1] * a1;
        }
    }

    /// Apply a 2-qubit gate on `(q0, q1)` — pair index `b0*2+b1` with
    /// `b0` = bit of `q0`.
    pub fn apply_2q(&mut self, g: &Gate2, q0: usize, q1: usize) {
        let b0 = 1usize << q0;
        let b1 = 1usize << q1;
        for idx in 0..self.amps.len() {
            if idx & (b0 | b1) != 0 {
                continue;
            }
            let src = [
                self.amps[idx],
                self.amps[idx | b1],
                self.amps[idx | b0],
                self.amps[idx | b0 | b1],
            ];
            for (t, g_t) in g.iter().enumerate() {
                let dst = idx
                    | if t & 1 != 0 { b1 } else { 0 }
                    | if t & 2 != 0 { b0 } else { 0 };
                let mut acc = c(0.0, 0.0);
                for (s, g_ts) in g_t.iter().enumerate() {
                    acc += *g_ts * src[s];
                }
                self.amps[dst] = acc;
            }
        }
    }

    pub fn h(&mut self, q: usize) {
        self.apply_1q(&gate_h(), q);
    }
    pub fn rx(&mut self, q: usize, theta: f64) {
        self.apply_1q(&gate_rx(theta), q);
    }
    pub fn ry(&mut self, q: usize, theta: f64) {
        self.apply_1q(&gate_ry(theta), q);
    }
    pub fn rz(&mut self, q: usize, theta: f64) {
        self.apply_1q(&gate_rz(theta), q);
    }
    /// CNOT with explicit control/target (any distance).
    pub fn cnot(&mut self, control: usize, target: usize) {
        self.apply_2q(&gate_cnot(), control, target);
    }
    /// Controlled-RZ: apply RZ to `target` when `control` = 1.
    pub fn crz(&mut self, control: usize, target: usize, theta: f64) {
        self.apply_2q(&gate_crz(theta), control, target);
    }

    /// Bitstring convention: `bitstring[q]` = measurement of qubit `q`
    /// (site-0 leftmost — consistent with `CircuitMps::sample`).
    pub fn measure(&self, shots: usize, rng: &mut StdRng) -> BTreeMap<String, u64> {
        let mut counts = BTreeMap::new();
        let probs = self.probabilities();
        let mut cdf = Vec::with_capacity(probs.len());
        let mut acc = 0.0;
        for p in &probs {
            acc += p;
            cdf.push(acc);
        }
        for _ in 0..shots {
            let u: f64 = rng.gen();
            let idx = cdf.partition_point(|&c| c < u).min(probs.len() - 1);
            let mut bs = String::with_capacity(self.n);
            for q in 0..self.n {
                bs.push(if idx & (1 << q) != 0 { '1' } else { '0' });
            }
            *counts.entry(bs).or_insert(0) += 1;
        }
        counts
    }

    /// Von Neumann entanglement entropy (bits) across the cut `0..cut | cut..n`.
    pub fn von_neumann_entropy(&self, cut: usize) -> f64 {
        let cut = cut.min(self.n).max(1);
        let d_a = 1usize << cut;
        let d_b = 1usize << (self.n - cut);
        // ρ_A[i,j] = Σ_k amps[i*2^r + k] * conj(amps[j*2^r + k])
        let mut rho = DMatrix::<C64>::zeros(d_a, d_a);
        for i in 0..d_a {
            for j in 0..d_a {
                let mut acc = c(0.0, 0.0);
                for k in 0..d_b {
                    acc += self.amps[i * d_b + k] * self.amps[j * d_b + k].conj();
                }
                rho[(i, j)] = acc;
            }
        }
        let (vals, _) = hermitian_eigendecomp(&rho);
        vals.iter()
            .filter(|&&l| l > 1e-12)
            .map(|&l| -l * l.log2())
            .sum()
    }
}

// =============================================================================
// 8. CircuitMps — bond-dimension Matrix Product State (13..=54 qubits)
// =============================================================================

/// One MPS site tensor `A[(l, s, r)]`, row-major `[l][s][r]`.
#[derive(Debug, Clone)]
pub struct SiteTensor {
    pub chi_l: usize,
    pub chi_r: usize,
    pub data: Vec<C64>,
}

impl SiteTensor {
    fn at(&self, l: usize, s: usize, r: usize) -> C64 {
        self.data[(l * 2 + s) * self.chi_r + r]
    }
    fn set(&mut self, l: usize, s: usize, r: usize, v: C64) {
        self.data[(l * 2 + s) * self.chi_r + r] = v;
    }
}

/// Bond-dimension-capped Matrix Product State simulator (13..=54 qubits).
///
/// Two-qubit gates act on adjacent sites via the θ-matrix SVD split;
/// non-adjacent controls/targets are routed through an explicit SWAP ladder
/// (swap the target tensor next to the control, apply, swap back) so any
/// `cnot(c,t)`/`crz(c,t,θ)` is exact.
#[derive(Debug, Clone)]
pub struct CircuitMps {
    n: usize,
    tensors: Vec<SiteTensor>,
    max_bond: usize,
    gate_count: usize,
}

impl CircuitMps {
    /// Initialize to `|0...0⟩` (all bonds χ=1).
    pub fn new(n: usize, max_bond: usize) -> Self {
        Self {
            n,
            tensors: vec![
                SiteTensor {
                    chi_l: 1,
                    chi_r: 1,
                    data: vec![c(1.0, 0.0), c(0.0, 0.0)],
                };
                n
            ],
            max_bond: max_bond.max(1),
            gate_count: 0,
        }
    }

    pub fn n_qubits(&self) -> usize {
        self.n
    }
    pub fn gate_count(&self) -> usize {
        self.gate_count
    }
    /// Largest bond dimension currently present.
    pub fn max_bond_dim_observed(&self) -> usize {
        self.tensors.iter().map(|t| t.chi_r.max(t.chi_l)).max().unwrap_or(0)
    }

    /// |ψ|² via full Gram contraction.
    pub fn norm(&self) -> f64 {
        let g = self.left_gram(self.n);
        g[(0, 0)].norm_sqr().sqrt()
    }

    /// Apply a 1-qubit gate at `site`.
    pub fn apply_1q(&mut self, g: &Gate1, site: usize) {
        let t = &mut self.tensors[site];
        for l in 0..t.chi_l {
            for r in 0..t.chi_r {
                let a0 = t.at(l, 0, r);
                let a1 = t.at(l, 1, r);
                t.set(l, 0, r, g[0][0] * a0 + g[0][1] * a1);
                t.set(l, 1, r, g[1][0] * a0 + g[1][1] * a1);
            }
        }
        self.gate_count += 1;
    }

    /// Apply a 2-qubit gate on the adjacent pair `(i, i+1)`.
    /// Pair index = `s_i*2 + s_{i+1}` (site `i` = most significant).
    pub fn apply_2q(&mut self, g: &Gate2, i: usize) {
        assert!(i + 1 < self.n, "two-qubit gate needs adjacent pair");
        let (l_t, r_t) = {
            let (l, r) = self.tensors.split_at_mut(i + 1);
            (&l[i], &r[0])
        };
        let (cl, cm, cr) = (l_t.chi_l, l_t.chi_r, r_t.chi_r);
        // θ[(a,s_i), (s_j,b)] = Σ_t L[(a,s_i),t] R[t,(s_j,b)]
        let cols = 2 * cr;
        let mut theta = DMatrix::<C64>::zeros(cl * 2, cols);
        for a in 0..cl {
            for s_i in 0..2 {
                for s_j in 0..2 {
                    for b in 0..cr {
                        let mut acc = c(0.0, 0.0);
                        for t in 0..cm {
                            acc += l_t.at(a, s_i, t) * r_t.at(t, s_j, b);
                        }
                        theta[(a * 2 + s_i, s_j * cr + b)] = acc;
                    }
                }
            }
        }
        // Apply the 4×4 gate over pair index (s_i*2+s_j)
        let mut theta2 = DMatrix::<C64>::zeros(cl * 2, cols);
        for a in 0..cl {
            for b in 0..cr {
                let src: Vec<C64> = (0..4)
                    .map(|x| theta[(a * 2 + x / 2, (x % 2) * cr + b)])
                    .collect();
                for t in 0..4 {
                    let mut acc = c(0.0, 0.0);
                    for s in 0..4 {
                        acc += g[t][s] * src[s];
                    }
                    theta2[(a * 2 + t / 2, (t % 2) * cr + b)] = acc;
                }
            }
        }
        // SVD via right Gram: G = θ†θ (cols×cols)
        let g_mat = theta2.adjoint() * &theta2;
        let (evals, evecs) = hermitian_eigendecomp(&g_mat);
        let rank = evals.iter().filter(|&&e| e > 1e-10 * evals[0].max(1e-30)).count();
        let r = rank.max(1).min(self.max_bond);
        // V_r (cols×r), σ
        let mut v_r = DMatrix::<C64>::zeros(cols, r);
        for j in 0..r {
            for row in 0..cols {
                v_r[(row, j)] = evecs[j][row];
            }
        }
        let sigma: Vec<f64> = (0..r).map(|j| evals[j].max(0.0).sqrt()).collect();
        // U = θ V_r Σ^{-1} (rows×r)
        let theta_v = &theta2 * &v_r;
        let mut u = DMatrix::<C64>::zeros(cl * 2, r);
        for i in 0..cl * 2 {
            for j in 0..r {
                if sigma[j] > 1e-12 {
                    u[(i, j)] = theta_v[(i, j)] / sigma[j];
                }
            }
        }
        // L' = U reshaped (cl×2×r); R' = Σ V† (r×cols) reshaped (r×2×cr)
        let mut new_l = SiteTensor {
            chi_l: cl,
            chi_r: r,
            data: vec![c(0.0, 0.0); cl * 2 * r],
        };
        for a in 0..cl {
            for s in 0..2 {
                for j in 0..r {
                    new_l.set(a, s, j, u[(a * 2 + s, j)]);
                }
            }
        }
        let mut new_r = SiteTensor {
            chi_l: r,
            chi_r: cr,
            data: vec![c(0.0, 0.0); r * 2 * cr],
        };
        for j in 0..r {
            for s_j in 0..2 {
                for b in 0..cr {
                    let col = s_j * cr + b;
                    new_r.set(j, s_j, b, v_r[(col, j)].conj() * sigma[j]);
                }
            }
        }
        self.tensors[i] = new_l;
        self.tensors[i + 1] = new_r;
        self.gate_count += 1;
    }

    pub fn h(&mut self, q: usize) {
        self.apply_1q(&gate_h(), q);
    }
    pub fn rx(&mut self, q: usize, theta: f64) {
        self.apply_1q(&gate_rx(theta), q);
    }
    pub fn ry(&mut self, q: usize, theta: f64) {
        self.apply_1q(&gate_ry(theta), q);
    }
    pub fn rz(&mut self, q: usize, theta: f64) {
        self.apply_1q(&gate_rz(theta), q);
    }

    /// CNOT with explicit control/target — adjacent pairs use the direct
    /// 4×4; non-adjacent pairs route through a SWAP ladder.
    pub fn cnot(&mut self, control: usize, target: usize) {
        if control + 1 == target {
            self.apply_2q(&gate_cnot(), control);
        } else if target + 1 == control {
            self.apply_2q(&gate_cnot_swapped(), target);
        } else if control < target {
            // Bubble target leftward to site control+1, apply, bubble back.
            for k in (control + 1..target).rev() {
                self.apply_2q(&gate_swap(), k);
            }
            self.apply_2q(&gate_cnot(), control);
            for k in control + 1..target {
                self.apply_2q(&gate_swap(), k);
            }
        } else {
            for k in (target + 1..control).rev() {
                self.apply_2q(&gate_swap(), k);
            }
            self.apply_2q(&gate_cnot_swapped(), target);
            for k in target + 1..control {
                self.apply_2q(&gate_swap(), k);
            }
        }
    }

    /// Controlled-RZ with explicit control/target.
    pub fn crz(&mut self, control: usize, target: usize, theta: f64) {
        if control + 1 == target {
            self.apply_2q(&gate_crz(theta), control);
        } else if target + 1 == control {
            self.apply_2q(&gate_crz_swapped(theta), target);
        } else if control < target {
            for k in (control + 1..target).rev() {
                self.apply_2q(&gate_swap(), k);
            }
            self.apply_2q(&gate_crz(theta), control);
            for k in control + 1..target {
                self.apply_2q(&gate_swap(), k);
            }
        } else {
            for k in (target + 1..control).rev() {
                self.apply_2q(&gate_swap(), k);
            }
            self.apply_2q(&gate_crz_swapped(theta), target);
            for k in target + 1..control {
                self.apply_2q(&gate_swap(), k);
            }
        }
    }

    /// Left Gram `GL[α,α'] = Σ_{s_0..s_{cut-1}} conj(ψL[s→α]) ψL[s→α']`
    /// over sites `0..cut`.
    fn left_gram(&self, cut: usize) -> DMatrix<C64> {
        let mut g = DMatrix::<C64>::identity(1, 1);
        for site in &self.tensors[..cut.min(self.n)] {
            g = propagate_gram_left(site, &g);
        }
        g
    }

    /// Right Gram `GR[α,α'] = ⟨R_α|R_α'⟩` over sites `cut..n`.
    fn right_gram(&self, cut: usize) -> DMatrix<C64> {
        let mut g = DMatrix::<C64>::identity(1, 1);
        for site in self.tensors[cut.min(self.n)..].iter().rev() {
            g = propagate_gram_right(site, &g);
        }
        g
    }

    /// Von Neumann entanglement entropy (bits) at the bond after site
    /// `cut-1` (bipartition `0..cut | cut..n`), via the Gram-product
    /// spectrum `eig(GL^{1/2} conj(GR) GL^{1/2})` normalized by its trace.
    pub fn bond_entropy(&self, cut: usize) -> f64 {
        if cut == 0 || cut >= self.n {
            return 0.0;
        }
        let gl = self.left_gram(cut);
        let gr = self.right_gram(cut);
        if gl.nrows() != gr.nrows() {
            return 0.0;
        }
        let gl_sqrt = hermitian_sqrt(&gl);
        let m = &gl_sqrt * gr.map(|x| x.conj()) * &gl_sqrt;
        let (evals, _) = hermitian_eigendecomp(&m);
        let trace: f64 = evals.iter().filter(|&&e| e > 0.0).sum();
        if trace <= 0.0 {
            return 0.0;
        }
        evals
            .iter()
            .filter(|&&l| l > 1e-12 * trace)
            .map(|&l| {
                let p = l / trace;
                -p * p.log2()
            })
            .sum()
    }

    /// Deterministic/seeded measurement — sequential marginal sampling
    /// through the MPS (per-site conditional probabilities via the left
    /// bond density matrix). Returns bitstring→count (`bitstring[i]` =
    /// qubit `i`, site-0 leftmost).
    pub fn measure(&self, shots: usize, rng: &mut StdRng) -> BTreeMap<String, u64> {
        let mut counts = BTreeMap::new();
        for _ in 0..shots {
            // D = left bond density matrix, start [[1]].
            let mut d = DMatrix::<C64>::identity(1, 1);
            let mut bs = String::with_capacity(self.n);
            for site in &self.tensors {
                // p(s) = Σ_{a,a'} Σ_r conj(A[a,s,r]) D[a,a'] A[a',s,r]
                let mut p = [0.0f64; 2];
                for (s, prob) in p.iter_mut().enumerate() {
                    let mut acc = c(0.0, 0.0);
                    for a in 0..site.chi_l {
                        for ap in 0..site.chi_l {
                            let mut inner = c(0.0, 0.0);
                            for r in 0..site.chi_r {
                                inner += site.at(a, s, r).conj() * site.at(ap, s, r);
                            }
                            acc += inner * d[(a, ap)];
                        }
                    }
                    *prob = acc.re.max(0.0);
                }
                let total = (p[0] + p[1]).max(1e-30);
                let u: f64 = rng.gen();
                let s_pick = if u < p[0] / total { 0usize } else { 1usize };
                bs.push(if s_pick == 0 { '0' } else { '1' });
                // D'[r,r'] = Σ conj(A[a,s,r]) D[a,a'] A[a',s,r'] / p(s)
                let mut d_new = DMatrix::<C64>::zeros(site.chi_r, site.chi_r);
                for r in 0..site.chi_r {
                    for rp in 0..site.chi_r {
                        let mut acc = c(0.0, 0.0);
                        for a in 0..site.chi_l {
                            for ap in 0..site.chi_l {
                                acc += site.at(a, s_pick, r).conj()
                                    * d[(a, ap)]
                                    * site.at(ap, s_pick, rp);
                            }
                        }
                        d_new[(r, rp)] = acc / total;
                    }
                }
                d = d_new;
            }
            *counts.entry(bs).or_insert(0) += 1;
        }
        counts
    }
}

/// `GL_new[r,r'] = Σ_s Σ_{a,a'} conj(A[a,s,r]) GL[a,a'] A[a',s,r']`.
fn propagate_gram_left(t: &SiteTensor, g: &DMatrix<C64>) -> DMatrix<C64> {
    let mut out = DMatrix::<C64>::zeros(t.chi_r, t.chi_r);
    for r in 0..t.chi_r {
        for rp in 0..t.chi_r {
            let mut acc = c(0.0, 0.0);
            for a in 0..t.chi_l {
                for ap in 0..t.chi_l {
                    let mut inner = c(0.0, 0.0);
                    for s in 0..2 {
                        inner += t.at(a, s, r).conj() * t.at(ap, s, rp);
                    }
                    acc += inner * g[(a, ap)];
                }
            }
            out[(r, rp)] = acc;
        }
    }
    out
}

/// `GR_new[l,l'] = Σ_s Σ_{r,r'} conj(A[l,s,r]) GR[r,r'] A[l',s,r']`.
fn propagate_gram_right(t: &SiteTensor, g: &DMatrix<C64>) -> DMatrix<C64> {
    let mut out = DMatrix::<C64>::zeros(t.chi_l, t.chi_l);
    for l in 0..t.chi_l {
        for lp in 0..t.chi_l {
            let mut acc = c(0.0, 0.0);
            for r in 0..t.chi_r {
                for rp in 0..t.chi_r {
                    let mut inner = c(0.0, 0.0);
                    for s in 0..2 {
                        inner += t.at(l, s, r).conj() * t.at(lp, s, rp);
                    }
                    acc += inner * g[(r, rp)];
                }
            }
            out[(l, lp)] = acc;
        }
    }
    out
}

// =============================================================================
// 9. NativeQubitProcessor — 27q sovereign / 54q bridge processor
// =============================================================================

/// Exact statevector cap: `2^12 = 4096` amplitudes stays cheap.
pub const MAX_STATEVECTOR_QUBITS: usize = 12;
/// MPS cap: 54 qubits (bridge profile).
pub const MAX_MPS_QUBITS: usize = 54;
/// Default bond-dimension cap for `CircuitMps`.
pub const DEFAULT_MAX_BOND: usize = 16;
/// Default measurement shots for the MPS backend (sampling cost scales
/// with n·χ²).
pub const DEFAULT_MPS_SHOTS: usize = 64;
/// Default measurement shots for the statevector backend.
pub const DEFAULT_STATEVECTOR_SHOTS: usize = 1024;

/// Which simulation backend the processor resolved for `num_qubits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendKind {
    /// Exact statevector (`n <= 12`).
    Statevector,
    /// Bond-dimension MPS (`13..=54`).
    CircuitMps,
}

/// The 12 Dodecatiad house frequencies (Hz, `GPUFrequencyResonator` parity).
pub const DODECATIAD_HOUSES: [(&str, f64); 12] = [
    ("aleph", 75.37),
    ("sigma", 150.74),
    ("axiom", 226.11),
    ("psi", 301.48),
    ("phi", 376.85),
    ("mu", 452.22),
    ("omega", 527.59),
    ("lambda", 602.96),
    ("gamma", 678.33),
    ("zeta", 753.70),
    ("kether", 829.07),
    ("malkuth", 904.44),
];

/// House → topological position (`GPUTopologicalMapper` parity).
fn house_topology(house: &str) -> &'static str {
    match house {
        "aleph" | "mu" | "kether" => "core",
        "sigma" | "omega" | "malkuth" => "periphery",
        "axiom" | "lambda" => "bridge",
        "psi" | "gamma" => "gateway",
        "phi" | "zeta" => "nexus",
        _ => "bridge",
    }
}

/// Quantum metrics computed from real measurement counts
/// (`calculate_quantum_metrics_gpu` parity).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantumMetrics {
    pub coherence: f64,
    pub entanglement: f64,
    pub norm: f64,
    pub max_amplitude: f64,
    pub mean_amplitude: f64,
    pub std_amplitude: f64,
}

/// Outcome of [`NativeQubitProcessor::encode_content_detailed`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantumEncodeOutcome {
    pub counts: BTreeMap<String, u64>,
    pub shots: usize,
    pub backend: BackendKind,
    pub effective_qubits: usize,
    /// Von Neumann entanglement entropy (bits) across the middle cut.
    pub von_neumann_entropy: f64,
    /// Trytes encoding the dominant measured bitstring.
    pub dominant_trytes: usize,
}

/// `QuantumThinkingStep` — real simulated thinking step
/// (`QuantumThinkingStepGPU` parity).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuantumThinkingStep {
    pub step_id: String,
    /// Real measurement counts (bitstring → hits).
    pub qubit_state: BTreeMap<String, u64>,
    /// 3, 7, 14, 21 or 28.
    pub superposition_level: u32,
    /// House → spectral amplitude.
    pub dodecatiad_resonance: BTreeMap<String, f64>,
    pub dominant_house: String,
    pub phi_contribution: f64,
    pub psi_quantum: f64,
    pub omega_ontology: f64,
    /// L1 coherence [0,1] (real measure).
    pub coherence: f64,
    /// Normalized Shannon entanglement degree [0,1].
    pub entanglement_degree: f64,
    /// Von Neumann entropy across the middle cut (bits).
    pub von_neumann_entropy: f64,
    pub decoherence_time: f64,
    pub processing_time_ms: f64,
    pub memory_used_mb: f64,
    pub topological_position: String,
    pub quantum_tunnel_target: Option<String>,
    pub timestamp: String,
    pub backend: BackendKind,
    pub step_type: String,
}

/// Native N-qubit processor — real quantum simulation, zero stubs.
///
/// - `n <= 12`: exact [`StatevectorSim`] (`2^n` amplitudes).
/// - `13..=54`: [`CircuitMps`] with a bond-dimension cap (default 16),
///   real two-site SVD updates, SWAP-ladder routing for long-range gates.
///
/// The encode circuit is the CPUQVM parity circuit:
/// `H` on every qubit → `RZ(q, byte[q % len]/255 · 2π)` → chained
/// `CNOT(q, q+1)` → projective measurement with a seeded RNG.
#[derive(Debug)]
pub struct NativeQubitProcessor {
    /// Nominal qubit count (profile value, e.g. 27 or 54).
    pub num_qubits: usize,
    /// Effective qubits actually simulated.
    pub effective_qubits: usize,
    pub backend_kind: BackendKind,
    pub max_bond: usize,
    seed: u64,
    step_counter: u64,
    /// Ring of processed thinking steps.
    pub thinking_history: VecDeque<QuantumThinkingStep>,
    /// Max retained thinking steps.
    pub max_thinking_history: usize,
}

impl NativeQubitProcessor {
    /// Deterministic-seeded processor for `num_qubits` (backend chosen by
    /// the `<=12` / `13..=54` split).
    pub fn new(num_qubits: usize) -> Self {
        Self::with_seed(num_qubits, 0x0DDECA710AD_u64.wrapping_add(num_qubits as u64), DEFAULT_MAX_BOND)
    }

    /// Full constructor — explicit seed and bond cap.
    pub fn with_seed(num_qubits: usize, seed: u64, max_bond: usize) -> Self {
        let effective = num_qubits.min(MAX_MPS_QUBITS);
        let backend_kind = if effective <= MAX_STATEVECTOR_QUBITS {
            BackendKind::Statevector
        } else {
            BackendKind::CircuitMps
        };
        Self {
            num_qubits,
            effective_qubits: effective,
            backend_kind,
            max_bond: max_bond.max(1),
            seed,
            step_counter: 0,
            thinking_history: VecDeque::new(),
            max_thinking_history: 128,
        }
    }

    /// Default shots for the active backend.
    pub fn default_shots(&self) -> usize {
        match self.backend_kind {
            BackendKind::Statevector => DEFAULT_STATEVECTOR_SHOTS,
            BackendKind::CircuitMps => DEFAULT_MPS_SHOTS,
        }
    }

    /// Build the canonical encode circuit gate list (shared by backends):
    /// H ∀q, RZ(content-byte angle) ∀q, chained CNOTs.
    fn encode_ops(n: usize, content: &str) -> Vec<EncodeOp> {
        let bytes = content.as_bytes();
        let mut ops = Vec::with_capacity(3 * n);
        for q in 0..n {
            ops.push(EncodeOp::H(q));
        }
        for q in 0..n {
            let byte_val = bytes.get(q % bytes.len().max(1)).copied().unwrap_or(0);
            let angle = (byte_val as f64 / 255.0) * 2.0 * std::f64::consts::PI;
            ops.push(EncodeOp::Rz(q, angle));
        }
        for q in 0..n.saturating_sub(1) {
            ops.push(EncodeOp::Cnot(q, q + 1));
        }
        ops
    }

    /// Encode `content` and measure `shots` times — deterministic for a
    /// fixed (seed, step index) pair: each call advances the RNG stream.
    pub fn encode_content(&mut self, content: &str, shots: usize) -> BTreeMap<String, u64> {
        self.encode_content_detailed(content, shots).counts
    }

    /// Full encode outcome: counts + middle-cut von Neumann entropy +
    /// Trit/Tryte dominant encoding.
    pub fn encode_content_detailed(
        &mut self,
        content: &str,
        shots: usize,
    ) -> QuantumEncodeOutcome {
        let n = self.effective_qubits;
        let ops = Self::encode_ops(n, content);
        // Deterministic per-step stream: seed XOR step counter.
        let stream_seed = self.seed ^ (self.step_counter.wrapping_mul(0x9E3779B97F4A7C15));
        let mut rng = StdRng::seed_from_u64(stream_seed);
        let (counts, entropy) = match self.backend_kind {
            BackendKind::Statevector => {
                let mut sim = StatevectorSim::new(n);
                for op in &ops {
                    op.apply_sv(&mut sim);
                }
                let counts = sim.measure(shots, &mut rng);
                let entropy = sim.von_neumann_entropy(n / 2);
                (counts, entropy)
            }
            BackendKind::CircuitMps => {
                let mut mps = CircuitMps::new(n, self.max_bond);
                for op in &ops {
                    op.apply_mps(&mut mps);
                }
                let counts = mps.measure(shots, &mut rng);
                let entropy = mps.bond_entropy(n / 2);
                (counts, entropy)
            }
        };
        self.step_counter += 1;
        let dominant_trytes = counts
            .iter()
            .max_by_key(|(_, c)| *c)
            .map(|(bs, _)| bitstring_to_trytes(bs).len())
            .unwrap_or(0);
        QuantumEncodeOutcome {
            counts,
            shots,
            backend: self.backend_kind,
            effective_qubits: n,
            von_neumann_entropy: entropy,
            dominant_trytes,
        }
    }

    /// L1 coherence `[0,1]`: `2·Σ|p_i − p_uniform|` normalized
    /// (`calculate_coherence_gpu` parity).
    pub fn calculate_coherence(counts: &BTreeMap<String, u64>) -> f64 {
        if counts.is_empty() {
            return 0.0;
        }
        let total: u64 = counts.values().sum();
        if total == 0 {
            return 0.0;
        }
        let n = counts.len();
        if n <= 1 {
            return 0.0;
        }
        let p_uniform = 1.0 / n as f64;
        let l1: f64 = counts
            .values()
            .map(|&c| (c as f64 / total as f64 - p_uniform).abs())
            .sum();
        let max_l1 = 2.0 * (1.0 - p_uniform);
        if max_l1 > 0.0 {
            (l1 / max_l1).min(1.0)
        } else {
            0.0
        }
    }

    /// Normalized Shannon entanglement degree `[0,1]` of the count
    /// distribution (`calculate_entanglement_gpu` parity).
    pub fn calculate_entanglement(counts: &BTreeMap<String, u64>) -> f64 {
        if counts.is_empty() {
            return 0.0;
        }
        let total: u64 = counts.values().sum();
        if total == 0 {
            return 0.0;
        }
        let mut entropy = 0.0;
        for &c in counts.values() {
            let p = c as f64 / total as f64;
            if p > 0.0 {
                entropy -= p * p.log2();
            }
        }
        let max_entropy = if counts.len() > 1 {
            (counts.len() as f64).log2()
        } else {
            1.0
        };
        if max_entropy > 0.0 {
            entropy / max_entropy
        } else {
            0.0
        }
    }

    /// Full metric set from counts (`calculate_quantum_metrics_gpu` parity).
    pub fn calculate_quantum_metrics(counts: &BTreeMap<String, u64>) -> QuantumMetrics {
        if counts.is_empty() {
            return QuantumMetrics {
                coherence: 0.0,
                entanglement: 0.0,
                norm: 0.0,
                max_amplitude: 0.0,
                mean_amplitude: 0.0,
                std_amplitude: 0.0,
            };
        }
        let total: u64 = counts.values().sum();
        let probs: Vec<f64> = counts
            .values()
            .map(|&c| c as f64 / total.max(1) as f64)
            .collect();
        let norm = probs.iter().map(|p| p * p).sum::<f64>().sqrt();
        let mean = probs.iter().sum::<f64>() / probs.len().max(1) as f64;
        let std = (probs
            .iter()
            .map(|p| (p - mean).powi(2))
            .sum::<f64>()
            / probs.len().max(1) as f64)
            .sqrt();
        QuantumMetrics {
            coherence: Self::calculate_coherence(counts),
            entanglement: Self::calculate_entanglement(counts),
            norm,
            max_amplitude: probs.iter().cloned().fold(0.0, f64::max),
            mean_amplitude: mean,
            std_amplitude: std,
        }
    }

    /// 12-house Dodecatiad resonance — DFT of the real probability vector
    /// (sorted bitstring order), amplitude at the bin nearest
    /// `freq_house/10000` cycles/sample (`calculate_resonance_gpu` parity).
    pub fn dodecatiad_resonance(counts: &BTreeMap<String, u64>) -> BTreeMap<String, f64> {
        let mut resonance = BTreeMap::new();
        if counts.is_empty() {
            for (house, _) in DODECATIAD_HOUSES {
                resonance.insert(house.to_string(), 0.0);
            }
            return resonance;
        }
        let total: u64 = counts.values().sum();
        // Deterministic order: BTreeMap iterates sorted bitstrings.
        let probs: Vec<f64> = counts
            .values()
            .map(|&c| c as f64 / total.max(1) as f64)
            .collect();
        let m = probs.len();
        // X[k] = Σ_j p_j e^{-2πi k j / m}
        let dft_mag = |k: usize| -> f64 {
            let mut re = 0.0;
            let mut im = 0.0;
            for (j, p) in probs.iter().enumerate() {
                let ang = -2.0 * std::f64::consts::PI * (k as f64) * (j as f64) / (m as f64);
                re += p * ang.cos();
                im += p * ang.sin();
            }
            (re * re + im * im).sqrt()
        };
        for (house, freq) in DODECATIAD_HOUSES {
            let target = freq / 10000.0;
            let mut best_bin = 0usize;
            let mut best_diff = f64::INFINITY;
            for k in 0..m {
                let f = if k <= m / 2 {
                    k as f64 / m as f64
                } else {
                    (k as f64 - m as f64) / m as f64
                };
                let diff = (f - target).abs();
                if diff < best_diff {
                    best_diff = diff;
                    best_bin = k;
                }
            }
            resonance.insert(house.to_string(), dft_mag(best_bin));
        }
        resonance
    }

    /// Dominant house (`get_dominant_house_gpu` parity).
    pub fn dominant_house(resonance: &BTreeMap<String, f64>) -> String {
        resonance
            .iter()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(h, _)| h.clone())
            .unwrap_or_else(|| "aleph".to_string())
    }

    /// Topological position from the dominant house.
    pub fn map_to_topology(resonance: &BTreeMap<String, f64>) -> String {
        if resonance.is_empty() {
            return "bridge".to_string();
        }
        house_topology(&Self::dominant_house(resonance)).to_string()
    }

    /// Structural superposition level: 28/21/14/7/3 by total resonance.
    pub fn superposition_level(resonance: &BTreeMap<String, f64>) -> u32 {
        let total: f64 = resonance.values().sum();
        if total > 10.0 {
            28
        } else if total > 7.0 {
            21
        } else if total > 5.0 {
            14
        } else if total > 3.0 {
            7
        } else {
            3
        }
    }

    /// Full thinking step (`process_thinking_step_gpu` parity):
    /// encode → resonance → dominant house → metrics → Φ/Ψ/Ω → step record.
    pub fn process_thinking_step(
        &mut self,
        content: &str,
        step_type: &str,
    ) -> QuantumThinkingStep {
        let started = std::time::Instant::now();
        let shots = self.default_shots();
        let outcome = self.encode_content_detailed(content, shots);
        let counts = outcome.counts;
        let resonance = Self::dodecatiad_resonance(&counts);
        let dominant_house = Self::dominant_house(&resonance);
        let metrics = Self::calculate_quantum_metrics(&counts);

        let phi_contribution = metrics.coherence * metrics.norm * resonance.len() as f64;
        let psi_quantum = metrics.entanglement
            * metrics.coherence
            * resonance.get(&dominant_house).copied().unwrap_or(0.0);
        let mean_res: f64 =
            resonance.values().sum::<f64>() / resonance.len().max(1) as f64;
        let omega_ontology = metrics.coherence * 54f64.log2() * mean_res;
        let topological_position = Self::map_to_topology(&resonance);
        let superposition_level = Self::superposition_level(&resonance);
        let processing_time_ms = started.elapsed().as_secs_f64() * 1000.0;

        self.step_counter += 1;
        let step_id = format!(
            "qts-{:016x}-{:04}",
            content_hash(content, self.step_counter),
            self.step_counter
        );

        let step = QuantumThinkingStep {
            step_id,
            qubit_state: counts,
            superposition_level,
            dodecatiad_resonance: resonance,
            dominant_house,
            phi_contribution,
            psi_quantum,
            omega_ontology,
            coherence: metrics.coherence,
            entanglement_degree: metrics.entanglement,
            von_neumann_entropy: outcome.von_neumann_entropy,
            decoherence_time: 1.0 / (metrics.coherence + 0.001),
            processing_time_ms,
            memory_used_mb: 0.0,
            topological_position,
            quantum_tunnel_target: None,
            timestamp: crate::multilattice::iso_utc_from_unix(
                crate::thermal::unix_time_seconds(),
            ),
            backend: self.backend_kind,
            step_type: step_type.to_string(),
        };

        if self.thinking_history.len() >= self.max_thinking_history {
            self.thinking_history.pop_front();
        }
        self.thinking_history.push_back(step.clone());
        step
    }

    /// Tensor-network simulation utility (`simulate_tensor_network` parity):
    /// `ghz` (H + CX cascade), `rsi` (Ry ramp + neighbour CX), `random`
    /// (seeded Ry/CX). Always available — the MPS backend is pure Rust.
    pub fn simulate_tensor_network(
        &mut self,
        n_qubits: usize,
        circuit_type: &str,
        max_bond: usize,
        shots: usize,
    ) -> TnSimResult {
        let started = std::time::Instant::now();
        let n = n_qubits.clamp(1, MAX_MPS_QUBITS);
        let mut mps = CircuitMps::new(n, max_bond.max(1));
        let mut rng = StdRng::seed_from_u64(self.seed ^ 0x5EED);
        match circuit_type {
            "ghz" => {
                mps.h(0);
                for i in 0..n.saturating_sub(1) {
                    mps.cnot(i, i + 1);
                }
            }
            "random" => {
                for i in 0..n {
                    mps.ry(i, rng.gen::<f64>() * std::f64::consts::PI);
                }
                for _ in 0..n {
                    let a = rng.gen_range(0..n);
                    let mut b = rng.gen_range(0..n);
                    if b == a {
                        b = (a + 1) % n;
                    }
                    mps.cnot(a, b);
                }
            }
            _ => {
                // "rsi" — Ry ramp + nearest-neighbour CX
                for i in 0..n {
                    mps.ry(i, 0.5 + 0.1 * i as f64);
                }
                for i in 0..n.saturating_sub(1) {
                    mps.cnot(i, i + 1);
                }
            }
        }
        let counts = mps.measure(shots, &mut rng);
        TnSimResult {
            available: true,
            method: "circuit_mps".to_string(),
            circuit_type: circuit_type.to_string(),
            n_qubits: n,
            max_bond,
            shots,
            unique_outcomes: counts.len(),
            counts,
            max_bond_dim_observed: mps.max_bond_dim_observed(),
            gate_count: mps.gate_count(),
            time_ms: started.elapsed().as_secs_f64() * 1000.0,
        }
    }

    /// Aggregate thinking summary (`get_thinking_summary_gpu` parity).
    pub fn thinking_summary(&self) -> serde_json::Value {
        if self.thinking_history.is_empty() {
            return serde_json::json!({"error": "Nenhum passo de pensamento registrado"});
        }
        let mut house_counts: BTreeMap<String, u64> = BTreeMap::new();
        for s in &self.thinking_history {
            *house_counts.entry(s.dominant_house.clone()).or_insert(0) += 1;
        }
        let most_frequent = house_counts
            .iter()
            .max_by_key(|(_, c)| *c)
            .map(|(h, _)| h.clone())
            .unwrap_or_default();
        let n = self.thinking_history.len() as f64;
        let avg_phi =
            self.thinking_history.iter().map(|s| s.phi_contribution).sum::<f64>() / n;
        let avg_psi =
            self.thinking_history.iter().map(|s| s.psi_quantum).sum::<f64>() / n;
        serde_json::json!({
            "total_steps": self.thinking_history.len(),
            "most_frequent_house": most_frequent,
            "house_distribution": house_counts,
            "avg_phi_contribution": avg_phi,
            "avg_psi_quantum": avg_psi,
            "backend": self.backend_kind,
            "effective_qubits": self.effective_qubits,
        })
    }
}

/// Circuit op shared by both backends (encode circuit).
#[derive(Debug, Clone, Copy)]
enum EncodeOp {
    H(usize),
    Rz(usize, f64),
    Cnot(usize, usize),
}

impl EncodeOp {
    fn apply_sv(&self, sim: &mut StatevectorSim) {
        match *self {
            Self::H(q) => sim.h(q),
            Self::Rz(q, a) => sim.rz(q, a),
            Self::Cnot(c, t) => sim.cnot(c, t),
        }
    }
    fn apply_mps(&self, mps: &mut CircuitMps) {
        match *self {
            Self::H(q) => mps.h(q),
            Self::Rz(q, a) => mps.rz(q, a),
            Self::Cnot(c, t) => mps.cnot(c, t),
        }
    }
}

/// Result of [`NativeQubitProcessor::simulate_tensor_network`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TnSimResult {
    pub available: bool,
    pub method: String,
    pub circuit_type: String,
    pub n_qubits: usize,
    pub max_bond: usize,
    pub shots: usize,
    pub unique_outcomes: usize,
    pub counts: BTreeMap<String, u64>,
    pub max_bond_dim_observed: usize,
    pub gate_count: usize,
    pub time_ms: f64,
}

/// Deterministic non-cryptographic content hash (FNV-1a 64) for step IDs.
fn content_hash(content: &str, step_index: u64) -> u64 {
    let mut h = 0xcbf29ce484222325u64 ^ step_index.wrapping_mul(0x100000001b3);
    for b in content.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn counts_of(pairs: &[(&str, u64)]) -> BTreeMap<String, u64> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    // ---- runtime policy ----

    #[test]
    fn test_resolve_builtin_profiles() {
        let root = std::env::temp_dir().join(format!("qprof_{}", std::process::id()));
        let s = resolve_quantum_profile_at(&root, "sovereign_27q", 1, 1, 1);
        assert_eq!(s.structural_qubits, 27);
        assert_eq!(s.allocated_qubits, 27);
        assert_eq!(s.cpu_qubits, 27);
        assert_eq!(s.policy_source, PolicySource::Builtin);
        let b = resolve_quantum_profile_at(&root, "bridge_54q", 1, 1, 1);
        assert_eq!(b.structural_qubits, 54);
        assert_eq!(b.allocated_qubits, 8);
        assert_eq!(b.cpu_qubits, 10);
        assert_eq!(b.policy_source, PolicySource::Builtin);
        // base_27q alias
        let a = resolve_quantum_profile_at(&root, "base_27q", 1, 1, 1);
        assert_eq!(a.structural_qubits, 27);
        // unknown → fallback args
        let u = resolve_quantum_profile_at(&root, "unknown_7q", 7, 3, 2);
        assert_eq!(u.structural_qubits, 7);
        assert_eq!(u.allocated_qubits, 3);
        assert_eq!(u.cpu_qubits, 2);
        assert_eq!(u.policy_source, PolicySource::Fallback);
    }

    #[test]
    fn test_resolve_policy_from_file() {
        let root = std::env::temp_dir().join(format!("qprof_file_{}", std::process::id()));
        let dir = root.join("runtime_config");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("quantum_runtime_policy.json"),
            serde_json::json!({
                "version": 1,
                "profiles": {
                    "sovereign_27q": {"structural_qubits": 27, "allocated_qubits": 12, "cpu_qubits": 9}
                }
            })
            .to_string(),
        )
        .unwrap();
        let p = resolve_quantum_profile_at(&root, "sovereign_27q", 1, 1, 1);
        assert_eq!(p.policy_source, PolicySource::RuntimeConfig);
        assert_eq!(p.allocated_qubits, 12);
        assert_eq!(p.cpu_qubits, 9);
        let _ = std::fs::remove_dir_all(&root);
    }

    // ---- projections + mesh ----

    #[test]
    fn test_projection_for_qubits() {
        let p27 = projection_for_qubits(27);
        assert_eq!(p27.projection_family, ProjectionFamily::PowerOfTwoQudit);
        assert_eq!(p27.qudit_dimensions, vec![512, 512, 512]);
        assert_eq!(p27.label, "3x512");
        let p54 = projection_for_qubits(54);
        assert_eq!(p54.qudit_dimensions, vec![512; 6]);
        assert_eq!(p54.label, "6x512");
        let p12 = projection_for_qubits(12);
        assert_eq!(p12.projection_family, ProjectionFamily::QutritStack);
        assert_eq!(p12.qudit_dimensions, vec![3; 4]);
        let p8 = projection_for_qubits(8);
        assert_eq!(p8.projection_family, ProjectionFamily::BinaryFallback);
        assert_eq!(p8.qudit_dimensions, vec![2; 8]);
    }

    #[test]
    fn test_nonbinary_projections() {
        let q27 = qutrit_stack_projection(27);
        assert_eq!(q27.qudit_dimensions, vec![3; 9]);
        let q54 = qutrit_stack_projection(54);
        assert_eq!(q54.qudit_dimensions, vec![3; 18]);
        let p27 = power_of_two_qudit_projection(27);
        assert_eq!(p27.qudit_dimensions, vec![512; 3]);
        let p54 = power_of_two_qudit_projection(54);
        assert_eq!(p54.qudit_dimensions, vec![512; 6]);
    }

    #[test]
    fn test_build_internal_quantum_mesh() {
        let mesh = build_internal_quantum_mesh(
            "bridge_54q",
            54,
            8,
            "bridge",
            "sovereign_daemon_54",
        );
        assert!(mesh.internal_only);
        assert_eq!(mesh.mesh_scope, "sovereign_internal_quantum_mesh");
        assert_eq!(mesh.septenary_control.rsi_levels, 3);
        assert_eq!(mesh.septenary_control.thermo_levels, 4);
        assert_eq!(mesh.septenary_control.mode, "septenary_3plus4");
        assert_eq!(mesh.bell_nonlocality.chsh_violation, 2.4);
        assert_eq!(mesh.bell_nonlocality.classical_limit, 2.0);
        assert_eq!(mesh.entanglement.concurrence, 0.9982);
        assert_eq!(mesh.transport.telecom_lambda_nm, 1310.0);
        assert_eq!(mesh.cn_septenary.basis, "3+4");
        assert_eq!(mesh.structural_projection.qudit_dimensions, vec![512; 6]);
        // allocated=8 → binary fallback
        assert_eq!(
            mesh.allocated_projection.projection_family,
            ProjectionFamily::BinaryFallback
        );
        assert_eq!(mesh.nonbinary_projections.qutrit_stack.qudit_dimensions, vec![3; 18]);
        assert_eq!(mesh.nonbinary_projections.power_of_two_qudit.qudit_dimensions, vec![512; 6]);
        assert_eq!(mesh.nonbinary_encoding.trits_per_tryte, 6);
        assert_eq!(mesh.nonbinary_encoding.tryte_states, 729);
    }

    // ---- Trit/Tryte encoding ----

    #[test]
    fn test_trit_tryte_encoding() {
        let trits = bitstring_to_trits("0110");
        assert_eq!(trits, vec![Trit::Neg, Trit::Pos, Trit::Pos, Trit::Neg]);
        let trytes = trits_to_trytes(&trits);
        assert_eq!(trytes.len(), 1);
        let back = trytes[0].to_trits();
        assert_eq!(&back[..4], &trits[..]);
        assert_eq!(back[4], Trit::Zero);
        assert_eq!(back[5], Trit::Zero);
        // 27 trits → 5 trytes (27/6 = 4.5 → 5)
        let t27 = bitstring_to_trytes(&"01".repeat(14)[..27]);
        assert_eq!(t27.len(), 5);
        let counts = counts_of(&[("010", 5), ("111", 50)]);
        let dom = dominant_trits(&counts);
        assert_eq!(dom, vec![Trit::Pos, Trit::Pos, Trit::Pos]);
    }

    // ---- pulsatile allocator ----

    fn alloc() -> PulsatileQuantumAllocator {
        PulsatileQuantumAllocator::new(54, 8)
    }

    #[test]
    fn test_allocator_thermal_guard_max() {
        let d = alloc().evaluate(0.9, 0.9, 0.9, 90.0, 40.0, 20, 5);
        assert_eq!(d.thermo_level, 4);
        assert_eq!(d.desired_allocated_qubits, 11); // max(base=8, 20-9)
        assert_eq!(d.reason, "thermal_guard_max");
        assert_eq!(d.allocation_mode, "pulsatile_contraction");
    }

    #[test]
    fn test_allocator_thermal_guard_high() {
        let d = alloc().evaluate(0.9, 0.9, 0.9, 75.0, 40.0, 20, 5);
        assert_eq!(d.thermo_level, 3);
        assert_eq!(d.desired_allocated_qubits, 17);
        assert_eq!(d.reason, "thermal_guard_high");
    }

    #[test]
    fn test_allocator_nonlocal_peak_expansion() {
        // RSI3 + thermo1 → expand to ≥27 or base+9
        let d = alloc().evaluate(0.9, 0.9, 0.9, 40.0, 40.0, 8, 5);
        assert_eq!(d.rsi_level, 3);
        assert_eq!(d.thermo_level, 1);
        assert_eq!(d.desired_allocated_qubits, 27);
        assert_eq!(d.reason, "nonlocal_peak_expansion");
        assert_eq!(d.allocation_mode, "pulsatile_expansion");
    }

    #[test]
    fn test_allocator_high_demand_tempered() {
        let d = alloc().evaluate(0.9, 0.9, 0.9, 60.0, 40.0, 8, 5);
        assert_eq!(d.rsi_level, 3);
        assert_eq!(d.thermo_level, 2);
        assert_eq!(d.desired_allocated_qubits, 14); // base 8 + 6
        assert_eq!(d.reason, "high_demand_tempered");
    }

    #[test]
    fn test_allocator_mid_demand_stabilization() {
        let d = alloc().evaluate(0.5, 0.5, 0.5, 40.0, 40.0, 8, 5);
        assert_eq!(d.rsi_level, 2);
        assert_eq!(d.thermo_level, 1);
        assert_eq!(d.desired_allocated_qubits, 11); // base 8 + 3
        assert_eq!(d.reason, "mid_demand_stabilization");
        assert_eq!(d.allocation_mode, "pulsatile_stabilization");
    }

    #[test]
    fn test_allocator_septenary_recalibration() {
        // RSI1 + thermo1 + cycle%21==0 → contract by 3
        let d = alloc().evaluate(0.1, 0.1, 0.1, 40.0, 40.0, 20, 21);
        assert_eq!(d.rsi_level, 1);
        assert_eq!(d.desired_allocated_qubits, 17);
        assert_eq!(d.reason, "septenary_macro_recalibration");
        assert_eq!(d.allocation_mode, "pulsatile_recalibration");
        // non-multiple of 21 → steady state
        let d2 = alloc().evaluate(0.1, 0.1, 0.1, 40.0, 40.0, 20, 22);
        assert_eq!(d2.reason, "steady_state");
        assert_eq!(d2.desired_allocated_qubits, 20);
    }

    #[test]
    fn test_allocator_observation_and_architecture() {
        let d = alloc().evaluate(0.5, 0.6, 0.7, 50.0, 45.0, 10, 3);
        let obs = d.quantum_architecture.allocator_observation.unwrap();
        assert_eq!(obs.cycle_count, 3);
        assert_eq!(obs.cpu_temp_c, 50.0);
        let expected = 0.5 * 0.45 + 0.6 * 0.35 + 0.7 * 0.20;
        assert!((d.allocation_pressure - expected).abs() < 1e-6);
        assert!(d.quantum_architecture.internal_only);
    }

    #[test]
    fn test_allocator_headroom_gates_expansion() {
        // Saturated soma (headroom 0.05): RSI3+thermo1 would expand 20→27,
        // but the free-core channel refuses expansion and contracts.
        let d = alloc().evaluate_with_headroom(0.9, 0.9, 0.9, 40.0, 40.0, 20, 5, 0.05);
        assert!(d.desired_allocated_qubits < 20);
        assert!(d.reason.starts_with("cpu_saturation_headroom_"));
        assert_eq!(d.allocation_mode, "pulsatile_contraction");

        // Ample headroom leaves the exact-port decision untouched.
        let d2 = alloc().evaluate_with_headroom(0.9, 0.9, 0.9, 40.0, 40.0, 20, 5, 0.5);
        assert_eq!(d2.desired_allocated_qubits, 27);
        assert_eq!(d2.reason, "nonlocal_peak_expansion");
    }

    // ---- statevector simulator ----

    #[test]
    fn test_statevector_hadamard() {
        let mut sim = StatevectorSim::new(1);
        sim.h(0);
        let p = sim.probabilities();
        assert!((p[0] - 0.5).abs() < 1e-9);
        assert!((p[1] - 0.5).abs() < 1e-9);
        assert!((sim.norm() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_statevector_bell_state() {
        let mut sim = StatevectorSim::new(2);
        sim.h(0);
        sim.cnot(0, 1);
        let p = sim.probabilities();
        assert!((p[0b00] - 0.5).abs() < 1e-9);
        assert!((p[0b11] - 0.5).abs() < 1e-9);
        assert!(p[0b01] < 1e-9);
        assert!(p[0b10] < 1e-9);
        // Bell state → 1 ebit of entanglement across the middle cut
        let s = sim.von_neumann_entropy(1);
        assert!((s - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_statevector_rotations() {
        let mut sim = StatevectorSim::new(1);
        sim.rx(0, std::f64::consts::PI);
        let p = sim.probabilities();
        assert!((p[1] - 1.0).abs() < 1e-9);
        let mut sim = StatevectorSim::new(1);
        sim.ry(0, std::f64::consts::PI);
        let p = sim.probabilities();
        assert!((p[1] - 1.0).abs() < 1e-9);
        // RZ is a phase gate — populations unchanged
        let mut sim = StatevectorSim::new(1);
        sim.h(0);
        sim.rz(0, std::f64::consts::PI / 3.0);
        let p = sim.probabilities();
        assert!((p[0] - 0.5).abs() < 1e-9);
        assert!((p[1] - 0.5).abs() < 1e-9);
    }

    #[test]
    fn test_statevector_crz() {
        // CRZ(control=0, target=1): target rotates only when control=1
        let mut sim = StatevectorSim::new(2);
        sim.h(0);
        sim.h(1);
        sim.crz(0, 1, std::f64::consts::PI);
        assert!((sim.norm() - 1.0).abs() < 1e-9);
        // probabilities still uniform — CRZ only changes phases
        for p in sim.probabilities() {
            assert!((p - 0.25).abs() < 1e-9);
        }
    }

    #[test]
    fn test_statevector_measure_deterministic() {
        let mut sim = StatevectorSim::new(3);
        sim.h(0);
        sim.cnot(0, 1);
        sim.cnot(1, 2);
        // Fixed seeds are intentional here: this test compares two RNG streams for
        // determinism, not for cryptographic unpredictability.
        let mut r1 = StdRng::seed_from_u64(42);
        let mut r2 = StdRng::seed_from_u64(42);
        let c1 = sim.measure(256, &mut r1);
        let c2 = sim.measure(256, &mut r2);
        assert_eq!(c1, c2);
        // GHZ(3): only "000" and "111"
        assert_eq!(c1.len(), 2);
        assert!(c1.contains_key("000"));
        assert!(c1.contains_key("111"));
    }

    // ---- CircuitMps ----

    #[test]
    fn test_mps_ghz() {
        let mut mps = CircuitMps::new(13, 8);
        mps.h(0);
        for i in 0..12 {
            mps.cnot(i, i + 1);
        }
        assert!((mps.norm() - 1.0).abs() < 1e-6);
        let s = mps.bond_entropy(6);
        assert!((s - 1.0).abs() < 1e-6);
        let mut rng = StdRng::seed_from_u64(7);
        let counts = mps.measure(64, &mut rng);
        assert_eq!(counts.len(), 2);
        assert!(counts.contains_key(&"0".repeat(13)));
        assert!(counts.contains_key(&"1".repeat(13)));
    }

    #[test]
    fn test_mps_nonadjacent_cnot() {
        // CNOT(0, 5) via swap ladder — control 0, target 5, on |100000⟩+...
        let mut mps = CircuitMps::new(6, 8);
        mps.apply_1q(&gate_x(), 0); // q0 = 1
        mps.cnot(0, 5);
        let mut rng = StdRng::seed_from_u64(1);
        let counts = mps.measure(16, &mut rng);
        assert_eq!(counts.len(), 1);
        // q0=1 and q5=1, rest 0
        assert!(counts.contains_key("100001"));
    }

    #[test]
    fn test_mps_vs_statevector_bell() {
        // Cross-validate MPS against exact statevector on a 4-qubit circuit.
        let mut mps = CircuitMps::new(4, 8);
        let mut sv = StatevectorSim::new(4);
        for q in 0..4 {
            mps.h(q);
            sv.h(q);
        }
        for q in 0..3 {
            mps.crz(q, q + 1, 0.7);
            sv.crz(q, q + 1, 0.7);
        }
        for q in 0..3 {
            mps.cnot(q, q + 1);
            sv.cnot(q, q + 1);
        }
        // Compare full probability distributions via single-shot marginals:
        // entropy at the middle cut must match the exact statevector.
        let s_sv = sv.von_neumann_entropy(2);
        let s_mps = mps.bond_entropy(2);
        assert!((s_sv - s_mps).abs() < 1e-6);
        assert!((mps.norm() - 1.0).abs() < 1e-6);
    }

    // ---- processor ----

    #[test]
    fn test_processor_backend_split() {
        let p12 = NativeQubitProcessor::new(12);
        assert_eq!(p12.backend_kind, BackendKind::Statevector);
        assert_eq!(p12.effective_qubits, 12);
        let p27 = NativeQubitProcessor::new(27);
        assert_eq!(p27.backend_kind, BackendKind::CircuitMps);
        assert_eq!(p27.effective_qubits, 27);
        let p54 = NativeQubitProcessor::new(54);
        assert_eq!(p54.backend_kind, BackendKind::CircuitMps);
        let p90 = NativeQubitProcessor::new(90);
        assert_eq!(p90.effective_qubits, 54);
    }

    #[test]
    fn test_encode_content_deterministic() {
        let mut p = NativeQubitProcessor::new(8);
        let a = p.encode_content("sovereign", 256);
        let mut p2 = NativeQubitProcessor::new(8);
        let b = p2.encode_content("sovereign", 256);
        // Same seed + same call index → identical counts
        assert_eq!(a, b);
        // Non-empty and sums to shots
        assert_eq!(a.values().sum::<u64>(), 256);
    }

    #[test]
    fn test_encode_content_detailed() {
        let mut p = NativeQubitProcessor::with_seed(6, 99, 8);
        let out = p.encode_content_detailed("aleph", 128);
        assert_eq!(out.backend, BackendKind::Statevector);
        assert_eq!(out.effective_qubits, 6);
        assert!(out.von_neumann_entropy >= 0.0);
        assert!(out.dominant_trytes >= 1);
    }

    #[test]
    fn test_metrics_from_counts() {
        // Single outcome → coherence 0 (n<=1), entanglement 0
        let one = counts_of(&[("00", 100)]);
        assert_eq!(NativeQubitProcessor::calculate_coherence(&one), 0.0);
        assert_eq!(NativeQubitProcessor::calculate_entanglement(&one), 0.0);
        // Uniform 4-outcome → coherence 0 (== uniform), entanglement 1
        let uni = counts_of(&[("00", 25), ("01", 25), ("10", 25), ("11", 25)]);
        assert_eq!(NativeQubitProcessor::calculate_coherence(&uni), 0.0);
        assert!((NativeQubitProcessor::calculate_entanglement(&uni) - 1.0).abs() < 1e-9);
        // Concentrated → high coherence, low entanglement
        let conc = counts_of(&[("00", 95), ("01", 3), ("10", 1), ("11", 1)]);
        assert!(NativeQubitProcessor::calculate_coherence(&conc) > 0.8);
        assert!(NativeQubitProcessor::calculate_entanglement(&conc) < 0.3);
        let m = NativeQubitProcessor::calculate_quantum_metrics(&uni);
        assert!((m.norm - 0.5).abs() < 1e-9);
        assert!((m.mean_amplitude - 0.25).abs() < 1e-9);
    }

    #[test]
    fn test_dodecatiad_resonance() {
        let counts = counts_of(&[("000", 40), ("011", 30), ("101", 20), ("111", 10)]);
        let res = NativeQubitProcessor::dodecatiad_resonance(&counts);
        assert_eq!(res.len(), 12);
        for (house, _) in DODECATIAD_HOUSES {
            assert!(res.contains_key(house));
        }
        let dom = NativeQubitProcessor::dominant_house(&res);
        assert!(res.contains_key(&dom));
        let topo = NativeQubitProcessor::map_to_topology(&res);
        assert!(["core", "periphery", "bridge", "gateway", "nexus"].contains(&topo.as_str()));
        let lvl = NativeQubitProcessor::superposition_level(&res);
        assert!([3, 7, 14, 21, 28].contains(&lvl));
        // Empty → all zeros
        let empty = NativeQubitProcessor::dodecatiad_resonance(&BTreeMap::new());
        assert_eq!(empty.len(), 12);
        assert!(empty.values().all(|v| *v == 0.0));
    }

    #[test]
    fn test_process_thinking_step() {
        let mut p = NativeQubitProcessor::with_seed(6, 7, 8);
        let step = p.process_thinking_step("homeostase do soma", "thought");
        assert!(!step.step_id.is_empty());
        assert_eq!(step.qubit_state.values().sum::<u64>(), 1024);
        assert_eq!(step.dodecatiad_resonance.len(), 12);
        assert!(step.coherence >= 0.0 && step.coherence <= 1.0);
        assert!(step.entanglement_degree >= 0.0 && step.entanglement_degree <= 1.0);
        assert!(step.phi_contribution >= 0.0);
        assert!(step.decoherence_time > 0.0);
        assert_eq!(p.thinking_history.len(), 1);
        let summary = p.thinking_summary();
        assert_eq!(summary["total_steps"], 1);
    }

    #[test]
    fn test_process_thinking_step_mps() {
        let mut p = NativeQubitProcessor::with_seed(27, 3, 8);
        let step = p.process_thinking_step("malha soberana 27q", "cognition");
        assert_eq!(step.backend, BackendKind::CircuitMps);
        assert_eq!(step.qubit_state.values().sum::<u64>(), DEFAULT_MPS_SHOTS as u64);
        assert!(step.von_neumann_entropy >= 0.0);
        // All bitstrings must be 27 chars long
        assert!(step.qubit_state.keys().all(|k| k.len() == 27));
    }

    #[test]
    fn test_simulate_tensor_network() {
        let mut p = NativeQubitProcessor::with_seed(27, 5, 8);
        let ghz = p.simulate_tensor_network(20, "ghz", 8, 32);
        assert!(ghz.available);
        assert_eq!(ghz.method, "circuit_mps");
        // GHZ → exactly 2 outcomes
        assert_eq!(ghz.unique_outcomes, 2);
        let rsi = p.simulate_tensor_network(16, "rsi", 8, 16);
        assert!(rsi.available);
        assert!(rsi.unique_outcomes >= 1);
        assert!(rsi.gate_count > 0);
    }
}

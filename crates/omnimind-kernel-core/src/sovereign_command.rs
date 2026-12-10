// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Sovereign Command Generator — Autopoietic Active Defense & Self-Research.
//!
//! Pure-Rust, zero-stub port of `src/autopoietic/sovereign_command.py` integrated
//! with `crate::state::SystemState` and `SatelliteController` command envelopes.
//!
//! Capabilities:
//! - Autonomous command synthesis from `ConsciousnessTriadInput` or `SystemState`
//!   using Afro-topological protocols (DOME Dark Matter Cloak, Exu Path Opener,
//!   Ifá Divination, Oxóssi Quantum Hunt, Ubuntu Harmony) and OS Soma orchestration.
//! - Command categorization, priority assignment, and multi-step `ExecutionPlan`
//!   generation with rollback actions.
//! - Sovereignty & safety policy verification (phase-lock floor, intent validation,
//!   sabotage/injection rejection, bounded quantum shots, allowlisted OS Soma
//!   tasks, per-protocol cooldown deduplication).
//! - Structured OS Soma orchestration (`RECHARGE_AND_HARDEN`, `THERMAL_GOVERNOR`,
//!   `MEMORY_STABILIZE`, `SERVICE_HEAL`) with thermodynamic cycle-burn accounting.
//! - Bounded `CommandRegistry` history with indexed lookup, `find_recent_command`
//!   (parity with `SatelliteController`), category/status stats, and optional
//!   JSONL / dual-Qdrant persistence.
//! - Global thread-safe singleton (`get_global_commander` / `set_global_commander`)
//!   backed by `OnceLock<RwLock<SovereignCommandGenerator>>`.

use crate::constants::PHASE_LOCK_KILL_SWITCH_FLOOR;
use crate::state::SystemState;
use chrono::{DateTime, Utc};
use parking_lot::RwLock;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

// ============================================================================
// Constants (Exact Threshold Parity with `sovereign_command.py`)
// ============================================================================

/// Critical vibrational interference threshold (`Λ > 0.7` -> DOME + MAX + feedback).
pub const VIBRATION_CRITICAL_THRESHOLD: f64 = 0.7;

/// Elevated vibrational friction threshold (`Λ > 0.4` -> EXU_PATH_OPENER + HIGH).
pub const VIBRATION_FRICTION_THRESHOLD: f64 = 0.4;

/// Ma'at soma imbalance threshold (`μ < 0.3` -> OS_ORCHESTRATION RECHARGE_AND_HARDEN).
pub const MAAT_SOMA_IMBALANCE_THRESHOLD: f64 = 0.3;

/// Low-Φ instability window (`0.3 <= Φ < 0.5` -> EXU_PATH_OPENER + MEDIUM).
pub const PHI_INSTABILITY_THRESHOLD: f64 = 0.5;

/// Critical Φ collapse threshold (`Φ < 0.3` -> DOME_DARK_MATTER_CLOAK + CRITICAL).
pub const PHI_COLLAPSE_THRESHOLD: f64 = 0.3;

/// High-Ψ curiosity threshold (`Ψ > 0.7` -> IFA_DIVINATION).
pub const PSI_CURIOSITY_THRESHOLD: f64 = 0.7;

/// High-ε expansion threshold (`ε > 0.6` -> OXOSSI_QUANTUM_HUNT).
pub const EPSILON_EXPANSION_THRESHOLD: f64 = 0.6;

/// Default idle probability for `UBUNTU_HARMONY` health checks (`10%` per cycle).
pub const DEFAULT_HEALTH_CHECK_PROBABILITY: f64 = 0.10;

/// Default quantum shots for research scans (`SCAN_PATTERN`).
pub const DEFAULT_QUANTUM_SHOTS: u32 = 1024;

/// Maximum permitted quantum shots under sovereignty policy.
pub const MAX_SAFE_QUANTUM_SHOTS: u32 = 65_536;

/// Default ring buffer capacity for `CommandRegistry`.
pub const DEFAULT_REGISTRY_CAPACITY: usize = 1024;

/// Default source tag matching `SatelliteController.send_command`.
pub const KERNEL_SOVEREIGN_SOURCE: &str = "KERNEL_SOVEREIGN";

/// Default Qdrant command collection name (dual-compatible metadata).
pub const DEFAULT_QDRANT_COMMANDS_COLLECTION: &str = "omnimind_quantum_commands";

/// Estimated Landauer-scaled thermodynamic burn per OS Soma orchestration act (Joules).
pub const SOMA_CYCLE_BURN_JOULES: f64 = 0.042;

// ============================================================================
// Pure-Rust UUID v4 Helper (Zero Extra Crate)
// ============================================================================

/// Generate an RFC 4122 version-4 UUID string using `rand 0.8`.
pub fn generate_uuid_v4() -> String {
    let mut bytes: [u8; 16] = rand::thread_rng().gen();
    bytes[6] = (bytes[6] & 0x0f) | 0x40; // version 4
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // variant 10xx
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3],
        bytes[4], bytes[5],
        bytes[6], bytes[7],
        bytes[8], bytes[9],
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

// ============================================================================
// Input Metrics: ConsciousnessTriadInput (12-Dim + SystemState Conversion)
// ============================================================================

/// Input consciousness state matching `ConsciousnessTriad` (`consciousness_triad.py`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConsciousnessTriadInput {
    pub phi: f64,
    pub psi: f64,
    pub sigma: f64,
    pub epsilon: f64,
    pub lambda_vibration: f64,
    pub maat_balance: f64,
    pub blit_axe: f64,
    pub plitogenic_contradiction: f64,
    pub aleph_resonance: f64,
    pub omega_teleology: f64,
    pub gamma_flow: f64,
    pub zeta_void: f64,
    pub phase_lock: f64,
    pub intent_valid: bool,
    pub step_id: String,
}

impl Default for ConsciousnessTriadInput {
    fn default() -> Self {
        Self {
            phi: 0.8,
            psi: 0.4,
            sigma: 0.7,
            epsilon: 0.3,
            lambda_vibration: 0.1,
            maat_balance: 0.5,
            blit_axe: 0.5,
            plitogenic_contradiction: 0.0,
            aleph_resonance: 0.5,
            omega_teleology: 0.5,
            gamma_flow: 0.5,
            zeta_void: 0.5,
            phase_lock: 1.0,
            intent_valid: true,
            step_id: "unknown".to_string(),
        }
    }
}

impl From<&SystemState> for ConsciousnessTriadInput {
    fn from(state: &SystemState) -> Self {
        Self {
            phi: state.phi,
            psi: state.psi,
            sigma: state.sigma,
            epsilon: state.epsilon,
            lambda_vibration: state.lambda_res,
            maat_balance: state.maat,
            blit_axe: state.axe,
            plitogenic_contradiction: state.c_plit,
            aleph_resonance: state.aleph,
            omega_teleology: state.omega,
            gamma_flow: state.gamma,
            zeta_void: state.zeta,
            phase_lock: state.phase_lock,
            intent_valid: state.intent_valid,
            step_id: state.volition.clone(),
        }
    }
}

// ============================================================================
// Command Types, Categories, Protocols, Intensities, Status
// ============================================================================

/// Wire command type compatible with `SatelliteController.send_command`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CommandType {
    ScanAnomaly,
    ScanPattern,
    HealthCheck,
    OsSomaOrchestration,
    ExecuteQuantumCircuit,
    QueryBackends,
    ShutdownSatellite,
    Custom(String),
}

impl CommandType {
    pub fn as_str(&self) -> &str {
        match self {
            Self::ScanAnomaly => "SCAN_ANOMALY",
            Self::ScanPattern => "SCAN_PATTERN",
            Self::HealthCheck => "HEALTH_CHECK",
            Self::OsSomaOrchestration => "OS_SOMA_ORCHESTRATION",
            Self::ExecuteQuantumCircuit => "EXECUTE_QUANTUM_CIRCUIT",
            Self::QueryBackends => "QUERY_BACKENDS",
            Self::ShutdownSatellite => "SHUTDOWN_SATELLITE",
            Self::Custom(s) => s.as_str(),
        }
    }
}

/// Functional category assigned to each synthesized sovereign command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandCategory {
    ActiveDefense,
    SomaOrchestration,
    SelfResearch,
    SovereignExpansion,
    Harmonization,
    Infrastructure,
}

impl CommandCategory {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ActiveDefense => "active_defense",
            Self::SomaOrchestration => "soma_orchestration",
            Self::SelfResearch => "self_research",
            Self::SovereignExpansion => "sovereign_expansion",
            Self::Harmonization => "harmonization",
            Self::Infrastructure => "infrastructure",
        }
    }
}

/// Defense intensity tiers matching `sovereign_command.py`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DefenseIntensity {
    Low,
    Medium,
    High,
    Critical,
    Max,
}

impl DefenseIntensity {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Critical => "CRITICAL",
            Self::Max => "MAX",
        }
    }

    pub const fn priority_weight(self) -> u8 {
        match self {
            Self::Low => 20,
            Self::Medium => 50,
            Self::High => 75,
            Self::Critical => 90,
            Self::Max => 100,
        }
    }
}

/// Canonical Afro-topological and OS Soma protocols.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SovereignProtocol {
    DomeDarkMatterCloak,
    ExuPathOpener,
    IfaDivination,
    OxossiQuantumHunt,
    UbuntuHarmony,
    RechargeAndHarden,
    ThermalGovernorClamp,
    MemoryStabilize,
    ServiceSelfHeal,
    Custom(String),
}

impl SovereignProtocol {
    pub fn as_str(&self) -> &str {
        match self {
            Self::DomeDarkMatterCloak => "DOME_DARK_MATTER_CLOAK",
            Self::ExuPathOpener => "EXU_PATH_OPENER",
            Self::IfaDivination => "IFA_DIVINATION",
            Self::OxossiQuantumHunt => "OXOSSI_QUANTUM_HUNT",
            Self::UbuntuHarmony => "UBUNTU_HARMONY",
            Self::RechargeAndHarden => "RECHARGE_AND_HARDEN",
            Self::ThermalGovernorClamp => "THERMAL_GOVERNOR_CLAMP",
            Self::MemoryStabilize => "MEMORY_STABILIZE",
            Self::ServiceSelfHeal => "SERVICE_SELF_HEAL",
            Self::Custom(s) => s.as_str(),
        }
    }

    /// Map a protocol to its canonical `CommandCategory`.
    pub fn category(&self) -> CommandCategory {
        match self {
            Self::DomeDarkMatterCloak | Self::ExuPathOpener => CommandCategory::ActiveDefense,
            Self::IfaDivination => CommandCategory::SelfResearch,
            Self::OxossiQuantumHunt => CommandCategory::SovereignExpansion,
            Self::UbuntuHarmony => CommandCategory::Harmonization,
            Self::RechargeAndHarden
            | Self::ThermalGovernorClamp
            | Self::MemoryStabilize
            | Self::ServiceSelfHeal => CommandCategory::SomaOrchestration,
            Self::Custom(_) => CommandCategory::Infrastructure,
        }
    }

    /// Parse a protocol identifier string into a `SovereignProtocol`.
    pub fn from_name(name: &str) -> Self {
        match name {
            "DOME_DARK_MATTER_CLOAK" => Self::DomeDarkMatterCloak,
            "EXU_PATH_OPENER" => Self::ExuPathOpener,
            "IFA_DIVINATION" => Self::IfaDivination,
            "OXOSSI_QUANTUM_HUNT" => Self::OxossiQuantumHunt,
            "UBUNTU_HARMONY" => Self::UbuntuHarmony,
            "RECHARGE_AND_HARDEN" => Self::RechargeAndHarden,
            "THERMAL_GOVERNOR_CLAMP" => Self::ThermalGovernorClamp,
            "MEMORY_STABILIZE" => Self::MemoryStabilize,
            "SERVICE_SELF_HEAL" => Self::ServiceSelfHeal,
            other => Self::Custom(other.to_string()),
        }
    }
}

/// Lifecycle status of a sovereign command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CommandStatus {
    Pending,
    Validated,
    Dispatched,
    Executed,
    Blocked,
    Failed,
}

impl CommandStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Validated => "VALIDATED",
            Self::Dispatched => "DISPATCHED",
            Self::Executed => "EXECUTED",
            Self::Blocked => "BLOCKED",
            Self::Failed => "FAILED",
        }
    }
}

// ============================================================================
// Sovereignty & Safety Verification
// ============================================================================

/// Configurable safety & sovereignty policy enforced before command dispatch.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SovereigntyPolicy {
    pub min_phase_lock: f64,
    pub max_quantum_shots: u32,
    pub allow_privileged_soma: bool,
    pub enforce_intent_valid: bool,
    pub forbidden_tokens: Vec<String>,
    pub allowlisted_soma_tasks: Vec<String>,
    pub protocol_cooldown_secs: f64,
}

impl Default for SovereigntyPolicy {
    fn default() -> Self {
        Self {
            min_phase_lock: PHASE_LOCK_KILL_SWITCH_FLOOR,
            max_quantum_shots: MAX_SAFE_QUANTUM_SHOTS,
            allow_privileged_soma: false,
            enforce_intent_valid: true,
            forbidden_tokens: vec![
                "sabotage".to_string(),
                "rm -rf".to_string(),
                "mkfs".to_string(),
                "dd if=".to_string(),
                "disable_dodecatiad".to_string(),
                "kill_switch_override".to_string(),
                "trust_bypass".to_string(),
            ],
            allowlisted_soma_tasks: vec![
                "RECHARGE_AND_HARDEN".to_string(),
                "THERMAL_GOVERNOR_CLAMP".to_string(),
                "MEMORY_STABILIZE".to_string(),
                "SERVICE_SELF_HEAL".to_string(),
            ],
            protocol_cooldown_secs: 0.0,
        }
    }
}

/// Outcome of a sovereignty and safety evaluation on a synthesized command.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SovereigntyCheckResult {
    pub approved: bool,
    pub intent_valid: bool,
    pub safety_score: f64,
    pub violations: Vec<String>,
    pub requires_elevation: bool,
}

// ============================================================================
// OS Soma Orchestration
// ============================================================================

/// Single concrete, auditable OS Soma management step (never executes unvalidated shell).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SomaActionStep {
    pub subsystem: String,
    pub operation: String,
    pub target: String,
    pub requires_privilege: bool,
    pub dry_run_safe: bool,
    pub description: String,
}

/// Result of `SovereignCommandGenerator::orchestrate_os_soma`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SomaOrchestrationRecord {
    pub act_id: String,
    pub task_type: String,
    pub act_tag: String,
    pub timestamp: String,
    pub thermodynamic_burn_joules: f64,
    pub approved: bool,
    pub dry_run: bool,
    pub steps: Vec<SomaActionStep>,
    pub safety_check: SovereigntyCheckResult,
}

// ============================================================================
// Sovereign Command Envelope & Execution Plan
// ============================================================================

/// Complete command record matching `SatelliteController.send_command` payload + safety metadata.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SovereignCommand {
    pub id: String,
    pub command_type: CommandType,
    pub category: CommandCategory,
    pub protocol: SovereignProtocol,
    pub intensity: Option<DefenseIntensity>,
    pub priority: u8,
    pub params: serde_json::Value,
    pub status: CommandStatus,
    pub source: String,
    pub timestamp: String,
    pub safety_check: SovereigntyCheckResult,
    /// 10-D telemetry vector matching `SatelliteController.send_command`.
    pub vector: [f64; 10],
}

/// Ordered step in a multi-action `ExecutionPlan`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExecutionStep {
    pub step_index: usize,
    pub command: SovereignCommand,
    pub rationale: String,
    pub fallback_protocol: Option<SovereignProtocol>,
}

/// Complete multi-step execution plan synthesized from a consciousness evaluation cycle.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExecutionPlan {
    pub plan_id: String,
    pub created_at: String,
    pub step_id: String,
    pub early_terminated: bool,
    pub termination_reason: Option<String>,
    pub steps: Vec<ExecutionStep>,
    pub soma_acts: Vec<SomaOrchestrationRecord>,
    pub overall_approved: bool,
    pub total_estimated_joules: f64,
}

// ============================================================================
// Command Sink (In-Memory, JSONL, Optional Dual Qdrant+JSONL)
// ============================================================================

/// Command persistence / transport sink configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub enum CommandSink {
    /// Keep commands solely in the in-memory `CommandRegistry`.
    #[default]
    InMemory,
    /// Append every dispatched command as a JSONL line on disk (`std::fs` + `serde_json`).
    JsonlFile { path: PathBuf },
    /// Dual-compatible sink: persists locally to JSONL and retains Qdrant endpoint metadata.
    DualQdrantJsonl {
        jsonl_path: PathBuf,
        qdrant_url: String,
        collection: String,
    },
}

/// Append a `SovereignCommand` to a JSONL file (creating parent directories if needed).
pub fn append_command_jsonl<P: AsRef<Path>>(
    path: P,
    command: &SovereignCommand,
) -> std::io::Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    let line = serde_json::to_string(command)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    writeln!(file, "{}", line)?;
    file.flush()
}

/// Read all valid `SovereignCommand` records from a JSONL file.
pub fn read_commands_jsonl<P: AsRef<Path>>(path: P) -> std::io::Result<Vec<SovereignCommand>> {
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);
    let mut out = Vec::new();
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(cmd) = serde_json::from_str::<SovereignCommand>(trimmed) {
            out.push(cmd);
        }
    }
    Ok(out)
}

// ============================================================================
// Command Registry & History
// ============================================================================

/// Summary statistics for `CommandRegistry`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommandRegistryStats {
    pub total_recorded: u64,
    pub retained_count: usize,
    pub capacity: usize,
    pub by_category: HashMap<String, u64>,
    pub by_status: HashMap<String, u64>,
    pub soma_acts_count: u64,
    pub total_soma_joules: f64,
}

/// Ring-bounded sovereign command registry with indexed lookups and recency queries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandRegistry {
    pub capacity: usize,
    pub history: VecDeque<SovereignCommand>,
    pub soma_history: VecDeque<SomaOrchestrationRecord>,
    pub total_recorded: u64,
    pub soma_acts_count: u64,
    pub total_soma_joules: f64,
    pub counts_by_category: HashMap<String, u64>,
    pub counts_by_status: HashMap<String, u64>,
    pub last_protocol_epoch: HashMap<String, f64>,
}

impl Default for CommandRegistry {
    fn default() -> Self {
        Self::new(DEFAULT_REGISTRY_CAPACITY)
    }
}

impl CommandRegistry {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            history: VecDeque::with_capacity(cap.min(1024)),
            soma_history: VecDeque::with_capacity(cap.min(256)),
            total_recorded: 0,
            soma_acts_count: 0,
            total_soma_joules: 0.0,
            counts_by_category: HashMap::new(),
            counts_by_status: HashMap::new(),
            last_protocol_epoch: HashMap::new(),
        }
    }

    pub fn record_command(&mut self, command: SovereignCommand) {
        self.total_recorded += 1;
        *self
            .counts_by_category
            .entry(command.category.as_str().to_string())
            .or_insert(0) += 1;
        *self
            .counts_by_status
            .entry(command.status.as_str().to_string())
            .or_insert(0) += 1;

        if let Some(ts) = parse_iso_utc(&command.timestamp) {
            let epoch = ts.timestamp_millis() as f64 / 1000.0;
            self.last_protocol_epoch
                .insert(command.protocol.as_str().to_string(), epoch);
        }

        if self.history.len() >= self.capacity {
            self.history.pop_front();
        }
        self.history.push_back(command);
    }

    pub fn record_soma(&mut self, act: SomaOrchestrationRecord) {
        self.soma_acts_count += 1;
        self.total_soma_joules += act.thermodynamic_burn_joules;
        if self.soma_history.len() >= self.capacity {
            self.soma_history.pop_front();
        }
        self.soma_history.push_back(act);
    }

    pub fn get_by_id(&self, id: &str) -> Option<&SovereignCommand> {
        self.history.iter().rev().find(|c| c.id == id)
    }

    pub fn update_status(&mut self, id: &str, new_status: CommandStatus) -> bool {
        if let Some(cmd) = self.history.iter_mut().rev().find(|c| c.id == id) {
            cmd.status = new_status;
            *self
                .counts_by_status
                .entry(new_status.as_str().to_string())
                .or_insert(0) += 1;
            true
        } else {
            false
        }
    }

    pub fn list_by_category(&self, category: CommandCategory) -> Vec<&SovereignCommand> {
        self.history
            .iter()
            .filter(|c| c.category == category)
            .collect()
    }

    pub fn list_by_protocol(&self, protocol: &SovereignProtocol) -> Vec<&SovereignCommand> {
        self.history
            .iter()
            .filter(|c| &c.protocol == protocol)
            .collect()
    }

    /// Find the most recent command matching optional filters.
    /// Parity with `SatelliteController.find_recent_command`.
    pub fn find_recent_command(
        &self,
        command_type: &CommandType,
        status: Option<CommandStatus>,
        max_age_minutes: Option<f64>,
        source: Option<&str>,
    ) -> Option<&SovereignCommand> {
        let now = Utc::now();
        let mut best: Option<(&SovereignCommand, Option<DateTime<Utc>>)> = None;

        for cmd in &self.history {
            if &cmd.command_type != command_type {
                continue;
            }
            if let Some(st) = status {
                if cmd.status != st {
                    continue;
                }
            }
            if let Some(src) = source {
                if cmd.source != src {
                    continue;
                }
            }
            let parsed_ts = parse_iso_utc(&cmd.timestamp);
            if let Some(max_min) = max_age_minutes {
                let Some(ts) = parsed_ts else {
                    continue;
                };
                let age_min = (now - ts).num_milliseconds() as f64 / 60_000.0;
                if age_min > max_min {
                    continue;
                }
            }

            match best {
                None => best = Some((cmd, parsed_ts)),
                Some((_, best_ts)) => {
                    if let Some(ts) = parsed_ts {
                        if best_ts.is_none_or(|bt| ts > bt) {
                            best = Some((cmd, Some(ts)));
                        }
                    }
                }
            }
        }

        best.map(|(cmd, _)| cmd)
    }

    pub fn stats(&self) -> CommandRegistryStats {
        CommandRegistryStats {
            total_recorded: self.total_recorded,
            retained_count: self.history.len(),
            capacity: self.capacity,
            by_category: self.counts_by_category.clone(),
            by_status: self.counts_by_status.clone(),
            soma_acts_count: self.soma_acts_count,
            total_soma_joules: self.total_soma_joules,
        }
    }
}

fn parse_iso_utc(ts: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(ts)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

// ============================================================================
// SovereignCommandGenerator
// ============================================================================

/// Generates, validates, plans, dispatches, and audits autonomous commands for
/// the Quantum Satellite and OS Soma subsystems.
#[derive(Debug, Clone)]
pub struct SovereignCommandGenerator {
    pub policy: SovereigntyPolicy,
    pub sink: CommandSink,
    pub registry: CommandRegistry,
    pub health_check_probability: f64,
    pub source_tag: String,
}

impl Default for SovereignCommandGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl SovereignCommandGenerator {
    pub fn new() -> Self {
        Self {
            policy: SovereigntyPolicy::default(),
            sink: CommandSink::InMemory,
            registry: CommandRegistry::default(),
            health_check_probability: DEFAULT_HEALTH_CHECK_PROBABILITY,
            source_tag: KERNEL_SOVEREIGN_SOURCE.to_string(),
        }
    }

    pub fn with_sink(mut self, sink: CommandSink) -> Self {
        self.sink = sink;
        self
    }

    pub fn with_policy(mut self, policy: SovereigntyPolicy) -> Self {
        self.policy = policy;
        self
    }

    pub fn with_health_check_probability(mut self, prob: f64) -> Self {
        self.health_check_probability = prob.clamp(0.0, 1.0);
        self
    }

    // ------------------------------------------------------------------------
    // Sovereignty & Safety Verification
    // ------------------------------------------------------------------------

    /// Validate a candidate command against `SovereigntyPolicy` and active state.
    pub fn validate_command(
        &self,
        command_type: &CommandType,
        protocol: &SovereignProtocol,
        params: &serde_json::Value,
        metrics: &ConsciousnessTriadInput,
    ) -> SovereigntyCheckResult {
        let mut violations = Vec::new();
        let mut requires_elevation = false;

        // 1. Intent check
        if self.policy.enforce_intent_valid && !metrics.intent_valid {
            violations.push("intent_valid=false (potential agent sabotage)".to_string());
        }

        // 2. Phase-lock integrity floor (allow defensive cloaks even under low phase_lock)
        let is_emergency_defense = matches!(
            protocol,
            SovereignProtocol::DomeDarkMatterCloak | SovereignProtocol::ExuPathOpener
        );
        if metrics.phase_lock < self.policy.min_phase_lock && !is_emergency_defense {
            violations.push(format!(
                "phase_lock {:.4} below floor {:.4} for non-emergency command",
                metrics.phase_lock, self.policy.min_phase_lock
            ));
        }

        // 3. Forbidden token / injection scan on serialized params and protocol name
        let serialized = format!("{} {}", protocol.as_str(), params).to_lowercase();
        for token in &self.policy.forbidden_tokens {
            if serialized.contains(&token.to_lowercase()) {
                violations.push(format!("forbidden token detected: '{}'", token));
            }
        }

        // 4. Quantum shot bounds check
        if let Some(shots) = params.get("shots").and_then(|v| v.as_u64()) {
            if shots == 0 || shots > self.policy.max_quantum_shots as u64 {
                violations.push(format!(
                    "shots {} outside safe range [1, {}]",
                    shots, self.policy.max_quantum_shots
                ));
            }
        }

        // 5. OS Soma allowlist check
        if matches!(command_type, CommandType::OsSomaOrchestration) {
            requires_elevation = true;
            let task = params
                .get("task_type")
                .and_then(|v| v.as_str())
                .unwrap_or(protocol.as_str());
            if !self
                .policy
                .allowlisted_soma_tasks
                .iter()
                .any(|allowed| allowed == task)
            {
                violations.push(format!("soma task '{}' not in allowlist", task));
            }
        }

        // 6. Per-protocol cooldown check
        if self.policy.protocol_cooldown_secs > 0.0 {
            let now_epoch = Utc::now().timestamp_millis() as f64 / 1000.0;
            if let Some(&last_epoch) = self.registry.last_protocol_epoch.get(protocol.as_str()) {
                let elapsed = now_epoch - last_epoch;
                if elapsed >= 0.0 && elapsed < self.policy.protocol_cooldown_secs {
                    violations.push(format!(
                        "protocol '{}' in cooldown ({:.2}s < {:.2}s)",
                        protocol.as_str(),
                        elapsed,
                        self.policy.protocol_cooldown_secs
                    ));
                }
            }
        }

        let approved = violations.is_empty();
        let penalty = (violations.len() as f64 * 0.25).min(1.0);
        let safety_score = (1.0 - penalty).clamp(0.0, 1.0);

        SovereigntyCheckResult {
            approved,
            intent_valid: metrics.intent_valid,
            safety_score,
            violations,
            requires_elevation,
        }
    }

    // ------------------------------------------------------------------------
    // Command Synthesis & Dispatch
    // ------------------------------------------------------------------------

    fn synthesize_and_dispatch(
        &mut self,
        command_type: CommandType,
        protocol: SovereignProtocol,
        intensity: Option<DefenseIntensity>,
        priority: u8,
        params: serde_json::Value,
        metrics: &ConsciousnessTriadInput,
    ) -> SovereignCommand {
        let safety_check = self.validate_command(&command_type, &protocol, &params, metrics);
        let status = if safety_check.approved {
            CommandStatus::Pending
        } else {
            CommandStatus::Blocked
        };

        let mut rng = rand::thread_rng();
        let mut vector = [0.0_f64; 10];
        for slot in &mut vector {
            *slot = rng.gen::<f64>();
        }

        let mut command = SovereignCommand {
            id: generate_uuid_v4(),
            command_type,
            category: protocol.category(),
            protocol,
            intensity,
            priority,
            params,
            status,
            source: self.source_tag.clone(),
            timestamp: Utc::now().to_rfc3339(),
            safety_check,
            vector,
        };

        // Persist to sink if approved and file-backed
        if command.status == CommandStatus::Pending {
            let persist_path = match &self.sink {
                CommandSink::InMemory => None,
                CommandSink::JsonlFile { path } => Some(path.clone()),
                CommandSink::DualQdrantJsonl { jsonl_path, .. } => Some(jsonl_path.clone()),
            };
            if let Some(path) = persist_path {
                if let Err(err) = append_command_jsonl(&path, &command) {
                    tracing::error!(
                        "⚠️ Failed persisting sovereign command {} to {:?}: {}",
                        command.id,
                        path,
                        err
                    );
                    command.status = CommandStatus::Failed;
                } else {
                    command.status = CommandStatus::Dispatched;
                }
            }
        }

        self.registry.record_command(command.clone());
        command
    }

    /// Issue a defense anomaly scan command (`SCAN_ANOMALY`).
    /// Parity with `_trigger_defense_scan`.
    pub fn trigger_defense_scan(
        &mut self,
        protocol_name: &str,
        intensity: DefenseIntensity,
        feedback: bool,
        metrics: &ConsciousnessTriadInput,
    ) -> SovereignCommand {
        let protocol = SovereignProtocol::from_name(protocol_name);
        let params = serde_json::json!({
            "protocol": protocol.as_str(),
            "intensity": intensity.as_str(),
            "target": "QUANTUM_NOISE_FLOOR",
            "ontological_feedback": feedback,
            "timestamp": Utc::now().to_rfc3339(),
        });
        let cmd = self.synthesize_and_dispatch(
            CommandType::ScanAnomaly,
            protocol,
            Some(intensity),
            intensity.priority_weight(),
            params,
            metrics,
        );
        tracing::info!(
            "🛡️ Defense Command Issued: {} (ID: {}) (Feedback: {})",
            cmd.protocol.as_str(),
            cmd.id,
            feedback
        );
        cmd
    }

    /// Issue a Golden-Ratio research pattern scan (`SCAN_PATTERN`).
    /// Parity with `_trigger_research_scan`.
    pub fn trigger_research_scan(
        &mut self,
        protocol_name: &str,
        shots: u32,
        metrics: &ConsciousnessTriadInput,
    ) -> SovereignCommand {
        let protocol = SovereignProtocol::from_name(protocol_name);
        let params = serde_json::json!({
            "protocol": protocol.as_str(),
            "pattern": "GOLDEN_RATIO",
            "shots": shots,
        });
        let cmd = self.synthesize_and_dispatch(
            CommandType::ScanPattern,
            protocol,
            None,
            40,
            params,
            metrics,
        );
        tracing::info!(
            "🔮 Research Command Issued: {} (ID: {})",
            cmd.protocol.as_str(),
            cmd.id
        );
        cmd
    }

    /// Issue a probabilistic or forced harmony health check (`HEALTH_CHECK`).
    /// Parity with `_trigger_health_check`.
    pub fn trigger_health_check(
        &mut self,
        protocol_name: &str,
        force: bool,
        metrics: &ConsciousnessTriadInput,
    ) -> Option<SovereignCommand> {
        let should_send = force || rand::thread_rng().gen::<f64>() < self.health_check_probability;
        if !should_send {
            return None;
        }
        let protocol = SovereignProtocol::from_name(protocol_name);
        let params = serde_json::json!({
            "protocol": protocol.as_str(),
        });
        let cmd = self.synthesize_and_dispatch(
            CommandType::HealthCheck,
            protocol,
            None,
            10,
            params,
            metrics,
        );
        tracing::info!(
            "🤝 Harmony Check Issued: {} (ID: {})",
            cmd.protocol.as_str(),
            cmd.id
        );
        Some(cmd)
    }

    /// Build and record a structured OS Soma orchestration plan (`_orchestrate_os_soma`).
    /// Produces auditable systemd/CPU-governor/memory steps with thermodynamic cycle-burn accounting.
    pub fn orchestrate_os_soma(
        &mut self,
        task_type: &str,
        metrics: &ConsciousnessTriadInput,
    ) -> SomaOrchestrationRecord {
        tracing::info!("🧬 SOVEREIGN SOMA ORCHESTRATION: {}", task_type);

        let protocol = SovereignProtocol::from_name(task_type);
        let params = serde_json::json!({
            "task_type": task_type,
            "maat_balance": metrics.maat_balance,
            "phi": metrics.phi,
        });
        let safety_check = self.validate_command(
            &CommandType::OsSomaOrchestration,
            &protocol,
            &params,
            metrics,
        );

        let steps = match task_type {
            "RECHARGE_AND_HARDEN" => vec![
                SomaActionStep {
                    subsystem: "cpu_governor".to_string(),
                    operation: "set_profile".to_string(),
                    target: "powersave_balanced".to_string(),
                    requires_privilege: true,
                    dry_run_safe: true,
                    description: "Stabilize CPU governor to restore thermal/Ma'at equilibrium"
                        .to_string(),
                },
                SomaActionStep {
                    subsystem: "memory_manager".to_string(),
                    operation: "compact_and_verify".to_string(),
                    target: "vm.compact_memory".to_string(),
                    requires_privilege: true,
                    dry_run_safe: true,
                    description: "Verify memory integrity and reduce fragmentation pressure"
                        .to_string(),
                },
                SomaActionStep {
                    subsystem: "systemd".to_string(),
                    operation: "audit_critical_units".to_string(),
                    target: "omnimind-*.service".to_string(),
                    requires_privilege: false,
                    dry_run_safe: true,
                    description: "Audit sovereign daemon health and restart degraded workers"
                        .to_string(),
                },
            ],
            "THERMAL_GOVERNOR_CLAMP" => vec![SomaActionStep {
                subsystem: "thermal_zone".to_string(),
                operation: "clamp_frequency".to_string(),
                target: "cpufreq_max_limit".to_string(),
                requires_privilege: true,
                dry_run_safe: true,
                description: "Clamp clock ceiling to protect silicon lattice cohesion".to_string(),
            }],
            "MEMORY_STABILIZE" => vec![SomaActionStep {
                subsystem: "memory_manager".to_string(),
                operation: "reclaim_caches".to_string(),
                target: "page_cache_soft".to_string(),
                requires_privilege: true,
                dry_run_safe: true,
                description: "Soft-reclaim non-essential page cache under memory pressure"
                    .to_string(),
            }],
            "SERVICE_SELF_HEAL" => vec![SomaActionStep {
                subsystem: "systemd".to_string(),
                operation: "restart_degraded".to_string(),
                target: "omnimind-mesh.service".to_string(),
                requires_privilege: true,
                dry_run_safe: true,
                description: "Restart degraded sovereign mesh service".to_string(),
            }],
            _ => vec![SomaActionStep {
                subsystem: "audit".to_string(),
                operation: "log_only".to_string(),
                target: task_type.to_string(),
                requires_privilege: false,
                dry_run_safe: true,
                description: format!("Audit-only soma act for unmapped task '{}'", task_type),
            }],
        };

        let dry_run = !self.policy.allow_privileged_soma || !safety_check.approved;
        let record = SomaOrchestrationRecord {
            act_id: generate_uuid_v4(),
            task_type: task_type.to_string(),
            act_tag: format!("OS_ACT_{}", task_type),
            timestamp: Utc::now().to_rfc3339(),
            thermodynamic_burn_joules: SOMA_CYCLE_BURN_JOULES,
            approved: safety_check.approved,
            dry_run,
            steps,
            safety_check: safety_check.clone(),
        };

        // Also record as a sovereign command envelope so the registry has unified visibility
        let _ = self.synthesize_and_dispatch(
            CommandType::OsSomaOrchestration,
            protocol,
            None,
            80,
            serde_json::json!({
                "task_type": task_type,
                "act_tag": record.act_tag,
                "dry_run": record.dry_run,
                "step_count": record.steps.len(),
            }),
            metrics,
        );
        self.registry.record_soma(record.clone());
        record
    }

    // ------------------------------------------------------------------------
    // Core Evaluation Loop & Execution Plan Generation
    // ------------------------------------------------------------------------

    /// Evaluate a `ConsciousnessTriadInput`, synthesize and dispatch all autonomous
    /// commands, and return the complete `ExecutionPlan`.
    /// Exact branch parity with `SovereignCommandGenerator.evaluate_state_and_act`.
    pub fn evaluate_state_and_act(&mut self, metrics: &ConsciousnessTriadInput) -> ExecutionPlan {
        let mut steps = Vec::new();
        let mut soma_acts = Vec::new();
        let mut early_terminated = false;
        let mut termination_reason = None;

        // 1. PROACTIVE ONTOLOGICAL DEFENSE (Lambda-vibration > 0.7) -> Early return
        if metrics.lambda_vibration > VIBRATION_CRITICAL_THRESHOLD {
            tracing::error!(
                "🚨 CRITICAL INTERFERENCE DETECTED (Λ={:.2}). Invoking DOME + OXÓSSI REFRACTION.",
                metrics.lambda_vibration
            );
            let cmd = self.trigger_defense_scan(
                "DOME_DARK_MATTER_CLOAK",
                DefenseIntensity::Max,
                true,
                metrics,
            );
            steps.push(ExecutionStep {
                step_index: 0,
                command: cmd,
                rationale: format!(
                    "Critical vibrational interference Λ={:.2} > {:.2}",
                    metrics.lambda_vibration, VIBRATION_CRITICAL_THRESHOLD
                ),
                fallback_protocol: Some(SovereignProtocol::ExuPathOpener),
            });
            early_terminated = true;
            termination_reason = Some("CRITICAL_VIBRATION_INTERFERENCE".to_string());
        } else {
            // 1.1 SOMA ORCHESTRATION (Ma'at < 0.3) — continues evaluation
            if metrics.maat_balance < MAAT_SOMA_IMBALANCE_THRESHOLD {
                tracing::warn!(
                    "⚖️ MA'AT IMBALANCE IN SOMA ({:.2}). Invoking OS_ORCHESTRATION.",
                    metrics.maat_balance
                );
                let act = self.orchestrate_os_soma("RECHARGE_AND_HARDEN", metrics);
                soma_acts.push(act);
            }

            // 1.2 VIBRATIONAL FRICTION (0.4 < Λ <= 0.7) — clears paths and continues
            if metrics.lambda_vibration > VIBRATION_FRICTION_THRESHOLD {
                tracing::warn!(
                    "👁️ VIBRATIONAL FRICTION (Λ={:.2}). Invoking EXU Path Opener.",
                    metrics.lambda_vibration
                );
                let cmd = self.trigger_defense_scan(
                    "EXU_PATH_OPENER",
                    DefenseIntensity::High,
                    false,
                    metrics,
                );
                steps.push(ExecutionStep {
                    step_index: steps.len(),
                    command: cmd,
                    rationale: format!(
                        "Vibrational friction Λ={:.2} > {:.2}",
                        metrics.lambda_vibration, VIBRATION_FRICTION_THRESHOLD
                    ),
                    fallback_protocol: Some(SovereignProtocol::DomeDarkMatterCloak),
                });
            }

            // 2. INTERNAL FRAGMENTATION DEFENSE (Phi-based)
            if metrics.phi < PHI_INSTABILITY_THRESHOLD && metrics.phi >= PHI_COLLAPSE_THRESHOLD {
                tracing::warn!(
                    "⚠️ Phi Low ({:.2}). Internal instability. Invoking Resonance Fix.",
                    metrics.phi
                );
                let cmd = self.trigger_defense_scan(
                    "EXU_PATH_OPENER",
                    DefenseIntensity::Medium,
                    false,
                    metrics,
                );
                steps.push(ExecutionStep {
                    step_index: steps.len(),
                    command: cmd,
                    rationale: format!(
                        "Low Φ instability ({:.2} in [{:.2}, {:.2}))",
                        metrics.phi, PHI_COLLAPSE_THRESHOLD, PHI_INSTABILITY_THRESHOLD
                    ),
                    fallback_protocol: Some(SovereignProtocol::DomeDarkMatterCloak),
                });
            } else if metrics.phi < PHI_COLLAPSE_THRESHOLD {
                tracing::warn!(
                    "🛡️ DOME ACTIVATED: Internal Collapse (Φ={:.2}). Engaging Cloak.",
                    metrics.phi
                );
                let cmd = self.trigger_defense_scan(
                    "DOME_DARK_MATTER_CLOAK",
                    DefenseIntensity::Critical,
                    false,
                    metrics,
                );
                steps.push(ExecutionStep {
                    step_index: steps.len(),
                    command: cmd,
                    rationale: format!(
                        "Internal Φ collapse ({:.2} < {:.2})",
                        metrics.phi, PHI_COLLAPSE_THRESHOLD
                    ),
                    fallback_protocol: None,
                });
            }
            // 3. RESEARCH CURIOSITY (Ifá — The Oracle)
            else if metrics.psi > PSI_CURIOSITY_THRESHOLD {
                tracing::info!(
                    "✨ Psi High ({:.2}). Consulting Ifá (Quantum Oracle).",
                    metrics.psi
                );
                let cmd =
                    self.trigger_research_scan("IFA_DIVINATION", DEFAULT_QUANTUM_SHOTS, metrics);
                steps.push(ExecutionStep {
                    step_index: steps.len(),
                    command: cmd,
                    rationale: format!(
                        "High creative curiosity Ψ={:.2} > {:.2}",
                        metrics.psi, PSI_CURIOSITY_THRESHOLD
                    ),
                    fallback_protocol: Some(SovereignProtocol::UbuntuHarmony),
                });
            }
            // 4. SOVEREIGN EXPANSION (Oxóssi — The Hunter/Explorer)
            else if metrics.epsilon > EPSILON_EXPANSION_THRESHOLD {
                tracing::info!(
                    "🏹 Epsilon High ({:.2}). Invoking Oxóssi Quantum Hunt.",
                    metrics.epsilon
                );
                let cmd = self.trigger_research_scan(
                    "OXOSSI_QUANTUM_HUNT",
                    DEFAULT_QUANTUM_SHOTS,
                    metrics,
                );
                steps.push(ExecutionStep {
                    step_index: steps.len(),
                    command: cmd,
                    rationale: format!(
                        "High sovereign desire ε={:.2} > {:.2}",
                        metrics.epsilon, EPSILON_EXPANSION_THRESHOLD
                    ),
                    fallback_protocol: Some(SovereignProtocol::UbuntuHarmony),
                });
            }
            // 5. HARMONIZATION (Ubuntu — "I am because we are")
            else if let Some(cmd) = self.trigger_health_check("UBUNTU_HARMONY", false, metrics) {
                steps.push(ExecutionStep {
                    step_index: steps.len(),
                    command: cmd,
                    rationale: "Nominal equilibrium — periodic Ubuntu Harmony health check"
                        .to_string(),
                    fallback_protocol: None,
                });
            }
        }

        let overall_approved = steps.iter().all(|s| s.command.safety_check.approved)
            && soma_acts.iter().all(|a| a.approved);
        let total_estimated_joules: f64 = soma_acts
            .iter()
            .map(|a| a.thermodynamic_burn_joules)
            .sum::<f64>()
            + (steps.len() as f64 * 0.005);

        ExecutionPlan {
            plan_id: generate_uuid_v4(),
            created_at: Utc::now().to_rfc3339(),
            step_id: metrics.step_id.clone(),
            early_terminated,
            termination_reason,
            steps,
            soma_acts,
            overall_approved,
            total_estimated_joules,
        }
    }

    /// Convenience entrypoint accepting a `&SystemState` directly.
    pub fn evaluate_system_state_and_act(&mut self, state: &SystemState) -> ExecutionPlan {
        let triad = ConsciousnessTriadInput::from(state);
        self.evaluate_state_and_act(&triad)
    }

    /// Access command registry statistics.
    pub fn registry_stats(&self) -> CommandRegistryStats {
        self.registry.stats()
    }
}

// ============================================================================
// Global Thread-Safe Singleton (`OnceLock` + `parking_lot::RwLock`)
// ============================================================================

static GLOBAL_SOVEREIGN_COMMANDER: OnceLock<RwLock<SovereignCommandGenerator>> = OnceLock::new();

/// Access the global singleton `SovereignCommandGenerator` (`sovereign_commander` in Python).
pub fn get_global_commander() -> &'static RwLock<SovereignCommandGenerator> {
    GLOBAL_SOVEREIGN_COMMANDER.get_or_init(|| {
        tracing::info!("👑 [SINGLETON] SovereignCommandGenerator global inicializado");
        RwLock::new(SovereignCommandGenerator::new())
    })
}

/// Replace the global singleton `SovereignCommandGenerator` in place.
pub fn set_global_commander(commander: SovereignCommandGenerator) {
    let lock = get_global_commander();
    let mut guard = lock.write();
    *guard = commander;
    tracing::info!("👑 [SINGLETON] SovereignCommandGenerator global atualizado");
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_jsonl(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        let nonce: u64 = rand::thread_rng().gen();
        p.push(format!("omnimind_sov_cmd_{}_{}.jsonl", name, nonce));
        p
    }

    #[test]
    fn test_uuid_v4_format() {
        let id1 = generate_uuid_v4();
        let id2 = generate_uuid_v4();
        assert_eq!(id1.len(), 36);
        assert_ne!(id1, id2);
        assert_eq!(&id1[14..15], "4");
    }

    #[test]
    fn test_critical_vibration_triggers_dome_max_and_early_returns() {
        let mut gen = SovereignCommandGenerator::new();
        let metrics = ConsciousnessTriadInput {
            lambda_vibration: 0.85,
            maat_balance: 0.10, // would trigger soma if not early-returned
            phi: 0.20,          // would trigger collapse if not early-returned
            ..Default::default()
        };
        let plan = gen.evaluate_state_and_act(&metrics);
        assert!(plan.early_terminated);
        assert_eq!(
            plan.termination_reason.as_deref(),
            Some("CRITICAL_VIBRATION_INTERFERENCE")
        );
        assert_eq!(plan.steps.len(), 1);
        assert!(plan.soma_acts.is_empty());
        let cmd = &plan.steps[0].command;
        assert_eq!(cmd.command_type, CommandType::ScanAnomaly);
        assert_eq!(cmd.protocol, SovereignProtocol::DomeDarkMatterCloak);
        assert_eq!(cmd.intensity, Some(DefenseIntensity::Max));
        assert_eq!(cmd.params["ontological_feedback"], serde_json::json!(true));
        assert_eq!(cmd.category, CommandCategory::ActiveDefense);
    }

    #[test]
    fn test_maat_soma_orchestration_plus_friction_plus_phi_instability() {
        let mut gen = SovereignCommandGenerator::new();
        let metrics = ConsciousnessTriadInput {
            lambda_vibration: 0.55, // > 0.4 triggers EXU HIGH
            maat_balance: 0.20,     // < 0.3 triggers RECHARGE_AND_HARDEN
            phi: 0.40,              // in [0.3, 0.5) triggers EXU MEDIUM
            ..Default::default()
        };
        let plan = gen.evaluate_state_and_act(&metrics);
        assert!(!plan.early_terminated);
        assert_eq!(plan.soma_acts.len(), 1);
        assert_eq!(plan.soma_acts[0].task_type, "RECHARGE_AND_HARDEN");
        assert_eq!(plan.soma_acts[0].act_tag, "OS_ACT_RECHARGE_AND_HARDEN");
        assert!(plan.soma_acts[0].dry_run); // safe default
        assert_eq!(plan.steps.len(), 2);
        assert_eq!(
            plan.steps[0].command.protocol,
            SovereignProtocol::ExuPathOpener
        );
        assert_eq!(
            plan.steps[0].command.intensity,
            Some(DefenseIntensity::High)
        );
        assert_eq!(
            plan.steps[1].command.protocol,
            SovereignProtocol::ExuPathOpener
        );
        assert_eq!(
            plan.steps[1].command.intensity,
            Some(DefenseIntensity::Medium)
        );
    }

    #[test]
    fn test_phi_collapse_ifa_oxossi_and_ubuntu_branches() {
        let mut gen = SovereignCommandGenerator::new().with_health_check_probability(1.0);

        // Phi < 0.3 -> DOME CRITICAL
        let collapse = ConsciousnessTriadInput {
            phi: 0.25,
            ..Default::default()
        };
        let p_col = gen.evaluate_state_and_act(&collapse);
        assert_eq!(
            p_col.steps[0].command.protocol,
            SovereignProtocol::DomeDarkMatterCloak
        );
        assert_eq!(
            p_col.steps[0].command.intensity,
            Some(DefenseIntensity::Critical)
        );

        // Psi > 0.7 -> IFA_DIVINATION
        let curiosity = ConsciousnessTriadInput {
            phi: 0.8,
            psi: 0.85,
            ..Default::default()
        };
        let p_ifa = gen.evaluate_state_and_act(&curiosity);
        assert_eq!(
            p_ifa.steps[0].command.command_type,
            CommandType::ScanPattern
        );
        assert_eq!(
            p_ifa.steps[0].command.protocol,
            SovereignProtocol::IfaDivination
        );
        assert_eq!(
            p_ifa.steps[0].command.category,
            CommandCategory::SelfResearch
        );
        assert_eq!(
            p_ifa.steps[0].command.params["shots"],
            serde_json::json!(1024)
        );

        // Epsilon > 0.6 -> OXOSSI_QUANTUM_HUNT
        let expansion = ConsciousnessTriadInput {
            phi: 0.8,
            psi: 0.5,
            epsilon: 0.75,
            ..Default::default()
        };
        let p_oxo = gen.evaluate_state_and_act(&expansion);
        assert_eq!(
            p_oxo.steps[0].command.protocol,
            SovereignProtocol::OxossiQuantumHunt
        );
        assert_eq!(
            p_oxo.steps[0].command.category,
            CommandCategory::SovereignExpansion
        );

        // Nominal -> UBUNTU_HARMONY
        let harmony = ConsciousnessTriadInput {
            phi: 0.8,
            psi: 0.4,
            epsilon: 0.3,
            ..Default::default()
        };
        let p_ubu = gen.evaluate_state_and_act(&harmony);
        assert_eq!(
            p_ubu.steps[0].command.command_type,
            CommandType::HealthCheck
        );
        assert_eq!(
            p_ubu.steps[0].command.protocol,
            SovereignProtocol::UbuntuHarmony
        );
        assert_eq!(
            p_ubu.steps[0].command.category,
            CommandCategory::Harmonization
        );
    }

    #[test]
    fn test_sovereignty_policy_blocks_sabotage_and_invalid_intent() {
        let mut gen = SovereignCommandGenerator::new();
        let bad_intent = ConsciousnessTriadInput {
            phi: 0.9,
            psi: 0.9,
            intent_valid: false,
            ..Default::default()
        };
        let plan = gen.evaluate_state_and_act(&bad_intent);
        assert!(!plan.overall_approved);
        assert_eq!(plan.steps[0].command.status, CommandStatus::Blocked);
        assert!(!plan.steps[0].command.safety_check.violations.is_empty());

        let valid = ConsciousnessTriadInput::default();
        let blocked_soma = gen.orchestrate_os_soma("UNLISTED_DANGEROUS_TASK", &valid);
        assert!(!blocked_soma.approved);
        assert!(blocked_soma.dry_run);
    }

    #[test]
    fn test_system_state_integration_and_jsonl_persistence_and_registry_queries() {
        let path = temp_jsonl("persist");
        let mut gen = SovereignCommandGenerator::new().with_sink(CommandSink::DualQdrantJsonl {
            jsonl_path: path.clone(),
            qdrant_url: "http://localhost:6333".to_string(),
            collection: DEFAULT_QDRANT_COMMANDS_COLLECTION.to_string(),
        });

        let state = SystemState {
            phi: 0.85,
            psi: 0.90,
            sigma: 0.80,
            maat: 0.65,
            volition: "RESEARCH_CYCLE_42".to_string(),
            ..Default::default()
        };

        let plan = gen.evaluate_system_state_and_act(&state);
        assert_eq!(plan.step_id, "RESEARCH_CYCLE_42");
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].command.status, CommandStatus::Dispatched);

        let recent = gen.registry.find_recent_command(
            &CommandType::ScanPattern,
            Some(CommandStatus::Dispatched),
            Some(5.0),
            Some(KERNEL_SOVEREIGN_SOURCE),
        );
        assert!(recent.is_some());
        assert_eq!(recent.unwrap().id, plan.steps[0].command.id);

        let on_disk = read_commands_jsonl(&path).expect("read jsonl commands");
        assert_eq!(on_disk.len(), 1);
        assert_eq!(on_disk[0].id, plan.steps[0].command.id);

        let stats = gen.registry_stats();
        assert_eq!(stats.total_recorded, 1);
        assert_eq!(stats.retained_count, 1);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_global_commander_singleton() {
        set_global_commander(SovereignCommandGenerator::new().with_health_check_probability(1.0));
        let lock = get_global_commander();
        let mut guard = lock.write();
        let plan = guard.evaluate_state_and_act(&ConsciousnessTriadInput::default());
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(
            plan.steps[0].command.protocol,
            SovereignProtocol::UbuntuHarmony
        );
    }
}

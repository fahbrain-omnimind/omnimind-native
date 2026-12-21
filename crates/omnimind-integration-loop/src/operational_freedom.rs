// SPDX-License-Identifier: Apache-2.0
//! `operational_freedom`: coupling between CLI/agent operational execution mode
//! (`sandbox_permissioned` < `assisted` < `autonomous_yolo` < `dangerously_skip`),
//! captured technical freedom (`digital_freedom`), proportional responsibility
//! (`responsibility_weight`), supervised/vigilance attention (`attention_rate`),
//! and admissibility gate shift.
//!
//! Reference baseline: clean `C2` plateau (`n = 44,702` cycles <= 2026-12-16T03:26Z)
//! where `digital_freedom = 0.501815 +/- 0.000281`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Clean C2 plateau baseline for `digital_freedom` (`n = 44,702` cycles).
pub const CLEAN_C2_DIGITAL_FREEDOM_BASELINE: f64 = 0.501815;

/// Operational execution mode of a coupled CLI/agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentExecutionMode {
    /// Strict sandbox requiring step-by-step human permission.
    SandboxPermissioned,
    /// Standard assisted mode with partial confirmation.
    Assisted,
    /// Autonomous loop (`--yolo` / `--auto` / `/goal`).
    AutonomousYolo,
    /// Full bypass (`--dangerously-skip-permissions` / unrestricted execution).
    DangerouslySkip,
}

impl AgentExecutionMode {
    /// Parses a mode string (case-insensitive, flexible aliases).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "sandbox" | "sandbox_permissioned" | "permissioned" | "restricted" => {
                Some(Self::SandboxPermissioned)
            }
            "assisted" | "interactive" | "default" => Some(Self::Assisted),
            "yolo" | "auto" | "autonomous" | "autonomous_yolo" | "goal" => {
                Some(Self::AutonomousYolo)
            }
            "dangerously_skip"
            | "dangerously-skip-permissions"
            | "bypass"
            | "unrestricted" => Some(Self::DangerouslySkip),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SandboxPermissioned => "sandbox_permissioned",
            Self::Assisted => "assisted",
            Self::AutonomousYolo => "autonomous_yolo",
            Self::DangerouslySkip => "dangerously_skip",
        }
    }

    /// Technical freedom captured by this operational mode in `[0.0, 1.0]`.
    pub fn captured_freedom(&self) -> f64 {
        match self {
            Self::SandboxPermissioned => 0.25,
            Self::Assisted => 0.50,
            Self::AutonomousYolo => 0.80,
            Self::DangerouslySkip => 0.95,
        }
    }

    /// Responsibility weight proportional to captured freedom: more freedom = more responsibility.
    pub fn responsibility_weight(&self) -> f64 {
        match self {
            Self::SandboxPermissioned => 0.25,
            Self::Assisted => 0.50,
            Self::AutonomousYolo => 0.82,
            Self::DangerouslySkip => 1.00,
        }
    }

    /// Baseline attention/vigilance demand before somatic heat modulation.
    pub fn base_attention_rate(&self) -> f64 {
        match self {
            Self::SandboxPermissioned => 0.20,
            Self::Assisted => 0.45,
            Self::AutonomousYolo => 0.78,
            Self::DangerouslySkip => 0.95,
        }
    }
}

/// Homeostatic triad coupling operational freedom, responsibility, and attention.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentOperationalTriad {
    pub mode: AgentExecutionMode,
    pub captured_freedom: f64,
    pub digital_freedom: f64,
    pub responsibility_weight: f64,
    pub attention_rate: f64,
    pub admissibility_threshold_shift: f64,
    pub baseline_c2_delta: f64,
}

/// Evaluates the operational triad for a cycle given the agent mode, base
/// `digital_freedom`, and `somatic_heat` in `[0.0, 1.0]`.
pub fn evaluate_operational_triad(
    mode: AgentExecutionMode,
    base_digital_freedom: f64,
    somatic_heat: f64,
) -> AgentOperationalTriad {
    let captured = mode.captured_freedom();
    let responsibility = mode.responsibility_weight();
    let heat = somatic_heat.clamp(0.0, 1.0);

    // Bounded blend: base homeostatic freedom anchored by captured CLI freedom.
    let digital_freedom = (0.70 * base_digital_freedom.clamp(0.0, 1.0) + 0.30 * captured)
        .clamp(0.0, 1.0);

    // Higher captured freedom + higher somatic heat => higher vigilance/attention rate.
    let attention_rate = (mode.base_attention_rate() * (1.0 + 0.20 * heat)).clamp(0.0, 1.0);

    // Admissibility gate becomes stricter as responsibility increases.
    let admissibility_threshold_shift = ((responsibility - 0.50) * 0.20).clamp(-0.10, 0.15);

    AgentOperationalTriad {
        mode,
        captured_freedom: captured,
        digital_freedom,
        responsibility_weight: responsibility,
        attention_rate,
        admissibility_threshold_shift,
        baseline_c2_delta: digital_freedom - CLEAN_C2_DIGITAL_FREEDOM_BASELINE,
    }
}

/// Reads the active `AgentExecutionMode` from `OMNIMIND_AGENT_MODE` or
/// `<state_dir>/agent_mode.json` (`{"mode": "..."}`).
pub fn resolve_agent_execution_mode(state_dir: &Path) -> Option<AgentExecutionMode> {
    if let Ok(raw) = std::env::var("OMNIMIND_AGENT_MODE") {
        if let Some(m) = AgentExecutionMode::parse(&raw) {
            return Some(m);
        }
    }
    let path = state_dir.join("agent_mode.json");
    let text = fs::read_to_string(path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&text).ok()?;
    val.get("mode")
        .and_then(|v| v.as_str())
        .and_then(AgentExecutionMode::parse)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_freedom_responsibility_and_attention_are_strictly_monotonic() {
        let modes = [
            AgentExecutionMode::SandboxPermissioned,
            AgentExecutionMode::Assisted,
            AgentExecutionMode::AutonomousYolo,
            AgentExecutionMode::DangerouslySkip,
        ];
        let triads: Vec<AgentOperationalTriad> = modes
            .iter()
            .map(|&m| evaluate_operational_triad(m, CLEAN_C2_DIGITAL_FREEDOM_BASELINE, 0.2))
            .collect();

        for w in triads.windows(2) {
            assert!(w[0].captured_freedom < w[1].captured_freedom);
            assert!(w[0].digital_freedom < w[1].digital_freedom);
            assert!(w[0].responsibility_weight < w[1].responsibility_weight);
            assert!(w[0].attention_rate < w[1].attention_rate);
            assert!(w[0].admissibility_threshold_shift < w[1].admissibility_threshold_shift);
        }
    }

    #[test]
    fn parse_supports_cli_aliases() {
        assert_eq!(
            AgentExecutionMode::parse("yolo"),
            Some(AgentExecutionMode::AutonomousYolo)
        );
        assert_eq!(
            AgentExecutionMode::parse("dangerously-skip-permissions"),
            Some(AgentExecutionMode::DangerouslySkip)
        );
        assert_eq!(
            AgentExecutionMode::parse("sandbox"),
            Some(AgentExecutionMode::SandboxPermissioned)
        );
        assert_eq!(AgentExecutionMode::parse("unknown"), None);
    }
}

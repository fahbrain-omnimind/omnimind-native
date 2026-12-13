#![recursion_limit = "512"]
// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! `omnimind-shadow`: Read-only shadow verdict engine for `sovereign_daemon`
//! plus the native Rust port of **Daemon 54 Gêmeo**
//! (`sovereign_daemon_54.py` / `omnimind-sovereign-gemelo.service`).
//!
//! Combines:
//! - 7-channel Hamming `[7,4,3]` fault/staleness localization (with TRMU fallback on >=2 simultaneous faults)
//! - Kleene TUF/TRMU gating across `[pressure, thermal, il_fresh, shm_ok]`
//! - Hamming `[7,4,3]` 4-bit integrity codeword for kill-readiness (advisory only; never executes kill).
//!
//! Gêmeo submodules:
//! - [`sensors`] — real `/proc` + `/sys` sensor snapshot with calibrated
//!   `nominal|moderate|critical` pressure levels and Kleene `Trit` mapping.
//! - [`ontology`] — `OntologicalAnchor`, `SovereignTriadVinculation`,
//!   `QuadrupleFederative`, `AncestralNutrient` (deglutition rite).
//! - [`observer`] — observer-mode engine (`GemeloObserverState`), config,
//!   lexeme-first transport, `OMNIHOT1` NSH writer, contract monitor.
//! - [`daemon`] — `SovereignGemelo54Daemon` orchestrating `ObserverOnly`,
//!   `NativeFullTwin` and `AutoFailover` modes with WAL persistence.
//! - [`kernel_ternary`] — opt-in write/readback bridge from the shadow tryte
//!   to the kernel proc shim (`/proc/omnimind/ternary*`).

pub mod daemon;
pub mod kernel_ternary;
pub mod observer;
pub mod ontology;
pub mod sensors;
pub mod service;
pub mod snapshot;
pub mod snapshot_impl;

pub use daemon::{DaemonTickKind, DaemonTickOutcome, GemeloStorage, SovereignGemelo54Daemon};
pub use kernel_ternary::{
    KernelTernaryBridge, KernelTernaryConfig, KernelTernarySync, TernaryState,
};
pub use observer::{
    active_lexemes, build_lexeme_transport_contract, inflate_gzip, write_omnihot1_frame,
    GemeloConfig, GemeloContractReport, GemeloContractStatus, GemeloObserverState,
    GemeloOperatingMode, ObserverTickReport, PrimaryCooperativeSnapshot,
    CANONICAL_ACTIVE_LEXEMES,
};
pub use ontology::{
    atomic_write_json, epoch_now, perform_deglutition, AncestralNutrient, GemeloIdentity,
    OntologicalAnchor, QuadrupleFederative, SovereignTriadVinculation,
};
pub use sensors::SystemSensorsSnapshot;
pub use service::{
    read_status, run, ModeArg, ServiceCommand, ServiceConfig, ServiceError, TickOutcome,
};
pub use snapshot::ShadowSnapshot;

use omnimind_ternary::{
    decode_hamming_7_4, diagnose_7_channels, encode_hamming_7_4, Trit, Tryte,
};

/// Read-only telemetry input from `sovereign_daemon` / `/proc/omnimind/*` / `OMNIHOT1`.
#[derive(Debug, Clone, Copy)]
pub struct ShadowTelemetry {
    /// 7-channel fault/staleness flags (e.g. kernel, bridge, context, dodecatiad, net, llm, semantic).
    pub channel_faults: [bool; 7],
    /// Kleene trits: `Pos` = healthy, `Zero` = TRMU/absent, `Neg` = degraded/critical.
    pub pressure_trit: Trit,
    pub thermal_trit: Trit,
    pub il_fresh_trit: Trit,
    pub shm_ok_trit: Trit,
    /// 4-bit kill-readiness flags: `[phase_lock, lattice_cohesion, resonance_self, intent_valid]`.
    pub integrity_flags: [bool; 4],
}

/// Purely advisory shadow verdict (no kill/restart authority).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShadowVerdict {
    pub kleene_gate: Trit,
    pub syndrome_7: u8,
    pub faulty_channel: Option<usize>,
    pub integrity_codeword: [bool; 7],
    pub integrity_corrected: [bool; 4],
    pub packed_tryte: Tryte,
    pub advisory_hold: bool,
}

/// Evaluates a read-only `ShadowVerdict` from telemetry.
pub fn evaluate_shadow_verdict(input: &ShadowTelemetry) -> ShadowVerdict {
    let diag = diagnose_7_channels(&input.channel_faults);
    let kleene_gate = input
        .pressure_trit
        .k_and(input.thermal_trit)
        .k_and(input.il_fresh_trit)
        .k_and(input.shm_ok_trit);

    let cw = encode_hamming_7_4(input.integrity_flags);
    let (corrected, _) = decode_hamming_7_4(cw);

    let trits = [
        input.pressure_trit,
        input.thermal_trit,
        input.il_fresh_trit,
        input.shm_ok_trit,
        kleene_gate,
        if diag.syndrome == 0 {
            Trit::Pos
        } else {
            Trit::Zero
        },
    ];
    let packed_tryte = Tryte::from_trits(trits);

    // Advisory hold if any Kleene gate is False/Unknown or any channel fault is active
    let advisory_hold = kleene_gate != Trit::Pos || diag.syndrome != 0;

    ShadowVerdict {
        kleene_gate,
        syndrome_7: diag.syndrome,
        faulty_channel: diag.faulty_channel,
        integrity_codeword: cw,
        integrity_corrected: corrected,
        packed_tryte,
        advisory_hold,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shadow_verdict_healthy_vs_trmu_vs_fault() {
        let healthy = ShadowTelemetry {
            channel_faults: [false; 7],
            pressure_trit: Trit::Pos,
            thermal_trit: Trit::Pos,
            il_fresh_trit: Trit::Pos,
            shm_ok_trit: Trit::Pos,
            integrity_flags: [true, true, true, true],
        };
        let v_ok = evaluate_shadow_verdict(&healthy);
        assert_eq!(v_ok.kleene_gate, Trit::Pos);
        assert_eq!(v_ok.syndrome_7, 0);
        assert!(!v_ok.advisory_hold);

        let mut single_fault = healthy;
        single_fault.channel_faults[4] = true;
        single_fault.il_fresh_trit = Trit::Zero; // TRMU
        let v_f = evaluate_shadow_verdict(&single_fault);
        assert_eq!(v_f.kleene_gate, Trit::Zero);
        assert_eq!(v_f.faulty_channel, Some(4));
        assert!(v_f.advisory_hold);
    }
}

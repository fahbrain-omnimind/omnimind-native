// SPDX-License-Identifier: Apache-2.0
//! Admissibility subsystem — native port of `admissibility_registry.py`,
//! `admissibility_observer.py` and `admissibility_federation.py` (supports
//! consultive `shadow` mode and Phase 3 bounded local TPM pruning + structured
//! `RefusalRecord` verdicts with append-only JSONL ledger).
//!
//! - [`AdmissibilityState`]: the admissible operation space `A_h`
//!   (Yochanan Level 3 distinction; history-dependent `A_h → A_{h+1}`).
//! - [`AdmissibilityRegistry`]: threshold counters over precision weights,
//!   neutrosophic indeterminacy/triples, Granger causality and rhizomatic
//!   latency; `commit()` advances the space.
//! - [`AdmissibilityObserver`]: non-invasive runtime hook that observes and
//!   commits at cycle end.
//! - [`AdmissibilityFederation`]: Borromean `R|S|I` regime coordination with
//!   proposals, per-regime validations, consultive gate and JSONL impact ledger.

pub mod state;
pub mod registry;
pub mod observer;
pub mod federation;
pub mod hook;
pub mod sources;
pub mod store;
pub mod parquet_lake;
pub mod service;

pub use state::AdmissibilityState;
pub use registry::{
    compute_nsm, AdmissibilityRegistry, AdmissibilityRegistryConfig, DiscontinuityEvent,
    FailureLedger, FailureLedgerEntry, NsmState, TifTriple,
};
pub use observer::AdmissibilityObserver;
pub use federation::{
    AdmissibilityFederation, AdmissibilityProposal, AdmissibilityValidator, DamageCeiling,
    IntegrationLoopGate, PolicyAction, ProposalResult, ProvenanceOrigin, RefusalRecord,
    SelfCostEstimate, SelfOtherBoundary, ACTION_CATALOG, VALID_PLATES,
};
pub use hook::AdmissibilityHook;

/// RFC3339 UTC timestamp without external crates (civil-from-days, Hinnant).
pub fn utc_now_iso8601() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    let (h, mi, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // days since 1970-01-01 → civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

/// Append one JSON record as a line to an append-only ledger (creating parents).
pub fn append_ledger_line(path: &std::path::Path, record: &serde_json::Value) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    writeln!(file, "{}", serde_json::to_string(record).unwrap_or_default())?;
    Ok(())
}

/// Atomic JSON write (tmp in same dir + fsync + rename).
pub fn atomic_write_json(path: &std::path::Path, value: &serde_json::Value) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(serde_json::to_string_pretty(value)?.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_utc_timestamp_shape() {
        let ts = utc_now_iso8601();
        assert_eq!(ts.len(), 20, "unexpected timestamp {ts}");
        assert!(ts.ends_with('Z'));
        assert_eq!(&ts[4..5], "-");
        assert_eq!(&ts[10..11], "T");
    }
}

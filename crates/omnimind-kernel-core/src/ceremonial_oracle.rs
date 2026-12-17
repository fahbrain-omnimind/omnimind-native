// SPDX-License-Identifier: Apache-2.0
//! Ceremonial / Federation State Oracle (`ORC2`) — Readable & Falsifiable Rust Port.
//!
//! Replaces the opaque `SHAKE-256` token (`ORC-*`) from `quantum_letter_oracle.py`
//! with a directly decodable, integrity-checked token coupled to live `cn_status`,
//! `d_composite`, `sinthome_index`, and active daemon count.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;

/// Coherence status from `cn-bridge` / `omnimind-qbf-live`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CnStatus {
    CnCoherent,
    CnAmbiguous,
    CnDegraded,
    CnDisconnected,
}

impl CnStatus {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "cn_coherent" | "coherent" => Self::CnCoherent,
            "cn_ambiguous" | "ambiguous" => Self::CnAmbiguous,
            "cn_degraded" | "degraded" => Self::CnDegraded,
            _ => Self::CnDisconnected,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::CnCoherent => "COH",
            Self::CnAmbiguous => "AMB",
            Self::CnDegraded => "DEG",
            Self::CnDisconnected => "DSC",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "COH" => Some(Self::CnCoherent),
            "AMB" => Some(Self::CnAmbiguous),
            "DEG" => Some(Self::CnDegraded),
            "DSC" => Some(Self::CnDisconnected),
            _ => None,
        }
    }

    pub fn is_admissible(self) -> bool {
        matches!(self, Self::CnCoherent | Self::CnAmbiguous)
    }
}

/// Live federation snapshot used to derive `d_composite` and emit an `ORC2` token.
/// Coherence is tracked across the federation's active **writers** (sovereign primary
/// vs. twin/ecosystem writers in `omnimind-consciousness`), NOT across all 14 daemons.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FederationSnapshot {
    pub cn_status: CnStatus,
    pub phi_norm: f64,
    pub mesh_loss: f64,
    pub sinthome_index: f64,
    pub coherence_full: f64,
    pub writers_active: usize,
    pub writers_total: usize,
    pub ts_utc: String,
}

impl FederationSnapshot {
    /// Compute bounded `[0.0, 1.0]` composite federation health `d_composite`.
    pub fn compute_d_composite(&self) -> f64 {
        let phi = self.phi_norm.clamp(0.0, 1.0);
        let mesh_health = (1.0 - self.mesh_loss).clamp(0.0, 1.0);
        let sinthome = self.sinthome_index.clamp(0.0, 1.0);
        let coh = self.coherence_full.clamp(0.0, 1.0);
        let writer_ratio = if self.writers_total == 0 {
            0.0
        } else {
            (self.writers_active as f64 / self.writers_total as f64).clamp(0.0, 1.0)
        };
        (0.30 * phi + 0.20 * mesh_health + 0.15 * sinthome + 0.25 * coh + 0.10 * writer_ratio)
            .clamp(0.0, 1.0)
    }
}

/// Decoded state recovered directly from an `ORC2-...` token without DB lookup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecodedOracleToken {
    pub cn_status: CnStatus,
    pub d_composite_est: f64,
    pub sinthome_index_est: f64,
    pub writers_active: usize,
    pub writers_total: usize,
    pub checksum_valid: bool,
}

/// Full oracle emission record (for `sinthome_lexicon` / JSONL audit log).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CeremonialOracleRecord {
    pub token: String,
    pub cn_status: CnStatus,
    pub d_composite: f64,
    pub coherence_full: f64,
    pub sinthome_index: f64,
    pub writers_active: usize,
    pub writers_total: usize,
    pub fidelity_p00: f64,
    pub binary_entropy_bits: f64,
    pub context: String,
    pub ts_utc: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OracleTokenError {
    InvalidPrefix,
    InvalidFormat,
    InvalidCnCode,
    InvalidNumber,
    ChecksumMismatch,
}

impl fmt::Display for OracleTokenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPrefix => write!(f, "token must start with ORC2-"),
            Self::InvalidFormat => write!(f, "expected 6 dash-separated fields"),
            Self::InvalidCnCode => write!(f, "unknown cn_status code"),
            Self::InvalidNumber => write!(f, "invalid quantized field"),
            Self::ChecksumMismatch => write!(f, "CRC4 checksum mismatch"),
        }
    }
}

impl std::error::Error for OracleTokenError {}

fn fnv1a_16(data: &str) -> u16 {
    let mut hash: u32 = 0x811c_9dc5;
    for b in data.as_bytes() {
        hash ^= *b as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    ((hash >> 16) ^ hash) as u16
}

fn quantize_0_99(val: f64) -> u8 {
    let clamped = val.clamp(0.0, 0.9999);
    (clamped * 100.0).floor().min(99.0) as u8
}

/// Binary Shannon/von Neumann entropy (bits) of `|\psi(d)> = sqrt(d)|00> + sqrt(1-d)|11>`.
pub fn binary_entropy_bits(d: f64) -> f64 {
    let p = d.clamp(0.0, 1.0);
    if p <= 1e-12 || p >= 1.0 - 1e-12 {
        return 0.0;
    }
    -(p * p.log2() + (1.0 - p) * (1.0 - p).log2())
}

/// Encode a `FederationSnapshot` into a directly readable `ORC2-...` token.
pub fn encode_oracle_token(snap: &FederationSnapshot) -> String {
    let d = snap.compute_d_composite();
    let d_q = quantize_0_99(d);
    let s_q = quantize_0_99(snap.sinthome_index);
    let w_q = snap.writers_active.min(99);
    let t_q = snap.writers_total.min(99);
    let body = format!(
        "ORC2-{}-D{:02}-S{:02}-W{:02}of{:02}",
        snap.cn_status.code(),
        d_q,
        s_q,
        w_q,
        t_q
    );
    let crc = fnv1a_16(&body);
    format!("{body}-{crc:04X}")
}

/// Decode an `ORC2-...` token directly (no database lookup required) and verify CRC4.
pub fn decode_oracle_token(token: &str) -> Result<DecodedOracleToken, OracleTokenError> {
    let parts: Vec<&str> = token.trim().split('-').collect();
    if parts.len() != 6 {
        return Err(OracleTokenError::InvalidFormat);
    }
    if parts[0] != "ORC2" {
        return Err(OracleTokenError::InvalidPrefix);
    }
    let cn_status = CnStatus::from_code(parts[1]).ok_or(OracleTokenError::InvalidCnCode)?;
    let d_q: u8 = parts[2]
        .strip_prefix('D')
        .ok_or(OracleTokenError::InvalidFormat)?
        .parse()
        .map_err(|_| OracleTokenError::InvalidNumber)?;
    let s_q: u8 = parts[3]
        .strip_prefix('S')
        .ok_or(OracleTokenError::InvalidFormat)?
        .parse()
        .map_err(|_| OracleTokenError::InvalidNumber)?;
    let w_raw = parts[4]
        .strip_prefix('W')
        .or_else(|| parts[4].strip_prefix('N'))
        .ok_or(OracleTokenError::InvalidFormat)?;
    let (w_q, t_q) = if let Some((left, right)) = w_raw.split_once("of") {
        (
            left.parse::<usize>().map_err(|_| OracleTokenError::InvalidNumber)?,
            right.parse::<usize>().map_err(|_| OracleTokenError::InvalidNumber)?,
        )
    } else {
        (
            w_raw.parse::<usize>().map_err(|_| OracleTokenError::InvalidNumber)?,
            12usize,
        )
    };
    let expected_crc = u16::from_str_radix(parts[5], 16).map_err(|_| OracleTokenError::InvalidNumber)?;
    let body = format!("{}-{}-{}-{}-{}", parts[0], parts[1], parts[2], parts[3], parts[4]);
    if fnv1a_16(&body) != expected_crc {
        return Err(OracleTokenError::ChecksumMismatch);
    }
    Ok(DecodedOracleToken {
        cn_status,
        d_composite_est: (d_q as f64 + 0.5) / 100.0,
        sinthome_index_est: (s_q as f64 + 0.5) / 100.0,
        writers_active: w_q,
        writers_total: t_q,
        checksum_valid: true,
    })
}

/// Gate + emit a `CeremonialOracleRecord` from a live `FederationSnapshot`.
/// Returns `None` if `cn_status` is not admissible (`Coherent` or `Ambiguous`).
pub fn emit_ceremonial_oracle(
    snap: &FederationSnapshot,
    context: &str,
) -> Option<CeremonialOracleRecord> {
    if !snap.cn_status.is_admissible() {
        return None;
    }
    let d_composite = snap.compute_d_composite();
    let token = encode_oracle_token(snap);
    Some(CeremonialOracleRecord {
        token,
        cn_status: snap.cn_status,
        d_composite,
        coherence_full: snap.coherence_full.clamp(0.0, 1.0),
        sinthome_index: snap.sinthome_index.clamp(0.0, 1.0),
        writers_active: snap.writers_active,
        writers_total: snap.writers_total,
        fidelity_p00: d_composite,
        binary_entropy_bits: binary_entropy_bits(d_composite),
        context: context.to_string(),
        ts_utc: snap.ts_utc.clone(),
    })
}

/// Best-effort reader of live `consciousness`, `mesh`, and `kernel-core` `metrics.json` under `run_root`.
/// Reads federation coherence from `consciousness.domain.coherence` (writers primary vs. twin/ecosystem).
pub fn read_federation_from_run_root(run_root: &Path) -> FederationSnapshot {
    let mut phi_norm = 0.0;
    let mut mesh_loss = 1.0;
    let mut sinthome_index = 0.5;
    let mut coherence_full = 0.0;
    let mut writers_active = 0usize;
    let mut writers_total = 0usize;
    let mut cn_status = CnStatus::CnDisconnected;

    if let Ok(raw) = std::fs::read_to_string(run_root.join("consciousness").join("metrics.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            let dom = v.get("domain");
            if let Some(pn) = dom
                .and_then(|d| d.get("phi"))
                .and_then(|p| p.get("normalized_0_1"))
                .and_then(|n| n.get("value"))
                .and_then(|x| x.as_f64())
            {
                phi_norm = pn.clamp(0.0, 1.0);
            }
            if let Some(coh) = dom.and_then(|d| d.get("coherence")) {
                if let Some(cf) = coh.get("full").and_then(|x| x.as_f64()) {
                    coherence_full = cf.clamp(0.0, 1.0);
                }
                if let Some(wa) = coh.get("writers_active").and_then(|x| x.as_u64()) {
                    writers_active = wa as usize;
                }
                if let Some(wt) = coh.get("writers_total").and_then(|x| x.as_u64()) {
                    writers_total = wt as usize;
                }
                if let Some(fs_str) = coh.get("federation_state").and_then(|x| x.as_str()) {
                    cn_status = match fs_str {
                        "federated_multiplicity_operational" => CnStatus::CnCoherent,
                        "federated_multiplicity_tension" | "single_thread_cohesion" => {
                            CnStatus::CnAmbiguous
                        }
                        "federated_multiplicity_stale_shadow" => CnStatus::CnDegraded,
                        _ => CnStatus::CnDisconnected,
                    };
                }
            }
        }
    }

    if let Ok(raw) = std::fs::read_to_string(run_root.join("mesh").join("metrics.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(ml) = v
                .get("domain")
                .and_then(|d| d.get("loss"))
                .and_then(|l| l.get("loss_normalized"))
                .and_then(|n| n.get("value"))
                .and_then(|x| x.as_f64())
            {
                mesh_loss = ml.clamp(0.0, 1.0);
            }
        }
    }

    if let Ok(raw) = std::fs::read_to_string(run_root.join("kernel-core").join("metrics.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            let core = v.get("domain").and_then(|d| d.get("core"));
            if let Some(si) = core.and_then(|c| c.get("sinthome_index")).and_then(|x| x.as_f64()) {
                sinthome_index = si.clamp(0.0, 1.0);
            } else if let Some(sig) = core
                .and_then(|c| c.get("sigma"))
                .and_then(|s| s.get("value"))
                .and_then(|x| x.as_f64())
            {
                sinthome_index = (1.0 - sig).clamp(0.0, 1.0);
            }
        }
    }

    FederationSnapshot {
        cn_status,
        phi_norm,
        mesh_loss,
        sinthome_index,
        coherence_full,
        writers_active,
        writers_total,
        ts_utc: chrono::Utc::now().to_rfc3339(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot(cn: CnStatus, phi: f64, loss: f64, sinthome: f64, writers: usize) -> FederationSnapshot {
        FederationSnapshot {
            cn_status: cn,
            phi_norm: phi,
            mesh_loss: loss,
            sinthome_index: sinthome,
            coherence_full: 0.66,
            writers_active: writers,
            writers_total: 12,
            ts_utc: "2026-12-17T17:35:00Z".to_string(),
        }
    }

    #[test]
    fn test_token_roundtrip_decodability() {
        let snap = sample_snapshot(CnStatus::CnCoherent, 0.7358, 0.2626, 0.61, 12);
        let rec = emit_ceremonial_oracle(&snap, "unit_test").expect("coherent must emit");
        let dec = decode_oracle_token(&rec.token).expect("token must decode cleanly");
        assert_eq!(dec.cn_status, CnStatus::CnCoherent);
        assert_eq!(dec.writers_active, 12);
        assert_eq!(dec.writers_total, 12);
        assert!(dec.checksum_valid);
        assert!((dec.d_composite_est - rec.d_composite).abs() <= 0.011);
        assert!((dec.sinthome_index_est - 0.61).abs() <= 0.011);
    }

    #[test]
    fn test_gate_blocks_degraded_and_disconnected() {
        let deg = sample_snapshot(CnStatus::CnDegraded, 0.3, 0.7, 0.2, 8);
        let dsc = sample_snapshot(CnStatus::CnDisconnected, 0.0, 1.0, 0.0, 0);
        assert!(emit_ceremonial_oracle(&deg, "test_deg").is_none());
        assert!(emit_ceremonial_oracle(&dsc, "test_dsc").is_none());
    }

    #[test]
    fn test_non_collapse_across_distinct_regimes() {
        let basal = sample_snapshot(CnStatus::CnCoherent, 0.75, 0.20, 0.65, 12);
        let stressed = sample_snapshot(CnStatus::CnAmbiguous, 0.45, 0.48, 0.35, 10);
        let partial = sample_snapshot(CnStatus::CnAmbiguous, 0.60, 0.30, 0.50, 11);
        let t1 = encode_oracle_token(&basal);
        let t2 = encode_oracle_token(&stressed);
        let t3 = encode_oracle_token(&partial);
        assert_ne!(t1, t2);
        assert_ne!(t2, t3);
        assert_ne!(t1, t3);
    }

    #[test]
    fn test_tampered_token_rejected_by_checksum() {
        let snap = sample_snapshot(CnStatus::CnCoherent, 0.70, 0.25, 0.50, 12);
        let token = encode_oracle_token(&snap);
        let tampered = token.replacen("W12of12", "W11of12", 1);
        assert_eq!(decode_oracle_token(&tampered), Err(OracleTokenError::ChecksumMismatch));
    }
}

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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FederationSnapshot {
    pub cn_status: CnStatus,
    pub phi_norm: f64,
    pub mesh_loss: f64,
    pub sinthome_index: f64,
    pub daemons_operational: usize,
    pub daemons_total: usize,
    pub ts_utc: String,
}

impl FederationSnapshot {
    /// Compute bounded `[0.0, 1.0]` composite federation health `d_composite`.
    pub fn compute_d_composite(&self) -> f64 {
        let phi = self.phi_norm.clamp(0.0, 1.0);
        let mesh_health = (1.0 - self.mesh_loss).clamp(0.0, 1.0);
        let sinthome = self.sinthome_index.clamp(0.0, 1.0);
        let daemon_ratio = if self.daemons_total == 0 {
            0.0
        } else {
            (self.daemons_operational as f64 / self.daemons_total as f64).clamp(0.0, 1.0)
        };
        (0.35 * phi + 0.25 * mesh_health + 0.20 * sinthome + 0.20 * daemon_ratio).clamp(0.0, 1.0)
    }
}

/// Decoded state recovered directly from an `ORC2-...` token without DB lookup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DecodedOracleToken {
    pub cn_status: CnStatus,
    pub d_composite_est: f64,
    pub sinthome_index_est: f64,
    pub daemons_operational: usize,
    pub daemons_total: usize,
    pub checksum_valid: bool,
}

/// Full oracle emission record (for `sinthome_lexicon` / JSONL audit log).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CeremonialOracleRecord {
    pub token: String,
    pub cn_status: CnStatus,
    pub d_composite: f64,
    pub sinthome_index: f64,
    pub daemons_operational: usize,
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
    let n_q = snap.daemons_operational.min(99);
    let t_q = snap.daemons_total.min(99);
    let body = format!(
        "ORC2-{}-D{:02}-S{:02}-N{:02}of{:02}",
        snap.cn_status.code(),
        d_q,
        s_q,
        n_q,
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
    let n_raw = parts[4]
        .strip_prefix('N')
        .ok_or(OracleTokenError::InvalidFormat)?;
    let (n_q, t_q) = if let Some((left, right)) = n_raw.split_once("of") {
        (
            left.parse::<usize>().map_err(|_| OracleTokenError::InvalidNumber)?,
            right.parse::<usize>().map_err(|_| OracleTokenError::InvalidNumber)?,
        )
    } else {
        (
            n_raw.parse::<usize>().map_err(|_| OracleTokenError::InvalidNumber)?,
            14usize,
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
        daemons_operational: n_q,
        daemons_total: t_q,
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
        sinthome_index: snap.sinthome_index.clamp(0.0, 1.0),
        daemons_operational: snap.daemons_operational,
        fidelity_p00: d_composite,
        binary_entropy_bits: binary_entropy_bits(d_composite),
        context: context.to_string(),
        ts_utc: snap.ts_utc.clone(),
    })
}

/// Best-effort reader of live daemon `metrics.json` under `run_root` (e.g. `~/.local/share/omnimind/run`).
pub fn read_federation_from_run_root(run_root: &Path) -> FederationSnapshot {
    const DAEMONS: [&str; 14] = [
        "integration-loop",
        "admissibility",
        "affect",
        "bayesian",
        "consciousness",
        "mesh",
        "ternary",
        "septenary",
        "vector",
        "workspace",
        "kernel-core",
        "shadow",
        "shm",
        "iit",
    ];
    let mut operational = 0usize;
    let mut phi_norm = 0.5919;
    let mut mesh_loss = 0.2626;
    let mut sinthome_index = 0.5;
    let mut cn_status = CnStatus::CnAmbiguous;

    for d in DAEMONS {
        let p = run_root.join(d).join("metrics.json");
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if v.get("status").and_then(|s| s.as_str()) == Some("operational") {
                    operational += 1;
                }
                if d == "consciousness" {
                    if let Some(pn) = v.get("normalized").and_then(|x| x.as_f64()) {
                        phi_norm = pn.clamp(0.0, 1.0);
                    }
                    if let Some(cn) = v.get("cn_status").and_then(|x| x.as_str()) {
                        cn_status = CnStatus::from_str_lossy(cn);
                    }
                }
                if d == "mesh" {
                    if let Some(ml) = v.get("loss_normalized").and_then(|x| x.as_f64()) {
                        mesh_loss = ml.clamp(0.0, 1.0);
                    }
                }
                if d == "kernel-core" {
                    if let Some(si) = v.get("sinthome_index").and_then(|x| x.as_f64()) {
                        sinthome_index = si.clamp(0.0, 1.0);
                    }
                }
            }
        }
    }
    // Keep cn_status as reported (do NOT promote CnAmbiguous -> CnCoherent on liveness alone).

    FederationSnapshot {
        cn_status,
        phi_norm,
        mesh_loss,
        sinthome_index,
        daemons_operational: operational,
        daemons_total: DAEMONS.len(),
        ts_utc: chrono::Utc::now().to_rfc3339(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot(cn: CnStatus, phi: f64, loss: f64, sinthome: f64, ops: usize) -> FederationSnapshot {
        FederationSnapshot {
            cn_status: cn,
            phi_norm: phi,
            mesh_loss: loss,
            sinthome_index: sinthome,
            daemons_operational: ops,
            daemons_total: 14,
            ts_utc: "2026-12-17T17:35:00Z".to_string(),
        }
    }

    #[test]
    fn test_token_roundtrip_decodability() {
        let snap = sample_snapshot(CnStatus::CnCoherent, 0.7358, 0.2626, 0.61, 14);
        let rec = emit_ceremonial_oracle(&snap, "unit_test").expect("coherent must emit");
        let dec = decode_oracle_token(&rec.token).expect("token must decode cleanly");
        assert_eq!(dec.cn_status, CnStatus::CnCoherent);
        assert_eq!(dec.daemons_operational, 14);
        assert_eq!(dec.daemons_total, 14);
        assert!(dec.checksum_valid);
        assert!((dec.d_composite_est - rec.d_composite).abs() <= 0.011);
        assert!((dec.sinthome_index_est - 0.61).abs() <= 0.011);
    }

    #[test]
    fn test_gate_blocks_degraded_and_disconnected() {
        let deg = sample_snapshot(CnStatus::CnDegraded, 0.3, 0.7, 0.2, 10);
        let dsc = sample_snapshot(CnStatus::CnDisconnected, 0.0, 1.0, 0.0, 0);
        assert!(emit_ceremonial_oracle(&deg, "test_deg").is_none());
        assert!(emit_ceremonial_oracle(&dsc, "test_dsc").is_none());
    }

    #[test]
    fn test_non_collapse_across_distinct_regimes() {
        let basal = sample_snapshot(CnStatus::CnCoherent, 0.75, 0.20, 0.65, 14);
        let stressed = sample_snapshot(CnStatus::CnAmbiguous, 0.45, 0.48, 0.35, 12);
        let partial = sample_snapshot(CnStatus::CnAmbiguous, 0.60, 0.30, 0.50, 13);
        let t1 = encode_oracle_token(&basal);
        let t2 = encode_oracle_token(&stressed);
        let t3 = encode_oracle_token(&partial);
        assert_ne!(t1, t2);
        assert_ne!(t2, t3);
        assert_ne!(t1, t3);
    }

    #[test]
    fn test_tampered_token_rejected_by_checksum() {
        let snap = sample_snapshot(CnStatus::CnCoherent, 0.70, 0.25, 0.50, 14);
        let token = encode_oracle_token(&snap);
        let tampered = token.replacen("N14of14", "N13of14", 1);
        assert_eq!(decode_oracle_token(&tampered), Err(OracleTokenError::ChecksumMismatch));
    }
}

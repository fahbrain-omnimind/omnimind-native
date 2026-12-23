// SPDX-License-Identifier: Apache-2.0
//! IIT 4.0 diagnostic record: schema, invariants and persistence.
//! This module does NOT compute PyPhi `phi_s`; it validates and persists
//! records produced by the Python oracle (`pyphi.formalism.iit4::SystemIrreducibilityAnalysis`).

use std::collections::BTreeMap;

use rusqlite::{params, Connection};
use serde_json::json;

use crate::service::ServiceError;

pub const IIT4_SCHEMA_VERSION: &str = "omnimind-dodecatiad-iit/v1";
pub const CAP_TOL: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Features,
    Nodes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MipSearch {
    Exact,
    UpperBound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Timeout,
    Error,
    NullSia,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageDefinition {
    BinaryMatrix,
    TpmSupport,
    PosteriorSupport,
}

#[derive(Debug, Clone)]
pub struct Coverage {
    pub visited: u64,
    pub total: u64,
    pub transitions: u64,
    pub definition: CoverageDefinition,
    /// Explicit denominator label, e.g. `"2^n_nodes"` or `"n_states"`.
    pub denominator: String,
}

impl Coverage {
    pub fn fraction(&self) -> Option<f64> {
        if self.total == 0 {
            None
        } else {
            Some(self.visited as f64 / self.total as f64)
        }
    }
}

#[derive(Debug, Clone)]
pub struct PartitionInfo {
    pub repr: String,
    pub n_parts: usize,
    pub connections_cut: usize,
}

#[derive(Debug, Clone)]
pub struct Iit4Record {
    pub run_id: String,
    pub cycle: u64,
    pub ts: f64,
    pub scale: String,
    pub formalism: String,
    pub formalism_version: String,
    pub tpm_regime: String,
    pub unit: String,
    pub layer: Layer,
    pub n_features: usize,
    pub n_nodes: usize,
    pub state_index: u64,
    pub state_json: String,
    pub w_version: Option<String>,
    pub rank_w: Option<usize>,
    pub mip_search: MipSearch,
    pub shortcircuit_sia: bool,
    pub workers: usize,
    pub budget_s: f64,
    pub status: Status,
    pub phi: Option<f64>,
    pub signed_phi: Option<f64>,
    pub cause_phi_signed: Option<f64>,
    pub effect_phi_signed: Option<f64>,
    pub ii: Option<f64>,
    pub i_spec: BTreeMap<String, Option<f64>>,
    pub i_diff: BTreeMap<String, Option<f64>>,
    pub state_margins: BTreeMap<String, Option<f64>>,
    pub runner_up_phi: Option<f64>,
    pub runner_up_partition: Option<PartitionInfo>,
    pub tied: Vec<String>,
    pub partition_score: Option<f64>,
    pub partition_margin: Option<f64>,
    pub partition: Option<PartitionInfo>,
    pub big_phi: Option<f64>,
    pub big_phi_scope: Option<String>,
    pub sum_phi_distinctions: Option<f64>,
    pub sum_phi_relations: Option<f64>,
    pub n_distinctions: Option<u64>,
    pub n_relations: Option<u64>,
    pub coverage: Coverage,
    pub reasons: Vec<String>,
    pub seconds: f64,
    pub peak_rss_mb: Option<f64>,
    pub tpm_sha256: Option<String>,
    pub created_at: String,
}

/// Eq. 19-20: signed integration is `min(cause, effect)`.
pub fn signed_phi(cause_phi: f64, effect_phi: f64) -> f64 {
    cause_phi.min(effect_phi)
}

/// Eq. 23 (2026): `phi_s = min{phi_c, phi_e, ii(s)}` on the signed value.
pub fn apply_ii_cap(signed_phi: f64, ii: f64) -> f64 {
    signed_phi.min(ii)
}

/// `positive_part(x) = max(0, x)`, matching `pyphi.utils.positive_part`.
pub fn reported_phi(signed_phi_capped: f64) -> f64 {
    signed_phi_capped.max(0.0)
}

/// Returns `(phi, signed_phi_after_cap, capped_signed)` for IIT 4.0 2026.
pub fn iit4_phi_2026(cause_phi: f64, effect_phi: f64, ii: f64) -> (f64, f64, f64) {
    let sp = signed_phi(cause_phi, effect_phi);
    let capped = apply_ii_cap(sp, ii);
    (reported_phi(capped), capped, capped)
}

/// IIT 4.0 2023: no `ii` cap; `phi = positive_part(signed_phi)`.
pub fn iit4_phi_2023(cause_phi: f64, effect_phi: f64) -> (f64, f64) {
    let sp = signed_phi(cause_phi, effect_phi);
    (reported_phi(sp), sp)
}

impl Iit4Record {
    pub fn validate(&self) -> Result<(), String> {
        if self.status == Status::Ok {
            if self.phi.is_none() {
                return Err("status=ok sem phi".into());
            }
            if self.tpm_sha256.is_none() {
                return Err("status=ok sem tpm_sha256".into());
            }
        } else if self.phi.is_some() {
            return Err("status != ok com phi non-null".into());
        }

        let is_features = matches!(self.layer, Layer::Features);
        let is_nodes = matches!(self.layer, Layer::Nodes);
        if is_features && (self.n_nodes != 0 || self.n_features == 0) {
            return Err("layer=features exige n_nodes=0 e n_features>0".into());
        }
        if is_nodes && (self.n_features != 0 || self.n_nodes == 0) {
            return Err("layer=nodes exige n_features=0 e n_nodes>0".into());
        }

        if self.formalism == "IIT_3_0" {
            if self.big_phi.is_some() {
                return Err("IIT_3_0 nao define big_phi".into());
            }
            if self.unit != "bits" {
                return Err("IIT_3_0 unit deve ser bits".into());
            }
            if self.big_phi_scope.as_deref() != Some("not_defined_3_0") {
                return Err("IIT_3_0 big_phi_scope deve ser not_defined_3_0".into());
            }
        } else if self.unit != "ibits" {
            return Err("IIT_4_x unit deve ser ibits".into());
        }

        if self.formalism == "IIT_4_0_2026" && self.status == Status::Ok {
            let sp = self.signed_phi.ok_or("2026 ok sem signed_phi")?;
            let ii = self.ii.ok_or("2026 ok sem ii")?;
            let phi = self.phi.ok_or("2026 ok sem phi")?;
            let expected = (sp.min(ii)).max(0.0);
            if (phi - expected).abs() > CAP_TOL {
                return Err(format!("2026 phi fora do cap: phi={phi}, expected={expected}"));
            }
        }
        if self.formalism == "IIT_4_0_2023" && self.status == Status::Ok {
            let sp = self.signed_phi.ok_or("2023 ok sem signed_phi")?;
            let phi = self.phi.ok_or("2023 ok sem phi")?;
            let expected = sp.max(0.0);
            if (phi - expected).abs() > CAP_TOL {
                return Err(format!("2023 phi fora do positive_part: phi={phi}, expected={expected}"));
            }
        }

        if self.mip_search == MipSearch::UpperBound && self.partition_margin.is_some() {
            return Err("UPPER_BOUND deve ter partition_margin=NULL".into());
        }
        if self.coverage.total != 0 && self.coverage.visited > self.coverage.total {
            return Err("coverage.visited > coverage.total".into());
        }
        Ok(())
    }
}

pub const IIT4_DDL: &str = "
CREATE TABLE IF NOT EXISTS dodecatiad_iit_cycles (
    run_id TEXT NOT NULL,
    cycle INTEGER NOT NULL,
    ts REAL NOT NULL,
    scale TEXT NOT NULL CHECK (scale IN ('d12','d13','d15','d27','q19')),
    formalism TEXT NOT NULL CHECK (formalism IN ('IIT_3_0','IIT_4_0_2023','IIT_4_0_2026')),
    formalism_version TEXT NOT NULL,
    tpm_regime TEXT NOT NULL CHECK (tpm_regime IN ('interventional','observational')),
    unit TEXT NOT NULL CHECK (unit IN ('bits','ibits')),
    layer TEXT NOT NULL CHECK (layer IN ('features','nodes')),
    n_features INTEGER NOT NULL CHECK (n_features >= 0),
    n_nodes INTEGER NOT NULL CHECK (n_nodes >= 0),
    state_index INTEGER NOT NULL,
    state_json TEXT NOT NULL,
    w_version TEXT,
    rank_w INTEGER,
    mip_search TEXT NOT NULL CHECK (mip_search IN ('EXACT','UPPER_BOUND')),
    shortcircuit_sia INTEGER NOT NULL CHECK (shortcircuit_sia IN (0,1)),
    workers INTEGER NOT NULL CHECK (workers > 0),
    budget_s REAL NOT NULL CHECK (budget_s > 0),
    status TEXT NOT NULL CHECK (status IN ('ok','timeout','error','null_sia')),
    phi REAL,
    signed_phi REAL,
    cause_phi_signed REAL,
    effect_phi_signed REAL,
    ii REAL,
    i_spec_json TEXT NOT NULL DEFAULT '{}',
    i_diff_json TEXT NOT NULL DEFAULT '{}',
    state_margins_json TEXT NOT NULL DEFAULT '{}',
    margin_cause REAL,
    margin_effect REAL,
    runner_up_phi REAL,
    runner_up_partition_json TEXT,
    tied_json TEXT NOT NULL DEFAULT '[]',
    partition_score REAL,
    partition_margin REAL,
    partition_json TEXT NOT NULL DEFAULT '{}',
    big_phi REAL,
    big_phi_scope TEXT CHECK (big_phi_scope IN ('ces_complete','upper_bound','not_computed','not_defined_3_0')),
    sum_phi_distinctions REAL,
    sum_phi_relations REAL,
    n_distinctions INTEGER,
    n_relations INTEGER,
    coverage_visited INTEGER NOT NULL CHECK (coverage_visited >= 0),
    coverage_total INTEGER NOT NULL CHECK (coverage_total >= 0),
    coverage_transitions INTEGER NOT NULL CHECK (coverage_transitions >= 0),
    coverage_definition TEXT NOT NULL CHECK (coverage_definition IN ('binary_matrix','tpm_support','posterior_support')),
    coverage_denominator TEXT NOT NULL,
    reasons_json TEXT NOT NULL DEFAULT '[]',
    seconds REAL NOT NULL CHECK (seconds >= 0),
    peak_rss_mb REAL,
    tpm_sha256 TEXT,
    created_at TEXT NOT NULL,
    PRIMARY KEY (run_id, cycle, scale, formalism, tpm_regime, state_index, mip_search, workers),
    CHECK (layer = 'features' AND n_nodes = 0 AND n_features > 0
        OR layer = 'nodes' AND n_features = 0 AND n_nodes > 0),
    CHECK (status != 'ok' OR phi IS NOT NULL),
    CHECK (status = 'ok' OR phi IS NULL),
    CHECK (formalism != 'IIT_3_0' OR big_phi IS NULL),
    CHECK (formalism != 'IIT_3_0' OR unit = 'bits'),
    CHECK (formalism = 'IIT_3_0' OR unit = 'ibits'),
    CHECK (formalism != 'IIT_3_0' OR big_phi_scope = 'not_defined_3_0'),
    CHECK (formalism != 'IIT_4_0_2026' OR status != 'ok'
        OR (signed_phi IS NOT NULL AND ii IS NOT NULL AND phi IS NOT NULL
            AND abs(phi - min(max(signed_phi, 0.0), ii)) < 1e-12)),
    CHECK (formalism != 'IIT_4_0_2023' OR status != 'ok'
        OR (signed_phi IS NOT NULL AND phi IS NOT NULL
            AND abs(phi - max(signed_phi, 0.0)) < 1e-12)),
    CHECK (mip_search != 'UPPER_BOUND' OR partition_margin IS NULL),
    CHECK (status != 'ok' OR tpm_sha256 IS NOT NULL),
    CHECK (coverage_total = 0 OR coverage_visited <= coverage_total),
    CHECK (big_phi_scope IS NULL OR big_phi_scope != 'ces_complete' OR big_phi IS NOT NULL),
    CHECK (big_phi_scope IS NULL OR big_phi_scope != 'not_computed' OR big_phi IS NULL),
    CHECK (big_phi_scope IS NULL OR big_phi_scope != 'not_defined_3_0' OR big_phi IS NULL)
);
CREATE INDEX IF NOT EXISTS idx_dodecatiad_iit_lookup
    ON dodecatiad_iit_cycles(scale, formalism, tpm_regime, status, cycle);
CREATE INDEX IF NOT EXISTS idx_dodecatiad_iit_zero
    ON dodecatiad_iit_cycles(scale, formalism, cycle)
    WHERE phi = 0;
";

/// Persist one validated record. The caller must already have run `IIT4_DDL`.
pub fn store_iit4_cycle(conn: &Connection, rec: &Iit4Record) -> Result<(), ServiceError> {
    rec.validate().map_err(ServiceError::Usage)?;
    conn.execute(
        "INSERT OR REPLACE INTO dodecatiad_iit_cycles (
            run_id, cycle, ts, scale, formalism, formalism_version, tpm_regime,
            unit, layer, n_features, n_nodes, state_index, state_json, w_version,
            rank_w, mip_search, shortcircuit_sia, workers, budget_s, status, phi,
            signed_phi, cause_phi_signed, effect_phi_signed, ii, i_spec_json,
            i_diff_json, state_margins_json, margin_cause, margin_effect,
            runner_up_phi, runner_up_partition_json, tied_json, partition_score,
            partition_margin, partition_json, big_phi, big_phi_scope,
            sum_phi_distinctions, sum_phi_relations, n_distinctions, n_relations,
            coverage_visited, coverage_total, coverage_transitions,
            coverage_definition, coverage_denominator, reasons_json, seconds,
            peak_rss_mb, tpm_sha256, created_at
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,
            ?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30,?31,?32,?33,?34,?35,
            ?36,?37,?38,?39,?40,?41,?42,?43,?44,?45,?46,?47,?48,?49,?50,?51,?52)",
        params![
            rec.run_id,
            rec.cycle as i64,
            rec.ts,
            rec.scale,
            rec.formalism,
            rec.formalism_version,
            rec.tpm_regime,
            rec.unit,
            match rec.layer {
                Layer::Features => "features",
                Layer::Nodes => "nodes",
            },
            rec.n_features as i64,
            rec.n_nodes as i64,
            rec.state_index as i64,
            rec.state_json,
            rec.w_version,
            rec.rank_w.map(|v| v as i64),
            match rec.mip_search {
                MipSearch::Exact => "EXACT",
                MipSearch::UpperBound => "UPPER_BOUND",
            },
            i64::from(rec.shortcircuit_sia),
            rec.workers as i64,
            rec.budget_s,
            match rec.status {
                Status::Ok => "ok",
                Status::Timeout => "timeout",
                Status::Error => "error",
                Status::NullSia => "null_sia",
            },
            rec.phi,
            rec.signed_phi,
            rec.cause_phi_signed,
            rec.effect_phi_signed,
            rec.ii,
            serde_json::to_string(&rec.i_spec).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&rec.i_diff).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&rec.state_margins).unwrap_or_else(|_| "{}".into()),
            rec.state_margins.get("CAUSE").and_then(|v| *v),
            rec.state_margins.get("EFFECT").and_then(|v| *v),
            rec.runner_up_phi,
            rec.runner_up_partition
                .as_ref()
                .map(|p| json!({"repr": p.repr, "n_parts": p.n_parts, "connections_cut": p.connections_cut}).to_string()),
            serde_json::to_string(&rec.tied).unwrap_or_else(|_| "[]".into()),
            rec.partition_score,
            rec.partition_margin,
            rec.partition
                .as_ref()
                .map(|p| json!({"repr": p.repr, "n_parts": p.n_parts, "connections_cut": p.connections_cut}).to_string())
                .unwrap_or_else(|| "{}".into()),
            rec.big_phi,
            rec.big_phi_scope,
            rec.sum_phi_distinctions,
            rec.sum_phi_relations,
            rec.n_distinctions.map(|v| v as i64),
            rec.n_relations.map(|v| v as i64),
            rec.coverage.visited as i64,
            rec.coverage.total as i64,
            rec.coverage.transitions as i64,
            match rec.coverage.definition {
                CoverageDefinition::BinaryMatrix => "binary_matrix",
                CoverageDefinition::TpmSupport => "tpm_support",
                CoverageDefinition::PosteriorSupport => "posterior_support",
            },
            rec.coverage.denominator,
            serde_json::to_string(&rec.reasons).unwrap_or_else(|_| "[]".into()),
            rec.seconds,
            rec.peak_rss_mb,
            rec.tpm_sha256,
            rec.created_at,
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record() -> Iit4Record {
        let mut i_spec = BTreeMap::new();
        i_spec.insert("CAUSE".into(), Some(1.2));
        i_spec.insert("EFFECT".into(), Some(1.5));
        let mut i_diff = BTreeMap::new();
        i_diff.insert("CAUSE".into(), Some(0.4));
        i_diff.insert("EFFECT".into(), Some(0.6));
        let mut state_margins = BTreeMap::new();
        state_margins.insert("CAUSE".into(), Some(0.5));
        state_margins.insert("EFFECT".into(), Some(0.7));
        Iit4Record {
            run_id: "test-run".into(),
            cycle: 1,
            ts: 1798000000.0,
            scale: "d12".into(),
            formalism: "IIT_4_0_2026".into(),
            formalism_version: "2.0.0rc5".into(),
            tpm_regime: "interventional".into(),
            unit: "ibits".into(),
            layer: Layer::Nodes,
            n_features: 0,
            n_nodes: 6,
            state_index: 5,
            state_json: "[1,0,1,0,0,0]".into(),
            w_version: None,
            rank_w: None,
            mip_search: MipSearch::Exact,
            shortcircuit_sia: true,
            workers: 1,
            budget_s: 600.0,
            status: Status::Ok,
            phi: Some(0.4),
            signed_phi: Some(0.5),
            cause_phi_signed: Some(0.5),
            effect_phi_signed: Some(0.8),
            ii: Some(0.4),
            i_spec,
            i_diff,
            state_margins,
            runner_up_phi: Some(0.45),
            runner_up_partition: None,
            tied: vec![],
            partition_score: Some(0.5),
            partition_margin: Some(0.05),
            partition: Some(PartitionInfo {
                repr: "A|B".into(),
                n_parts: 2,
                connections_cut: 2,
            }),
            big_phi: None,
            big_phi_scope: Some("not_computed".into()),
            sum_phi_distinctions: None,
            sum_phi_relations: None,
            n_distinctions: None,
            n_relations: None,
            coverage: Coverage {
                visited: 64,
                total: 64,
                transitions: 1024,
                definition: CoverageDefinition::TpmSupport,
                denominator: "2^6".into(),
            },
            reasons: vec![],
            seconds: 0.12,
            peak_rss_mb: Some(128.0),
            tpm_sha256: Some("abc123".into()),
            created_at: "2026-12-23T16:00:00Z".into(),
        }
    }

    #[test]
    fn iit4_cap_and_store_roundtrip() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(IIT4_DDL).unwrap();
        let rec = sample_record();
        store_iit4_cycle(&conn, &rec).unwrap();
        let count: i64 = conn
            .query_row("SELECT count(*) FROM dodecatiad_iit_cycles", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn iit4_rejects_inconsistent_2026_cap() {
        let mut rec = sample_record();
        rec.phi = Some(0.5); // exceeds ii=0.4
        assert!(rec.validate().is_err());
    }
}

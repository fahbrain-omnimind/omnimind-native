// SPDX-License-Identifier: Apache-2.0
//! Cross-daemon feedback hub (`BusFeedbackHub`) for `omnimind-integration-loop`.
//!
//! Bridges the 13 sibling daemons (`metrics.json` + `bus.sqlite`) and
//! `erika_server` (`erika.llm` events on `bus.sqlite`) into the loop's
//! [`SharedWorkspace`] and cycle state, and publishes `integration.cycle` back
//! onto the shared bus.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use omnimind_bus::{BusEvent, BusHandle};
use omnimind_cn_bridge::{
    evaluate_cn_cycle, CnCycleInput, CulturalRegister, WaveFeatures,
};
use omnimind_cn_ledger::ReindexingBuffer;
use omnimind_phenomenology::{
    DendriticQualiaLayer as PoiraziDendriticLayer, DreamObserver, HorizonTracker, IgnitionCandidate,
    LongitudinalDuration, MeaningMaker, SymbolicQualiaField, ValueCategory,
    WorkspaceIgnitionEngine,
};
use omnimind_qbf_live::{QbfLiveRecord, QbfLiveStore};
use omnimind_workspace_core::SharedWorkspace;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::loop_engine::IntegrationLoop;

static LAST_ERIKA_COUPLING: OnceLock<Mutex<Option<(Option<f64>, Option<f64>)>>> = OnceLock::new();

fn last_erika_cache() -> &'static Mutex<Option<(Option<f64>, Option<f64>)>> {
    LAST_ERIKA_COUPLING.get_or_init(|| Mutex::new(None))
}

const SIBLING_DAEMONS: &[(&str, &str)] = &[
    ("mesh", "loss.loss_total.value"),
    ("affect", "trytes.sum"),
    ("ternary", "trytes.sum"),
    ("consciousness", "phi.normalized_0_1.value"),
    ("iit", "phi.value"),
    ("bayesian", "phi_star.gaussian_nats.value"),
    ("kernel-core", "core.maat"),
    ("septenary", "thermo.entropy_bits"),
    ("vector", "quantization.nonzero_trit_ratio.value"),
    ("shadow", "machine.mem_used_pct"),
    ("admissibility", "cycle_duration_ms"),
    ("shm", "host.mem_used_fraction"),
    ("workspace", "run.cycle"),
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BusFeedbackSummary {
    pub sources_active: usize,
    pub bus_events_consumed: usize,
    pub erika_chi_eff: Option<f64>,
    pub erika_drift: Option<f64>,
    pub mesh_loss: Option<f64>,
    pub mesh_reg_epistemic: Option<f64>,
    pub mesh_reg_conflict: Option<f64>,
    pub mesh_reg_fatigue: Option<f64>,
    pub affect_trytes_sum: Option<f64>,
    pub ternary_tryte_sum: Option<f64>,
    pub iit_phi_star: Option<f64>,
    pub consciousness_phi_norm: Option<f64>,
    pub last_bus_seq: i64,
    pub ignition_winner: Option<String>,
    pub ignition_count: u64,
    pub dream_sleep_state: String,
    pub dream_novelty: f64,
    pub meaning_overall: f64,
    pub scars_emerged: usize,
    pub recommended_stance: Option<String>,
    pub damping_ratio_xi: Option<f64>,
    pub somatic_heat: Option<f64>,
    pub symbolic_modulation_bias: Option<f64>,
    pub cn_regime: Option<String>,
    pub cn_concurrence: Option<f64>,
    pub qbf_bias: Option<f64>,
    pub wave_theta: Option<f64>,
    pub qbf_live_persisted: bool,
    pub kernel_freud_omega: Option<f64>,
    pub sketch_8192_l2: Option<f64>,
    pub sketch_8192_ipr: Option<f64>,
    pub sketch_8192_abs_max: Option<f64>,
    pub sketch_8192_active_scales: Option<f64>,
    pub skipped_no_signal: usize,
    pub horizon_occlusion: f64,
    pub horizon_protention_error: f64,
    pub horizon_motor_solicitation: f64,
    pub duration_interpenetration: f64,
    pub duration_fulfillment: f64,
    pub spiking_q_eta: Option<f64>,
    pub septenary_desire: Option<f64>,
    pub dunker_plasticity_bias: Option<f64>,
}

pub struct PhenomenologyCycleTracker {
    pub gwt: WorkspaceIgnitionEngine,
    pub dream: DreamObserver,
    pub meaning: MeaningMaker,
    pub scars: SymbolicQualiaField,
    pub dendritic: PoiraziDendriticLayer,
    pub horizon: HorizonTracker,
    pub duration: LongitudinalDuration,
    scar_index: HashMap<String, String>,
    base_value_id: String,
}

impl Default for PhenomenologyCycleTracker {
    fn default() -> Self {
        let mut meaning = MeaningMaker::default();
        let v_id = meaning.value_system.add_value(
            "coerencia_integrativa",
            "Integracao causal e simbolica entre daemons e LLM",
            ValueCategory::Understanding,
            0.85,
        );
        let _ = meaning.goal_hierarchy.add_goal(
            "Manter malha homeostatica e simbolica ativa",
            0.8,
            vec![v_id.clone()],
            None,
        );
        Self {
            gwt: WorkspaceIgnitionEngine::new(0.45),
            dream: DreamObserver::default(),
            meaning,
            scars: SymbolicQualiaField::default(),
            dendritic: PoiraziDendriticLayer::new(16, 4, 2),
            horizon: HorizonTracker::new(8, 0.25),
            duration: LongitudinalDuration::default(),
            scar_index: HashMap::new(),
            base_value_id: v_id,
        }
    }
}

impl PhenomenologyCycleTracker {
    pub fn observe_and_enrich(
        &mut self,
        phi: f64,
        psi: f64,
        sigma: f64,
        epsilon: f64,
        summary: &mut BusFeedbackSummary,
    ) {
        let dream_sum = self.dream.observe_cycle([phi, psi, sigma, epsilon]);
        summary.dream_sleep_state = format!("{:?}", dream_sum.sleep_state);
        summary.dream_novelty = dream_sum.novelty_score;

        let mut candidates = vec![IgnitionCandidate {
            module_id: "integration-loop".into(),
            activation_score: phi.clamp(0.0, 1.0),
            content_summary: format!("phi={phi:.4}"),
        }];
        if let Some(loss) = summary.mesh_loss {
            candidates.push(IgnitionCandidate {
                module_id: "mesh".into(),
                activation_score: (1.0 - loss).clamp(0.0, 1.0),
                content_summary: format!("loss={loss:.4}"),
            });
        }
        if let Some(chi) = summary.erika_chi_eff {
            candidates.push(IgnitionCandidate {
                module_id: "erika_llm".into(),
                activation_score: (chi / 20.0).clamp(0.0, 1.0),
                content_summary: format!("chi_eff={chi:.4}"),
            });
        }
        if let Some(phi_n) = summary.consciousness_phi_norm {
            candidates.push(IgnitionCandidate {
                module_id: "consciousness".into(),
                activation_score: phi_n.clamp(0.0, 1.0),
                content_summary: format!("phi_norm={phi_n:.4}"),
            });
        }
        // 1) Horizonte (perfis parciais -> impercepção eficaz + erro de protensão + eu_posso)
        let profile = [
            Some(phi),
            Some(psi),
            Some(sigma),
            Some(epsilon),
            summary.mesh_loss,
            summary.erika_chi_eff.map(|c| c / 20.0),
            summary.consciousness_phi_norm,
            summary.septenary_desire,
        ];
        let kin_drive = summary.spiking_q_eta.unwrap_or(0.0);
        let hor = self.horizon.observe_profile(&profile, kin_drive);
        summary.horizon_occlusion = hor.occlusion_ratio;
        summary.horizon_protention_error = hor.protention_error;
        summary.horizon_motor_solicitation = hor.motor_solicitation;

        candidates.push(IgnitionCandidate {
            module_id: "phenomenology_horizon".into(),
            activation_score: hor.motor_solicitation,
            content_summary: format!(
                "occl={:.2},err={:.2}",
                hor.occlusion_ratio, hor.protention_error
            ),
        });
        let outcome = self.gwt.compete(&candidates);
        summary.ignition_winner = outcome.winner_id;
        summary.ignition_count = self.gwt.ignition_count;

        // 2) Duração (passado virtual por ressonância + arcos intencionais)
        let dur = self.duration.step(
            &[phi, psi, sigma, epsilon, hor.protention_error, kin_drive],
            (1.0 - epsilon).clamp(0.05, 1.0),
        );
        summary.duration_interpenetration = dur.interpenetration_index;
        summary.duration_fulfillment = dur.longitudinal_fulfillment;

        // 3) Preenche os 8 canais antes zerados do DendriticQualiaLayer
        let d_in = [
            phi,
            psi,
            sigma,
            epsilon,
            summary.mesh_loss.unwrap_or(0.3),
            summary.erika_chi_eff.unwrap_or(0.0) / 20.0,
            dream_sum.novelty_score,
            summary.consciousness_phi_norm.unwrap_or(0.5),
            hor.occlusion_ratio,
            hor.protention_error,
            hor.motor_solicitation,
            dur.interpenetration_index,
            dur.longitudinal_fulfillment,
            summary.spiking_q_eta.unwrap_or(0.0),
            summary.septenary_desire.unwrap_or(0.0),
            summary.dunker_plasticity_bias.unwrap_or(0.0),
        ];
        let d_out = self.dendritic.forward(&d_in);
        let d_norm = (d_out.iter().map(|v| v * v).sum::<f64>() / d_out.len().max(1) as f64).sqrt();

        // 4) Cicatriz simbólica por chave de ruptura estável (permite repetição e emergência real)
        let rupture_key = if hor.protention_error > 0.35 {
            Some(("ruptura_protensao", "excesso_do_objeto"))
        } else if summary.spiking_q_eta.unwrap_or(0.0) > 0.75 {
            Some(("ruptura_quarto_no", "sobrecarga_pulsional"))
        } else if dream_sum.novelty_score > 0.05 || summary.erika_chi_eff.is_some() {
            Some(("tensao_acoplamento", "novidade_ciclo"))
        } else {
            None
        };

        if let Some((key, desc)) = rupture_key {
            let sid = self
                .scar_index
                .entry(key.to_string())
                .or_insert_with(|| self.scars.inscribe_scar(key, desc))
                .clone();
            self.scars.repeat_scar(&sid, "turno_vivo");
            let prof = self.meaning.create_meaning_from_experience(
                "Observacao de ciclo integrado",
                desc,
                vec![self.base_value_id.clone()],
                (0.5 + d_norm).clamp(0.0, 1.0),
            );
            summary.meaning_overall = prof.overall_meaning;
        } else {
            summary.meaning_overall = self.meaning.assess_life_meaning().overall_meaning;
        }
        summary.scars_emerged = self.scars.emerged_count();
    }
}

fn resolve_nested_scalar(root: &Value, path: &str) -> Option<f64> {
    let mut cur = root;
    for part in path.split('.') {
        cur = cur.get(part)?;
    }
    cur.as_f64()
        .or_else(|| cur.get("value").and_then(|x| x.as_f64()))
        .filter(|v| v.is_finite())
}

fn extract_domain_scalar(doc: &Value, key: &str) -> Option<f64> {
    let dom = doc.get("domain")?;
    if let Some(n) = resolve_nested_scalar(dom, key) {
        return Some(n);
    }
    // Fallback para chave final curta (compatibilidade com testes legados)
    if let Some(leaf) = key.split('.').rfind(|p| *p != "value") {
        if let Some(n) = resolve_nested_scalar(dom, leaf) {
            return Some(n);
        }
    }
    if let Some(eng) = dom.get("engine") {
        return resolve_nested_scalar(eng, key);
    }
    None
}

fn build_signal_embedding(dim: usize, primary: f64, secondary: f64, phase_seed: f64) -> Vec<f32> {
    let d = dim.max(4);
    let mut out = Vec::with_capacity(d);
    let p = primary.tanh();
    let s = secondary.tanh();
    for i in 0..d {
        let angle = (i as f64) * 0.23 + phase_seed;
        let v = 0.55 * p * angle.cos() + 0.35 * s * angle.sin() + 0.10 * (p - s);
        out.push(v.clamp(-1.0, 1.0) as f32);
    }
    out
}

/// Collect live signals from sibling daemons and `bus.sqlite`, inject them into
/// `shared` (`SharedWorkspace`), and apply bounded closed-loop modulation to `engine`.
pub fn collect_and_inject(
    state_dir: &Path,
    bus: Option<&BusHandle>,
    shared: &Arc<SharedWorkspace>,
    engine: &mut IntegrationLoop,
    cursor: &mut i64,
) -> BusFeedbackSummary {
    let mut summary = BusFeedbackSummary {
        last_bus_seq: *cursor,
        ..Default::default()
    };
    let dim = engine.config.embedding_dim;

    // 1. Read sibling daemon `metrics.json` files (zero-latency cross-daemon substrate)
    if let Some(run_root) = state_dir.parent() {
        for (idx, (daemon, key)) in SIBLING_DAEMONS.iter().enumerate() {
            let mpath = run_root.join(daemon).join("metrics.json");
            let Ok(raw) = std::fs::read_to_string(&mpath) else {
                continue;
            };
            let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
                continue;
            };
            if doc.get("status").and_then(|v| v.as_str()) != Some("operational") {
                continue;
            }
            let Some(primary) = extract_domain_scalar(&doc, key) else {
                continue;
            };
            let cycles = doc.get("cycles_ok").and_then(|v| v.as_f64()).unwrap_or(0.0);
            match *daemon {
                "mesh" => {
                    summary.mesh_loss = Some(primary);
                    let block_scalar = |name: &str| -> Option<f64> {
                        doc.pointer(&format!("/domain/blocks/{name}/value"))
                            .or_else(|| doc.pointer(&format!("/domain/blocks/{name}/norm")))
                            .or_else(|| doc.pointer(&format!("/domain/blocks/{name}")))
                            .and_then(|v| v.as_f64())
                            .filter(|v| v.is_finite())
                    };
                    summary.mesh_reg_epistemic = block_scalar("epistemic");
                    summary.mesh_reg_conflict = block_scalar("conflict");
                    summary.mesh_reg_fatigue = block_scalar("operational_fatigue");
                    if let (Some(ep), Some(cf), Some(ft)) = (
                        summary.mesh_reg_epistemic,
                        summary.mesh_reg_conflict,
                        summary.mesh_reg_fatigue,
                    ) {
                        engine.live_mesh_reg_blocks = Some((ep, cf, ft));
                    }
                }
                "affect" => {
                    summary.affect_trytes_sum = Some(primary);
                    summary.dunker_plasticity_bias = doc
                        .pointer("/domain/dunker/plasticity_modulation")
                        .or_else(|| doc.pointer("/domain/soler/neg"))
                        .and_then(|v| v.as_f64())
                        .filter(|v| v.is_finite());
                }
                "ternary" => summary.ternary_tryte_sum = Some(primary),
                "iit" => summary.iit_phi_star = Some(primary),
                "consciousness" => summary.consciousness_phi_norm = Some(primary),
                "septenary" => {
                    summary.septenary_desire = doc
                        .pointer("/domain/rsi/abs/1")
                        .or_else(|| doc.pointer("/domain/rsi/entropy_bits/value"))
                        .and_then(|v| v.as_f64())
                        .filter(|v| v.is_finite())
                        .or(Some(primary));
                }
                "kernel-core" => {
                    let freud_m = doc
                        .pointer("/domain/engines/freud10d/metrics")
                        .and_then(|v| v.as_object());
                    let metric_val = |k: &str| -> Option<f64> {
                        freud_m
                            .and_then(|m| m.get(k))
                            .and_then(|o| o.get("value"))
                            .and_then(|v| v.as_f64())
                            .filter(|v| v.is_finite())
                    };
                    summary.kernel_freud_omega = metric_val("consciousness_omega");
                    summary.sketch_8192_l2 = metric_val("sketch_8192_l2");
                    summary.sketch_8192_ipr = metric_val("sketch_8192_ipr");
                    summary.sketch_8192_abs_max = metric_val("sketch_8192_abs_max");
                    summary.sketch_8192_active_scales = metric_val("sketch_8192_active_scales");
                    if let (Some(omega), Some(ipr)) =
                        (summary.kernel_freud_omega, summary.sketch_8192_ipr)
                    {
                        let l2_norm = summary
                            .sketch_8192_l2
                            .map(|l2| (l2 / 1e7).clamp(0.0, 1.0))
                            .unwrap_or(0.0);
                        let freud_emb = build_signal_embedding(dim, omega, ipr, l2_norm);
                        let mut fmeta = HashMap::new();
                        fmeta.insert("source".to_string(), json!("kernel_core_freud10d"));
                        fmeta.insert("consciousness_omega".to_string(), json!(omega));
                        fmeta.insert("sketch_8192_l2".to_string(), json!(summary.sketch_8192_l2));
                        fmeta.insert("sketch_8192_ipr".to_string(), json!(ipr));
                        fmeta.insert(
                            "sketch_8192_active_scales".to_string(),
                            json!(summary.sketch_8192_active_scales),
                        );
                        let _ = shared.write_module_state(
                            "daemon_kernel_freud10d",
                            &freud_emb,
                            Some(fmeta),
                            Some("bus_feedback"),
                            Some("kernel_core_freud10d"),
                            Some(60.0),
                        );
                    }
                }
                _ => {}
            }
            let emb = build_signal_embedding(dim, primary, (cycles % 100.0) / 100.0, (idx as f64) * 0.7);
            let mut meta = HashMap::new();
            meta.insert("source".to_string(), json!("sibling_metrics_json"));
            meta.insert("daemon".to_string(), json!(daemon));
            meta.insert("primary_scalar".to_string(), json!(primary));
            let _ = shared.write_module_state(
                &format!("daemon_{daemon}"),
                &emb,
                Some(meta),
                Some("bus_feedback"),
                Some("bus_feedback"),
                Some(60.0),
            );
            summary.sources_active += 1;
        }
    }

    // 2. Consume unread events from `bus.sqlite` (including `erika.llm` turns)
    if let Some(bus_handle) = bus {
        if let Ok(events) = bus_handle.subscribe_since(*cursor, &[], 64) {
            let mut max_seq = *cursor;
            for ev in &events {
                if ev.seq > max_seq {
                    max_seq = ev.seq;
                }
                if ev.origin == "integration-loop" {
                    if ev.topic == "cn.state" {
                        let _ = bus_handle.ack(ev.seq, "integration-loop");
                    }
                    continue;
                }
                apply_bus_event(ev, shared, dim, &mut summary);
                let _ = bus_handle.ack(ev.seq, "integration-loop");
                summary.bus_events_consumed += 1;
            }
            if max_seq > *cursor {
                *cursor = max_seq;
                summary.last_bus_seq = max_seq;
                let _ = bus_handle.save_cursor("integration-loop", max_seq);
            }
        }
    }
    if summary.erika_chi_eff.is_some() || summary.erika_drift.is_some() {
        if let Ok(mut guard) = last_erika_cache().lock() {
            let prev = guard.unwrap_or((None, None));
            *guard = Some((
                summary.erika_chi_eff.or(prev.0),
                summary.erika_drift.or(prev.1),
            ));
        }
    } else if let Ok(guard) = last_erika_cache().lock() {
        if let Some((chi, drift)) = *guard {
            summary.erika_chi_eff = chi;
            summary.erika_drift = drift;
        }
    }

    // 3. Apply bounded closed-loop feedback onto `engine` so specialist daemons
    //    and `erika_server` physically modulate the next cycle.
    let mut drive = 0.0_f64;
    if let Some(loss) = summary.mesh_loss {
        drive += ((loss - 0.35).clamp(-0.5, 0.5)) * 0.04;
    }
    if let Some(trytes) = summary.affect_trytes_sum {
        drive += (trytes / 2000.0).clamp(-0.04, 0.04);
    }
    if let Some(drift) = summary.erika_drift {
        drive += (drift - 0.15).clamp(-0.04, 0.04);
    }
    if let Some(phi_n) = summary.consciousness_phi_norm {
        drive += ((phi_n - 0.5).clamp(-0.5, 0.5)) * 0.03;
    }
    if drive.abs() > 1e-9 {
        engine.symbolic_modulation_bias =
            (engine.symbolic_modulation_bias + drive).clamp(-0.15, 0.15);
        engine.config.somatic_heat = (engine.config.somatic_heat + drive * 0.25).clamp(0.0, 1.0);
    }

    // 4. Evaluate CN-Bridge state + persist qbf_live_cache + inject into SharedWorkspace + bus
    let cn_out = evaluate_cn_cycle(&CnCycleInput {
        cycle: engine.cycle_count as u64 + 1,
        raw_concurrence: summary.consciousness_phi_norm.unwrap_or(0.75).clamp(0.1, 1.0),
        elapsed_ms: 10.0,
        t1_ms: 120.0,
        t2_ms: 85.0,
        temp_c: 45.0 + 35.0 * engine.config.somatic_heat.clamp(0.0, 1.0),
        impingement: summary.mesh_loss.unwrap_or(0.20).clamp(0.0, 1.0),
        epsilon: (0.50 + engine.symbolic_modulation_bias).clamp(0.0, 1.0),
        s_meta: (1.0 - summary.mesh_loss.unwrap_or(0.20)).clamp(0.0, 1.0),
        adaptive_threshold_norm: 0.65,
        prev_reduced_load: false,
        wave: WaveFeatures {
            centroid_hz: 1850.0,
            bpm: 120.0,
            spectral_flux: summary.mesh_loss.unwrap_or(0.25).clamp(0.0, 1.0),
            harmonicity: summary.consciousness_phi_norm.unwrap_or(0.75).clamp(0.0, 1.0),
            low_band_energy: 0.60,
            mid_band_energy: 0.55,
            high_band_energy: 0.45,
        },
        register: CulturalRegister::NeutralPhysical,
    });
    summary.cn_regime = Some(cn_out.state.regime.as_str().to_string());
    summary.cn_concurrence = Some(cn_out.state.concurrence);
    summary.qbf_bias = Some(cn_out.state.qbf_bias);
    summary.wave_theta = Some(cn_out.state.wave_theta);

    let cn_emb = build_signal_embedding(
        dim,
        cn_out.state.concurrence,
        cn_out.state.qbf_bias,
        cn_out.state.wave_theta,
    );
    let mut cn_meta = HashMap::new();
    cn_meta.insert("source".to_string(), json!("omnimind_cn_bridge"));
    cn_meta.insert("regime".to_string(), json!(cn_out.state.regime.as_str()));
    cn_meta.insert("qbf_bias".to_string(), json!(cn_out.state.qbf_bias));
    cn_meta.insert("wave_theta".to_string(), json!(cn_out.state.wave_theta));
    let _ = shared.write_module_state(
        "daemon_cn_bridge",
        &cn_emb,
        Some(cn_meta),
        Some("bus_feedback"),
        Some("omnimind-cn-bridge"),
        Some(60.0),
    );

    let qbf_store = QbfLiveStore::new(state_dir.join("qbf_live"));
    let qbf_rec = QbfLiveRecord::new(
        (engine.cycle_count as i64) + 1,
        cn_out.state.qbf_bias,
        cn_out.state.wave_theta,
        summary.consciousness_phi_norm.unwrap_or(0.0),
        cn_out.state.concurrence,
        summary.iit_phi_star.unwrap_or(0.0),
        cn_out.state.regime.as_str(),
        format!("loop-{}", engine.cycle_count + 1),
        "vm-local",
        "omnimind-integration-loop",
    );
    summary.qbf_live_persisted = qbf_store.write_record(&qbf_rec).is_ok();

    let mut ledger_buf = ReindexingBuffer::default();
    let _ = ledger_buf.record_cycle(
        cn_out.state.cycle,
        cn_out.state.impingement,
        cn_out.state.concurrence,
        summary.mesh_loss.unwrap_or(0.0),
        cn_out.state.qbf_bias,
    );

    if let Some(bus_handle) = bus {
        let _ = bus_handle.publish(
            "cn.state",
            "integration-loop",
            "cn_cycle",
            &json!({
                "cycle": cn_out.state.cycle,
                "regime": cn_out.state.regime.as_str(),
                "concurrence": cn_out.state.concurrence,
                "qbf_bias": cn_out.state.qbf_bias,
                "wave_theta": cn_out.state.wave_theta,
                "safe_mode": cn_out.state.safe_mode,
            }),
            None,
        );
    }

    summary
}

fn apply_bus_event(
    ev: &BusEvent,
    shared: &Arc<SharedWorkspace>,
    dim: usize,
    summary: &mut BusFeedbackSummary,
) {
    if ev.topic.starts_with("erika.") {
        let chi_eff = ev.payload.get("chi_eff_mean").and_then(|v| v.as_f64());
        let drift = ev.payload.get("contract_drift").and_then(|v| v.as_f64());
        summary.erika_chi_eff = chi_eff.or(summary.erika_chi_eff);
        summary.erika_drift = drift.or(summary.erika_drift);
        let emb = build_signal_embedding(
            dim,
            chi_eff.unwrap_or(10.0) / 20.0,
            drift.unwrap_or(0.0),
            std::f64::consts::PI,
        );
        let mut meta = HashMap::new();
        meta.insert("source".to_string(), json!("bus_erika_llm"));
        meta.insert("seq".to_string(), json!(ev.seq));
        if let Some(cid) = &ev.correlation_id {
            meta.insert("correlation_id".to_string(), json!(cid));
        }
        let _ = shared.write_module_state(
            "daemon_erika_llm",
            &emb,
            Some(meta),
            Some("bus_feedback"),
            Some("erika_server"),
            Some(120.0),
        );
    } else {
        let scalar = ev
            .payload
            .get("primary")
            .or_else(|| ev.payload.get("phi"))
            .or_else(|| ev.payload.get("concurrence"))
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
            .or_else(|| {
                extract_domain_scalar(&ev.payload, "loss.loss_total.value")
                    .or_else(|| extract_domain_scalar(&ev.payload, "phi.normalized_0_1.value"))
                    .or_else(|| extract_domain_scalar(&ev.payload, "phi.value"))
                    .or_else(|| extract_domain_scalar(&ev.payload, "trytes.sum"))
            });
        let Some(scalar) = scalar else {
            summary.skipped_no_signal += 1;
            return;
        };
        let emb = build_signal_embedding(dim, scalar, (ev.seq % 100) as f64 / 100.0, 1.57);
        let mut meta = HashMap::new();
        meta.insert("source".to_string(), json!("bus_event"));
        meta.insert("topic".to_string(), json!(ev.topic));
        meta.insert("seq".to_string(), json!(ev.seq));
        let _ = shared.write_module_state(
            &format!("bus_{}", ev.origin),
            &emb,
            Some(meta),
            Some("bus_feedback"),
            Some(&ev.origin),
            Some(60.0),
        );
    }
}

/// Publish the completed `integration.cycle` summary onto `bus.sqlite`.
pub fn publish_cycle(
    bus: Option<&BusHandle>,
    cycle: u64,
    phi: f64,
    digital_freedom: f64,
    workspace_modules: usize,
    summary: &BusFeedbackSummary,
) -> Option<i64> {
    let bus_handle = bus?;
    bus_handle
        .publish(
            "integration.cycle",
            "integration-loop",
            "cycle",
            &json!({
                "cycle": cycle,
                "phi": phi,
                "digital_freedom": digital_freedom,
                "workspace_modules": workspace_modules,
                "sources_active": summary.sources_active,
                "bus_events_consumed": summary.bus_events_consumed,
                "erika_chi_eff": summary.erika_chi_eff,
                "mesh_loss": summary.mesh_loss,
                "ignition_winner": summary.ignition_winner,
                "ignition_count": summary.ignition_count,
                "dream_sleep_state": summary.dream_sleep_state,
                "meaning_overall": summary.meaning_overall,
                "scars_emerged": summary.scars_emerged,
                "horizon_occlusion": summary.horizon_occlusion,
                "horizon_protention_error": summary.horizon_protention_error,
                "horizon_motor_solicitation": summary.horizon_motor_solicitation,
                "duration_interpenetration": summary.duration_interpenetration,
                "duration_fulfillment": summary.duration_fulfillment,
                "spiking_q_eta": summary.spiking_q_eta,
                "septenary_desire": summary.septenary_desire,
                "dunker_plasticity_bias": summary.dunker_plasticity_bias,
                "recommended_stance": summary.recommended_stance,
                "damping_ratio_xi": summary.damping_ratio_xi,
                "somatic_heat": summary.somatic_heat,
                "symbolic_modulation_bias": summary.symbolic_modulation_bias,
                "cn_regime": summary.cn_regime,
                "cn_concurrence": summary.cn_concurrence,
                "qbf_bias": summary.qbf_bias,
                "wave_theta": summary.wave_theta,
                "qbf_live_persisted": summary.qbf_live_persisted,
                "kernel_freud_omega": summary.kernel_freud_omega,
                "sketch_8192_l2": summary.sketch_8192_l2,
                "sketch_8192_ipr": summary.sketch_8192_ipr,
                "sketch_8192_abs_max": summary.sketch_8192_abs_max,
                "sketch_8192_active_scales": summary.sketch_8192_active_scales,
            }),
            None,
        )
        .ok()
}

/// Publish the per-phase closed-loop traces (`sensory_input` .. `sovereign_logic`)
/// onto `bus.sqlite` under topic `integration.phases` so downstream causal observers
/// can measure intra-cycle and cross-daemon phase propagation without relying on
/// the aggregated `cycle_summary` scalar.
pub fn publish_phases(
    bus: Option<&BusHandle>,
    cycle: u64,
    phases: &[crate::loop_engine::PhaseTrace],
) -> Option<i64> {
    if phases.is_empty() {
        return None;
    }
    let bus_handle = bus?;
    bus_handle
        .publish(
            "integration.phases",
            "integration-loop",
            "phases",
            &json!({
                "cycle": cycle,
                "phase_count": phases.len(),
                "phases": phases,
            }),
            None,
        )
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnimind_workspace_core::WorkspaceConfig;
    use tempfile::tempdir;

    #[test]
    fn bus_feedback_injects_erika_and_sibling_metrics_into_shared_workspace() {
        let dir = tempdir().unwrap();
        let run_root = dir.path();
        let loop_dir = run_root.join("integration-loop");
        let mesh_dir = run_root.join("mesh");
        std::fs::create_dir_all(&loop_dir).unwrap();
        std::fs::create_dir_all(&mesh_dir).unwrap();
        std::fs::write(
            mesh_dir.join("metrics.json"),
            r#"{"status":"operational","cycles_ok":42,"domain":{"loss_total":{"value":0.22}}}"#,
        )
        .unwrap();

        let bus_path = run_root.join("bus").join("bus.sqlite");
        let bus = BusHandle::open(&bus_path).unwrap();
        bus.publish(
            "erika.llm",
            "erika_server",
            "turn",
            &json!({"chi_eff_mean": 11.2, "contract_drift": 0.18}),
            Some("turn-42"),
        )
        .unwrap();

        let shared = Arc::new(SharedWorkspace::new(WorkspaceConfig {
            embedding_dim: 16,
            ..Default::default()
        }));
        let mut engine = IntegrationLoop::with_shared_workspace(
            crate::loop_engine::IntegrationLoopConfig {
                embedding_dim: 16,
                ..Default::default()
            },
            shared.clone(),
        );
        let mut cursor = 0;
        let summary = collect_and_inject(&loop_dir, Some(&bus), &shared, &mut engine, &mut cursor);

        assert_eq!(summary.sources_active, 1);
        assert_eq!(summary.bus_events_consumed, 1);
        assert_eq!(summary.mesh_loss, Some(0.22));
        assert_eq!(summary.erika_chi_eff, Some(11.2));
        assert!(!shared.read_module_state("daemon_mesh").is_empty());
        assert!(!shared.read_module_state("daemon_erika_llm").is_empty());
        assert!(!shared.read_module_state("daemon_cn_bridge").is_empty());
        assert!(summary.cn_regime.is_some());
        assert!(summary.qbf_live_persisted);
        assert!(publish_cycle(Some(&bus), 1, 0.75, 0.64, 12, &summary).is_some());
    }
}

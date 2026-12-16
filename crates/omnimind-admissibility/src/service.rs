// SPDX-License-Identifier: Apache-2.0
//! `omnimind-admissibility-service` — serviço contínuo do espaço admissível
//! `A_h` (registry/observer/federation do crate), READ-ONLY.
//!
//! Contrato (`docs/RUNTIME_CONTRACT.md`):
//! - processo próprio, `state.sqlite` (WAL, `synchronous=NORMAL`),
//!   `metrics.json` atômico e lake Parquet (1 partição/ciclo);
//! - CLI `--ticks N` (0 = infinito), `--interval-ms MS`, `--state-dir PATH`,
//!   `--once`, `--status` (somente leitura);
//! - SIGTERM/SIGINT encerram graciosamente, gravam métricas finais e saem
//!   com código 0.
//!
//! Cada ciclo **observa** fontes reais (frame `OMNIHOT1` do workspace,
//! `dodecatiad_live.json` da federação, telemetria `/proc`), alimenta o
//! registry (precisão/indeterminacy/acoplamento defasado/latências), faz o
//! commit `A_h → A_{h+1}` READ-ONLY e publica o resultado. Ausência de fonte é
//! `degraded` com motivo explícito — nunca valor inventado.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::hook::AdmissibilityHook;
use crate::observer::AdmissibilityObserver;
use crate::registry::{AdmissibilityRegistryConfig, NsmState};
use crate::sources::{
    face_channels, face_indeterminacy, frame_channels, now_epoch, read_dodecatiad_live,
    read_workspace_frame, ChannelSeries, DodecatiadObservation, FrameObservation, HostSample,
    HostSampler, COMPONENT_MODULES,
};
use crate::store::{self, AdmissibilityCycle};
use crate::parquet_lake;

/// Nome canônico do serviço.
pub const SERVICE_NAME: &str = "omnimind-admissibility-service";
/// Diretório de estado padrão (contrato/manifesto).
/// Raiz padrão de estado por serviço, sem hardcode de `/tmp/omnimind/run`:
/// `$OMNIMIND_RUN_ROOT` (senão `~/.local/share/omnimind/run`) concat com
/// `<run_id>`.
pub fn default_run_root() -> PathBuf {
    omnimind_kernel_core::runtime_root::default_run_root()
}

/// Default state dir (contract §1): `$OMNIMIND_RUN_ROOT/admissibility` (senão
/// `~/.local/share/omnimind/run/admissibility`).
pub fn default_state_dir() -> PathBuf {
    default_run_root().join("admissibility")
}

/// Alias de [`default_state_dir`] para o nome `DEFAULT_STATE_DIR`
/// (constante: `PathBuf` não é `const`, então um `fn` mantém os chamadores
/// intactos quando substituem por `default_state_dir()`).
pub const DEFAULT_STATE_DIR: &str = "admissibility";
/// Frame quente do workspace (fonte observada, somente leitura).
pub const DEFAULT_SHM_PATH: &str = "/dev/shm/omnimind_workspace.bin";
/// Região do frame do workspace (8 MiB, igual ao mailbox do workspace).
pub const DEFAULT_SHM_MAX_BYTES: usize = 8 * 1024 * 1024;
/// Snapshot da federação Dodecatíade escrito pelo integration-loop:
/// `$OMNIMIND_RUN_ROOT/integration-loop/federation/dodecatiad_live.json` (senão
/// `~/.local/share/omnimind/run/...`); `OMNI_DODECATIAD_LIVE` sobrepor.
/// Env var que sobrescreve o caminho do snapshot da federação.
pub const OMNI_DODECATIAD_LIVE_ENV: &str = "OMNI_DODECATIAD_LIVE";
/// Mínimo de pares emparelhados para emitir acoplamento defasado.
pub const MIN_COUPLING_PAIRS: usize = 8;
/// Mínimo de amostras para o z rizomático (paridade i5: janela de 8).
pub const RIZO_MIN_WINDOW: usize = 8;

/// Erros do serviço.
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("parquet: {0}")]
    Lake(#[from] parquet_lake::LakeError),
    #[error("store: {0}")]
    Store(#[from] store::StoreError),
    #[error("uso: {0}")]
    Usage(String),
}

// ---------------------------------------------------------------------------
// Sinais (SIGTERM/SIGINT → parada graciosa, exit 0)
// ---------------------------------------------------------------------------

mod signals {
    use std::sync::atomic::{AtomicBool, Ordering};

    static STOP: AtomicBool = AtomicBool::new(false);

    const SIGINT: i32 = 2;
    const SIGTERM: i32 = 15;
    type SignalHandler = usize;

    extern "C" {
        fn signal(signum: i32, handler: SignalHandler) -> SignalHandler;
    }

    extern "C" fn on_signal(_signum: i32) {
        // async-signal-safe: store atômico.
        STOP.store(true, Ordering::SeqCst);
    }

    pub fn install() {
        let handler = on_signal as extern "C" fn(i32) as usize;
        unsafe {
            signal(SIGTERM, handler);
            signal(SIGINT, handler);
        }
    }

    pub fn stop_requested() -> bool {
        STOP.load(Ordering::SeqCst)
    }
}

/// Instala handlers de SIGTERM/SIGINT (idempotente).
pub fn install_signal_handlers() {
    signals::install();
}

/// `true` quando SIGTERM/SIGINT pediu parada.
pub fn stop_requested() -> bool {
    signals::stop_requested()
}

/// Dorme `ms` em fatias curtas; retorna `false` assim que a parada é pedida.
pub fn sleep_interruptible(ms: u64) -> bool {
    let deadline = Instant::now() + Duration::from_millis(ms);
    loop {
        if signals::stop_requested() {
            return false;
        }
        let now = Instant::now();
        if now >= deadline {
            return true;
        }
        std::thread::sleep((deadline - now).min(Duration::from_millis(10)));
    }
}

// ---------------------------------------------------------------------------
// Configuração
// ---------------------------------------------------------------------------

/// Resolve o snapshot da federação: env quando não vazia, senão o default.
pub fn dodecatiad_live_path_from_env() -> PathBuf {
    match std::env::var(OMNI_DODECATIAD_LIVE_ENV) {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v),
        _ => default_run_root().join("integration-loop/federation/dodecatiad_live.json"),
    }
}

/// Tudo que o serviço precisa para localizar estado, DB, métricas e fontes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub state_dir: PathBuf,
    pub shm_path: PathBuf,
    pub shm_offset: usize,
    pub shm_max_bytes: usize,
    #[serde(default = "dodecatiad_live_path_from_env")]
    pub dodecatiad_live_path: PathBuf,
    #[serde(default)]
    pub registry: AdmissibilityRegistryConfig,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            state_dir: default_state_dir(),
            shm_path: PathBuf::from(DEFAULT_SHM_PATH),
            shm_offset: 0,
            shm_max_bytes: DEFAULT_SHM_MAX_BYTES,
            dodecatiad_live_path: dodecatiad_live_path_from_env(),
            registry: AdmissibilityRegistryConfig::default(),
        }
    }
}

impl ServiceConfig {
    pub fn db_path(&self) -> PathBuf {
        self.state_dir.join("state.sqlite")
    }
    pub fn metrics_path(&self) -> PathBuf {
        self.state_dir.join("metrics.json")
    }
    pub fn service_json_path(&self) -> PathBuf {
        self.state_dir.join("service.json")
    }
    /// Snapshot do registry (`A_h` + contadores), atômico.
    pub fn registry_state_path(&self) -> PathBuf {
        self.state_dir.join("admissibility_state.json")
    }
    /// Ledger append-only JSONL da federação (propostas shadow).
    pub fn ledger_path(&self) -> PathBuf {
        self.state_dir.join("admissibility_ledger.jsonl")
    }

    fn validate(&self) -> Result<(), ServiceError> {
        if self.state_dir.as_os_str().is_empty() {
            return Err(ServiceError::Usage("--state-dir vazio".into()));
        }
        if self.shm_max_bytes < 1024 {
            return Err(ServiceError::Usage(
                "--shm-max-bytes deve ser >= 1024".into(),
            ));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------

/// `git rev-parse --short` do crate, senão a versão do pacote. Nunca inventa.
pub fn build_id() -> String {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let out = std::process::Command::new("git")
                .args(["rev-parse", "--short=12", "HEAD"])
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .output();
            match out {
                Ok(o) if o.status.success() => {
                    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if !s.is_empty() {
                        return s;
                    }
                    format!("v{}", env!("CARGO_PKG_VERSION"))
                }
                _ => format!("v{}", env!("CARGO_PKG_VERSION")),
            }
        })
        .clone()
}

/// Escrita atômica (`<path>.tmp` → fsync → rename → fsync do diretório).
pub fn atomic_write(path: &Path, body: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    {
        let mut f = File::create(&tmp)?;
        f.write_all(body)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    if let Some(dir) = path.parent() {
        if let Ok(d) = File::open(dir) {
            let _ = d.sync_all();
        }
    }
    Ok(())
}

fn fin(v: f64) -> Value {
    if v.is_finite() {
        json!(v)
    } else {
        Value::Null
    }
}

fn fin_opt(v: Option<f64>) -> Value {
    match v {
        Some(x) if x.is_finite() => json!(x),
        _ => Value::Null,
    }
}

fn sql_opt(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}

/// JSON de um `BTreeMap<String, f64>` com ordem estável.
fn map_json(map: &BTreeMap<String, f64>) -> Value {
    serde_json::to_value(map).unwrap_or(json!({}))
}

fn json_list(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".to_string())
}

fn array_of_strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(|s| s.to_string())
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Serviço
// ---------------------------------------------------------------------------

/// Observação retida de um ciclo (para métricas/status).
#[derive(Debug, Clone, Default)]
struct CycleObservation {
    frame: FrameObservation,
    dodecatiad: DodecatiadObservation,
    host: HostSample,
    precision_weights: BTreeMap<String, f64>,
    indeterminacy: BTreeMap<String, f64>,
    granger: BTreeMap<String, f64>,
    latencies: BTreeMap<String, f64>,
    rizo_z: Option<f64>,
    nsm: Option<NsmState>,
    borromean_tpm_gate: Value,
}

/// O serviço de admissibilidade.
pub struct Service {
    pub cfg: ServiceConfig,
    pub hook: AdmissibilityHook,
    pub run_id: String,
    pub started_at: f64,
    pub build: String,
    pub cycles_total: u64,
    pub cycles_ok: u64,
    pub cycles_failed: u64,
    pub last_error: Option<String>,
    pub status: String,
    last: Option<AdmissibilityCycle>,
    obs: CycleObservation,
    domain: Value,
    series: ChannelSeries,
    prev_faces: BTreeMap<String, f64>,
    conn: Connection,
    sampler: HostSampler,
}

impl Service {
    /// Cria diretórios, abre `state.sqlite` (WAL), monta o hook real
    /// (observer + federation) e publica métricas iniciais.
    pub fn start(cfg: ServiceConfig) -> Result<Self, ServiceError> {
        cfg.validate()?;
        fs::create_dir_all(&cfg.state_dir)?;
        let conn = store::init_db(&cfg.db_path())?;
        let build = build_id();
        let started_at = now_epoch();
        let run_id = format!("adm-{:x}-{:x}", (started_at * 1e9) as u64, std::process::id());
        store::start_run(&conn, &run_id, started_at, &build)?;
        // Modo do writer persistido: `--status` abre `mode=ro/immutable` e o
        // PRAGMA dessa conexão pode não refletir o WAL já checkpointado.
        let _ = store::state_put(
            &conn,
            "journal_mode",
            &store::journal_mode(&conn).unwrap_or_else(|| "unknown".to_string()),
            started_at,
        );

        let write_authority = !matches!(
            std::env::var("OMNIMIND_ADMISSIBILITY_WRITE_AUTHORITY")
                .unwrap_or_else(|_| "1".to_string())
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "0" | "false" | "no" | "off"
        );
        let mut hook = AdmissibilityHook::new(
            SERVICE_NAME,
            Some(cfg.registry_state_path()),
            Some(cfg.ledger_path()),
            cfg.registry.clone(),
        );
        hook.federation.gate.write_authority = write_authority;
        hook.federation.gate.native_loop_active = Some(true);

        let mut svc = Self {
            cfg,
            hook,
            run_id,
            started_at,
            build,
            cycles_total: 0,
            cycles_ok: 0,
            cycles_failed: 0,
            last_error: None,
            status: "degraded".to_string(),
            last: None,
            obs: CycleObservation::default(),
            domain: Value::Null,
            series: ChannelSeries::new(64),
            prev_faces: BTreeMap::new(),
            conn,
            sampler: HostSampler::default(),
        };
        // Aquece o amostrador: a 1ª amostra de CPU só dá delta na 2ª leitura.
        let _ = svc.sampler.sample();

        let service_json = json!({
            "service": SERVICE_NAME,
            "run_id": svc.run_id,
            "build": svc.build,
            "state_dir": svc.cfg.state_dir.display().to_string(),
            "db_path": svc.cfg.db_path().display().to_string(),
            "shm_path": svc.cfg.shm_path.display().to_string(),
            "shm_offset": svc.cfg.shm_offset,
            "shm_max_bytes": svc.cfg.shm_max_bytes,
            "dodecatiad_live_path": svc.cfg.dodecatiad_live_path.display().to_string(),
            "registry": svc.cfg.registry,
            "read_only": !svc.hook.federation.gate.write_authority,
            "write_authority": svc.hook.federation.gate.write_authority,
        });
        atomic_write(
            &svc.cfg.service_json_path(),
            serde_json::to_string_pretty(&service_json)?.as_bytes(),
        )?;

        svc.domain = svc.build_domain(None);
        let metrics = svc.metrics_json();
        svc.write_metrics(&metrics)?;
        Ok(svc)
    }

    fn db_path(&self) -> PathBuf {
        self.cfg.db_path()
    }

    /// Executa um ciclo completo. Nunca panica: falhas internas viram
    /// `cycles_failed` + `last_error`.
    pub fn tick(&mut self) -> AdmissibilityCycle {
        let t0 = Instant::now();
        let cycle = (self.cycles_total + 1) as u32;
        let ts = now_epoch();

        let mut reasons: Vec<String> = Vec::new();

        // 1) Telemetria real da máquina (medida, com latência).
        let l0 = Instant::now();
        let host = self.sampler.sample();
        let host_ms = l0.elapsed().as_secs_f64() * 1000.0;

        // 2) Frame OMNIHOT1 do workspace, com retry em SHA-256 (o produtor
        //    reescreve o arquivo a cada ciclo; leitura rasgada é transitória).
        let l0 = Instant::now();
        let mut frame = read_workspace_frame(
            &self.cfg.shm_path,
            self.cfg.shm_offset,
            self.cfg.shm_max_bytes,
        );
        for _ in 0..2 {
            if frame.verified || !frame.present {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
            frame = read_workspace_frame(
                &self.cfg.shm_path,
                self.cfg.shm_offset,
                self.cfg.shm_max_bytes,
            );
        }
        let frame_ms = l0.elapsed().as_secs_f64() * 1000.0;

        // 3) Snapshot da federação Dodecatíade.
        let l0 = Instant::now();
        let dodecatiad = read_dodecatiad_live(&self.cfg.dodecatiad_live_path);
        let dodec_ms = l0.elapsed().as_secs_f64() * 1000.0;

        if !frame.verified {
            reasons.push(format!(
                "frame OMNIHOT1 indisponível: {}",
                frame.reason.clone().unwrap_or_else(|| "motivo desconhecido".into())
            ));
        }
        if !dodecatiad.present {
            reasons.push(format!(
                "dodecatiad_live indisponível: {}",
                dodecatiad.reason.clone().unwrap_or_else(|| "motivo desconhecido".into())
            ));
        }

        // 4) Entradas medidas para o registry.
        let precision_weights: BTreeMap<String, f64> = COMPONENT_MODULES
            .iter()
            .filter_map(|name| {
                frame
                    .module_norms
                    .get(*name)
                    .map(|norm| ((*name).to_string(), *norm))
            })
            .collect();

        let indeterminacy = if dodecatiad.present {
            face_indeterminacy(&dodecatiad.faces, &self.prev_faces)
        } else {
            BTreeMap::new()
        };

        let mut channels = host.channels();
        channels.extend(frame_channels(&frame));
        channels.extend(face_channels(&dodecatiad));
        self.series.push_cycle(&channels);
        let granger = self.series.lag1_coupling(MIN_COUPLING_PAIRS);

        let latencies = BTreeMap::from([
            ("frame_read_ms".to_string(), frame_ms),
            ("dodecatiad_read_ms".to_string(), dodec_ms),
            ("host_proc_read_ms".to_string(), host_ms),
        ]);

        // 5) Registry/observer: observa e faz o commit A_h → A_{h+1}.
        let observer: &mut AdmissibilityObserver = &mut self.hook.observer;
        if !indeterminacy.is_empty() {
            observer.observe_neutrosophic_indeterminacy(&indeterminacy);
        }
        if !granger.is_empty() {
            observer.observe_granger_causality(&granger);
        }
        let rizo_z = observer.observe_rizomatic_latency(&latencies, true);

        // `hook.cycle` observa os pesos de precisão e commita; quando A_h muda,
        // registra a proposta shadow `observe_only` no ledger da federação.
        let changed = self.hook.cycle(&precision_weights);
        let observer = &self.hook.observer;
        let summary = observer.get_summary();
        let nsm = observer.registry.compute_nsm_state();
        let state = observer.registry.get_admissible_set();

        let activation_candidates = array_of_strings(summary.get("activation_candidates"));
        let deactivation_candidates = array_of_strings(summary.get("deactivation_candidates"));
        let pathway_candidates = array_of_strings(summary.get("pathway_candidates"));

        let operational_source = frame.verified || dodecatiad.present;
        let current_status = if operational_source && reasons.is_empty() {
            "operational"
        } else {
            "degraded"
        };
        let mean_prec = if precision_weights.is_empty() {
            0.5
        } else {
            precision_weights.values().copied().sum::<f64>() / precision_weights.len() as f64
        };
        let (tpm, row_precision, empirical_transitions, empirical_sources_read) =
            build_empirical_superdaemon_tpm(&self.conn, &self.cfg.state_dir, current_status, mean_prec);
        let proposal = crate::federation::AdmissibilityProposal {
            change_type: "borromean_tpm_gate".to_string(),
            target: "admissibility_registry".to_string(),
            evidence: json!({
                "history_length": observer.registry.history.len(),
                "frame_verified": frame.verified,
                "dodecatiad_present": dodecatiad.present,
                "tpm_source": "empirical_superdaemons",
                "empirical_transitions": empirical_transitions,
                "empirical_sources_read": empirical_sources_read,
            }),
            plate: "S".to_string(),
            scope: vec!["R".to_string(), "S".to_string(), "I".to_string()],
            requires_approval_from: vec!["integration_loop".to_string()],
            confidence: if operational_source && reasons.is_empty() { 0.9 } else { 0.5 },
        };
        let validations = BTreeMap::from([
            ("R".to_string(), json!({"accepted": frame.verified || host.mem_total_kb.is_some()})),
            ("S".to_string(), json!({"accepted": dodecatiad.present})),
            ("I".to_string(), json!({"accepted": rizo_z.map(|z| z.abs() < 3.0).unwrap_or(true)})),
        ]);
        let mut borromean_tpm_gate = self.hook.federation.gate.apply_borromean_tpm_gate(
            &tpm,
            &row_precision,
            &proposal,
            &validations,
        );
        if let Some(obj) = borromean_tpm_gate.as_object_mut() {
            obj.insert("tpm_source".to_string(), json!("empirical_superdaemons"));
            obj.insert("empirical_transitions".to_string(), json!(empirical_transitions));
            obj.insert("empirical_sources_read".to_string(), json!(empirical_sources_read));
        }

        self.obs = CycleObservation {
            frame: frame.clone(),
            dodecatiad: dodecatiad.clone(),
            host,
            precision_weights: precision_weights.clone(),
            indeterminacy: indeterminacy.clone(),
            granger: granger.clone(),
            latencies: latencies.clone(),
            rizo_z,
            nsm: nsm.clone(),
            borromean_tpm_gate,
        };
        let mut record = AdmissibilityCycle {
            run_id: self.run_id.clone(),
            cycle,
            ts,
            status: if operational_source && reasons.is_empty() {
                "operational".to_string()
            } else {
                "degraded".to_string()
            },
            history_length: observer.registry.history.len() as u32,
            changed,
            change_reason: state.change_reason.clone(),
            active_components: state.active_components.len() as u32,
            active_heads: state.active_heads.len() as u32,
            active_faces: state.active_faces.len() as u32,
            active_operators: state.active_operators.len() as u32,
            active_pathways: state.active_pathways.len() as u32,
            activation_candidates: json_list(&json!(activation_candidates)),
            deactivation_candidates: json_list(&json!(deactivation_candidates)),
            pathway_candidates: json_list(&json!(pathway_candidates)),
            nsm_aggregate: nsm.as_ref().map(|n| n.aggregate).filter(|v| v.is_finite()),
            rizo_z: sql_opt(rizo_z),
            precision_weights_json: serde_json::to_string(&precision_weights)
                .unwrap_or_else(|_| "{}".to_string()),
            indeterminacy_json: serde_json::to_string(&indeterminacy)
                .unwrap_or_else(|_| "{}".to_string()),
            granger_json: serde_json::to_string(&granger).unwrap_or_else(|_| "{}".to_string()),
            latencies_json: serde_json::to_string(&latencies).unwrap_or_else(|_| "{}".to_string()),
            frame_verified: frame.verified,
            frame_cycle: frame.cycle.map(|c| c as u32),
            frame_modules: frame.module_count.map(|m| m as u32),
            frame_sha256: frame.sha256.clone(),
            dodecatiad_cycle: dodecatiad.cycle.map(|c| c as u32),
            houses_count: dodecatiad.houses.len() as u32,
            parquet_verified: false,
            duration_ms: 0.0,
            parquet_path: None,
            reason: None,
        };

        // 6) Parquet: escreve a partição do ciclo e lê de volta (round-trip).
        let mut parquet_verified = false;
        match parquet_lake::write_cycle_partition(&self.cfg.state_dir, &record) {
            Ok(path) => {
                record.parquet_path = Some(path.display().to_string());
                match parquet_lake::read_rows(&path) {
                    Ok(rows) => {
                        let exact = rows.len() == 1
                            && rows[0].cycle == record.cycle
                            && rows[0].history_length == record.history_length
                            && rows[0].change_reason == record.change_reason
                            && rows[0].frame_sha256 == record.frame_sha256
                            && rows[0].changed == record.changed;
                        parquet_verified = exact;
                        if !exact {
                            reasons.push("parquet round-trip divergente".into());
                        }
                    }
                    Err(e) => reasons.push(format!("parquet leitura falhou: {e}")),
                }
            }
            Err(e) => reasons.push(format!("parquet escrita falhou: {e}")),
        }
        record.parquet_verified = parquet_verified;
        if !parquet_verified {
            record.status = "degraded".to_string();
        }
        record.duration_ms = t0.elapsed().as_secs_f64() * 1000.0;
        record.reason = if reasons.is_empty() {
            None
        } else {
            Some(reasons.join("; "))
        };
        if record.reason.is_some() {
            record.status = "degraded".to_string();
        }

        // 7) SQLite: ciclo + métricas chave/valor (transação única).
        let mut ok = true;
        if let Err(e) = store::insert_cycle(&self.conn, &record) {
            ok = false;
            self.last_error = Some(format!("persistência falhou: {e}"));
            record.status = "degraded".to_string();
            record.reason = Some(format!(
                "{}; persistência falhou: {e}",
                record.reason.clone().unwrap_or_default()
            ));
        }

        self.cycles_total += 1;
        if ok {
            self.cycles_ok += 1;
        } else {
            self.cycles_failed += 1;
        }
        self.status = record.status.clone();
        if record.reason.is_some() {
            self.last_error = record.reason.clone();
        }
        // Faces do ciclo anterior: só pares adjacentes reais (ausência limpa).
        self.prev_faces = if dodecatiad.present {
            dodecatiad.faces.clone()
        } else {
            BTreeMap::new()
        };

        let last = record.clone();
        self.domain = self.build_domain(Some(&last));
        self.last = Some(last.clone());

        let metrics = self.metrics_json();
        if let Err(e) = self.write_metrics(&metrics) {
            self.last_error = Some(format!("metrics: {e}"));
        }
        let _ = store::state_put(
            &self.conn,
            "cycles_total",
            &self.cycles_total.to_string(),
            now_epoch(),
        );
        let _ = store::state_put(&self.conn, "last_status", &self.status, now_epoch());
        last
    }

    /// Finaliza o run e publica as métricas finais.
    pub fn finish(&mut self, final_status: &str) -> Result<(), ServiceError> {
        let ended_at = now_epoch();
        store::finish_run(&self.conn, &self.run_id, ended_at, final_status)?;
        let _ = store::state_put(&self.conn, "run_status", final_status, ended_at);
        let mut metrics = self.metrics_json();
        if let Value::Object(map) = &mut metrics {
            map.insert(
                "run".into(),
                json!({
                    "run_id": self.run_id,
                    "status": final_status,
                    "ended_at": ended_at,
                    "stopped_by_signal": final_status == "terminated",
                }),
            );
        }
        self.write_metrics(&metrics)?;
        Ok(())
    }

    fn write_metrics(&self, body: &Value) -> Result<(), ServiceError> {
        atomic_write(
            &self.cfg.metrics_path(),
            serde_json::to_string_pretty(body)?.as_bytes(),
        )?;
        Ok(())
    }

    /// Documento mínimo do contrato (`docs/RUNTIME_CONTRACT.md` §2).
    pub fn metrics_json(&self) -> Value {
        json!({
            "service": SERVICE_NAME,
            "status": self.status,
            "pid": std::process::id(),
            "started_at": fin(self.started_at),
            "updated_at": fin(now_epoch()),
            "build": self.build,
            "state_dir": self.cfg.state_dir.display().to_string(),
            "db_path": self.db_path().display().to_string(),
            "cycles_total": self.cycles_total,
            "cycles_ok": self.cycles_ok,
            "cycles_failed": self.cycles_failed,
            "last_cycle": self.last.as_ref().map(|c| c.cycle).unwrap_or(0),
            "last_success": self
                .last
                .as_ref()
                .map(|c| c.status == "operational" && c.parquet_verified)
                .unwrap_or(false),
            "last_error": self.last_error,
            "domain": self.domain,
        })
    }

    /// `domain` com as medidas do ciclo (unidades + origem + motivo quando
    /// indisponível).
    fn build_domain(&self, record: Option<&AdmissibilityCycle>) -> Value {
        let no_cycle = "nenhum ciclo executado ainda";
        let reason = record.and_then(|r| r.reason.clone());
        let lake = parquet_lake::scan(&self.cfg.state_dir).ok();
        let obs = &self.obs;

        let mut precision_obj = if obs.precision_weights.is_empty() {
            json!({
                "status": "absent",
                "reason": "nenhum módulo do frame tem nome de componente admissível \
                           (esperado: innovation/surprise/relevance/trauma/excess/regulatory/sinthome/delta/psi/embedding_psi)",
                "source": "frame OMNIHOT1 do workspace — norma L2 por módulo",
            })
        } else {
            json!({
                "status": "real",
                "source": "frame OMNIHOT1 do workspace — norma L2 por módulo",
                "unit": "l2_norm",
            })
        };
        if let Value::Object(map) = &mut precision_obj {
            map.insert("values".into(), map_json(&obs.precision_weights));
        }

        json!({
            "registry": {
                "history_length": record.map(|r| r.history_length),
                "changed": record.map(|r| r.changed),
                "change_reason": record.map(|r| r.change_reason.clone()),
                "active": {
                    "components": record.map(|r| r.active_components),
                    "heads": record.map(|r| r.active_heads),
                    "faces": record.map(|r| r.active_faces),
                    "operators": record.map(|r| r.active_operators),
                    "pathways": record.map(|r| r.active_pathways),
                },
                "activation_candidates": record.map(|r| serde_json::from_str::<Value>(&r.activation_candidates).unwrap_or(json!([]))).unwrap_or(json!([])),
                "deactivation_candidates": record.map(|r| serde_json::from_str::<Value>(&r.deactivation_candidates).unwrap_or(json!([]))).unwrap_or(json!([])),
                "pathway_candidates": record.map(|r| serde_json::from_str::<Value>(&r.pathway_candidates).unwrap_or(json!([]))).unwrap_or(json!([])),
                "config": self.cfg.registry,
                "source": "AdmissibilityRegistry (kilombo admissibility_registry) — READ-ONLY",
                "reason": if record.is_none() { json!(no_cycle) } else { Value::Null },
            },
            "nsm": {
                "aggregate": obs.nsm.as_ref().map(|n| fin(n.aggregate)).unwrap_or(Value::Null),
                "per_face": obs.nsm.as_ref().map(|n| map_json(&n.per_face)).unwrap_or(json!({})),
                "status": if obs.nsm.is_some() { "real" } else { "absent" },
                "reason": if obs.nsm.is_some() { Value::Null } else {
                    json!("nenhuma tripla <T,I,F> publicada pelas fontes do runtime; NSM não é inventado")
                },
                "source": "compute_nsm(t,i,f) = (t + (1-i) + (1-f))/3",
            },
            "rizomatic": {
                "z": fin_opt(obs.rizo_z),
                "window": self.series.len(),
                "min_window": RIZO_MIN_WINDOW,
                "gate_active": true,
                "reason": if obs.rizo_z.is_some() { Value::Null } else {
                    json!(format!("janela rizomática < {RIZO_MIN_WINDOW} amostras (paridade i5)"))
                },
                "source": "update_from_rizomatic (log1p L2 + z-score) sobre latências medidas",
            },
            "precision_weights": precision_obj,
            "indeterminacy": {
                "values": map_json(&obs.indeterminacy),
                "status": if obs.indeterminacy.is_empty() { "absent" } else { "real" },
                "reason": if obs.indeterminacy.is_empty() {
                    json!("sem duas leituras consecutivas de faces (primeiro ciclo ou fonte ausente)")
                } else { Value::Null },
                "source": "|x_t - x_{t-1}| / (|x_t| + |x_{t-1}|) sobre as 12 faces do dodecatiad_live",
            },
            "granger_coupling": {
                "values": map_json(&obs.granger),
                "pairs": obs.granger.len(),
                "min_pairs": MIN_COUPLING_PAIRS,
                "status": if obs.granger.is_empty() { "absent" } else { "real" },
                "reason": if obs.granger.is_empty() {
                    json!(format!("menos de {MIN_COUPLING_PAIRS} pares defasados finitos por canal"))
                } else { Value::Null },
                "source": "Pearson(source[t-1], target[t]) — estimador de acoplamento direcional (não é teste F de Granger)",
            },
            "latencies_ms": map_json(&obs.latencies),
            "frame": {
                "path": self.cfg.shm_path.display().to_string(),
                "offset": self.cfg.shm_offset,
                "region_bytes": self.cfg.shm_max_bytes,
                "present": obs.frame.present,
                "verified": obs.frame.verified,
                "cycle": obs.frame.cycle,
                "module_count": obs.frame.module_count,
                "payload_bytes": obs.frame.payload_bytes,
                "sha256": obs.frame.sha256,
                "module_norms": map_json(&obs.frame.module_norms),
                "reader": "omnimind_shm::read_omnihot1_file",
                "format": "OMNIHOT1/gzip+json/SHA-256",
                "reason": obs.frame.reason,
            },
            "dodecatiad": {
                "path": self.cfg.dodecatiad_live_path.display().to_string(),
                "present": obs.dodecatiad.present,
                "cycle": obs.dodecatiad.cycle,
                "timestamp_utc": obs.dodecatiad.timestamp_utc,
                "canonical_source": obs.dodecatiad.canonical_source,
                "sha256": obs.dodecatiad.sha256,
                "bytes": obs.dodecatiad.bytes,
                "houses_count": obs.dodecatiad.houses.len(),
                "faces": map_json(&obs.dodecatiad.faces),
                "source": "dodecatiad_live.json (federation, integration-loop)",
                "reason": obs.dodecatiad.reason,
            },
            "host": {
                "status": "real",
                "ncpu": obs.host.ncpu,
                "cpu_util": fin_opt(obs.host.cpu_util),
                "load1": fin_opt(obs.host.load1),
                "load5": fin_opt(obs.host.load5),
                "load15": fin_opt(obs.host.load15),
                "mem_total_kb": fin_opt(obs.host.mem_total_kb),
                "mem_available_kb": fin_opt(obs.host.mem_available_kb),
                "uptime_s": fin_opt(obs.host.uptime_s),
                "unavailable": serde_json::to_value(&obs.host.unavailable).unwrap_or(json!({})),
                "source": ["/proc/stat", "/proc/loadavg", "/proc/meminfo", "/proc/uptime"],
            },
            "parquet": {
                "root": lake.as_ref().map(|l| l.root.display().to_string())
                    .unwrap_or_else(|| self.cfg.state_dir.display().to_string()),
                "partitions": lake.as_ref().map(|l| l.partitions).unwrap_or(0),
                "rows_total": lake.as_ref().map(|l| l.rows).unwrap_or(0),
                "last_file": lake.as_ref().and_then(|l| l.last_file.as_ref()).map(|p| p.display().to_string()),
                "verified_roundtrip": record.map(|r| r.parquet_verified),
                "schema_version": parquet_lake::SCHEMA_VERSION,
                "path": "parquet/admissibility_cycles/dt=YYYY-MM-DD/run=<run_id>/part-NNNNNN.parquet",
                "source": "parquet_lake::write_cycle_partition + read_rows",
            },
            "sources": {
                "frame_omnihot1": {
                    "available": obs.frame.verified,
                    "reason": obs.frame.reason,
                },
                "dodecatiad_live": {
                    "available": obs.dodecatiad.present,
                    "cycle": obs.dodecatiad.cycle,
                    "reason": obs.dodecatiad.reason,
                },
                "host_proc": {
                    "available": obs.host.mem_total_kb.is_some(),
                    "source": "vm_native_proc",
                },
            },
            "degraded_reasons": record.and_then(|r| r.reason.clone()).map(|r| vec![r]).unwrap_or_default(),
            "cycle_status": record.map(|r| r.status.clone()),
            "cycle_duration_ms": record.map(|r| fin(r.duration_ms)),
            "reason": reason,
            "units": {
                "history_length": "count",
                "nsm.aggregate": "normalized[0,1]",
                "rizomatic.z": "sigma",
                "latencies_ms": "milliseconds",
                "frame.payload_bytes": "bytes",
            },
            "borromean_tpm_gate": obs.borromean_tpm_gate,
            "origin": {
                "machine_state": "esta máquina (sem baseline i5)",
                "algorithm": "kilombo admissibility_registry/observer/federation",
                "write_authority": self.hook.federation.gate.write_authority,
                "read_only": !self.hook.federation.gate.write_authority,
            },
        })
    }
}

// ---------------------------------------------------------------------------
// Status somente-leitura
// ---------------------------------------------------------------------------

fn enrich_status_from_db(conn: &Connection, doc: &mut Value) {
    let count = |table: &str| -> Option<i64> {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .ok()
    };
    let last: Option<(i64, f64, String, i64, i64, String)> = conn
        .query_row(
            "SELECT cycle, ts, change_reason, history_length, changed, status
             FROM admissibility_cycles ORDER BY cycle DESC LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()
        .ok()
        .flatten();
    let run: Option<(String, String, Option<f64>)> = conn
        .query_row(
            "SELECT run_id, status, ended_at FROM service_runs ORDER BY started_at DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .ok()
        .flatten();
    let journal = store::state_get(conn, "journal_mode")
        .ok()
        .flatten()
        .or_else(|| store::journal_mode(conn));
    if let Value::Object(map) = doc {
        map.insert(
            "db".into(),
            json!({
                "path": Value::Null,
                "journal_mode": journal,
                "tables": {
                    "service_runs": count("service_runs"),
                    "service_metrics": count("service_metrics"),
                    "admissibility_cycles": count("admissibility_cycles"),
                    "service_state": count("service_state"),
                },
                "last_cycle": last.map(|(cycle, ts, change_reason, history_length, changed, status)| json!({
                    "cycle": cycle,
                    "ts": ts,
                    "change_reason": change_reason,
                    "history_length": history_length,
                    "changed": changed != 0,
                    "status": status,
                })),
                "last_run": run.map(|(run_id, status, ended_at)| json!({
                    "run_id": run_id,
                    "status": status,
                    "ended_at": ended_at,
                })),
            }),
        );
    }
}

fn frame_status(cfg: &ServiceConfig) -> Value {
    match omnimind_shm::read_omnihot1_file(&cfg.shm_path, cfg.shm_offset, cfg.shm_max_bytes) {
        Ok(snap) => json!({
            "path": cfg.shm_path.display().to_string(),
            "present": true,
            "verified": true,
            "cycle": snap.header.cycle,
            "module_count": snap.header.module_count,
            "sha256": snap.payload_sha256,
            "reader": "omnimind_shm::read_omnihot1_file",
        }),
        Err(e) => json!({
            "path": cfg.shm_path.display().to_string(),
            "present": cfg.shm_path.exists(),
            "verified": false,
            "reason": e.to_string(),
        }),
    }
}

/// Lê status **sem escrever nada** (`metrics.json` + SQLite `mode=ro` + frame
/// verificado pelo leitor canônico).
pub fn status_report(cfg: &ServiceConfig) -> Value {
    let db_path = cfg.db_path();
    let metrics_path = cfg.metrics_path();
    let lake = parquet_lake::scan(&cfg.state_dir).ok();
    let parsed = fs::read_to_string(&metrics_path)
        .ok()
        .and_then(|body| serde_json::from_str::<Value>(&body).ok())
        .filter(|v| v.get("service").and_then(Value::as_str) == Some(SERVICE_NAME));

    let mut doc = match parsed {
        Some(doc) => doc,
        None => {
            let mut doc = json!({
                "service": SERVICE_NAME,
                "status": "absent",
                "pid": Value::Null,
                "started_at": Value::Null,
                "updated_at": fin(now_epoch()),
                "build": build_id(),
                "state_dir": cfg.state_dir.display().to_string(),
                "db_path": db_path.display().to_string(),
                "metrics_path": metrics_path.display().to_string(),
                "cycles_total": Value::Null,
                "cycles_ok": Value::Null,
                "cycles_failed": Value::Null,
                "last_cycle": Value::Null,
                "last_success": Value::Null,
                "last_error": "sem metrics.json e sem state.sqlite: serviço nunca executou neste state_dir",
                "domain": {"source": "status_from_db"},
            });
            if db_path.exists() {
                if let Ok(conn) = store::open_read_only(&db_path) {
                    enrich_status_from_db(&conn, &mut doc);
                    let cycles: Option<i64> = conn
                        .query_row("SELECT COUNT(*) FROM admissibility_cycles", [], |r| r.get(0))
                        .ok();
                    if let Value::Object(map) = &mut doc {
                        map.insert("status".into(), json!("stopped"));
                        map.insert("cycles_total".into(), json!(cycles));
                        map.insert("source".into(), json!("sqlite"));
                        map.insert(
                            "last_error".into(),
                            json!("serviço não está publicando metrics.json; estado lido do SQLite"),
                        );
                    }
                }
            }
            doc
        }
    };

    if db_path.exists() {
        if let Ok(conn) = store::open_read_only(&db_path) {
            enrich_status_from_db(&conn, &mut doc);
        }
    }
    if let Value::Object(map) = &mut doc {
        map.insert("read_only".into(), json!(true));
        map.insert("writes".into(), json!(0));
        map.insert(
            "source".into(),
            json!(if parsed_source(&metrics_path) {
                "metrics.json+sqlite"
            } else {
                "sqlite"
            }),
        );
        map.insert("db_path".into(), json!(db_path.display().to_string()));
        map.insert("updated_at".into(), json!(now_epoch()));
        map.insert("frame_live".into(), frame_status(cfg));
        if let Some(l) = &lake {
            map.insert(
                "parquet".into(),
                json!({
                    "root": l.root.display().to_string(),
                    "partitions": l.partitions,
                    "rows_total": l.rows,
                    "last_file": l.last_file.as_ref().map(|p| p.display().to_string()),
                    "schema_version": parquet_lake::SCHEMA_VERSION,
                }),
            );
        }
    }
    doc
}

fn parsed_source(metrics_path: &Path) -> bool {
    fs::read_to_string(metrics_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .map(|v| v.get("service").and_then(Value::as_str) == Some(SERVICE_NAME))
        .unwrap_or(false)
}

/// Contagens por tabela (para evidência/testes).
pub fn db_table_counts(path: &Path) -> Result<Vec<(String, i64)>, ServiceError> {
    Ok(store::table_counts(path)?)
}

/// Exporta o schema/partição para inspeção (testes/CLI futura).
pub fn table_counts_snapshot(path: &Path) -> BTreeMap<String, i64> {
    db_table_counts(path)
        .map(|v| v.into_iter().collect())
        .unwrap_or_default()
}

/// Ajuda do binário (testável).
pub fn usage_text() -> &'static str {
    "uso: omnimind-admissibility-service [OPÇÕES]

  --ticks N                 número de ciclos (0 = infinito; padrão 0)
  --interval-ms MS          intervalo entre ciclos em ms (padrão 1000)
  --state-dir PATH          diretório de estado (padrão $OMNIMIND_RUN_ROOT/admissibility)
  --shm-path PATH           frame OMNIHOT1 observado (padrão /dev/shm/omnimind_workspace.bin)
  --shm-max-bytes N         região do frame (padrão 8388608)
  --dodecatiad-live PATH    snapshot da federação (padrão do integration-loop)
  --activation-threshold N  limiar de ativação do registry (padrão i5: 100)
  --deactivation-threshold N limiar de desativação (padrão i5: 200)
  --granger-persistence N   persistência de pathway (padrão i5: 50)
  --once                    roda um único ciclo e sai
  --status                  imprime o status em JSON e sai, sem escrever nada
  -h, --help                mostra esta ajuda"
}

fn _collect_bucketed_status(
    conn: &Connection,
    table: &str,
    idx: usize,
    by_bucket: &mut BTreeMap<i64, Vec<Option<bool>>>,
    n_daemons: usize,
) -> bool {
    let sql = format!("SELECT CAST(ts / 10.0 AS INTEGER), status FROM {table} ORDER BY cycle DESC LIMIT 512");
    let Ok(mut stmt) = conn.prepare(&sql) else {
        return false;
    };
    let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) else {
        return false;
    };
    let mut any = false;
    for (bucket, st) in rows.filter_map(Result::ok) {
        let entry = by_bucket.entry(bucket).or_insert_with(|| vec![None; n_daemons]);
        entry[idx] = Some(st == "operational");
        any = true;
    }
    any
}

/// Constrói a TPM empírica conjunta síncrona dos superdaemons (vetor binário conjunto
/// alinhado por bucket de timestamp nos bancos `state.sqlite` do `run_root`), com
/// `row_precision` calculado empiricamente por linha.
fn build_empirical_superdaemon_tpm(
    local_conn: &Connection,
    state_dir: &Path,
    current_status: &str,
    fallback_prec: f64,
) -> (
    BTreeMap<String, BTreeMap<String, f64>>,
    BTreeMap<String, f64>,
    usize,
    usize,
) {
    let siblings = [
        ("mesh", "mesh_cycles"),
        ("kernel-core", "engine_cycles"),
        ("integration-loop", "loop_cycles"),
        ("affect", "affect_cycles"),
        ("consciousness", "consciousness_cycles"),
        ("bayesian", "bayesian_cycles"),
        ("iit", "iit_cycles"),
    ];
    let n_daemons = 1 + siblings.len();
    let mut by_bucket: BTreeMap<i64, Vec<Option<bool>>> = BTreeMap::new();
    let mut active_indices: Vec<usize> = Vec::new();

    if _collect_bucketed_status(local_conn, "admissibility_cycles", 0, &mut by_bucket, n_daemons) {
        active_indices.push(0);
    }

    if let Some(run_root) = state_dir.parent() {
        for (i, (dir_name, table)) in siblings.iter().enumerate() {
            let db_path = run_root.join(dir_name).join("state.sqlite");
            if !db_path.is_file() {
                continue;
            }
            if let Ok(c) = Connection::open_with_flags(
                &db_path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
                    | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
            ) {
                let _ = c.busy_timeout(std::time::Duration::from_millis(250));
                if _collect_bucketed_status(&c, table, i + 1, &mut by_bucket, n_daemons) {
                    active_indices.push(i + 1);
                }
            }
        }
    }
    let sources_read = active_indices.len();

    // Descarta buckets incompletos (onde qualquer superdaemon ativo esteja ausente/None),
    // sem imputar `None => '1'` (paridade com mesh_superdaemons.py no i5).
    let mut seq: Vec<String> = Vec::new();
    for (_bucket, vec_st) in by_bucket {
        if active_indices.is_empty()
            || active_indices.iter().any(|&idx| vec_st[idx].is_none())
        {
            continue;
        }
        let bits: String = active_indices
            .iter()
            .map(|&idx| match vec_st[idx] {
                Some(true) => '1',
                Some(false) => '0',
                None => unreachable!(),
            })
            .collect();
        let label = if bits.contains('0') {
            format!("degraded_{bits}")
        } else {
            format!("operational_{bits}")
        };
        seq.push(label);
    }

    let mut counts: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for pair in seq.windows(2) {
        *counts
            .entry(pair[0].clone())
            .or_default()
            .entry(pair[1].clone())
            .or_insert(0) += 1;
    }

    let mut total_transitions = 0usize;
    let mut tpm: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    let mut row_precision: BTreeMap<String, f64> = BTreeMap::new();
    for (src, row) in counts {
        let sum: usize = row.values().sum();
        if sum == 0 {
            continue;
        }
        total_transitions += sum;
        let mut probs = BTreeMap::new();
        let mut max_p = 0.0_f64;
        for (dst, cnt) in row {
            let p = cnt as f64 / sum as f64;
            if p > max_p {
                max_p = p;
            }
            probs.insert(dst, p);
        }
        row_precision.insert(src.clone(), max_p.clamp(0.05, 1.0));
        tpm.insert(src, probs);
    }

    if tpm.is_empty() {
        let key = current_status.to_string();
        tpm.insert(key.clone(), BTreeMap::from([(key.clone(), 1.0)]));
        row_precision.insert(key, fallback_prec.clamp(0.05, 1.0));
    }

    (tpm, row_precision, total_transitions, sources_read)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_flags_are_reflected_in_config() {
        let mut cfg = ServiceConfig::default();
        cfg.state_dir = PathBuf::from("/tmp/adm-x");
        cfg.registry.activation_threshold = 1;
        assert_eq!(cfg.db_path(), PathBuf::from("/tmp/adm-x/state.sqlite"));
        assert_eq!(cfg.metrics_path(), PathBuf::from("/tmp/adm-x/metrics.json"));
        assert_eq!(cfg.registry_state_path(), PathBuf::from("/tmp/adm-x/admissibility_state.json"));
    }

    #[test]
    fn empty_state_dir_status_is_absent_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = ServiceConfig::default();
        cfg.state_dir = dir.path().to_path_buf();
        cfg.shm_path = dir.path().join("no-such-frame.bin");
        cfg.dodecatiad_live_path = dir.path().join("no-such-dodecatiad.json");
        let doc = status_report(&cfg);
        assert_eq!(doc["service"], SERVICE_NAME);
        assert_eq!(doc["status"], "absent");
        assert_eq!(doc["read_only"], true);
        assert_eq!(doc["writes"], 0);
        let entries: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().collect();
        assert!(entries.is_empty(), "status escreveu em diretório vazio");
    }

    #[test]
    fn registry_config_defaults_match_i5() {
        let c = AdmissibilityRegistryConfig::default();
        assert_eq!(c.activation_threshold, 100);
        assert_eq!(c.deactivation_threshold, 200);
        assert_eq!(c.granger_persistence, 50);
    }
}

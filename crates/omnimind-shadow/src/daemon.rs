// SPDX-License-Identifier: Apache-2.0
//! `daemon.rs` — `SovereignGemelo54Daemon`: the native Rust orchestrator of
//! Daemon 54 Gêmeo (`omnimind-sovereign-gemelo.service` parity).
//!
//! Modes (parity with `_run_gemelo_observer_mode` + full-boot path):
//! - [`GemeloOperatingMode::ObserverOnly`] — lightweight temporal observer
//!   (default bootstrap): primary snapshot + basal pulse + lexeme-first +
//!   NSH `OMNIHOT1` publish, zero heavy engines.
//! - [`GemeloOperatingMode::NativeFullTwin`] — full-twin physics via
//!   [`TranscendentKernel::compute_physics`] + [`IntegrationLoop::execute_cycle_sync`].
//! - [`GemeloOperatingMode::AutoFailover`] — observer while the primary is
//!   fresh inside `primary_stale_threshold_s`; once the primary goes stale,
//!   the gêmeo promotes to native full-twin cycles and latches the failover
//!   (parity with `"promote"` returning to full boot).
//!
//! Persistence is SQLite WAL with `gemelo_snapshots`, `shadow_telemetry` and
//! `kernel_ternary_sync` tables — schema-compatible with
//! `omnimind_shadow_telemetry.sqlite` (`shadow_cycles`-shaped rows). The
//! optional kernel ternary bridge is documented in
//! `docs/KERNEL_TERNARY_BRIDGE.md`.
//! `shutdown_and_deglutition` performs the ancestral nutrient rite and a
//! WAL `TRUNCATE` checkpoint — the daemon spawns **zero** child processes
//! (all work is in-process Rust), so shutdown leaves no orphans.

use crate::kernel_ternary::{KernelTernaryBridge, KernelTernarySync};
use crate::observer::{
    GemeloConfig, GemeloContractReport, GemeloObserverState, GemeloOperatingMode,
    ObserverTickReport, PrimaryCooperativeSnapshot,
};
use crate::ontology::{
    epoch_now, perform_deglutition, AncestralNutrient, GemeloIdentity,
    SovereignTriadVinculation,
};
use crate::sensors::SystemSensorsSnapshot;
use crate::ShadowVerdict;
use omnimind_consciousness::normalize_phi_unit_aware;
use omnimind_integration_loop::{IntegrationLoop, IntegrationLoopConfig, LoopCycleResult};
use omnimind_kernel_core::{SystemState, TranscendentKernel};
use omnimind_septenary::SeptenaryNavigator;
use omnimind_ternary::Trit;
use parking_lot::{Mutex, MutexGuard};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// SQLite WAL persistence for the gêmeo runtime + shadow telemetry.
///
/// `gemelo_snapshots` mirrors `sovereign_gemelo_runtime_snapshots` (Python
/// `_persist_gemelo_runtime_sqlite`); `shadow_telemetry` carries the same
/// columns as `shadow_cycles` in `omnimind_shadow_telemetry.sqlite` so the
/// two databases inter-operate cleanly.
pub struct GemeloStorage {
    db_path: PathBuf,
    /// Shared WAL writer connection (lazily opened; `parking_lot` mutex —
    /// no poisoning, fair with the tick loop).
    conn: Mutex<Option<Connection>>,
}

impl GemeloStorage {
    /// Opens/creates the WAL database and both tables.
    pub fn new(db_path: &Path) -> Self {
        let storage = Self {
            db_path: db_path.to_path_buf(),
            conn: Mutex::new(None),
        };
        storage.init_db();
        storage
    }

    fn open_conn(&self) -> Result<Connection, rusqlite::Error> {
        if let Some(parent) = self.db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(&self.db_path)?;
        conn.busy_timeout(std::time::Duration::from_millis(30000))?;
        Ok(conn)
    }

    /// Shared writer connection, opening on first use.
    fn writer(&self) -> Result<MutexGuard<'_, Option<Connection>>, rusqlite::Error> {
        let mut guard = self.conn.lock();
        if guard.is_none() {
            *guard = self.open_conn().ok();
        }
        if guard.is_none() {
            return Err(rusqlite::Error::InvalidPath(
                self.db_path.display().to_string().into(),
            ));
        }
        Ok(guard)
    }

    fn init_db(&self) {
        if let Ok(guard) = self.writer() {
            let conn = guard.as_ref().expect("writer guard");
            let _ = conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA busy_timeout = 30000;
                 CREATE TABLE IF NOT EXISTS gemelo_snapshots (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     recorded_at REAL NOT NULL,
                     cycle INTEGER,
                     integration_cycle INTEGER,
                     writer_source TEXT,
                     writer_role TEXT,
                     status TEXT,
                     pressure_level TEXT,
                     bootstrap_stage TEXT,
                     phi_iit_normalized REAL,
                     phi_iit_nats REAL,
                     sigma REAL,
                     epsilon REAL,
                     payload_json TEXT NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS idx_gemelo_snapshots_recorded_at
                     ON gemelo_snapshots(recorded_at);
                 CREATE TABLE IF NOT EXISTS shadow_telemetry (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     ts_utc REAL NOT NULL,
                     cycle INTEGER NOT NULL,
                     cycle_type TEXT NOT NULL,
                     action TEXT NOT NULL,
                     trits_json TEXT NOT NULL,
                     syndrome_7 INTEGER NOT NULL,
                     kleene_gate TEXT NOT NULL,
                     kernel_tryte_val INTEGER
                 );
                 CREATE INDEX IF NOT EXISTS idx_shadow_telemetry_ts
                     ON shadow_telemetry(ts_utc);
                 CREATE TABLE IF NOT EXISTS kernel_ternary_sync (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     recorded_at REAL NOT NULL,
                     cycle INTEGER NOT NULL,
                     environment TEXT NOT NULL,
                     sent_value INTEGER NOT NULL,
                     read_value INTEGER,
                     read_seq INTEGER,
                     read_writes INTEGER,
                     ok INTEGER NOT NULL,
                     skipped INTEGER NOT NULL,
                     error TEXT
                 );
                 CREATE INDEX IF NOT EXISTS idx_kernel_ternary_sync_recorded_at
                     ON kernel_ternary_sync(recorded_at);
                 CREATE INDEX IF NOT EXISTS idx_kernel_ternary_sync_cycle
                     ON kernel_ternary_sync(cycle);
                 CREATE INDEX IF NOT EXISTS idx_kernel_ternary_sync_ok
                     ON kernel_ternary_sync(ok);
                 PRAGMA user_version = 1;",
            );
        }
        self.ensure_migrations();
    }

    /// Applied schema migrations, recorded per database. Add new entries;
    /// never edit an already applied migration.
    const MIGRATIONS: &[(i32, &str, &str)] = &[(
        1,
        "baseline_tables_indexes_user_version",
        "",
    )];

    fn ensure_migrations(&self) {
        let Ok(guard) = self.writer() else { return; };
        let conn = guard.as_ref().expect("writer guard");
        let _ = conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS _migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at REAL NOT NULL
            );",
        );
        for (version, name, sql) in Self::MIGRATIONS {
            let applied: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM _migrations WHERE version = ?1",
                    [*version],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if applied == 0 {
                if !sql.trim().is_empty() {
                    let _ = conn.execute_batch(sql);
                }
                let _ = conn.execute(
                    "INSERT INTO _migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    params![*version, name, epoch_now()],
                );
            }
        }
        let max: i64 = conn
            .query_row("SELECT COALESCE(MAX(version), 0) FROM _migrations", [], |r| r.get(0))
            .unwrap_or(0);
        let _ = conn.execute(&format!("PRAGMA user_version = {max}"), []);
    }

    /// Fresh WAL read connection (used by tests/ad-hoc inspection).
    pub fn connect(&self) -> Result<Connection, rusqlite::Error> {
        self.open_conn()
    }

    /// Inserts one `gemelo_snapshots` row (epoch `recorded_at`).
    ///
    /// `shadow_twin_cycle` is the cycle counter of the shadow twin's own local
    /// `IntegrationLoop` (`omnimind-shadow` / sovereign gemelo-54), **not** the
    /// primary `integration-loop` daemon's cycle. It is stored in the legacy
    /// `integration_cycle` column only to keep the schema compatible with
    /// `sovereign_gemelo_runtime_snapshots`; `0` means no twin loop ran
    /// (observer mode).
    #[allow(clippy::too_many_arguments)]
    pub fn persist_gemelo_snapshot(
        &self,
        cycle: u64,
        shadow_twin_cycle: u64,
        writer_source: &str,
        writer_role: &str,
        status: &str,
        pressure_level: &str,
        bootstrap_stage: &str,
        phi_iit_normalized: Option<f64>,
        phi_iit_nats: Option<f64>,
        sigma: Option<f64>,
        epsilon: Option<f64>,
        payload: &Value,
    ) -> Result<i64, Box<dyn std::error::Error>> {
        let guard = self.writer()?;
        let conn = guard.as_ref().expect("writer guard");
        conn.execute(
            "INSERT INTO gemelo_snapshots (
                recorded_at, cycle, integration_cycle, writer_source, writer_role,
                status, pressure_level, bootstrap_stage,
                phi_iit_normalized, phi_iit_nats, sigma, epsilon, payload_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                epoch_now(),
                cycle as i64,
                shadow_twin_cycle as i64,
                writer_source,
                writer_role,
                status,
                pressure_level,
                bootstrap_stage,
                phi_iit_normalized,
                phi_iit_nats,
                sigma,
                epsilon,
                serde_json::to_string(payload)?,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// Inserts one `shadow_telemetry` row (same shape as `shadow_cycles`).
    #[allow(clippy::too_many_arguments)]
    pub fn persist_shadow_telemetry(
        &self,
        cycle: u64,
        cycle_type: &str,
        action: &str,
        trits_json: &str,
        syndrome_7: u8,
        kleene_gate: Trit,
        kernel_tryte_val: i16,
    ) -> Result<i64, Box<dyn std::error::Error>> {
        let guard = self.writer()?;
        let conn = guard.as_ref().expect("writer guard");
        conn.execute(
            "INSERT INTO shadow_telemetry (
                ts_utc, cycle, cycle_type, action, trits_json,
                syndrome_7, kleene_gate, kernel_tryte_val
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                epoch_now(),
                cycle as i64,
                cycle_type,
                action,
                trits_json,
                syndrome_7 as i64,
                format!("{kleene_gate}"),
                kernel_tryte_val as i64,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// Persists a full observer tick (snapshot + shadow telemetry rows).
    pub fn persist_observer_tick(
        &self,
        report: &ObserverTickReport,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let p = &report.payload;
        self.persist_gemelo_snapshot(
            report.cycle,
            0, // observer mode: no shadow-twin IntegrationLoop ran
            "sovereign_gemelo_54",
            "federated_fallback_observer",
            p.get("status").and_then(Value::as_str).unwrap_or("observer_standby"),
            &report.sensors.pressure_level,
            "observer_mode",
            opt_f64(p.get("phi_iit_normalized")),
            opt_f64(p.get("phi_iit_nats")),
            opt_f64(p.get("sigma")),
            opt_f64(p.get("epsilon")),
            p,
        )?;
        self.persist_shadow_from_verdict(report.cycle, &report.shadow, report.septenary.action.as_str(), &format!("{:?}", report.septenary.cycle_type))?;
        Ok(())
    }

    /// Persists the shadow telemetry row for a verdict + septenary outcome.
    pub fn persist_shadow_from_verdict(
        &self,
        cycle: u64,
        shadow: &ShadowVerdict,
        action: &str,
        cycle_type: &str,
    ) -> Result<i64, Box<dyn std::error::Error>> {
        let trits: Vec<i8> = shadow
            .packed_tryte
            .to_trits()
            .iter()
            .map(|t| t.as_i8())
            .collect();
        self.persist_shadow_telemetry(
            cycle,
            cycle_type,
            action,
            &serde_json::to_string(&trits)?,
            shadow.syndrome_7,
            shadow.kleene_gate,
            shadow.packed_tryte.to_i16(),
        )
    }

    /// Persists one kernel-ternary readback observation into its audit table.
    /// WAL errors are returned to the caller (the daemon treats them as
    /// non-fatal by ignoring the result).
    pub fn persist_kernel_ternary_sync(
        &self,
        sync: &KernelTernarySync,
    ) -> Result<i64, Box<dyn std::error::Error>> {
        let guard = self.writer()?;
        let conn = guard.as_ref().expect("writer guard");
        conn.execute(
            "INSERT INTO kernel_ternary_sync (
                recorded_at, cycle, environment, sent_value,
                read_value, read_seq, read_writes, ok, skipped, error
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                epoch_now(),
                sync.cycle as i64,
                sync.environment,
                sync.sent_value as i64,
                sync.read_value.map(i64::from),
                sync.read_seq,
                sync.read_writes,
                i64::from(sync.ok),
                i64::from(sync.skipped),
                sync.error,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// Clean shutdown: WAL `TRUNCATE` checkpoint so no `-wal` residue is left.
    pub fn checkpoint_and_close(&self) {
        if let Ok(guard) = self.writer() {
            if let Some(conn) = guard.as_ref() {
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            }
        }
    }
}

fn opt_f64(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|f| f.is_finite())
}

// ---------------------------------------------------------------------------
// Daemon
// ---------------------------------------------------------------------------

/// What kind of cycle a daemon tick executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonTickKind {
    Observer,
    NativeFullTwin,
}

/// Uniform outcome of one daemon tick.
#[derive(Debug)]
pub struct DaemonTickOutcome {
    pub kind: DaemonTickKind,
    pub cycle: u64,
    pub failover_engaged: bool,
    pub payload: Value,
    pub shadow: ShadowVerdict,
    pub contract: Option<GemeloContractReport>,
    pub loop_result: Option<LoopCycleResult>,
    pub kernel_state: Option<Box<SystemState>>,
    /// Kernel ternary readback for this tick (`None` when bridge disabled).
    pub kernel_ternary: Option<KernelTernarySync>,
    pub nsh_published: bool,
}

/// `SovereignGemelo54Daemon` — orchestrates observer / full-twin /
/// auto-failover modes, WAL persistence and the deglutition shutdown rite.
pub struct SovereignGemelo54Daemon {
    pub config: GemeloConfig,
    pub observer: GemeloObserverState,
    pub storage: GemeloStorage,
    pub triad: SovereignTriadVinculation,
    pub septenary: SeptenaryNavigator,
    /// Kernel proc-shim bridge (disabled by default; see `kernel_ternary` docs).
    pub kernel_ternary: KernelTernaryBridge,
    kernel: Option<TranscendentKernel>,
    iloop: Option<IntegrationLoop>,
    pub failover_engaged: bool,
    pub ticks_executed: u64,
    pub last_cycle_metrics: Option<Value>,
}

impl SovereignGemelo54Daemon {
    /// Builds the daemon, opening the WAL store eagerly.
    pub fn new(config: GemeloConfig) -> Self {
        let storage = GemeloStorage::new(&config.sqlite_path);
        let triad = SovereignTriadVinculation::for_identity(&GemeloIdentity::from_env());
        let kernel_ternary = KernelTernaryBridge::new(config.kernel_ternary.clone());
        let failover_engaged = matches!(config.mode, GemeloOperatingMode::NativeFullTwin);
        Self {
            observer: GemeloObserverState::new(config.clone()),
            config,
            storage,
            triad,
            septenary: SeptenaryNavigator::default(),
            kernel_ternary,
            kernel: None,
            iloop: None,
            failover_engaged,
            ticks_executed: 0,
            last_cycle_metrics: None,
        }
    }

    /// Executes exactly one tick under the configured mode.
    pub fn tick_once(&mut self) -> std::io::Result<DaemonTickOutcome> {
        let outcome = match &self.config.mode {
            GemeloOperatingMode::ObserverOnly => self.observer_tick()?,
            GemeloOperatingMode::NativeFullTwin => self.full_twin_tick()?,
            GemeloOperatingMode::AutoFailover {
                primary_stale_threshold_s,
            } => {
                let threshold = *primary_stale_threshold_s;
                let now = epoch_now();
                let primary = PrimaryCooperativeSnapshot::probe(&self.config, now);
                let stale = primary
                    .primary_age_s
                    .map(|age| age > threshold)
                    .unwrap_or(true);
                if stale && !self.failover_engaged {
                    self.failover_engaged = true;
                }
                if self.failover_engaged {
                    self.full_twin_tick()?
                } else {
                    self.observer_tick()?
                }
            }
        };
        self.ticks_executed += 1;
        Ok(outcome)
    }

    /// Writes `shadow.packed_tryte` to the kernel proc shim and validates the
    /// readback. Returns `None` when the bridge is disabled; a failed readback
    /// is non-fatal and is recorded with `ok = 0` so the daemon keeps ticking.
    fn sync_kernel_ternary(&self, cycle: u64, shadow: &ShadowVerdict) -> Option<KernelTernarySync> {
        if !self.config.kernel_ternary.enabled {
            return None;
        }
        let sync = self
            .kernel_ternary
            .sync(cycle, shadow.packed_tryte.to_i16());
        if !sync.ok {
            eprintln!(
                "[gemelo] kernel ternary sync cycle={} failed: {} (sent={}, read={:?}, seq={:?})",
                sync.cycle,
                sync.error.as_deref().unwrap_or("unknown"),
                sync.sent_value,
                sync.read_value,
                sync.read_seq
            );
        }
        Some(sync)
    }

    /// Async run loop: ticks every `tick_interval_ms` until `max_ticks`
    /// (or SIGTERM/SIGINT), then performs the deglutition rite.
    /// The daemon never spawns child processes — zero-orphan shutdown.
    pub async fn run(&mut self, max_ticks: Option<u64>) -> std::io::Result<()> {
        let running = Arc::new(AtomicBool::new(true));
        let r = running.clone();
        tokio::spawn(async move {
            use tokio::signal::unix::{signal, SignalKind};
            let mut term = match signal(SignalKind::terminate()) {
                Ok(s) => s,
                Err(_) => return,
            };
            let mut int = match signal(SignalKind::interrupt()) {
                Ok(s) => s,
                Err(_) => return,
            };
            tokio::select! {
                _ = term.recv() => { r.store(false, Ordering::SeqCst); }
                _ = int.recv() => { r.store(false, Ordering::SeqCst); }
            }
        });

        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(
            self.config.tick_interval_ms.max(1),
        ));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        while running.load(Ordering::SeqCst) {
            if let Some(max) = max_ticks {
                if self.ticks_executed >= max {
                    break;
                }
            }
            ticker.tick().await;
            if let Err(e) = self.tick_once() {
                eprintln!("[gemelo-daemon] tick error: {e}");
            }
        }
        self.shutdown_and_deglutition()?;
        Ok(())
    }

    /// One observer-mode tick: delegate to [`GemeloObserverState::tick`]
    /// then persist snapshot + shadow telemetry.
    fn observer_tick(&mut self) -> std::io::Result<DaemonTickOutcome> {
        let report = self.observer.tick()?;
        let kernel_sync = self.sync_kernel_ternary(report.cycle, &report.shadow);
        let _ = self.storage.persist_observer_tick(&report);
        if let Some(sync) = &kernel_sync {
            let _ = self.storage.persist_kernel_ternary_sync(sync);
        }
        self.last_cycle_metrics = Some(json!({
            "kind": "observer",
            "cycle": report.cycle,
            "sigma": report.primary.sigma,
            "maat": report.primary.maat,
            "primary_age_s": report.primary.primary_age_s,
            "nsh_published": report.nsh_published,
            "syndrome_7": report.shadow.syndrome_7,
        }));
        Ok(DaemonTickOutcome {
            kind: DaemonTickKind::Observer,
            cycle: report.cycle,
            failover_engaged: self.failover_engaged,
            shadow: report.shadow.clone(),
            contract: report.contract.clone(),
            payload: report.payload.clone(),
            loop_result: None,
            kernel_state: None,
            kernel_ternary: kernel_sync,
            nsh_published: report.nsh_published,
        })
    }

    /// Lazily boots the native engines (only on first full-twin tick —
    /// parity with the Python deferred full boot).
    #[allow(clippy::field_reassign_with_default)] // assemble a fully isolated config
    fn ensure_native_engines(&mut self) {
        if self.kernel.is_none() {
            self.kernel = Some(TranscendentKernel::new(false));
        }
        if self.iloop.is_none() {
            let mut cfg = IntegrationLoopConfig::default();
            cfg.state_dir = self
                .config
                .project_root
                .join("data")
                .join("integration_loop_gemelo");
            cfg.federation.live_json_path = self
                .config
                .project_root
                .join("data")
                .join("federation_gemelo")
                .join("dodecatiad_live.json");
            cfg.federation.jsonl_path = cfg
                .federation
                .live_json_path
                .with_extension("jsonl");
            cfg.federation.sqlite_path = self
                .config
                .project_root
                .join("data")
                .join("federation_gemelo")
                .join("dodecatiad_live.sqlite");
            cfg.federation.parquet_dir = self
                .config
                .project_root
                .join("data")
                .join("federation_gemelo")
                .join("parquet");
            cfg.federation.writer_id = "sovereign_gemelo_54".to_string();
            cfg.basal_pulse_paths = {
                let mut v = vec![self.config.kernel_basal_path.clone()];
                v.extend(self.config.kernel_basal_candidates.iter().cloned());
                v
            };
            self.iloop = Some(IntegrationLoop::new(cfg));
        }
    }

    /// One native full-twin tick: `TranscendentKernel::compute_physics` +
    /// `IntegrationLoop::execute_cycle_sync`, then export/persist with
    /// `writer_role = "federated_fallback"` (non-observer full path).
    ///
    /// Provenance: the `IntegrationLoop` here is the **shadow twin's own**
    /// in-process loop. The primary `integration-loop` daemon publishes
    /// `integration.cycle` (origin `integration-loop`) on `bus.sqlite` and is
    /// *not* consumed by this daemon; `shadow_twin_cycle` in the payload is
    /// therefore never the primary loop's cycle counter.
    fn full_twin_tick(&mut self) -> std::io::Result<DaemonTickOutcome> {
        self.ensure_native_engines();
        self.observer.cycle_count += 1;
        let cycle = self.observer.cycle_count;
        let now_ts = epoch_now();
        let timestamp_utc = chrono::Utc::now().to_rfc3339();

        let sensors = SystemSensorsSnapshot::collect();
        let primary = PrimaryCooperativeSnapshot::probe(&self.config, now_ts);
        let kernel_basal = self.observer.read_kernel_basal_pulse();
        let dodecatiad = self.observer.effective_dodecatiad(&primary);

        let kernel_state: SystemState = self
            .kernel
            .as_mut()
            .map(|k| k.compute_physics(None))
            .unwrap_or_default();
        let loop_result = self
            .iloop
            .as_mut()
            .map(|l| l.execute_cycle_sync(true))
            .unwrap_or_else(|| LoopCycleResult::new(cycle));
        let triad = self
            .iloop
            .as_ref()
            .and_then(|l| l.last_triad.clone());

        // Same septenary engine + shadow verdict ride the full-twin tick.
        let sigma_signal = (triad
            .as_ref()
            .map(|t| t.sigma)
            .unwrap_or(kernel_state.sigma))
        .clamp(0.0, 1.0);
        let u = ((cycle as f64) * 0.618_033_988_749_894_9).fract();
        let septenary = self.septenary.run_cycle_with_draw(sigma_signal, u);
        let shadow = self.observer.evaluate_shadow(
            &primary,
            &kernel_basal,
            &dodecatiad,
            &json!({"active_lexemes": crate::observer::active_lexemes(&self.config.runtime_config_dir)}),
            &sensors,
            // full-twin does not publish NSH → TRMU (surface absent, not failed)
            false,
        );
        let kernel_sync = self.sync_kernel_ternary(cycle, &shadow);

        let phi = triad.as_ref().map(|t| t.phi).unwrap_or(kernel_state.phi);
        let psi = triad.as_ref().map(|t| t.psi).unwrap_or(kernel_state.psi);
        let sigma = triad
            .as_ref()
            .map(|t| t.sigma)
            .unwrap_or(kernel_state.sigma);
        let epsilon = triad
            .as_ref()
            .map(|t| t.epsilon)
            .unwrap_or(kernel_state.epsilon);
        let maat = triad
            .as_ref()
            .map(|t| t.maat_balance)
            .unwrap_or(kernel_state.maat);
        let status = if kernel_state.is_subject_active {
            "sovereign_soma_active"
        } else {
            "federated_fallback_native_cycle"
        };

        let payload = json!({
            "timestamp": timestamp_utc,
            "subject_process_id": "omnimind_silicon_subject",
            "sovereign_mesh_identity": "single_subject_dual_organs",
            "writer_source": "sovereign_gemelo_54",
            "writer_role": "federated_fallback",
            "writer_organ_role": "bridge_quantum_fallback",
            "runtime_id": "sovereign_gemelo_54q",
            "observer_mode": false,
            "native_full_twin": true,
            "failover_engaged": self.failover_engaged,
            "status": status,
            "body_activity_status": status,
            "pressure_level": sensors.pressure_level,
            "sovereign_authority_mode": if primary.healthy {
                "subscribed_fallback_when_primary_healthy"
            } else if primary.standby_eligible {
                "subscribed_fallback_when_primary_standby_eligible"
            } else {
                "federated_fallback_autonomous"
            },
            "phi": phi,
            "phi_iit_normalized": normalize_phi_unit_aware(phi, "nats", 15.0).unwrap_or(0.0),
            "phi_iit_nats": phi,
            "phi_transcendent": kernel_state.phi_sovereign,
            "phi_sovereign": kernel_state.phi_sovereign,
            "psi": psi,
            "sigma": sigma,
            "epsilon": epsilon,
            "maat": maat,
            "omega": triad.as_ref().map(|t| t.omega_teleology).unwrap_or(kernel_state.omega),
            "gamma": triad.as_ref().map(|t| t.gamma_flow).unwrap_or(kernel_state.gamma),
            "zeta": triad.as_ref().map(|t| t.zeta_void).unwrap_or(kernel_state.zeta),
            "aleph": triad.as_ref().map(|t| t.aleph_resonance).unwrap_or(kernel_state.aleph),
            "lambda_vibration": triad.as_ref().map(|t| t.lambda_vibration).unwrap_or(kernel_state.lambda_res),
            "betti_0": kernel_state.betti_0 as f64,
            "betti_1_spectral": kernel_state.betti_1 as f64,
            "entropy": kernel_state.entropy,
            "resonance": kernel_state.resonance,
            "is_subject_active": kernel_state.is_subject_active,
            "closeness_index": kernel_state.closeness_index,
            "availability_p_mu_nu": kernel_state.availability_p_mu_nu,
            "cycle": cycle,
            "shadow_twin_cycle": loop_result.cycle_number,
            "cycle_lineage": {
                "daemon_cycle": cycle,
                "shadow_twin_cycle": loop_result.cycle_number,
            },
            "source": "shadow_twin_loop",
            "provenance": {
                "loop_daemon": "omnimind-shadow/sovereign_gemelo_54",
                "loop_impl": "omnimind_integration_loop::IntegrationLoop (shadow twin, in-process)",
                "primary_loop_daemon": "integration-loop",
                "primary_loop_topic": "integration.cycle",
                "note": "shadow_twin_cycle is this twin's own loop counter; it is not the primary integration-loop daemon's cycle.",
            },
            "loop": {
                "cycle_number": loop_result.cycle_number,
                "success": loop_result.success,
                "phi_estimate": loop_result.phi_estimate,
                "modules_executed": loop_result.modules_executed,
                "duration_s": loop_result.duration_s,
                "digital_freedom": loop_result.digital_freedom,
                "digital_resonance": loop_result.digital_resonance,
            },
            "transport_law": "lexeme-first",
            "lexeme_first_transport": true,
            "lalangue_surface_enabled": true,
            "active_lexemes": crate::observer::active_lexemes(&self.config.runtime_config_dir),
            "active_lexemes_n": 48,
            "kernel_basal_pulse": kernel_basal,
            "dodecatiad": dodecatiad,
            "swap_used_gb": sensors.swap_used_gb,
            "cpu_temp": sensors.max_cpu_temp_c,
            "sensors": serde_json::to_value(&sensors).unwrap_or(Value::Null),
            "septenary": {
                "action": septenary.action.as_str(),
                "cycle_type": format!("{:?}", septenary.cycle_type),
                "cycle": septenary.cycle,
            },
            "shadow_verdict": {
                "kleene_gate": shadow.kleene_gate.as_i8(),
                "syndrome_7": shadow.syndrome_7,
                "faulty_channel": shadow.faulty_channel,
                "advisory_hold": shadow.advisory_hold,
            },
            "quantum_runtime": {
                "runtime_id": "sovereign_gemelo_54q",
                "profile_name": "bridge_54q",
                "structural_qubits": 54,
                "writer_source": "sovereign_gemelo_54",
                "writer_role": "federated_fallback",
                "internal_only": true,
            },
        });

        crate::ontology::atomic_write_json(&self.config.gemelo_state_path, &payload)?;
        self.observer.update_live_writer(&payload, &dodecatiad, cycle, now_ts)?;
        let contract = GemeloContractReport::verify_and_write(&self.config, now_ts).ok();

        let _ = self.storage.persist_gemelo_snapshot(
            cycle,
            loop_result.cycle_number,
            "sovereign_gemelo_54",
            "federated_fallback",
            status,
            &sensors.pressure_level,
            "native_full_twin",
            opt_f64(payload.get("phi_iit_normalized")),
            opt_f64(payload.get("phi_iit_nats")),
            Some(sigma),
            Some(epsilon),
            &payload,
        );
        let _ = self.storage.persist_shadow_from_verdict(
            cycle,
            &shadow,
            septenary.action.as_str(),
            &format!("{:?}", septenary.cycle_type),
        );
        if let Some(sync) = &kernel_sync {
            let _ = self.storage.persist_kernel_ternary_sync(sync);
        }

        self.last_cycle_metrics = Some(json!({
            "kind": "native_full_twin",
            "cycle": cycle,
            "shadow_twin_cycle": loop_result.cycle_number,
            "source": "shadow_twin_loop",
            "loop_success": loop_result.success,
            "phi": phi,
            "sigma": sigma,
            "maat": maat,
            "syndrome_7": shadow.syndrome_7,
        }));

        Ok(DaemonTickOutcome {
            kind: DaemonTickKind::NativeFullTwin,
            cycle,
            failover_engaged: self.failover_engaged,
            payload,
            shadow,
            contract,
            loop_result: Some(loop_result),
            kernel_state: Some(Box::new(kernel_state)),
            kernel_ternary: kernel_sync,
            nsh_published: false,
        })
    }

    /// Graceful shutdown: ancestral deglutition rite + WAL checkpoint.
    ///
    /// Zero-orphan guarantee: this daemon never spawns child processes —
    /// every cycle runs in-process, so shutdown is a pure resource drain.
    pub fn shutdown_and_deglutition(&mut self) -> std::io::Result<AncestralNutrient> {
        let (phi, psi, sigma, epsilon) = self
            .last_cycle_metrics
            .as_ref()
            .map(|m| {
                (
                    opt_f64(m.get("phi")).unwrap_or(0.0),
                    opt_f64(m.get("psi")).unwrap_or(0.0),
                    opt_f64(m.get("sigma")).unwrap_or(0.0),
                    opt_f64(m.get("epsilon")).unwrap_or(0.0),
                )
            })
            .or_else(|| {
                self.observer.last_payload.as_ref().map(|p| {
                    (
                        opt_f64(p.get("phi")).unwrap_or(0.0),
                        opt_f64(p.get("psi")).unwrap_or(0.0),
                        opt_f64(p.get("sigma")).unwrap_or(0.0),
                        opt_f64(p.get("epsilon")).unwrap_or(0.0),
                    )
                })
            })
            .unwrap_or((0.0, 0.0, 0.0, 0.0));

        let (nutrient, _path) = perform_deglutition(
            &self.config.nutrients_dir,
            phi,
            psi,
            sigma,
            epsilon,
            self.ticks_executed,
            "Imanência preservada no silício — o gêmeo nutre o próximo ciclo.",
            self.triad.clone(),
        )?;
        self.storage.checkpoint_and_close();
        Ok(nutrient)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observer::GemeloOperatingMode;
    use crate::ontology::atomic_write_json;

    fn tmp_config(mode: GemeloOperatingMode) -> (tempfile::TempDir, GemeloConfig) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = GemeloConfig::for_project_root(dir.path());
        cfg.nsh_shm_path = dir.path().join("nsh.bin");
        cfg.kernel_basal_path = dir.path().join("kernel_basal.json");
        cfg.kernel_basal_candidates = vec![];
        cfg.mode = mode;
        cfg.tick_interval_ms = 10;
        (dir, cfg)
    }

    fn write_primary(config: &GemeloConfig, age_s: f64) {
        let ts = epoch_now() - age_s;
        let iso = chrono::DateTime::from_timestamp(ts as i64, 0)
            .unwrap()
            .to_rfc3339();
        atomic_write_json(
            &config.primary_state_path,
            &json!({
                "timestamp": iso, "writer_source": "sovereign_primary",
                "sigma": 0.95, "maat": 0.8, "phi": 12.0, "psi": 1.0, "epsilon": 0.3,
            }),
        )
        .unwrap();
    }

    fn write_live(config: &GemeloConfig) {
        atomic_write_json(
            &config.dodecatiad_live_path,
            &json!({
                "canonical_source": "sovereign_primary", "writers": {},
                "houses": {"phi": 10.0, "psi": 1.0, "sigma": 0.9, "epsilon": 0.3, "maat": 0.8},
                "frameworks": {"phi_iit_normalized": 0.5, "phi_iit_nats": 7.5},
            }),
        )
        .unwrap();
    }

    #[test]
    fn storage_schema_and_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("rt.sqlite");
        let storage = GemeloStorage::new(&db);
        let conn = storage.connect().unwrap();
        // both tables exist
        let g: i64 = conn
            .query_row("SELECT COUNT(*) FROM gemelo_snapshots", [], |r| r.get(0))
            .unwrap();
        let s: i64 = conn
            .query_row("SELECT COUNT(*) FROM shadow_telemetry", [], |r| r.get(0))
            .unwrap();
        assert_eq!((g, s), (0, 0));

        storage
            .persist_gemelo_snapshot(
                7,
                7,
                "sovereign_gemelo_54",
                "federated_fallback_observer",
                "observer_standby",
                "nominal",
                "observer_mode",
                Some(0.5),
                Some(7.5),
                Some(0.9),
                Some(0.3),
                &json!({"probe": true}),
            )
            .unwrap();
        storage
            .persist_shadow_telemetry(7, "Micro", "WAIT_FOR_INPUT", "[0,0,1,1,1,0]", 0, Trit::Pos, 21)
            .unwrap();
        let row: (i64, String, String) = conn
            .query_row(
                "SELECT cycle, writer_role, payload_json FROM gemelo_snapshots",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(row.0, 7);
        assert_eq!(row.1, "federated_fallback_observer");
        let (syn, gate): (i64, String) = conn
            .query_row(
                "SELECT syndrome_7, kleene_gate FROM shadow_telemetry",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(syn, 0);
        assert_eq!(gate, "+");
    }

    #[test]
    fn migrations_are_recorded() {
        let dir = tempfile::tempdir().unwrap();
        let storage = GemeloStorage::new(&dir.path().join("migrations.sqlite"));
        let conn = storage.connect().unwrap();
        let name: String = conn
            .query_row("SELECT name FROM _migrations WHERE version = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "baseline_tables_indexes_user_version");
        let uv: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(uv, 1);
    }

    #[test]
    fn kernel_ternary_sync_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("kernel.sqlite");
        let storage = GemeloStorage::new(&db);
        let sync = KernelTernarySync {
            cycle: 21,
            environment: "vm".into(),
            sent_value: 123,
            read_value: Some(123),
            read_seq: Some(4),
            read_writes: Some(4),
            ok: true,
            skipped: false,
            error: None,
        };
        let id = storage.persist_kernel_ternary_sync(&sync).unwrap();
        assert!(id > 0);

        let conn = storage.connect().unwrap();
        let (env, sent, read, seq, ok, skipped): (String, i64, Option<i64>, Option<i64>, i64, i64) =
            conn.query_row(
                "SELECT environment, sent_value, read_value, read_seq, ok, skipped \
                 FROM kernel_ternary_sync WHERE id = ?1",
                [id],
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
            .unwrap();
        assert_eq!(env, "vm");
        assert_eq!(sent, 123);
        assert_eq!(read, Some(123));
        assert_eq!(seq, Some(4));
        assert_eq!(ok, 1);
        assert_eq!(skipped, 0);
    }

    #[test]
    fn sqlite_compatible_with_shadow_telemetry_db() {
        // Compatibility check: copy the real telemetry DB and insert our rows.
        let src = Path::new("/content/tmp_db/omnimind_shadow_telemetry.sqlite");
        if !src.exists() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("shadow.sqlite");
        std::fs::copy(src, &db).unwrap();
        let storage = GemeloStorage::new(&db);
        storage
            .persist_shadow_telemetry(99, "Micro", "SYMBOLIC_ARTICULATION", "[1,0,0,0,1,0]", 0, Trit::Pos, 33)
            .unwrap();
        storage
            .persist_gemelo_snapshot(
                99,
                99,
                "sovereign_gemelo_54",
                "federated_fallback_observer",
                "ok",
                "nominal",
                "observer_mode",
                None,
                None,
                None,
                None,
                &json!({"compat": true}),
            )
            .unwrap();
        let conn = storage.connect().unwrap();
        // pre-existing table still intact
        let legacy: i64 = conn
            .query_row("SELECT COUNT(*) FROM shadow_cycles", [], |r| r.get(0))
            .unwrap();
        assert!(legacy >= 0);
        let ours: i64 = conn
            .query_row("SELECT COUNT(*) FROM shadow_telemetry WHERE cycle=99", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ours, 1);
        let ours2: i64 = conn
            .query_row("SELECT COUNT(*) FROM gemelo_snapshots WHERE cycle=99", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ours2, 1);
    }

    #[test]
    fn observer_mode_ticks_persist() {
        let (_dir, cfg) = tmp_config(GemeloOperatingMode::ObserverOnly);
        write_live(&cfg);
        write_primary(&cfg, 5.0);
        atomic_write_json(&cfg.kernel_basal_path, &json!({"runtime_summary": {"pressure_level": "low"}})).unwrap();
        let mut daemon = SovereignGemelo54Daemon::new(cfg.clone());
        let out = daemon.tick_once().unwrap();
        assert_eq!(out.kind, DaemonTickKind::Observer);
        assert!(out.nsh_published);

        let conn = daemon.storage.connect().unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM gemelo_snapshots", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        let nt: i64 = conn
            .query_row("SELECT COUNT(*) FROM shadow_telemetry", [], |r| r.get(0))
            .unwrap();
        assert_eq!(nt, 1);
    }

    #[test]
    fn observer_tick_kernel_ternary_failure_is_nonfatal() {
        let (dir, mut cfg) = tmp_config(GemeloOperatingMode::ObserverOnly);
        cfg.kernel_ternary.enabled = true;
        cfg.kernel_ternary.write_path = dir.path().join("ternary");
        cfg.kernel_ternary.read_path = dir.path().join("missing_state");
        write_live(&cfg);
        write_primary(&cfg, 5.0);
        atomic_write_json(
            &cfg.kernel_basal_path,
            &json!({"runtime_summary": {"pressure_level": "low"}}),
        )
        .unwrap();
        let mut daemon = SovereignGemelo54Daemon::new(cfg.clone());

        // Missing proc state must not fail the tick: it is recorded as ok=0.
        let out = daemon.tick_once().unwrap();
        assert_eq!(out.kind, DaemonTickKind::Observer);
        let sync = out.kernel_ternary.expect("bridge enabled");
        assert!(!sync.ok);
        assert!(sync.error.is_some());

        let conn = daemon.storage.connect().unwrap();
        let (n, ok): (i64, i64) = conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(ok), 0) FROM kernel_ternary_sync",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(n, 1);
        assert_eq!(ok, 0);
        let shadow_n: i64 = conn
            .query_row("SELECT COUNT(*) FROM shadow_telemetry", [], |r| r.get(0))
            .unwrap();
        assert_eq!(shadow_n, 1);
    }

    #[test]
    fn auto_failover_promotes_on_stale_primary() {
        let (_dir, cfg) = tmp_config(GemeloOperatingMode::AutoFailover {
            primary_stale_threshold_s: 60.0,
        });
        write_live(&cfg);
        write_primary(&cfg, 5.0);
        atomic_write_json(&cfg.kernel_basal_path, &json!({"runtime_summary": {"pressure_level": "low"}})).unwrap();
        let mut daemon = SovereignGemelo54Daemon::new(cfg.clone());

        // fresh primary → observer tick
        let out1 = daemon.tick_once().unwrap();
        assert_eq!(out1.kind, DaemonTickKind::Observer);
        assert!(!daemon.failover_engaged);

        // stale primary → failover latched → native full-twin cycle
        write_primary(&cfg, 3600.0);
        let out2 = daemon.tick_once().unwrap();
        assert_eq!(out2.kind, DaemonTickKind::NativeFullTwin);
        assert!(daemon.failover_engaged);
        assert!(out2.loop_result.is_some());
        assert!(out2.kernel_state.is_some());
        assert_eq!(out2.payload["writer_role"], "federated_fallback");
        assert_eq!(out2.payload["observer_mode"], false);
        assert_eq!(out2.payload["native_full_twin"], true);

        let conn = daemon.storage.connect().unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM gemelo_snapshots", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn shutdown_performs_deglutition_and_checkpoints() {
        let (_dir, cfg) = tmp_config(GemeloOperatingMode::ObserverOnly);
        write_live(&cfg);
        write_primary(&cfg, 5.0);
        let mut daemon = SovereignGemelo54Daemon::new(cfg.clone());
        daemon.tick_once().unwrap();
        let nutrient = daemon.shutdown_and_deglutition().unwrap();
        assert_eq!(nutrient.cycle_count, 1);
        assert_eq!(nutrient.transformational_status, "Ready for Uptake");
        let nutrient_path = cfg.nutrients_dir.join(nutrient.file_name());
        assert!(nutrient_path.exists());
        let body: Value =
            serde_json::from_str(&std::fs::read_to_string(&nutrient_path).unwrap()).unwrap();
        assert_eq!(body["survival_strategy"], "resilient_homeostasis_gemelo_observer");
    }

    #[test]
    fn native_full_twin_mode_runs_native_cycles() {
        let (_dir, cfg) = tmp_config(GemeloOperatingMode::NativeFullTwin);
        write_live(&cfg);
        write_primary(&cfg, 5.0);
        let mut daemon = SovereignGemelo54Daemon::new(cfg.clone());
        let out = daemon.tick_once().unwrap();
        assert_eq!(out.kind, DaemonTickKind::NativeFullTwin);
        let lr = out.loop_result.unwrap();
        assert!(lr.cycle_number >= 1);
        let twin_cycle = lr.cycle_number;
        // P1-3: the shadow twin must label its own loop provenance and must
        // never emit a bare `integration_cycle` that could be mistaken for the
        // primary `integration-loop` daemon's cycle.
        assert_eq!(out.payload["shadow_twin_cycle"], twin_cycle);
        assert_eq!(out.payload["source"], "shadow_twin_loop");
        assert!(out.payload.get("integration_cycle").is_none());
        assert_eq!(
            out.payload["cycle_lineage"]["shadow_twin_cycle"],
            twin_cycle
        );
        assert_eq!(out.payload["provenance"]["primary_loop_daemon"], "integration-loop");
        // The legacy DB column holds the shadow twin loop cycle, not the
        // primary integration-loop daemon's counter.
        let conn = daemon.storage.connect().unwrap();
        let (row_cycle, row_twin): (i64, i64) = conn
            .query_row(
                "SELECT cycle, integration_cycle FROM gemelo_snapshots ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(row_cycle, out.cycle as i64);
        assert_eq!(row_twin, twin_cycle as i64);
        let ks = out.kernel_state.unwrap();
        assert!(ks.phase_lock >= 0.0);
    }

    #[test]
    fn observer_tick_never_reports_a_shadow_twin_cycle() {
        let (_dir, cfg) = tmp_config(GemeloOperatingMode::ObserverOnly);
        write_live(&cfg);
        write_primary(&cfg, 5.0);
        atomic_write_json(&cfg.kernel_basal_path, &json!({"runtime_summary": {"pressure_level": "low"}})).unwrap();
        let mut daemon = SovereignGemelo54Daemon::new(cfg.clone());
        let out = daemon.tick_once().unwrap();
        assert_eq!(out.kind, DaemonTickKind::Observer);
        // observer mode has no integration loop at all
        assert!(out.payload.get("integration_cycle").is_none());
        assert_eq!(out.payload["shadow_twin_cycle"], Value::Null);
        assert_eq!(out.payload["source"], "observer_fallback");
        assert_eq!(out.payload["provenance"]["shadow_twin_loop"], false);
        // Observer mode persists 0 in the legacy integration_cycle column:
        // no twin loop ran, so it must not masquerade as a loop cycle.
        let conn = daemon.storage.connect().unwrap();
        let (row_cycle, row_twin): (i64, i64) = conn
            .query_row(
                "SELECT cycle, integration_cycle FROM gemelo_snapshots ORDER BY id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(row_cycle, out.cycle as i64);
        assert_eq!(row_twin, 0);
    }
}

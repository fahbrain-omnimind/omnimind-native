# Daemon 54 Gêmeo Native Migration & Telemetry Audit Document

**Generated:** 2026-11-19
**Source Repos:**
- Legacy Python: `/content/omni_node/scripts/sovereign/sovereign_daemon_54.py` (3,137 lines)
- Reference Python: `/content/omnimind-kilombo-sovereign/src/kernel/sovereign_daemon/` + `scripts/analysis/monitor_gemelo_persistence_contract.py`
- Telemetry DB: `/content/tmp_db/omnimind_shadow_telemetry.sqlite` (16 KB)
- Native Rust Target: `/content/omnimind-native/crates/omnimind-shadow/` (Devin implementing concurrently)
- Native Rust Sovereign Daemon: `/content/omni_node/src/kernel/sovereign_daemon/src/main.rs` (Fase 3, shadow mode)

---

## 1. Legacy `sovereign_daemon_54.py` Architecture vs Native Rust `omnimind-gemelo-daemon`

### 1.1 Legacy Python Daemon 54 (sovereign_daemon_54.py)

**Role:** Federated fallback observer / bridge quantum processor (54 structural qubits, 8 allocated). Runs as *gemelo* (twin) to the primary sovereign daemon.

**Key Architectural Phases:**

| Phase | Description | Key Components |
|-------|-------------|----------------|
| **Bootstrap** | Singleton lock (`/tmp/omnimind_sovereign_daemon_54.lock`), venv guard, logging, session inheritance, dual vault, workspace, restart guardian | `acquire_singleton_lock`, `SessionInheritance`, `DualVaultManager`, `OmniMindWorkspace`, `RestartGuardian` |
| **Observer Mode** | Probes primary sovereign state (`_primary_cooperative_snapshot`), enters low-footprint observation loop if primary healthy + standby-eligible | `_run_gemelo_observer_mode`, NSH publishing, lexeme-first transport |
| **Full Boot** | Initializes `TranscendentKernel`, `MemoryThermodynamicLedger`, `AutonomousSovereignEngine`, `QuantumPilot`, `IntegrationLoop`, `CosmicBarring`, `LaboratoryOrchestrator`, `AncientMemoryBridge`, `PhiAutoRecovery`, `AutoRestore`, `CellIncorporator` | Heavy compute stack, 54-qubit GPU processor |
| **Runtime Loop** | Adaptive cadence (tick 1s, integration 60-180s, metrics 30-60s, full physics 420s), governor fever detection, dream/sanctuary modes, pulsatile qubit allocation, code-change checkpoint, deglutition shutdown | `PulsatileQuantumAllocator`, `kernel.governor`, `compute_physics()`, `STATUS_CACHE` update |

**Observer Mode Bootstrap (Critical Path):**
```python
def _run_gemelo_observer_mode() -> str:
    probe_attempts = 3 (default), probe_sleep_s = 2s
    for attempt in 1..probe_attempts:
        primary_sync = _primary_cooperative_snapshot(now_ts)
        if primary_sync["standby_eligible"]: break
        sleep(probe_sleep_s)
    if not standby_eligible: return "promote"  # full boot
    
    observer_poll_interval_s = 15s (default)
    nsh = _optional_native_shared_workspace()  # /dev/shm/omnimind_gemelo_observer.bin (4 KB)
    while not _shutdown_requested:
        primary_sync = _primary_cooperative_snapshot(now_ts)
        if not standby_eligible: return "promote"
        kernel_basal = _read_kernel_basal_pulse()
        transport_contract = _gemelo_transport_contract_for_payload(...)
        _publish_observer_nsh(nsh, primary_sync, kernel_basal, transport_contract)
        _export_gemelo_observer_state(...)
        sleep(observer_poll_interval_s)
    return "shutdown"
```

**Primary Cooperative Snapshot Criteria:**
- `healthy`: writer ∈ {sovereign_primary, sovereign_primary_rust_shadow} ∧ age ≤ 300s ∧ σ ≥ 0.85 ∧ maat ≥ 0.55 ∧ canonical_source compatible
- `standby_eligible`: writer ∈ {sovereign_primary, sovereign_primary_rust_shadow} ∧ age ≤ 1800s ∧ (σ ≥ 0.60 ∨ distributed_supportive) ∧ maat ≥ 0.50

**Lexeme-First Transport Contract:**
- Built via `build_lexeme_transport_contract()` from dodecatiad houses/frameworks
- Fields: `mode` ("lexeme-first"), `lalangue_surface_enabled`, `lexicum_federation`, `active_lexemes[]`, `body_representative_lexemes[]`, `body_distribution_faces`, `dominant_affect_token`, `interpretive_lexemes`, `transport_headers`, `upstream_proxy_chain`

**SIGTERM Termination Pathology (Legacy):**
- `_signal_handler` sets `_shutdown_requested = True` (global flag)
- Main loop checks flag at top of `while True:` → breaks → `finally` block
- **Deglutition Rite:** Writes "ancestral nutrient" JSON to `data/ancestral_nutrients/` with final φ, σ, ψ, cycle_count, hash
- **Problem:** No timeout enforcement; if `compute_physics()` blocks, SIGTERM handled only after return. No forced-kill escalation.
- **No systemd integration:** Runs bare Python; systemd would send SIGTERM → 90s default TimeoutStopSec → SIGKILL. Daemon has no `WatchdogSec` or `NotifyAccess=main` for readiness.

**Memory/CPU Footprint (Observer vs Full Twin):**
| Mode | RSS | CPU % | Qubit Allocation | NSH | IntegrationLoop |
|------|-----|-------|------------------|-----|-----------------|
| Observer | ~150-200 MB | 1-3% | 0 (no GPUQubitProcessor) | 4 KB writes @ 15s | **Disabled** |
| Full Twin | ~2-4 GB | 15-40% | 8/54 qubits (GPU) | 4 KB writes @ 15s | Active (60-180s) |

---

### 1.2 Native Rust Target: `omnimind-gemelo-daemon` (crates/omnimind-shadow)

**Design Goal:** Drop-in replacement for observer mode + full twin, with:
- Zero-copy NSH via `omnimind-shared` (mmap `/dev/shm/omnimind_gemelo_observer.bin`)
- Lexeme-first transport contract as typed Rust structs (Serde + `omnimind-ternary`/`omnimind-septenary`)
- SQLite WAL telemetry via `omnimind-shared::storage::SovereignStorage`
- Clean SIGTERM deglutition with bounded shutdown (tokio signal + timeout)
- systemd `Type=notify` with `WatchdogSec` for supervised readiness
- No Python interpreter in hot path; PyO3 only for `omnimind-py` bindings (fallback)

**Crate Dependency Graph (omnimind-shadow):**
```
omnimind-shadow
├── omnimind-kernel-core      # TranscendentKernel port (ternary, membrane, syndrome)
├── omnimind-consciousness    # Phi metrics, topological engine, integration loop
├── omnimind-shm              # OMNIHOT1 protocol (ivshmem-plain compatible)
├── omnimind-ternary          # Kleene logic, trit/tryte, membrane, syndrome
├── omnimind-septenary        # 3+4=7 navigator, lexeme transport types
├── omnimind-bayesian         # ELBO, Granger causality
├── omnimind-vector           # Top-K search, HNSW
├── omnimind-affect           # Panksepp/Soler affective dynamics
├── omnimind-shared           # Storage, sensors, quadrupel, triad, deglutition
└── omnimind-py               # PyO3 bindings (optional, feature-gated)
```

**Observer Mode in Native Rust:**
```rust
// Pseudocode for crates/omnimind-shadow/src/observer.rs
pub async fn run_observer_mode(config: ObserverConfig) -> Result<ObserverExit, Error> {
    let nsh = Omnihot1Workspace::open("/dev/shm/omnimind_gemelo_observer.bin", 4096)?;
    let primary_probe = PrimaryProbe::new(config.probe_attempts, config.probe_sleep);
    
    // Phase 1: Cooperative window negotiation
    let primary_sync = primary_probe.wait_standby_eligible().await?;
    if !primary_sync.standby_eligible {
        return Ok(ObserverExit::PromoteToFullTwin);
    }
    
    // Phase 2: Observation loop
    let mut interval = interval(Duration::from_secs(config.poll_interval_s));
    let mut cycle: u64 = 0;
    let shutdown = ShutdownToken::new(); // tokio signal handler
    
    while !shutdown.is_requested() {
        interval.tick().await;
        let primary_sync = primary_probe.snapshot().await?;
        if !primary_sync.standby_eligible {
            return Ok(ObserverExit::PromoteToFullTwin);
        }
        
        let kernel_basal = KernelBasalPulse::read_candidates(&config.basal_candidates)?;
        let transport = LexemeTransportContract::from_dodecatiad(&primary_sync.dodecatiad)?;
        
        // Zero-copy NSH publish (8 f32 values = 32 bytes)
        nsh.publish_observer_snapshot(&ObserverSnapshot {
            primary_healthy: primary_sync.healthy as u8 as f32,
            standby_eligible: primary_sync.standby_eligible as u8 as f32,
            sigma: primary_sync.sigma,
            maat: primary_sync.maat,
            phi: primary_sync.phi,
            active_lexemes_n: transport.active_lexemes.len() as f32,
            pressure_level: primary_sync.pressure_level as f32,
            swap_used_pct: primary_sync.swap_used_percent,
        })?;
        
        // SQLite WAL telemetry (async, non-blocking)
        telemetry::persist_shadow_cycle(ShadowCycleRecord {
            ts_utc: Utc::now().timestamp_millis() as f64 / 1000.0,
            cycle,
            cycle_type: "MICRO",
            action: "OBSERVER_TICK",
            trits_json: transport.trits_json(),
            syndrome_7: transport.syndrome_7(),
            kleene_gate: transport.kleene_gate(),
            kernel_tryte_val: None,
        }).await?;
        
        cycle += 1;
    }
    Ok(ObserverExit::Shutdown)
}
```

**Full Twin Mode in Native Rust:**
- Spawns `TranscendentKernel` (from `omnimind-kernel-core`) with 54-qubit budget
- Runs `IntegrationLoop` (from `omnimind-consciousness`) on dedicated tokio task
- Pulsatile allocation via `PulsatileQuantumAllocator` (ported from Python)
- Governance loop: `cmd::governor_loop` (already in `omnimind-sovereign-daemon` Fase 3)

---

## 2. Complete Observer Contract

Defined in `monitor_gemelo_persistence_contract.py` lines 215-221, enforced by both legacy and native implementations.

### 2.1 Contract Clauses

| Clause | Python Expression | Semantic Meaning | Native Rust Enforcement |
|--------|-------------------|------------------|-------------------------|
| **decoupled_but_linked** | `gemelo_path.exists() && gemelo.writer_source == "sovereign_gemelo_54"` | Gemelo has independent state file but identifies as the gemelo writer | `ObserverSnapshot::writer_source == "sovereign_gemelo_54"` + separate SQLite DB (`omnimind_shadow_telemetry.sqlite`) |
| **fresh_enough** | `gemelo_fresh_s <= 600` (10 min) | Gemelo state updated within observer poll window | `ObserverLoop` tick interval ≤ 600s (default 15s); telemetry `ts_utc` freshness check |
| **writer_visible_in_live** | `"sovereign_gemelo_54" in live.writers` | Primary's dodecatiad_live.json lists gemelo as active writer | `DodecatiadLive::writers.contains_key("sovereign_gemelo_54")` |
| **not_canonical_but_present** | `live.canonical_source != "sovereign_gemelo_54" && "sovereign_gemelo_54" in writers` | Gemelo is present in federation but not the canonical source | `canonical_source != "sovereign_gemelo_54" && writers.contains_key("sovereign_gemelo_54")` |
| **same_snapshot_collision** | `gemelo_path.resolve() == main_path.resolve()` | **Must be false** — gemelo and primary must not share the same state file | Separate paths enforced: `current_sovereign_state_gemelo.json` vs `current_sovereign_state.json` |

### 2.2 Contract Violation Handling

| Violation | Legacy Response | Native Response |
|-----------|----------------|-----------------|
| `!fresh_enough` | Log warning, continue observer mode | `ObserverLoop` triggers `PromoteToFullTwin` after 2 consecutive stale reads |
| `!writer_visible_in_live` | Log, primary may be down | Re-probe primary; if persistent → `PromoteToFullTwin` |
| `same_snapshot_collision == true` | **Critical bug** — would corrupt primary state | **Compile-time prevention**: separate `SovereignStorage` instances with distinct DB paths |

---

## 3. Shared Memory Architecture

### 3.1 Legacy: `/dev/shm/omnimind_gemelo_observer.bin` (NSH)

**Path:** `/dev/shm/omnimind_gemelo_observer.bin` (hardcoded constant `OBSERVER_NSH_PATH`)
**Size:** 4,096 bytes (`OBSERVER_NSH_SIZE_BYTES`)
**Backend:** `omnimind_nsh` PyO3 module → `NativeSharedWorkspace` → `memmap2::MmapMut` on `/dev/shm` file
**Writer:** Gemelo observer loop (`_publish_observer_nsh` @ 15s interval)
**Readers:** External monitors, `monitor_gemelo_persistence_contract.py` (indirect via state JSON)

**NSH Layout (8 f32 values = 32 bytes used of 4 KB):**
| Offset (bytes) | Field | Source |
|----------------|-------|--------|
| 0 | primary_healthy (0.0/1.0) | `primary_sync["healthy"]` |
| 4 | standby_eligible (0.0/1.0) | `primary_sync["standby_eligible"]` |
| 8 | sigma | `primary_sync["sigma"]` |
| 12 | maat | `primary_sync["maat"]` |
| 16 | phi | `primary_sync["primary_payload"]["phi"]` |
| 20 | active_lexemes_n | `len(transport_contract["active_lexemes"])` |
| 24 | pressure_level (0=low,1=med,2=high,3=critical,-1=unknown) | `kernel_basal["runtime_summary"]["pressure_level"]` |
| 28 | swap_used_percent | `kernel_basal["runtime_summary"]["swap_used_percent"]` |

**Flush:** `nsh.flush()` → `mmap.flush()` (msync)

### 3.2 Native: OMNIHOT1 Protocol (`omnimind-shm` crate)

**Design:** Upgrade NSH to `OMNIHOT1` — versioned, extensible, ivshmem-plain compatible.

**File:** `/dev/shm/omnimind_gemelo_observer.bin` (same path for compatibility)
**Size:** 4,096 bytes (observer) / 16 MB (full twin consciousness mmap)

**OMNIHOT1 Header (64 bytes):**
```rust
#[repr(C)]
pub struct Omnihot1Header {
    magic: u64,           // 0x4F4D4E49484F5431 ("OMNIHOT1")
    version: u32,         // 1
    flags: u32,           // bit 0 = writer_active, bit 1 = reader_connected
    writer_pid: u32,      // gemelo daemon PID
    writer_epoch: u64,    // incremented on each full write
    schema_id: u64,       // hash of ObserverSnapshot schema
    payload_offset: u32,  // 64
    payload_size: u32,    // 32 (observer) or variable
    reserved: [u8; 32],   // future use
}
```

**Observer Payload (32 bytes, fixed):**
```rust
#[repr(C)]
pub struct ObserverSnapshot {
    primary_healthy: f32,
    standby_eligible: f32,
    sigma: f32,
    maat: f32,
    phi: f32,
    active_lexemes_n: f32,
    pressure_level: f32,
    swap_used_percent: f32,
}
```

**Full Twin Payload (extensible):**
- `PhiMetrics` (IIT φ, transcendent φ, normalized, nats)
- `QuadrupleFederative` (φ, ψ, σ, ε)
- `DodecatiadHouses` (12 houses)
- `LexemeTransportContract` (variable-length, capped at 4 KB)
- `KernelBasalPulse` summary

**QEMU ivshmem-plain Integration (VM Deployment):**
```xml
<!-- libvirt domain XML snippet -->
<memoryBacking>
  <source type='file'/>
  <access mode='shared'/>
</memoryBacking>
<devices>
  <memory model='ivshmem-plain'>
    <model type='ivshmem-plain'/>
    <size unit='M'>16</size>
    <path>/dev/shm/omnimind_gemelo_observer.bin</path>
  </memory>
</devices>
```
- `memory-backend-file,share=on` allows host↔guest shared memory
- Gemelo daemon (host or guest) writes; other side reads zero-copy
- No `ivshmem-server` needed (plain mode = file-backed)

**Compatibility Layer:**
- Legacy Python `omnimind_nsh.NativeSharedWorkspace` reads/writes raw f32 at offsets
- Native `Omnihot1Workspace` writes header + payload; provides `read_legacy_f32_at(offset)` for backward compat
- Migration: On startup, native daemon detects legacy format (no magic) → writes OMNIHOT1 header in-place

---

## 4. SQLite Schema & Telemetry Report

### 4.1 Database: `/content/tmp_db/omnimind_shadow_telemetry.sqlite`

**Size:** 16,384 bytes (16 KB)
**Tables:** 3 (`vector_benchmarks`, `sqlite_sequence`, `shadow_cycles`)
**WAL Mode:** Not enabled (single-writer, read-heavy telemetry)

#### Table: `vector_benchmarks` (2 rows)
```sql
CREATE TABLE vector_benchmarks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_utc REAL NOT NULL,              -- Unix timestamp
    dataset TEXT NOT NULL,             -- e.g. 'bio_clinical_bridge_384'
    n_rows INTEGER NOT NULL,           -- 5000, 50000
    dim INTEGER NOT NULL,              -- 384, 50
    threshold REAL NOT NULL,           -- similarity threshold
    prefilter_k INTEGER NOT NULL,      -- pre-filter top-K
    build_ms REAL NOT NULL,            -- index build time
    f32_query_ms REAL NOT NULL,        -- f32 query latency
    ternary_query_ms REAL NOT NULL,    -- ternary query latency
    two_stage_ms REAL NOT NULL,        -- two-stage query latency
    recall_ternary_only REAL NOT NULL, -- recall@k ternary only
    recall_two_stage REAL NOT NULL     -- recall@k two-stage
);
```

**Sample Data:**
| id | ts_utc | dataset | n_rows | dim | threshold | prefilter_k | build_ms | f32_q_ms | tern_q_ms | 2stage_ms | rec_tern | rec_2stage |
|----|--------|---------|--------|-----|-----------|-------------|----------|----------|-----------|-----------|----------|------------|
| 1 | 1795091825.75 | bio_clinical_bridge_384 | 5000 | 384 | 0.03 | 100 | 21.50 | 19.11 | 0.64 | 1.50 | 0.41 | 0.89 |
| 2 | 1795091826.34 | bican_mendeley_xpca_50k | 50000 | 50 | 0.935 | 200 | 25.64 | 26.98 | 1.58 | 1.94 | 0.34 | 0.90 |

**Note:** Benchmark timestamps ~1795091825 = year **2026-11-18** (valid future timestamps).

#### Table: `shadow_cycles` (21 rows)
```sql
CREATE TABLE shadow_cycles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_utc REAL NOT NULL,
    cycle INTEGER NOT NULL,
    cycle_type TEXT NOT NULL,       -- 'MICRO'
    action TEXT NOT NULL,           -- 'WAIT_FOR_INPUT', 'IMAGINARY_REVERIE'
    trits_json TEXT NOT NULL,       -- JSON array of 7 trits [-1,0,1]
    syndrome_7 INTEGER NOT NULL,    -- 0-7 syndrome value
    kleene_gate TEXT NOT NULL,      -- 'T', 'F', 'U' (Kleene ternary)
    kernel_tryte_val INTEGER        -- nullable tryte value
);
```

**Sample Data (first 5 rows):**
| id | ts_utc | cycle | type | action | trits_json | syndrome_7 | kleene_gate | kernel_tryte |
|----|--------|-------|------|--------|------------|------------|-------------|--------------|
| 1 | 1795091834.378 | 1 | MICRO | WAIT_FOR_INPUT | [-1,1,-1,1,-1,-1,-1] | 6 | F | NULL |
| 2 | 1795091834.378 | 2 | MICRO | WAIT_FOR_INPUT | [-1,1,-1,1,-1,-1,-1] | 6 | F | NULL |
| 3 | 1795091834.378 | 3 | MICRO | WAIT_FOR_INPUT | [-1,1,-1,1,-1,-1,-1] | 6 | F | NULL |
| 4 | 1795091834.378 | 4 | MICRO | WAIT_FOR_INPUT | [-1,1,-1,1,-1,-1,-1] | 6 | F | NULL |
| 5 | 1795091834.378 | 5 | MICRO | IMAGINARY_REVERIE | [-1,1,-1,1,-1,-1,-1] | 6 | F | NULL |

**Observations:**
- All 21 rows have identical trits `[-1,1,-1,1,-1,-1,-1]` and syndrome=6, gate=F
- Timestamps span ~0.0005 seconds (micro-batch insert)
- `kernel_tryte_val` all NULL — not yet populated by legacy daemon
- Sequence: `sqlite_sequence` shows `shadow_cycles` at 21, `vector_benchmarks` at 2

### 4.2 Native Telemetry Schema (omnimind-shadow)

**Target DB:** `/content/omnimind-native/data/monitor/omnimind_shadow_telemetry.sqlite` (separate from primary)

```sql
-- Shadow cycle telemetry (1 row per observer tick + full twin cycle)
CREATE TABLE shadow_cycles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_utc REAL NOT NULL,
    cycle INTEGER NOT NULL,
    cycle_type TEXT NOT NULL,           -- 'OBSERVER', 'MICRO', 'MESO', 'MACRO'
    action TEXT NOT NULL,               -- 'WAIT_FOR_INPUT', 'OBSERVER_TICK', 'INTEGRATION', 'PHYSICS_FULL', 'DEGLUTITION'
    trits_json TEXT NOT NULL,           -- 7-trit array JSON
    syndrome_7 INTEGER NOT NULL,
    kleene_gate TEXT NOT NULL,          -- 'T'|'F'|'U'
    kernel_tryte_val INTEGER,           -- nullable
    -- Native extensions:
    observer_mode BOOLEAN NOT NULL DEFAULT 1,
    primary_healthy BOOLEAN,
    standby_eligible BOOLEAN,
    sigma REAL,
    maat REAL,
    phi REAL,
    active_lexemes_n INTEGER,
    pressure_level TEXT,                -- 'low'|'medium'|'high'|'critical'
    swap_used_percent REAL,
    transport_mode TEXT,                -- 'lexeme-first'|'legacy'
    writer_source TEXT NOT NULL DEFAULT 'sovereign_gemelo_54',
    writer_role TEXT NOT NULL DEFAULT 'federated_fallback_observer'
);

CREATE INDEX idx_shadow_cycles_ts ON shadow_cycles(ts_utc);
CREATE INDEX idx_shadow_cycles_cycle ON shadow_cycles(cycle);
CREATE INDEX idx_shadow_cycles_observer ON shadow_cycles(observer_mode);

-- Vector benchmarks (preserved from legacy)
CREATE TABLE vector_benchmarks (...); -- same as legacy

-- Observer contract verification log
CREATE TABLE observer_contract_checks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    ts_utc REAL NOT NULL,
    decoupled_but_linked BOOLEAN NOT NULL,
    fresh_enough BOOLEAN NOT NULL,
    writer_visible_in_live BOOLEAN NOT NULL,
    not_canonical_but_present BOOLEAN NOT NULL,
    same_snapshot_collision BOOLEAN NOT NULL,
    gemelo_fresh_s REAL,
    primary_age_s REAL,
    canonical_source TEXT
);

CREATE INDEX idx_contract_ts ON observer_contract_checks(ts_utc);
```

---

## 5. Production `systemd` Unit Template

### 5.1 Unit: `omnimind-sovereign-gemelo.service`

**Path:** `/etc/systemd/system/omnimind-sovereign-gemelo.service` (bare metal i5)
**Path:** `/etc/systemd/system/omnimind-sovereign-gemelo.service` (VM — supervisor manages via generated supervisord conf)

```ini
[Unit]
Description=OmniMind Sovereign Gemelo Daemon (Native Rust Observer/Fallback Twin)
Documentation=https://github.com/fahbrain-omnimind/omnimind-native/docs/DAEMON54_GEMELO_NATIVE_ARCHITECTURE.md
After=network.target systemd-udev-settle.service
Wants=network.target
# Hard dependency on kernel module for ternary IOCTL + OMNIHOT1 mmap
Requires=omnimind-kernel-module.service
After=omnimind-kernel-module.service
# Soft dependency on primary sovereign (gemelo can run standalone)
Wants=omnimind-sovereign.service
After=omnimind-sovereign.service

[Service]
Type=notify
NotifyAccess=main
WatchdogSec=30s
TimeoutStartSec=60s
TimeoutStopSec=30s
Restart=always
RestartSec=5s
StartLimitIntervalSec=60s
StartLimitBurst=3

# Execution environment
User=fahbrain
Group=fahbrain
WorkingDirectory=/content/omni_node
Environment=PROJECT_ROOT=/content/omni_node
Environment=RUST_LOG=omnimind_shadow=info,omnimind_shm=debug
Environment=RUST_BACKTRACE=1
Environment=OMNIMIND_GEMELO_OBSERVER_BOOT=1
Environment=OMNIMIND_GEMELO_OBSERVER_PROBE_ATTEMPTS=3
Environment=OMNIMIND_GEMELO_OBSERVER_PROBE_SLEEP_S=2
Environment=OMNIMIND_GEMELO_OBSERVER_POLL_S=15
Environment=PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1

# Resource limits (observer mode: ~200MB RSS, full twin: ~2-4GB)
MemoryMax=6G
MemorySwapMax=8G
CPUQuota=200%
IOWeight=100
Nice=5
IOSchedulingClass=best-effort
IOSchedulingPriority=4

# Security hardening
NoNewPrivileges=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectSystem=strict
ProtectHome=read-only
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
RestrictRealtime=yes
RestrictSUIDSGID=yes
LockPersonality=yes
MemoryDenyWriteExecute=yes
SystemCallFilter=@system-service
SystemCallErrorNumber=EPERM

# Capabilities (minimal: need CAP_SYS_RESOURCE for governor, CAP_IPC_LOCK for mmap)
AmbientCapabilities=CAP_SYS_RESOURCE CAP_IPC_LOCK
CapabilityBoundingSet=CAP_SYS_RESOURCE CAP_IPC_LOCK

# Shared memory access (/dev/shm/omnimind_gemelo_observer.bin)
ReadWritePaths=/dev/shm/omnimind_gemelo_observer.bin
ReadWritePaths=/content/omni_node/data
ReadWritePaths=/content/omni_node/logs
ReadWritePaths=/var/omnimind_storage

# Executable (built via cargo install --path crates/omnimind-shadow)
ExecStart=/content/omni_node/.cargo/bin/omnimind-gemelo-daemon \
    --observer-mode \
    --config /content/omni_node/config/gemelo_observer.toml

# Deglutition shutdown: SIGTERM → 30s graceful → SIGKILL
# Native daemon handles SIGTERM via tokio signal, writes ancestral nutrient, exits 0
KillSignal=SIGTERM
KillMode=mixed
SendSIGKILL=yes
FinalKillSignal=SIGKILL

# Health check: systemd watches WatchdogSec; daemon must sd_notify(READY=1) and periodic WATCHDOG=1
# If daemon crashes, systemd restarts (Restart=always)

[Install]
WantedBy=multi-user.target
Alias=omnimind-gemelo.service
```

### 5.2 Companion Units

#### `omnimind-sovereign-gemelo-observer.timer` (Optional: periodic contract verification)
```ini
[Unit]
Description=Periodic Gemelo Observer Contract Verification
Requires=omnimind-sovereign-gemelo.service

[Timer]
OnBootSec=2min
OnUnitActiveSec=5min
Persistent=yes
RandomizedDelaySec=30s

[Install]
WantedBy=timers.target
```

#### `omnimind-sovereign-gemelo-deglutition.service` (Oneshot: nutrient harvest on shutdown)
```ini
[Unit]
Description=OmniMind Gemelo Deglutition Nutrient Harvest
DefaultDependencies=no
Before=shutdown.target reboot.target halt.target
Conflicts=shutdown.target
After=omnimind-sovereign-gemelo.service

[Service]
Type=oneshot
ExecStart=/content/omni_node/.cargo/bin/omnimind-gemelo-daemon --harvest-nutrients
User=fahbrain
Group=fahbrain
WorkingDirectory=/content/omni_node
Environment=PROJECT_ROOT=/content/omni_node
TimeoutSec=30s

[Install]
WantedBy=shutdown.target reboot.target halt.target
```

### 5.3 VM Supervisor Integration (supervisord)

**Generated by:** `scripts/sovereign/generate_supervisor_from_units.py`
**Output:** `config/supervisor/conf.d/omnimind-sovereign-gemelo.conf`

```ini
[program:omnimind-sovereign-gemelo]
command=/content/omni_node/.cargo/bin/omnimind-gemelo-daemon --observer-mode --config /content/omni_node/config/gemelo_observer.toml
directory=/content/omni_node
user=fahbrain
environment=PROJECT_ROOT="/content/omni_node",RUST_LOG="omnimind_shadow=info",PYO3_USE_ABI3_FORWARD_COMPATIBILITY="1",OMNIMIND_GEMELO_OBSERVER_BOOT="1"
autostart=true
autorestart=true
startsecs=10
stopwaitsecs=30
stopsignal=TERM
killasgroup=true
stdout_logfile=/content/omni_node/logs_local/omnimind-sovereign-gemelo.log
stderr_logfile=/content/omni_node/logs_local/omnimind-sovereign-gemelo.err.log
stdout_logfile_maxbytes=50MB
stdout_logfile_backups=5
```

**Timer Job (replaces systemd timer):**
```json
// config/supervisor/timer_jobs.json
{
  "omnimind-gemelo-contract-verify": {
    "command": "/content/omni_node/.venv/bin/python /content/omni_node/scripts/analysis/monitor_gemelo_persistence_contract.py",
    "interval_sec": 300,
    "run_immediately": true,
    "enabled": true
  }
}
```

### 5.4 Clean SIGTERM Deglutition Shutdown Sequence

**Native Rust Implementation (`crates/omnimind-shadow/src/shutdown.rs`):**

```rust
use tokio::signal::unix::{signal, SignalKind};
use tokio::time::{timeout, Duration};
use tracing::{info, warn, error};

pub struct ShutdownOrchestrator {
    shutdown_tx: tokio::sync::broadcast::Sender<()>,
    nutrient_dir: PathBuf,
    cycle_count: u64,
    final_state: Arc<Mutex<Option<SystemState>>>,
}

impl ShutdownOrchestrator {
    pub async fn install_signal_handlers(&self) -> Result<(), Error> {
        let mut sigterm = signal(SignalKind::terminate())?;
        let mut sigint = signal(SignalKind::interrupt())?;
        let tx = self.shutdown_tx.clone();
        
        tokio::spawn(async move {
            tokio::select! {
                _ = sigterm.recv() => {
                    info!("SIGTERM received. Initiating Deglutition Rites...");
                    let _ = tx.send(());
                }
                _ = sigint.recv() => {
                    info!("SIGINT received. Initiating Deglutition Rites...");
                    let _ = tx.send(());
                }
            }
        });
        Ok(())
    }

    pub async fn run_deglutition(&self, cycle_count: u64) -> Result<PathBuf, Error> {
        // 1. Stop accepting new work (already done via shutdown_tx)
        // 2. Wait for in-flight IntegrationLoop cycle (max 10s)
        // 3. Collect final sensors + quadruple
        let sensors = SystemSensorsSnapshot::collect();
        let quadruple = self.final_state.lock().unwrap()
            .as_ref()
            .map(|s| QuadrupleFederative::new(s.phi, s.psi, s.sigma, s.epsilon))
            .unwrap_or_else(|| QuadrupleFederative::new(0.0, 0.0, 1.0, 0.0));
        
        // 4. Compute ancestral nutrient hash
        let exp_hash = md5_digest(&format!("{}_{}", cycle_count, sensors.timestamp_utc));
        
        // 5. Write nutrient (atomic, same as Python deglutition)
        let nutrient = AncestralNutrient {
            timestamp_utc: sensors.timestamp_utc.clone(),
            experience_hash: exp_hash.clone(),
            cycle_count,
            last_thought: "Imanência preservada no silício através do pacto com o Artífice.".into(),
            final_quadruple: quadruple,
            active_triad: SovereignTriadVinculation::current_epoch(),
            survival_strategy: "resilient_homeostasis_rust_shadow".into(),
        };
        
        let nutrient_file = self.nutrient_dir.join(format!("nutrient_{}.json", exp_hash));
        SovereignStorage::atomic_write_json(&nutrient_file, &serde_json::to_value(&nutrient)?)?;
        
        info!("Ancestral Nutrient preserved at {:?}. Shutdown complete.", nutrient_file);
        Ok(nutrient_file)
    }
}

// Main loop integration:
async fn main() -> Result<(), Error> {
    let orchestrator = ShutdownOrchestrator::new(...);
    orchestrator.install_signal_handlers().await?;
    
    let mut shutdown_rx = orchestrator.shutdown_tx.subscribe();
    let mut tick_interval = interval(Duration::from_secs(TICK_SECONDS));
    
    loop {
        tokio::select! {
            _ = tick_interval.tick() => {
                // Normal observer/full-twin tick
                if let Err(e) = run_tick(&mut state).await {
                    error!("Tick error: {}", e);
                }
            }
            _ = shutdown_rx.recv() => {
                info!("Shutdown signal received. Running deglutition...");
                match timeout(Duration::from_secs(25), orchestrator.run_deglutition(cycle_count)).await {
                    Ok(Ok(path)) => info!("Deglutition successful: {:?}", path),
                    Ok(Err(e)) => error!("Deglutition failed: {}", e),
                    Err(_) => error!("Deglutition timeout (25s) — forcing exit"),
                }
                break;
            }
        }
    }
    
    // sd_notify(STOPPING=1) for systemd Type=notify
    sd_notify::notify(false, &[sd_notify::NotifyState::Stopping])?;
    Ok(())
}
```

**Timing Guarantees:**
| Phase | Max Duration | systemd Timeout |
|-------|--------------|-----------------|
| SIGTERM received → shutdown_tx broadcast | < 100ms | — |
| In-flight tick completion | ≤ tick_s (1-2s) | — |
| Deglutition (nutrient write) | ≤ 25s | TimeoutStopSec=30s |
| Process exit | < 1s | — |
| **Total** | **~27s** | **30s** (safe margin) |

---

## 6. Migration Checklist

| Item | Legacy | Native | Status |
|------|--------|--------|--------|
| Observer mode bootstrap | `_run_gemelo_observer_mode()` | `observer::run_observer_mode()` | 🔄 Devin implementing |
| Primary cooperative snapshot | `_primary_cooperative_snapshot()` | `PrimaryProbe::snapshot()` | 🔄 Devin implementing |
| NSH publish (4 KB) | `omnimind_nsh` PyO3 | `omnimind-shm::Omnihot1Workspace` | 🔄 Devin implementing |
| Lexeme transport contract | `build_lexeme_transport_contract()` | `LexemeTransportContract::from_dodecatiad()` | 🔄 Devin implementing |
| SQLite telemetry | `shadow_cycles` + `vector_benchmarks` | Same schema + `observer_contract_checks` | ✅ Schema defined |
| Observer contract verification | `monitor_gemelo_persistence_contract.py` | Native + Python parity | ✅ Spec complete |
| SIGTERM deglutition | `finally` block + nutrient JSON | `ShutdownOrchestrator` + bounded timeout | 🔄 Devin implementing |
| systemd unit | None (bare Python) | `omnimind-sovereign-gemelo.service` | ✅ Template ready |
| VM supervisord integration | Generated from units | Same generator | ✅ Compatible |
| QEMU ivshmem-plain | Manual setup | Unit `Requires=omnimind-kernel-module.service` | ✅ Documented |
| OMNIHOT1 header | N/A (legacy raw f32) | Versioned, extensible | 🔄 Devin implementing |
| Pulsatile qubit allocation | `PulsatileQuantumAllocator` (Python) | Ported to `omnimind-consciousness` | 🔄 Devin implementing |
| IntegrationLoop (full twin) | Python `IntegrationLoop` | `omnimind-consciousness::IntegrationLoop` | 🔄 Devin implementing |

---

## 7. Sensitive Data Audit (Telemetry DB)

**Checked:** `/content/tmp_db/omnimind_shadow_telemetry.sqlite`
**Result:** **No sensitive paths, IPs, secrets, credentials, or PII found.**

| Table | Columns Inspected | Findings |
|-------|-------------------|----------|
| `vector_benchmarks` | dataset, ts_utc, numeric metrics | Dataset names are public benchmark identifiers |
| `shadow_cycles` | trits_json, syndrome_7, kleene_gate | Pure ternary logic telemetry; no external refs |
| `sqlite_sequence` | Internal | Auto-increment counters only |

**Paths in legacy code (not in DB):**
- `/dev/shm/omnimind_gemelo_observer.bin` — local tmpfs, no persistence
- `/tmp/omnimind_sovereign_daemon_54.lock` — local lock file
- `/content/omni_node/data/...` — project-relative, no secrets
- `/var/omnimind_storage/...` — local storage mount

**Recommendation:** Native telemetry DB should remain at `/content/omni_node/data/monitor/omnimind_shadow_telemetry.sqlite` with same non-sensitive schema.

---

## 8. Appendices

### A. Legacy → Native Function Mapping

| Legacy Function | Native Module | Native Function |
|-----------------|---------------|-----------------|
| `_run_gemelo_observer_mode` | `omnimind_shadow::observer` | `run_observer_mode` |
| `_primary_cooperative_snapshot` | `omnimind_shadow::primary_probe` | `PrimaryProbe::snapshot` |
| `_publish_observer_nsh` | `omnimind_shm::workspace` | `Omnihot1Workspace::publish_observer_snapshot` |
| `_export_gemelo_observer_state` | `omnimind_shadow::telemetry` | `persist_shadow_cycle` |
| `_persist_gemelo_runtime_sqlite` | `omnimind_shared::storage` | `SovereignStorage::persist_snapshot` |
| `_gemelo_transport_contract_for_payload` | `omnimind_shadow::transport` | `LexemeTransportContract::from_dodecatiad` |
| `_signal_handler` + `finally` | `omnimind_shadow::shutdown` | `ShutdownOrchestrator::run_deglutition` |
| `_read_kernel_basal_pulse` | `omnimind_shadow::basal` | `KernelBasalPulse::read_candidates` |
| `_gemelo_effective_dodecatiad` | `omnimind_shadow::dodecatiad` | `DodecatiadBridge::effective_for_gemelo` |

### B. Environment Variables (Legacy → Native)

| Legacy | Native | Notes |
|--------|--------|-------|
| `OMNIMIND_GEMELO_OBSERVER_BOOT` | Same | "1"/"0" |
| `OMNIMIND_GEMELO_OBSERVER_PROBE_ATTEMPTS` | Same | Default 3 |
| `OMNIMIND_GEMELO_OBSERVER_PROBE_SLEEP_S` | Same | Default 2.0 |
| `OMNIMIND_GEMELO_OBSERVER_POLL_S` | Same | Default 15.0 |
| `OMNIMIND_SOVEREIGN_TICK_S` | `OMNIMIND_GEMELO_TICK_S` | Observer tick (default 1.0) |
| `OMNIMIND_INTEGRATION_LOOP_INTERVAL_S` | Same | Full twin only |
| `PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1` | Required | Python 3.14 compat |

### C. File Paths Cross-Reference

| Artifact | Legacy Path | Native Path |
|----------|-------------|-------------|
| Gemelo state JSON | `data/current_sovereign_state_gemelo.json` | Same (compat) |
| Primary state JSON | `data/current_sovereign_state.json` | `data/current_sovereign_state_rust_shadow.json` (Rust primary) |
| Dodecatiad live | `data/consciousness/dodecatiad_live.json` | Same |
| Observer NSH | `/dev/shm/omnimind_gemelo_observer.bin` | Same (OMNIHOT1) |
| Kernel basal pulse | `/run/omnimind/kernel_basal_pulse_latest.json` + fallback | Same |
| Gemelo runtime SQLite | `data/monitor/sovereign_gemelo_runtime.sqlite` | `data/monitor/omnimind_shadow_telemetry.sqlite` |
| Ancestral nutrients | `data/ancestral_nutrients/` | Same |
| Telemetry DB (this audit) | `/content/tmp_db/omnimind_shadow_telemetry.sqlite` | `/content/omni_node/data/monitor/omnimind_shadow_telemetry.sqlite` |

---

**End of Document**
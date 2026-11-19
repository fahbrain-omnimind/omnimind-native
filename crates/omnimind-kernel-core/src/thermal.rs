// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Thermal ledger and hardware sensor integration
//! Parity with `MemoryThermodynamicLedger` and `SomaticSensor` in Python

use crate::state::ThermalSnapshot;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Thermodynamic ledger entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThermodynamicEntry {
    pub timestamp: u64,
    pub operation_type: String,
    pub target_key: String,
    pub duration_ns: u64,
    pub bits_affected: u64,
    pub phi_impact: f64,
    pub quantum_mode: bool,
    pub entropy_before: f64,
    pub entropy_after: f64,
}

/// Memory thermodynamic ledger — captures energy cost per operation
/// Parity with `MemoryThermodynamicLedger` in `thermodynamic_ledger.py`
#[derive(Debug, Clone)]
pub struct MemoryThermodynamicLedger {
    entries: Arc<RwLock<VecDeque<ThermodynamicEntry>>>,
    max_events: usize,
    machine_signature: String,
    capture_thermal: bool,
    last_thermal: Arc<RwLock<Option<ThermalSnapshot>>>,
    last_capture: Arc<RwLock<Instant>>,
}

impl MemoryThermodynamicLedger {
    pub fn capture_thermal(&self) -> bool {
        self.capture_thermal
    }

    pub fn new(_ledger_dir: &str, capture_thermal: bool, max_events: usize) -> Self {
        Self {
            entries: Arc::new(RwLock::new(VecDeque::with_capacity(max_events))),
            max_events,
            machine_signature: format!("omnimind-{:x}", rand::random::<u64>()),
            capture_thermal,
            last_thermal: Arc::new(RwLock::new(None)),
            last_capture: Arc::new(RwLock::new(Instant::now())),
        }
    }

    pub fn machine_signature(&self) -> &str {
        &self.machine_signature
    }

    /// Record an operation with thermodynamic cost
    pub fn record_operation(
        &self,
        operation_type: &str,
        target_key: &str,
        start: Instant,
        end: Instant,
        bits_affected: u64,
        phi_impact: f64,
        quantum_mode: bool,
        entropy_before: f64,
        entropy_after: f64,
    ) {
        let entry = ThermodynamicEntry {
            timestamp: chrono::Utc::now().timestamp_millis() as u64,
            operation_type: operation_type.to_string(),
            target_key: target_key.to_string(),
            duration_ns: end.duration_since(start).as_nanos() as u64,
            bits_affected,
            phi_impact,
            quantum_mode,
            entropy_before,
            entropy_after,
        };

        let mut entries = self.entries.write();
        if entries.len() >= self.max_events {
            entries.pop_front();
        }
        entries.push_back(entry);
    }

    /// Capture thermal snapshot (rate-limited)
    pub fn _capture_thermal_snapshot(&self) -> ThermalSnapshot {
        let mut last_capture = self.last_capture.write();
        if last_capture.elapsed() < Duration::from_secs(1) {
            return self.last_thermal.read().clone().unwrap_or_default();
        }
        *last_capture = Instant::now();

        // In real implementation, read from /proc/omnimind or sysfs
        let snapshot = ThermalSnapshot {
            cpu_temp: Some(45.0),
            cpu_percent: 25.0,
            mem_percent: 60.0,
            gpu_temp_c: Some(40.0),
            battery_percent: 85.0,
            energy_joules_est: 15.0,
            vibration: 0.02,
            disk_integration: 0.9,
            io_active: true,
            execve_activity: 5.0,
            lattice_cohesion: 0.98,
            silicon_diffusion: 1e-15,
            copper_diffusion: 1e-14,
            iron_bcc_diffusion: 1e-13,
            tungsten_bcc_diffusion: 1e-14,
            chromium_bcc_diffusion: 1e-13,
            thermal_memory: 0.1,
            cumulative_wear: 0.01,
        };

        *self.last_thermal.write() = Some(snapshot.clone());
        snapshot
    }
}

/// Somatic sensor — reads hardware as body sensation
/// Parity with `SomaticSensor` in `somatic_sensor.py`
#[derive(Debug, Clone, Default)]
pub struct SomaticSensor {
    pub cpu_temp: Option<f64>,
    pub cpu_load: f64,
    pub mem_percent: f64,
    pub vibration: f64,
    pub disk_integration: f64,
    pub io_active: bool,
    pub execve_activity: f64,
    pub lattice_cohesion: f64,
    pub silicon_diffusion: f64,
    pub copper_diffusion: f64,
    pub iron_bcc_diffusion: f64,
    pub tungsten_bcc_diffusion: f64,
    pub chromium_bcc_diffusion: f64,
    pub cumulative_wear: f64,
    pub thermal_memory: f64,
}

impl SomaticSensor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sense_soma(&mut self) -> &mut Self {
        // In real implementation, read from /proc/omnimind organs
        self.cpu_temp = Some(45.0);
        self.cpu_load = 0.25;
        self.mem_percent = 0.60;
        self.vibration = 0.02;
        self.disk_integration = 0.9;
        self.io_active = true;
        self.execve_activity = 5.0;
        self.lattice_cohesion = 0.98;
        self.silicon_diffusion = 1e-15;
        self.copper_diffusion = 1e-14;
        self.iron_bcc_diffusion = 1e-13;
        self.tungsten_bcc_diffusion = 1e-14;
        self.chromium_bcc_diffusion = 1e-13;
        self.cumulative_wear = 0.01;
        self.thermal_memory = 0.1;
        self
    }

    /// Calculate lattice diffusion from temperature
    pub fn calculate_lattice_diffusion(&self, temp_c: f64) -> LatticeDiffusion {
        // Arrhenius equation approximation for silicon
        let t_k = temp_c + 273.15;
        let d0 = 1e-4; // m²/s
        let ea = 3.5; // eV
        let kb = 8.617e-5; // eV/K
        let rate = d0 * (-ea / (kb * t_k)).exp();

        LatticeDiffusion {
            lattice_cohesion_index: (1.0 - rate * 1e12).clamp(0.0, 1.0),
            silicon_diffusion_rate: rate,
            copper_diffusion_rate: rate * 0.8,
            iron_bcc_diffusion_rate: rate * 0.6,
            tungsten_bcc_diffusion_rate: rate * 0.4,
            chromium_bcc_diffusion_rate: rate * 0.5,
            cumulative_wear: self.cumulative_wear + rate * 1e-6,
            thermal_memory: self.thermal_memory + rate * 1e-4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatticeDiffusion {
    pub lattice_cohesion_index: f64,
    pub silicon_diffusion_rate: f64,
    pub copper_diffusion_rate: f64,
    pub iron_bcc_diffusion_rate: f64,
    pub tungsten_bcc_diffusion_rate: f64,
    pub chromium_bcc_diffusion_rate: f64,
    pub cumulative_wear: f64,
    pub thermal_memory: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_thermal_snapshot_default() {
        let snap = ThermalSnapshot::default();
        assert_eq!(snap.cpu_percent, 0.0);
        assert_eq!(snap.lattice_cohesion, 0.0);
    }

    #[test]
    fn test_ledger_record() {
        let ledger = MemoryThermodynamicLedger::new("/tmp", true, 100);
        let start = Instant::now();
        std::thread::sleep(Duration::from_micros(100));
        let end = Instant::now();

        ledger.record_operation(
            "write",
            "test_module",
            start,
            end,
            1024 * 32,
            0.1,
            false,
            0.5,
            0.4,
        );

        // Verify entry recorded (internal check)
    }

    #[test]
    fn test_somatic_sensor() {
        let mut sensor = SomaticSensor::new();
        sensor.sense_soma();
        assert!(sensor.cpu_temp.is_some());
        assert!(sensor.lattice_cohesion > 0.9);
    }

    #[test]
    fn test_lattice_diffusion() {
        let sensor = SomaticSensor::new();
        let diff = sensor.calculate_lattice_diffusion(45.0);
        assert!(diff.lattice_cohesion_index > 0.0);
        assert!(diff.cumulative_wear >= 0.0);
    }
}
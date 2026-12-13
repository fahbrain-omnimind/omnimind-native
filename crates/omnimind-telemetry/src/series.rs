// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Série multivariada **real** da máquina para o Φ* gaussiano.
//!
//! O Φ* de Oizumi–Amari é definido sobre a densidade conjunta de um processo
//! `X_t → X_{t+τ}`. Este módulo constrói essa série a partir de leituras
//! diretas de `/proc` (sem subprocesso, sem RNG, sem fixture):
//!
//! - **canais de CPU**: fração de tempo ocupado de cada core, medida como
//!   delta de jiffies de `/proc/stat` dentro da janela de amostragem;
//! - **canais auxiliares** (quando `dim > n_cores`): fração de RAM usada
//!   (`/proc/meminfo`), PSI de CPU (`/proc/pressure/cpu`, `some avg10`) e
//!   carga por core (`/proc/loadavg`).
//!
//! Unidade dos canais: fração em `[0, 1]` para CPU/RAM/PSI; `load/core`
//! para a carga. A série é o insumo do cálculo; nenhum valor é sintetizado.
//! Quando `/proc` não existe ou a série degenera (canal constante), o
//! chamador recebe `Err` e o ciclo vira `degraded` com motivo — nunca um
//! Φ inventado.
//!
//! Este é o contrato de **série** (amostras ao longo do tempo), distinto do
//! snapshot por ciclo de [`super::telemetry`] usado pelos demais substratos.

use std::fs;
use std::time::Duration;

/// Resolução mínima útil da janela: `/proc/stat` conta jiffies (tipicamente
/// 100 Hz no kernel desta VM). Janelas menores que ~10 ms devolvem delta 0
/// para todos os cores e degeneram a série; o amostrador eleva o intervalo
/// efetivo para este piso e publica o valor efetivo.
pub const MIN_INTERVAL_MS: u64 = 10;

/// Plano de amostragem de um ciclo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SamplePlan {
    /// Dimensão desejada (número de canais).
    pub dim: usize,
    /// Número de amostras (linhas) na série.
    pub samples: usize,
    /// Intervalo entre amostras (ms).
    pub interval_ms: u64,
}

impl Default for SamplePlan {
    fn default() -> Self {
        Self {
            dim: 6,
            samples: 192,
            interval_ms: 10,
        }
    }
}

/// Série pronta para `compute_gaussian_phi_star`.
#[derive(Debug, Clone, PartialEq)]
pub struct SeriesGrid {
    /// Nome de cada canal (origem explícita).
    pub channels: Vec<String>,
    /// Linhas `samples × dim` (ordem temporal).
    pub values: Vec<Vec<f64>>,
    /// Intervalo efetivo de amostragem (ms).
    pub interval_ms: u64,
    /// Canais descartados por variância nula (honestidade: não mascarar).
    pub dropped: Vec<String>,
    /// Cores detectados em `/proc/stat`.
    pub cores: usize,
}

impl SeriesGrid {
    /// `n_samples`.
    pub fn n_samples(&self) -> usize {
        self.values.len()
    }

    /// `n_vars`.
    pub fn n_vars(&self) -> usize {
        self.channels.len()
    }
}

/// Estatística descritiva de um canal (publicada no `metrics.json`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelStat {
    /// Média amostral.
    pub mean: f64,
    /// Desvio padrão amostral.
    pub std: f64,
    /// Mínimo.
    pub min: f64,
    /// Máximo.
    pub max: f64,
}

/// Estatística de todos os canais, na ordem de [`SeriesGrid::channels`].
pub fn channel_stats(grid: &SeriesGrid) -> Vec<ChannelStat> {
    let n = grid.n_samples();
    if n == 0 {
        return Vec::new();
    }
    (0..grid.n_vars())
        .map(|j| {
            let mut sum = 0.0f64;
            let mut min = f64::INFINITY;
            let mut max = f64::NEG_INFINITY;
            for row in &grid.values {
                let v = row[j];
                sum += v;
                min = min.min(v);
                max = max.max(v);
            }
            let mean = sum / n as f64;
            let var = grid
                .values
                .iter()
                .map(|row| {
                    let d = row[j] - mean;
                    d * d
                })
                .sum::<f64>()
                / n as f64;
            ChannelStat {
                mean,
                std: var.max(0.0).sqrt(),
                min,
                max,
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Leitores de /proc
// ---------------------------------------------------------------------------

/// Lê `/proc/stat` e devolve `(busy, total)` por core, na ordem `cpu0..cpuN`.
///
/// `busy` = user+nice+system+irq+softirq+steal; `total` = busy+idle+iowait.
/// Campos `guest*` são excluídos (já contabilizados em user/nice).
pub fn read_proc_stat() -> Option<Vec<(u64, u64)>> {
    let body = fs::read_to_string("/proc/stat").ok()?;
    let mut out = Vec::new();
    for line in body.lines() {
        let mut it = line.split_whitespace();
        let label = it.next()?;
        if !label.starts_with("cpu") || label == "cpu" {
            continue;
        }
        if !label[3..].chars().all(|c| c.is_ascii_digit()) || label.len() == 3 {
            continue;
        }
        let nums: Vec<u64> = it.filter_map(|v| v.parse::<u64>().ok()).collect();
        if nums.len() < 4 {
            continue;
        }
        let get = |i: usize| nums.get(i).copied().unwrap_or(0);
        // user nice system idle iowait irq softirq steal
        let busy = get(0) + get(1) + get(2) + get(5) + get(6) + get(7);
        let idle = get(3) + get(4);
        out.push((busy, busy + idle));
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Fração de RAM usada, `0..1` (`/proc/meminfo`).
pub fn read_ram_used_fraction() -> Option<f64> {
    let body = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = 0u64;
    let mut avail = 0u64;
    for line in body.lines() {
        let mut it = line.split_whitespace();
        let key = it.next().unwrap_or("");
        let val: u64 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        match key {
            "MemTotal:" => total = val,
            "MemAvailable:" => avail = val,
            _ => {}
        }
    }
    if total == 0 {
        return None;
    }
    Some(((total - avail.min(total)) as f64 / total as f64).clamp(0.0, 1.0))
}

/// `some avg10` de `/proc/pressure/cpu`, já em fração `0..1`.
pub fn read_psi_cpu_fraction() -> Option<f64> {
    let body = fs::read_to_string("/proc/pressure/cpu").ok()?;
    for line in body.lines() {
        if !line.starts_with("some ") {
            continue;
        }
        for field in line.split_whitespace() {
            if let Some(raw) = field.strip_prefix("avg10=") {
                let pct: f64 = raw.parse().ok()?;
                return Some((pct / 100.0).clamp(0.0, 1.0));
            }
        }
    }
    None
}

/// Carga de 1 minuto (`/proc/loadavg`).
pub fn read_load1() -> Option<f64> {
    let body = fs::read_to_string("/proc/loadavg").ok()?;
    body.split_whitespace().next()?.parse().ok()
}

// ---------------------------------------------------------------------------
// Amostragem
// ---------------------------------------------------------------------------

fn sleep_interruptible(total_ms: u64, stop: &mut impl FnMut() -> bool) -> bool {
    let mut remaining = total_ms;
    while remaining > 0 {
        if stop() {
            return true;
        }
        let slice = remaining.min(5);
        std::thread::sleep(Duration::from_millis(slice));
        remaining -= slice;
    }
    stop()
}

fn push_extra_channels(row: &mut Vec<f64>, want: usize, cores: usize) {
    if row.len() >= want {
        return;
    }
    if let Some(v) = read_ram_used_fraction() {
        row.push(v);
    }
    if row.len() >= want {
        return;
    }
    if let Some(v) = read_psi_cpu_fraction() {
        row.push(v);
    }
    if row.len() >= want {
        return;
    }
    if let Some(v) = read_load1() {
        row.push(v / cores.max(1) as f64);
    }
}

/// Amostra a máquina e devolve a série; `Err` com motivo quando a fonte não
/// existe ou a série é degenerada (nunca preenche com constante artificial).
pub fn sample_machine(
    plan: &SamplePlan,
    mut stop: impl FnMut() -> bool,
) -> Result<SeriesGrid, String> {
    if plan.samples < 8 {
        return Err(format!(
            "janela de amostragem curta demais ({} < 8 amostras)",
            plan.samples
        ));
    }
    if plan.interval_ms == 0 {
        return Err("intervalo de amostragem zero".to_string());
    }
    let first = read_proc_stat().ok_or_else(|| "sem /proc/stat nesta máquina".to_string())?;
    let interval_ms = plan.interval_ms.max(MIN_INTERVAL_MS);
    let cores = first.len();
    let want = plan.dim.max(2).min(cores + 3);
    let mut channels: Vec<String> = (0..want.min(cores)).map(|i| format!("cpu{i}")).collect();
    let mut extras = Vec::new();
    if want > cores {
        extras.push("ram_used_fraction");
    }
    if want > cores + 1 {
        extras.push("psi_cpu_some");
    }
    if want > cores + 2 {
        extras.push("load1_per_core");
    }
    channels.extend(extras.iter().map(|s| s.to_string()));

    let mut prev = first;
    let mut rows: Vec<Vec<f64>> = Vec::with_capacity(plan.samples);
    for _ in 0..plan.samples {
        if sleep_interruptible(interval_ms, &mut stop) {
            break;
        }
        let Some(next) = read_proc_stat() else {
            break;
        };
        if next.len() != prev.len() {
            prev = next;
            continue;
        }
        let mut row = Vec::with_capacity(want);
        for (p, n) in prev.iter().zip(next.iter()) {
            let db = n.0.saturating_sub(p.0) as f64;
            let dt = n.1.saturating_sub(p.1) as f64;
            let frac = if dt > 0.0 { (db / dt).clamp(0.0, 1.0) } else { 0.0 };
            if row.len() < cores.min(want) {
                row.push(frac);
            }
        }
        push_extra_channels(&mut row, want, cores);
        if row.len() == want {
            rows.push(row);
        }
        prev = next;
    }

    if rows.len() < 8 {
        return Err(format!(
            "série insuficiente: {} amostras coletadas de {} pedidas",
            rows.len(),
            plan.samples
        ));
    }
    if rows.iter().flatten().any(|v| !v.is_finite()) {
        return Err("série com valor não finito".to_string());
    }

    // Descarta canais constantes (variância nula) — Φ* sobre canal constante é
    // indefinido e inflaria a interpretação. O descarte é publicado.
    let n = rows.len();
    let mut keep = Vec::new();
    let mut dropped = Vec::new();
    for j in 0..channels.len() {
        let mean = rows.iter().map(|r| r[j]).sum::<f64>() / n as f64;
        let var = rows
            .iter()
            .map(|r| {
                let d = r[j] - mean;
                d * d
            })
            .sum::<f64>()
            / n as f64;
        if var.sqrt() < 1e-9 {
            dropped.push(channels[j].clone());
        } else {
            keep.push(j);
        }
    }
    if keep.len() < 2 {
        return Err(format!(
            "série degenerada: só {} canal(is) com variância ({})",
            keep.len(),
            dropped.join(", ")
        ));
    }
    let values: Vec<Vec<f64>> = rows
        .into_iter()
        .map(|r| keep.iter().map(|&j| r[j]).collect())
        .collect();
    let channels: Vec<String> = keep.iter().map(|&j| channels[j].clone()).collect();

    Ok(SeriesGrid {
        channels,
        values,
        interval_ms,
        dropped,
        cores,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_stat_is_real_and_ordered() {
        let cores = read_proc_stat().expect("/proc/stat");
        assert!(!cores.is_empty());
        assert!(cores.iter().all(|(b, t)| t >= b));
        assert!(cores.iter().all(|(_, t)| *t > 0));
    }

    #[test]
    fn ram_and_load_parse() {
        let ram = read_ram_used_fraction().expect("/proc/meminfo");
        assert!((0.0..=1.0).contains(&ram));
        let load = read_load1().expect("/proc/loadavg");
        assert!(load >= 0.0);
    }

    #[test]
    fn machine_series_has_requested_shape_or_explicit_reason() {
        let plan = SamplePlan {
            dim: 4,
            samples: 24,
            interval_ms: 5,
        };
        // Numa máquina ociosa todos os cores podem ficar em 0 durante a janela;
        // nesse caso o amostrador DEVE recusar a série (nunca inventar Φ).
        match sample_machine(&plan, || false) {
            Ok(grid) => {
                assert!(grid.n_samples() >= 8);
                assert!(grid.n_vars() >= 2);
                assert_eq!(grid.n_vars(), grid.channels.len());
                assert!(grid.values.iter().all(|r| r.len() == grid.n_vars()));
                assert!(grid.values.iter().flatten().all(|v| v.is_finite()));
                assert!(grid.interval_ms >= MIN_INTERVAL_MS);
                let stats = channel_stats(&grid);
                assert_eq!(stats.len(), grid.n_vars());
                assert!(stats.iter().all(|s| s.std >= 0.0));
            }
            Err(err) => {
                assert!(
                    err.contains("degenerada")
                        || err.contains("insuficiente")
                        || err.contains("/proc/stat"),
                    "motivo inesperado: {err}"
                );
            }
        }
    }

    #[test]
    fn channel_stats_match_hand_computed_values() {
        let grid = SeriesGrid {
            channels: vec!["a".into(), "b".into()],
            values: vec![vec![1.0, 10.0], vec![3.0, 20.0], vec![5.0, 30.0]],
            interval_ms: 10,
            dropped: Vec::new(),
            cores: 2,
        };
        let stats = channel_stats(&grid);
        assert!((stats[0].mean - 3.0).abs() < 1e-12);
        assert!((stats[0].min - 1.0).abs() < 1e-12);
        assert!((stats[0].max - 5.0).abs() < 1e-12);
        assert!((stats[0].std - (8.0f64 / 3.0).sqrt()).abs() < 1e-12);
        assert!((stats[1].mean - 20.0).abs() < 1e-12);
    }

    #[test]
    fn short_window_is_rejected() {
        let plan = SamplePlan {
            dim: 2,
            samples: 4,
            interval_ms: 5,
        };
        assert!(sample_machine(&plan, || false).is_err());
    }
}
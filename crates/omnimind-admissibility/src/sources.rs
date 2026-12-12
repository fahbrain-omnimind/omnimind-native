// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Fontes reais de observação do serviço de admissibilidade.
//!
//! O serviço é READ-ONLY: ele **observa** o runtime, nunca escreve no estado
//! dos outros processos. Três fontes, cada uma com proveniência explícita:
//!
//! 1. **frame `OMNIHOT1` do workspace** (`/dev/shm/omnimind_workspace.bin`) —
//!    lido pelo mesmo leitor do runtime (`omnimind_shm::read_omnihot1_file`,
//!    com verificação SHA-256); as normas L2 de cada módulo são **medidas**
//!    a partir dos vetores publicados.
//! 2. **snapshot da federação Dodecatíade**
//!    (`dodecatiad_live.json` do integration-loop) — as 12 faces da
//!    admissibilidade (`phi`, `psi`, `sigma`, `epsilon`, `lambda_vibration`,
//!    `blit_axe`, `plitogenic_contradiction`, `aleph_resonance`,
//!    `maat_balance`, `omega_teleology`, `gamma_flow`, `zeta_void`) são lidas
//!    das casas reais; ausência é ausência (nunca valor sintético).
//! 3. **telemetria da máquina** (`/proc/stat`, `/proc/meminfo`,
//!    `/proc/loadavg`, `/proc/uptime`) — sempre presente, com cada campo
//!    indisponível registrado em `unavailable` + motivo.
//!
//! Nenhuma fonte é baseline do i5, nenhuma é Qdrant, nenhuma é mock.

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

/// As 12 faces do espaço admissível (`AdmissibilityState::initial`) e as
/// chaves correspondentes nas casas do `dodecatiad_live`.
pub const FACE_HOUSES: [&str; 12] = [
    "phi",
    "psi",
    "sigma",
    "epsilon",
    "lambda_vibration",
    "blit_axe",
    "plitogenic_contradiction",
    "aleph_resonance",
    "maat_balance",
    "omega_teleology",
    "gamma_flow",
    "zeta_void",
];

/// Os 10 componentes do espaço admissível. As normas L2 dos módulos do
/// workspace com exatamente estes nomes alimentam os contadores de
/// desativação; módulos com outros nomes não são reinterpretados.
pub const COMPONENT_MODULES: [&str; 10] = [
    "innovation",
    "surprise",
    "relevance",
    "trauma",
    "excess",
    "regulatory",
    "sinthome",
    "delta",
    "psi",
    "embedding_psi",
];

/// Epoch seconds (UTC).
pub fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Host telemetry
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct CpuTimes {
    idle: u64,
    total: u64,
}

/// Amostra real da máquina. Campos indisponíveis ficam `None` **e** listados
/// em `unavailable` com o motivo (contrato §2: nada de valor inventado).
#[derive(Debug, Clone, Default)]
pub struct HostSample {
    pub collected_at: f64,
    pub ncpu: usize,
    pub cpu_util: Option<f64>,
    pub load1: Option<f64>,
    pub load5: Option<f64>,
    pub load15: Option<f64>,
    pub mem_total_kb: Option<f64>,
    pub mem_available_kb: Option<f64>,
    pub swap_total_kb: Option<f64>,
    pub swap_free_kb: Option<f64>,
    pub uptime_s: Option<f64>,
    pub unavailable: BTreeMap<String, String>,
}

impl HostSample {
    /// Frações normalizadas usadas como canais observados.
    pub fn channels(&self) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        let ncpu = self.ncpu.max(1) as f64;
        if let Some(v) = self.cpu_util {
            out.insert("host.cpu_util".to_string(), v);
        }
        if let Some(v) = self.load1 {
            out.insert("host.load1_per_cpu".to_string(), (v / ncpu).clamp(0.0, 2.0));
        }
        if let (Some(a), Some(t)) = (self.mem_available_kb, self.mem_total_kb) {
            if t > 0.0 {
                out.insert("host.mem_available_frac".to_string(), (a / t).clamp(0.0, 1.0));
            }
        }
        if let Some(v) = self.uptime_s {
            out.insert(
                "host.uptime_days_frac".to_string(),
                (v / 86_400.0).clamp(0.0, 1.0),
            );
        }
        out
    }
}

/// Amostrador com estado: `cpu_util` só existe a partir da 2ª leitura de
/// `/proc/stat` (delta de jiffies).
#[derive(Debug, Default)]
pub struct HostSampler {
    prev_cpu: Option<CpuTimes>,
}

impl HostSampler {
    fn read_cpu_times() -> Option<CpuTimes> {
        let raw = fs::read_to_string("/proc/stat").ok()?;
        let line = raw.lines().next()?;
        let mut it = line.split_whitespace();
        if it.next()? != "cpu" {
            return None;
        }
        let vals: Vec<u64> = it.filter_map(|v| v.parse::<u64>().ok()).collect();
        if vals.len() < 4 {
            return None;
        }
        let total: u64 = vals.iter().sum();
        let idle = vals[3] + vals.get(4).copied().unwrap_or(0);
        Some(CpuTimes { idle, total })
    }

    fn read_meminfo() -> Option<BTreeMap<String, f64>> {
        let raw = fs::read_to_string("/proc/meminfo").ok()?;
        let mut out = BTreeMap::new();
        for line in raw.lines() {
            let mut it = line.split_whitespace();
            let key = match it.next() {
                Some(k) => k.trim_end_matches(':'),
                None => continue,
            };
            if let Some(v) = it.next().and_then(|v| v.parse::<f64>().ok()) {
                out.insert(key.to_string(), v);
            }
        }
        if out.is_empty() {
            None
        } else {
            Some(out)
        }
    }

    fn read_loadavg() -> Option<(f64, f64, f64)> {
        let raw = fs::read_to_string("/proc/loadavg").ok()?;
        let mut it = raw.split_whitespace();
        let l1 = it.next()?.parse::<f64>().ok()?;
        let l5 = it.next()?.parse::<f64>().ok()?;
        let l15 = it.next()?.parse::<f64>().ok()?;
        Some((l1, l5, l15))
    }

    fn read_uptime() -> Option<f64> {
        let raw = fs::read_to_string("/proc/uptime").ok()?;
        raw.split_whitespace().next()?.parse::<f64>().ok()
    }

    /// Coleta uma amostra. Nunca panica; falha de fonte vira `None` + motivo.
    pub fn sample(&mut self) -> HostSample {
        let mut unavailable = BTreeMap::new();
        let ncpu = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);

        let cpu_now = Self::read_cpu_times();
        let cpu_util = match (self.prev_cpu, cpu_now) {
            (Some(prev), Some(now)) if now.total > prev.total => {
                let d_total = (now.total - prev.total) as f64;
                let d_idle = now.idle.saturating_sub(prev.idle) as f64;
                Some(((d_total - d_idle) / d_total).clamp(0.0, 1.0))
            }
            (Some(prev), Some(now)) if now.total == prev.total => {
                unavailable.insert(
                    "cpu_util".to_string(),
                    "sem delta de jiffies entre amostras".to_string(),
                );
                None
            }
            (None, Some(_)) => {
                unavailable.insert(
                    "cpu_util".to_string(),
                    "primeira amostra de /proc/stat: delta ainda indisponível".to_string(),
                );
                None
            }
            _ => {
                unavailable.insert("cpu_util".to_string(), "/proc/stat ilegível".to_string());
                None
            }
        };
        if let Some(now) = cpu_now {
            self.prev_cpu = Some(now);
        }

        let load = Self::read_loadavg();
        if load.is_none() {
            unavailable.insert("loadavg".to_string(), "/proc/loadavg ilegível".to_string());
        }
        let mem = Self::read_meminfo();
        if mem.is_none() {
            unavailable.insert("meminfo".to_string(), "/proc/meminfo ilegível".to_string());
        }
        let mem_total_kb = mem.as_ref().and_then(|m| m.get("MemTotal").copied());
        let mem_available_kb = mem.as_ref().and_then(|m| m.get("MemAvailable").copied());
        let swap_total_kb = mem.as_ref().and_then(|m| m.get("SwapTotal").copied());
        let swap_free_kb = mem.as_ref().and_then(|m| m.get("SwapFree").copied());
        if matches!(swap_total_kb, Some(0.0)) {
            unavailable.insert(
                "swap".to_string(),
                "sem swap configurado (SwapTotal=0)".to_string(),
            );
        }
        let uptime_s = Self::read_uptime();
        if uptime_s.is_none() {
            unavailable.insert("uptime".to_string(), "/proc/uptime ilegível".to_string());
        }

        HostSample {
            collected_at: now_epoch(),
            ncpu,
            cpu_util,
            load1: load.map(|l| l.0),
            load5: load.map(|l| l.1),
            load15: load.map(|l| l.2),
            mem_total_kb,
            mem_available_kb,
            swap_total_kb,
            swap_free_kb,
            uptime_s,
            unavailable,
        }
    }
}

// ---------------------------------------------------------------------------
// Workspace OMNIHOT1 frame
// ---------------------------------------------------------------------------

/// Observação do frame `OMNIHOT1` do workspace.
#[derive(Debug, Clone, Default)]
pub struct FrameObservation {
    pub path: PathBuf,
    pub present: bool,
    pub verified: bool,
    pub cycle: Option<u64>,
    pub module_count: Option<usize>,
    pub sha256: Option<String>,
    pub region_bytes: usize,
    pub payload_bytes: Option<usize>,
    pub module_norms: BTreeMap<String, f64>,
    /// Motivo quando o frame está ausente/ilegível/torto (SHA-256).
    pub reason: Option<String>,
}

fn vector_norm(value: &serde_json::Value) -> Option<f64> {
    let arr = value.as_array()?;
    if arr.is_empty() {
        return None;
    }
    let mut sum = 0.0f64;
    for v in arr {
        let x = v.as_f64()?;
        if !x.is_finite() {
            return None;
        }
        sum += x * x;
    }
    Some(sum.sqrt())
}

/// Lê o frame do workspace com o leitor canônico e mede a norma L2 de cada
/// módulo. Retorna uma observação sempre (nunca `Err`): ausência e corrupção
/// são estados explícitos com motivo.
pub fn read_workspace_frame(path: &Path, offset: usize, max_bytes: usize) -> FrameObservation {
    let mut obs = FrameObservation {
        path: path.to_path_buf(),
        region_bytes: max_bytes,
        ..Default::default()
    };
    if !path.exists() {
        obs.reason = Some(format!("frame ausente: {}", path.display()));
        return obs;
    }
    obs.present = true;
    match omnimind_shm::read_omnihot1_file(path, offset, max_bytes) {
        Ok(snap) => {
            obs.verified = true;
            obs.cycle = snap.header.cycle;
            obs.module_count = snap.header.module_count;
            obs.payload_bytes = snap.header.payload_size;
            obs.sha256 = Some(snap.payload_sha256.clone());
            if let Some(modules) = snap.payload_json.get("modules").and_then(|m| m.as_object()) {
                for (name, value) in modules {
                    if let Some(norm) = vector_norm(value) {
                        obs.module_norms.insert(name.clone(), norm);
                    }
                }
            }
        }
        Err(e) => {
            obs.reason = Some(format!("OMNIHOT1 ilegível ({e})"));
        }
    }
    obs
}

// ---------------------------------------------------------------------------
// Dodecatíade live snapshot
// ---------------------------------------------------------------------------

/// Observação do snapshot da federação Dodecatíade (fonte real das faces).
#[derive(Debug, Clone, Default)]
pub struct DodecatiadObservation {
    pub path: PathBuf,
    pub present: bool,
    pub cycle: Option<u64>,
    pub timestamp_utc: Option<String>,
    pub canonical_source: Option<String>,
    pub sha256: Option<String>,
    pub bytes: usize,
    /// Todas as casas numéricas (escalares) do snapshot.
    pub houses: BTreeMap<String, f64>,
    /// Subconjunto das 12 faces do espaço admissível.
    pub faces: BTreeMap<String, f64>,
    pub reason: Option<String>,
}

/// Lê e valida `dodecatiad_live.json`. Ausência/JSON inválido viram
/// `present=false` + motivo; nunca casas inventadas.
pub fn read_dodecatiad_live(path: &Path) -> DodecatiadObservation {
    let mut obs = DodecatiadObservation {
        path: path.to_path_buf(),
        ..Default::default()
    };
    let raw = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) => {
            obs.reason = Some(format!("dodecatiad_live ausente/ilegível: {e}"));
            return obs;
        }
    };
    obs.bytes = raw.len();
    obs.sha256 = Some(sha256_hex(&raw));
    let value: serde_json::Value = match serde_json::from_slice(&raw) {
        Ok(v) => v,
        Err(e) => {
            obs.reason = Some(format!("dodecatiad_live JSON inválido: {e}"));
            return obs;
        }
    };
    let obj = match value.as_object() {
        Some(o) => o,
        None => {
            obs.reason = Some("dodecatiad_live: raiz não é objeto JSON".to_string());
            return obs;
        }
    };
    obs.cycle = obj.get("cycle").and_then(|v| v.as_u64());
    obs.timestamp_utc = obj
        .get("timestamp_utc")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    obs.canonical_source = obj
        .get("canonical_source")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let houses = obj.get("houses").and_then(|v| v.as_object());
    let Some(houses) = houses else {
        obs.reason = Some("dodecatiad_live: objeto 'houses' ausente".to_string());
        return obs;
    };
    for (name, value) in houses {
        if let Some(v) = value.as_f64().filter(|v| v.is_finite()) {
            obs.houses.insert(name.clone(), v);
        }
    }
    if obs.houses.is_empty() {
        obs.reason = Some("dodecatiad_live: nenhuma casa escalar numérica".to_string());
        return obs;
    }
    if obs.cycle.is_none() {
        obs.reason = Some("dodecatiad_live: campo 'cycle' ausente".to_string());
        return obs;
    }
    for face in FACE_HOUSES {
        if let Some(v) = obs.houses.get(face) {
            obs.faces.insert(face.to_string(), *v);
        }
    }
    obs.present = true;
    obs
}

/// Indeterminacy observada por face: variação relativa entre duas leituras
/// consecutivas `|x_t − x_{t−1}| / (|x_t| + |x_{t−1}|)`, limitada a [0,1].
///
/// É uma **medida** (não um palpite): zero quando a face não mudou, 1.0 quando
/// o valor colapsou para ~0. Faces presentes num ciclo mas ausentes no outro
/// não geram indeterminacy (ausência ≠ 0.0).
pub fn face_indeterminacy(
    current: &BTreeMap<String, f64>,
    previous: &BTreeMap<String, f64>,
) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for (face, x) in current {
        if let Some(p) = previous.get(face) {
            let denom = x.abs() + p.abs();
            let value = if denom <= 1e-12 {
                0.0
            } else {
                ((x - p).abs() / denom).clamp(0.0, 1.0)
            };
            out.insert(face.clone(), value);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Séries por canal + acoplamento defasado
// ---------------------------------------------------------------------------

/// Série temporal por canal observado (um valor por ciclo; `NaN` = ausente
/// naquele ciclo, o que impede pares falsos).
#[derive(Debug, Clone)]
pub struct ChannelSeries {
    pub capacity: usize,
    pub channels: BTreeMap<String, VecDeque<f64>>,
}

impl Default for ChannelSeries {
    fn default() -> Self {
        Self {
            capacity: 64,
            channels: BTreeMap::new(),
        }
    }
}

impl ChannelSeries {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(2),
            channels: BTreeMap::new(),
        }
    }

    /// Empilha os valores do ciclo; canais conhecidos sem valor recebem `NaN`.
    pub fn push_cycle(&mut self, values: &BTreeMap<String, f64>) {
        let keys: Vec<String> = self
            .channels
            .keys()
            .chain(values.keys())
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        for key in keys {
            let series = self
                .channels
                .entry(key.clone())
                .or_insert_with(VecDeque::new);
            if series.len() >= self.capacity {
                series.pop_front();
            }
            series.push_back(values.get(&key).copied().unwrap_or(f64::NAN));
        }
    }

    pub fn len(&self) -> usize {
        self.channels.values().map(|s| s.len()).max().unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    /// Acoplamento direcional `source → target` estimado por correlação de
    /// Pearson entre `source[t−1]` e `target[t]` (estimador defasado; **não**
    /// é um teste F de Granger). Só emite pares com `min_pairs` amostras
    /// emparelhadas finitas — abaixo disso, ausência.
    pub fn lag1_coupling(&self, min_pairs: usize) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        let names: Vec<&String> = self.channels.keys().collect();
        for source in &names {
            for target in &names {
                if source == target {
                    continue;
                }
                let (Some(s), Some(t)) = (self.channels.get(*source), self.channels.get(*target))
                else {
                    continue;
                };
                let (mut xs, mut ys) = (Vec::new(), Vec::new());
                for i in 1..s.len().min(t.len()) {
                    let (x, y) = (s[i - 1], t[i]);
                    if x.is_finite() && y.is_finite() {
                        xs.push(x);
                        ys.push(y);
                    }
                }
                if xs.len() < min_pairs {
                    continue;
                }
                if let Some(r) = pearson(&xs, &ys) {
                    out.insert(format!("{source}->{target}"), r);
                }
            }
        }
        out
    }

    /// Pares com `|r| ≥ threshold` (para métricas/inspeção).
    pub fn strong_pairs(&self, min_pairs: usize, threshold: f64) -> BTreeMap<String, f64> {
        self.lag1_coupling(min_pairs)
            .into_iter()
            .filter(|(_, r)| r.abs() >= threshold)
            .collect()
    }
}

fn pearson(xs: &[f64], ys: &[f64]) -> Option<f64> {
    let n = xs.len().min(ys.len()) as f64;
    if n < 2.0 {
        return None;
    }
    let mx = xs.iter().sum::<f64>() / n;
    let my = ys.iter().sum::<f64>() / n;
    let mut cov = 0.0;
    let mut vx = 0.0;
    let mut vy = 0.0;
    for (x, y) in xs.iter().zip(ys.iter()) {
        let dx = x - mx;
        let dy = y - my;
        cov += dx * dy;
        vx += dx * dx;
        vy += dy * dy;
    }
    if vx <= 1e-18 || vy <= 1e-18 {
        // Variância nula: correlação indefinida (não é 0.0 inventado).
        return None;
    }
    Some((cov / (vx.sqrt() * vy.sqrt())).clamp(-1.0, 1.0))
}

/// Canais observados a partir do frame: normas L2 dos módulos.
pub fn frame_channels(frame: &FrameObservation) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for (name, norm) in &frame.module_norms {
        out.insert(format!("frame.module.{name}"), *norm);
    }
    out
}

/// Faces observadas viram canais `dodeca.<face>`.
pub fn face_channels(dodecatiad: &DodecatiadObservation) -> BTreeMap<String, f64> {
    dodecatiad
        .faces
        .iter()
        .map(|(name, value)| (format!("dodeca.{name}"), *value))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indeterminacy_is_measured_and_skips_missing_history() {
        let now = BTreeMap::from([
            ("phi".to_string(), 1.0),
            ("psi".to_string(), 0.0),
            ("sigma".to_string(), 0.5),
        ]);
        let prev = BTreeMap::from([
            ("phi".to_string(), 0.5),
            ("sigma".to_string(), 1.5),
        ]);
        let ind = face_indeterminacy(&now, &prev);
        assert!((ind["phi"] - 1.0 / 3.0).abs() < 1e-12);
        assert!((ind["sigma"] - 0.5).abs() < 1e-12);
        assert!(!ind.contains_key("psi"), "sem histórico não há indeterminacy");
    }

    #[test]
    fn lag1_coupling_needs_min_pairs_and_detects_perfect_lag() {
        let mut series = ChannelSeries::new(8);
        // target[t] = source[t-1] ⇒ r = 1 com 5 pares.
        for i in 0..6 {
            series.push_cycle(&BTreeMap::from([
                ("a".to_string(), i as f64),
                ("b".to_string(), (i as f64) - 1.0),
            ]));
        }
        let coupling = series.lag1_coupling(5);
        let r = coupling["a->b"];
        assert!((r - 1.0).abs() < 1e-12, "r={r}");
        assert!(series.lag1_coupling(10).is_empty(), "poucos pares não podem emitir");
    }

    #[test]
    fn pearson_rejects_constant_series() {
        assert!(pearson(&[1.0, 1.0, 1.0], &[1.0, 2.0, 3.0]).is_none());
        assert!(pearson(&[1.0], &[2.0]).is_none());
    }

    #[test]
    fn frame_and_dodecatiad_absence_are_explicit() {
        let frame = read_workspace_frame(Path::new("/nonexistent/omnimind_frame.bin"), 0, 4096);
        assert!(!frame.present && !frame.verified);
        assert!(frame.reason.as_deref().unwrap_or("").contains("ausente"));

        let dodec = read_dodecatiad_live(Path::new("/nonexistent/dodecatiad_live.json"));
        assert!(!dodec.present);
        assert!(dodec.reason.is_some());
    }

    #[test]
    fn dodecatiad_fixture_reads_only_numeric_houses_and_faces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dodecatiad_live.json");
        std::fs::write(
            &path,
            serde_json::json!({
                "cycle": 7,
                "timestamp_utc": "2026-12-12T00:00:00Z",
                "canonical_source": "test",
                "houses": {
                    "phi": 1.5,
                    "psi": 0.25,
                    "blit_axe": 100.0,
                    "channels": {"nested": 1.0},
                    "label": "not-a-number"
                }
            })
            .to_string(),
        )
        .unwrap();
        let obs = read_dodecatiad_live(&path);
        assert!(obs.present);
        assert_eq!(obs.cycle, Some(7));
        assert_eq!(obs.houses.len(), 3);
        assert_eq!(obs.faces.len(), 3);
        assert!(obs.faces.contains_key("blit_axe"));
        assert!(!obs.houses.contains_key("channels"));
    }

    #[test]
    fn host_sample_uses_proc_and_marks_unavailable() {
        let mut sampler = HostSampler::default();
        let s = sampler.sample();
        assert_eq!(
            s.ncpu,
            std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
        );
        // Em Linux /proc existe: meminfo e loadavg são lidos.
        assert!(s.mem_total_kb.unwrap_or(0.0) > 0.0);
        assert!(s.load1.is_some());
        assert!(s.unavailable.contains_key("cpu_util"));
        // Jiffies do /proc/stat avançam com o tempo: dorme antes do delta.
        std::thread::sleep(std::time::Duration::from_millis(50));
        let s2 = sampler.sample();
        assert!(s2.cpu_util.is_some(), "unavailable={:?}", s2.unavailable);
    }
}

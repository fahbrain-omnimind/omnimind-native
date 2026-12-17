use nalgebra::DMatrix;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    Ajuda,
    Neutro,
    Atrapalha,
}

impl Default for Verdict {
    fn default() -> Self {
        Verdict::Neutro
    }
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Verdict::Ajuda => write!(f, "ajuda"),
            Verdict::Neutro => write!(f, "neutro"),
            Verdict::Atrapalha => write!(f, "atrapalha"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Telemetry {
    pub chi_eff_mean: f64,
    pub pr_traj: f64,
    pub svd_entropy_mean: f64,
    pub ipr_mean: f64,
    pub unique_ratio: f64,
    pub contract_drift: f64,
    pub kuramoto_r_music: f64,
    pub beta_1f: f64,
    pub centroid_hz: f64,
    pub rms: f64,
}

impl Default for Telemetry {
    fn default() -> Self {
        Self {
            chi_eff_mean: 1.0,
            pr_traj: 1.0,
            svd_entropy_mean: 1.0,
            ipr_mean: 1.0,
            unique_ratio: 1.0,
            contract_drift: 0.0,
            kuramoto_r_music: 0.5,
            beta_1f: 1.0,
            centroid_hz: 1000.0,
            rms: 0.01,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Feedback {
    pub verdict: Verdict,
    pub resonance_score: f64,
    pub reason: String,
    pub delta_attn_entropy: f64,
    pub delta_chi_eff: f64,
    pub delta_pr_traj: f64,
    pub delta_contract_drift: f64,
    pub delta_unique_ratio: f64,
    pub art_vigilance_flag: bool,
}

impl Default for Feedback {
    fn default() -> Self {
        Self {
            verdict: Verdict::Neutro,
            resonance_score: 0.0,
            reason: String::new(),
            delta_attn_entropy: 0.0,
            delta_chi_eff: 0.0,
            delta_pr_traj: 0.0,
            delta_contract_drift: 0.0,
            delta_unique_ratio: 0.0,
            art_vigilance_flag: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MelFilterBank {
    pub filters: Vec<Vec<f32>>,
    pub sample_rate: u32,
    pub n_fft: usize,
    pub n_mels: usize,
}

impl MelFilterBank {
    pub fn to_dmatrix(&self) -> DMatrix<f32> {
        let nrows = self.filters.len();
        let ncols = if nrows > 0 { self.filters[0].len() } else { 0 };
        let mut m = DMatrix::zeros(nrows, ncols);
        for (i, row) in self.filters.iter().enumerate() {
            for (j, &val) in row.iter().enumerate() {
                m[(i, j)] = val;
            }
        }
        m
    }
    
    pub fn from_dmatrix(m: &DMatrix<f32>, sample_rate: u32, n_fft: usize, n_mels: usize) -> Self {
        let mut filters = Vec::with_capacity(m.nrows());
        for i in 0..m.nrows() {
            let mut row = Vec::with_capacity(m.ncols());
            for j in 0..m.ncols() {
                row.push(m[(i, j)]);
            }
            filters.push(row);
        }
        Self {
            filters,
            sample_rate,
            n_fft,
            n_mels,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum BandMask {
    Audio { lo_hz: f32, hi_hz: f32, frac: f32 },
    SampleAll,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Beta1fConfig {
    pub lo_hz: f32,
    pub hi_hz: f32,
    pub min_bins: usize,
    pub frame_rate: f32,
}

impl Beta1fConfig {
    pub fn audio(sample_rate: u32, hop_length: usize) -> Self {
        let frame_rate = sample_rate as f32 / hop_length as f32;
        Self {
            lo_hz: 0.5,
            hi_hz: (20.0_f32).min(0.45 * frame_rate),
            min_bins: 5,
            frame_rate,
        }
    }

    pub fn sample_all(sample_rate: u32, hop_length: usize) -> Self {
        let frame_rate = sample_rate as f32 / hop_length as f32;
        let nyquist = frame_rate / 2.0;
        Self {
            lo_hz: 1.0,
            hi_hz: nyquist,
            min_bins: 1,
            frame_rate,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtVigilanceConfig {
    pub rho: f64,
    pub degenerate_flag: bool,
}

impl Default for ArtVigilanceConfig {
    fn default() -> Self {
        Self {
            rho: 0.45,
            degenerate_flag: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct F3ControllerConfig {
    pub alpha: f64,
    pub base_alpha: f64,
}

impl Default for F3ControllerConfig {
    fn default() -> Self {
        Self {
            alpha: 0.008,
            base_alpha: 0.008,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct F3ControllerState {
    pub alpha: f64,
    pub base_alpha: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParityResult {
    pub metric_name: String,
    pub rust_value: String,
    pub py_value: String,
    pub abs_diff: f64,
    pub rel_diff: f64,
    pub tol: f64,
    pub pass: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParityConfig {
    pub default_tolerance: f64,
}

impl Default for ParityConfig {
    fn default() -> Self {
        Self {
            default_tolerance: 1e-4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedactionConfig {
    pub private_path_prefixes: Vec<String>,
    pub private_field_names: Vec<String>,
}

impl Default for RedactionConfig {
    fn default() -> Self {
        Self {
            private_path_prefixes: vec![
                "/content/".to_string(),
                "/home/".to_string(),
                "/tmp/omni".to_string(),
                "/root/.local/".to_string(),
            ],
            private_field_names: vec![
                "path".to_string(),
                "_path".to_string(),
                "track_path".to_string(),
                "session_id".to_string(),
                "corpus_name".to_string(),
                "file_path".to_string(),
                "dir_path".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamState {
    pub schema_version: u32,
    pub kind: String,
    pub stream_id: String,
    pub track_id: String,
    pub active: bool,
    pub regime: String,
    pub alpha: f64,
    pub base_alpha: f64,
    pub target_layers: Vec<usize>,
    pub phase_delay_t: f64,
    pub art_vigilance_rho: f64,
    pub art_vigilance_flag: bool,
    pub proj_mode: String,
    pub proj_sha256: String,
    pub frame_idx: usize,
    pub n_frames: usize,
    pub centroid_hz: f64,
    pub kuramoto_r_music: f64,
    pub beta_1f: f64,
    pub rms: f64,
    pub last_feedback: Feedback,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteeringRequest {
    pub stream_id: String,
    pub layer_idx: usize,
    pub frame_idx: usize,
    pub hidden_dim: usize,
    pub n_layers: usize,
    pub alpha: f64,
    pub direction: Vec<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymbiosisCycle {
    pub schema_version: u32,
    pub kind: String,
    pub ts_utc: String,
    pub producer: String,
    pub spike_rate: f64,
    pub habituated: bool,
    pub sensitized: bool,
    pub pause_code: f64,
    pub topology: String,
    pub n_qubits: usize,
    pub bond_dim_max: usize,
    pub entanglement_entropy: f64,
    pub ground_energy: f64,
    pub neuromodulation_nm: f64,
    pub glial_layer_before: Option<String>,
    pub glial_layer_after: Option<String>,
    pub vagus_sedative: Option<String>,
    pub latency_ms: f64,
    pub payload: HashMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OracleResult {
    pub d: f64,
    pub shots: usize,
    pub p00: f64,
    pub entropy: f64,
    pub provenance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParityRun {
    pub run_id: String,
    pub mode: String,
    pub fixture: String,
    pub rust_value: serde_json::Value,
    pub py_value: serde_json::Value,
    pub abs_diff: f64,
    pub rel_diff: f64,
    pub tol: f64,
    pub pass: bool,
    pub rust_version: String,
    pub quimb_version: String,
    pub schema_version: u32,
}
// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Vetor interno `z_464` da malha, publicado por ciclo.
//!
//! O crate sempre compôs `z_t` (464 = 368 clínicos + 96 regulatórios) a cada
//! ciclo, mas persistia apenas agregados (`mesh_cycles`/`metrics.json`). Este
//! módulo torna o **próprio vetor** um artefato de runtime:
//!
//! - JSON atômico `<state_dir>/mesh_z_464.json` (`VECTOR_FILE`), com ciclo,
//!   ts, identidade da máquina, 464 valores, normas por bloco, contratos e
//!   `sha256` do vetor/payload/blocos;
//! - linha em `mesh_vectors` (SQLite) com `vector_json` + `sha256`;
//! - coluna `vector` (`fixed_size_list<f64, 464>`) na partição Parquet;
//! - bloco `domain.vector` no `metrics.json`.
//!
//! ## Identidades SHA-256 (compatíveis com o consumidor do workspace)
//!
//! | campo | bytes hasheados |
//! |---|---|
//! | `sha256.vector` | `"omnimind-mesh-464d/vector/v1\0"` + 464×f64 LE |
//! | `sha256.payload` | `"omnimind-mesh-464d/payload/v1\0"` + cycle (u64 LE) + 464×f64 LE |
//! | `sha256.blocks` | `"omnimind-mesh-blocks/v1\0"` + JSON canônico das 15 normas |
//!
//! Os dois primeiros prefixos são exatamente os do
//! `omnimind-workspace-core` (`mesh_vector_sha256`/`mesh_payload_sha256`):
//! o `sha256` que o workspace recalcula a partir do artefato tem de bater
//! byte a byte com o publicado aqui — é a auditoria cruzada do contrato.
//!
//! O vetor é sempre o `z_t` composto por `StructuredState::compose(alpha)`
//! sobre o estado que o ciclo realmente evoluiu (telemetria da máquina). Nada
//! é amostrado de distribuição, baseline ou banco externo.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::algebra;
use crate::loss::LossReport;
use crate::mesh::MeshMetrics;
use crate::structure::BlockContracts;

/// Dimensão do vetor clínico+regulatório.
pub const VECTOR_DIM: usize = 464;
/// Dimensão clínica (9 blocos).
pub const CLINICAL_DIM: usize = 368;
/// Dimensão regulatória (6 blocos).
pub const REGULATORY_DIM: usize = 96;
/// Número de blocos canônicos.
pub const BLOCK_COUNT: usize = 15;

/// Nome do artefato publicado no `state_dir` da malha.
pub const VECTOR_FILE: &str = "mesh_z_464.json";
/// Schema do documento do artefato.
pub const VECTOR_SCHEMA: &str = "omnimind-mesh-vector/v1";

/// Prefixo de domínio do SHA-256 do vetor (idêntico ao do workspace).
pub const HASH_DOMAIN_VECTOR: &[u8] = b"omnimind-mesh-464d/vector/v1\0";
/// Prefixo de domínio do SHA-256 de `cycle + vetor` (idêntico ao do workspace).
pub const HASH_DOMAIN_PAYLOAD: &[u8] = b"omnimind-mesh-464d/payload/v1\0";
/// Prefixo de domínio do SHA-256 das normas por bloco.
pub const HASH_DOMAIN_BLOCKS: &[u8] = b"omnimind-mesh-blocks/v1\0";

/// Env var que sobrepõe a identidade local da máquina.
pub const MACHINE_ID_ENV: &str = "OMNI_MACHINE_ID";

/// Caminho do artefato num state dir.
pub fn vector_path(state_dir: &Path) -> PathBuf {
    state_dir.join(VECTOR_FILE)
}

// ---------------------------------------------------------------------------
// SHA-256
// ---------------------------------------------------------------------------

/// Hex minúsculo de um SHA-256.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// `sha256.vector`: identifica o vetor independentemente do ciclo.
pub fn sha256_vector(v: &[f64]) -> String {
    let mut h = Sha256::new();
    h.update(HASH_DOMAIN_VECTOR);
    for x in v {
        h.update(x.to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// `sha256.payload`: amarra `cycle` + vetor.
pub fn sha256_payload(cycle: u64, v: &[f64]) -> String {
    let mut h = Sha256::new();
    h.update(HASH_DOMAIN_PAYLOAD);
    h.update(cycle.to_le_bytes());
    for x in v {
        h.update(x.to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// `sha256.blocks`: amarra as 15 normas publicadas (JSON canônico ordenado).
pub fn sha256_blocks(blocks: &BTreeMap<String, f64>) -> String {
    let canonical = serde_json::to_string(blocks).unwrap_or_else(|_| "{}".to_string());
    let mut h = Sha256::new();
    h.update(HASH_DOMAIN_BLOCKS);
    h.update(canonical.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// Identidade da máquina
// ---------------------------------------------------------------------------

/// Identidade estável da máquina do runtime (nunca o hostname do container).
///
/// Mesma base e mesma formatação do `local_machine_identity` do
/// `omnimind-workspace-core` (DMI + CPU + kernel + RAM), de modo que o
/// `machine_id` do artefato coincide com o que o workspace publica — a
/// auditoria cruzada não depende de configuração.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineId {
    /// `omnimind-machine-v1:<32 hex>` ou o valor de `OMNI_MACHINE_ID`.
    pub id: String,
    /// `env` | `local_stable_dmi` | `unavailable`.
    pub source: String,
    /// Componentes que entraram no hash local (vazio quando vem de env).
    pub basis: Vec<String>,
    /// Hostname do container — diagnóstico, nunca identidade.
    pub container_hostname: Option<String>,
}

fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn cpu_model() -> Option<String> {
    let raw = fs::read_to_string("/proc/cpuinfo").ok()?;
    raw.lines()
        .find(|l| l.to_ascii_lowercase().starts_with("model name"))
        .and_then(|l| l.split(':').nth(1))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn mem_total_mib() -> Option<u64> {
    let raw = fs::read_to_string("/proc/meminfo").ok()?;
    let kb: u64 = raw
        .lines()
        .find(|l| l.starts_with("MemTotal:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    Some(kb / 1024)
}

fn read_hostname() -> Option<String> {
    read_trimmed("/proc/sys/kernel/hostname")
}

/// Resolve a identidade da máquina (`OMNI_MACHINE_ID` quando definido).
pub fn machine_identity() -> MachineId {
    if let Some(id) = std::env::var(MACHINE_ID_ENV)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    {
        return MachineId {
            id,
            source: "env".to_string(),
            basis: Vec::new(),
            container_hostname: read_hostname(),
        };
    }
    let mut basis: Vec<String> = Vec::new();
    for (tag, path) in [
        ("dmi.sys_vendor", "/sys/devices/virtual/dmi/id/sys_vendor"),
        ("dmi.product_name", "/sys/devices/virtual/dmi/id/product_name"),
        (
            "dmi.product_version",
            "/sys/devices/virtual/dmi/id/product_version",
        ),
        ("dmi.product_uuid", "/sys/devices/virtual/dmi/id/product_uuid"),
        ("dmi.board_name", "/sys/devices/virtual/dmi/id/board_name"),
    ] {
        if let Some(v) = read_trimmed(path) {
            basis.push(format!("{tag}={v}"));
        }
    }
    if let Some(model) = cpu_model() {
        basis.push(format!("cpu.model={model}"));
    }
    basis.push(format!(
        "cpu.count={}",
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0)
    ));
    if let Some(kernel) = read_trimmed("/proc/sys/kernel/osrelease") {
        basis.push(format!("kernel={kernel}"));
    }
    if let Some(mib) = mem_total_mib() {
        basis.push(format!("mem_total_mib={mib}"));
    }
    let has_hardware = basis
        .iter()
        .any(|b| b.starts_with("dmi.") || b.starts_with("cpu.model="));
    let id = if has_hardware {
        format!(
            "omnimind-machine-v1:{}",
            &sha256_hex(basis.join("|").as_bytes())[..32]
        )
    } else {
        "unavailable".to_string()
    };
    MachineId {
        id,
        source: if has_hardware {
            "local_stable_dmi".to_string()
        } else {
            "unavailable".to_string()
        },
        basis,
        container_hostname: read_hostname(),
    }
}

// ---------------------------------------------------------------------------
// Contratos publicados junto do vetor
// ---------------------------------------------------------------------------

/// Contratos algébricos medidos no ciclo (linear + por bloco).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VectorContracts {
    /// `max|N(N(s))−s|`.
    pub res_n2: f64,
    /// `max|N(R(s))−C(s)|`.
    pub res_rc: f64,
    /// `max|WᵀW−I|`.
    pub w_orth: f64,
    /// `‖R(s)‖/‖s‖`.
    pub norm_ratio: f64,
    /// `max|N²(bloco)−bloco|`.
    pub n2_dev: f64,
    /// `max|R²(bloco)−bloco|`.
    pub r2_dev: f64,
    /// `max|C(basal)−basal|`.
    pub c_fixed_point: f64,
    /// Lipschitz empírico de `C` (≤ 0.7).
    pub c_lipschitz: f64,
    /// Todos dentro da tolerância.
    pub ok: bool,
}

impl VectorContracts {
    /// Combina os contratos lineares (`MeshMetrics`) e os de bloco.
    pub fn from_metrics(linear: &MeshMetrics, blocks: &BlockContracts) -> Self {
        Self {
            res_n2: linear.res_n2,
            res_rc: linear.res_rc,
            w_orth: linear.w_orth,
            norm_ratio: linear.norm_ratio,
            n2_dev: blocks.max_n2,
            r2_dev: blocks.max_r2,
            c_fixed_point: blocks.max_c_fixed_point,
            c_lipschitz: blocks.max_c_lipschitz,
            ok: linear.contracts_ok() && blocks.ok(),
        }
    }

    /// Objeto JSON publicado.
    pub fn to_json(&self) -> Value {
        json!({
            "res_N2": self.res_n2,
            "res_RC": self.res_rc,
            "w_orth": self.w_orth,
            "norm_ratio": self.norm_ratio,
            "n2_dev": self.n2_dev,
            "r2_dev": self.r2_dev,
            "c_fixed_point": self.c_fixed_point,
            "c_lipschitz": self.c_lipschitz,
            "ok": self.ok,
        })
    }

    /// Lê o objeto JSON de volta (artefato/SQLite).
    pub fn from_json(v: &Value) -> Option<Self> {
        let f = |k: &str| v.get(k).and_then(Value::as_f64);
        Some(Self {
            res_n2: f("res_N2")?,
            res_rc: f("res_RC")?,
            w_orth: f("w_orth")?,
            norm_ratio: f("norm_ratio")?,
            n2_dev: f("n2_dev")?,
            r2_dev: f("r2_dev")?,
            c_fixed_point: f("c_fixed_point")?,
            c_lipschitz: f("c_lipschitz")?,
            ok: v.get("ok").and_then(Value::as_bool)?,
        })
    }
}

// ---------------------------------------------------------------------------
// Erros
// ---------------------------------------------------------------------------

/// Erros do artefato de vetor.
#[derive(Debug, thiserror::Error)]
pub enum VectorError {
    /// I/O.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// JSON.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    /// Documento inválido.
    #[error("vetor 464 inválido: {0}")]
    Invalid(String),
    /// Hash divergente.
    #[error("sha256 divergente: {0}")]
    HashMismatch(String),
}

// ---------------------------------------------------------------------------
// Payload publicado
// ---------------------------------------------------------------------------

/// `z_464` de um ciclo, com tudo que o artefato/DB/Parquet publicam.
#[derive(Debug, Clone)]
pub struct VectorPayload {
    /// Ciclo dentro do run (1-based, o mesmo de `mesh_cycles.cycle`).
    pub cycle: u32,
    /// `mesh_cycles.id` global (preenchido após o INSERT).
    pub cycle_id: Option<i64>,
    /// Run lógico do serviço.
    pub run_id: String,
    /// Epoch seconds do ciclo.
    pub ts: f64,
    /// `machine_id` (ver [`machine_identity`]).
    pub machine_id: String,
    /// `env` | `local_stable_dmi` | `unavailable`.
    pub machine_source: String,
    /// Operador INRC aplicado no ciclo.
    pub operator: String,
    /// Os 464 valores (`z_t` composto).
    pub vector: Vec<f64>,
    /// Norma L2 por bloco canônico (15 chaves, ordem do kilombo).
    pub block_norms: BTreeMap<String, f64>,
    /// Norma L2 dos 368 clínicos.
    pub clinical_norm: f64,
    /// Norma L2 dos 96 regulatórios.
    pub regulatory_norm: f64,
    /// Contratos medidos no ciclo.
    pub contracts: VectorContracts,
    /// Contrato de loss/falso self do ciclo (metadado do artefato).
    pub loss: LossReport,
    /// Caminho do artefato (intenção antes da escrita, confirmado depois).
    pub artifact_path: Option<PathBuf>,
    /// Epoch da publicação atômica do artefato.
    pub published_at: Option<f64>,
}

impl VectorPayload {
    /// Monta e valida o payload do ciclo.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        cycle: u32,
        run_id: &str,
        ts: f64,
        machine: &MachineId,
        operator: &str,
        vector: Vec<f64>,
        block_norms: BTreeMap<String, f64>,
        clinical_norm: f64,
        regulatory_norm: f64,
        contracts: VectorContracts,
        loss: LossReport,
        state_dir: &Path,
    ) -> Result<Self, VectorError> {
        let payload = Self {
            cycle,
            cycle_id: None,
            run_id: run_id.to_string(),
            ts,
            machine_id: machine.id.clone(),
            machine_source: machine.source.clone(),
            operator: operator.to_string(),
            vector,
            block_norms,
            clinical_norm,
            regulatory_norm,
            contracts,
            loss,
            artifact_path: Some(vector_path(state_dir)),
            published_at: None,
        };
        payload.validate()?;
        Ok(payload)
    }

    /// Invariantes que nunca podem ser relaxadas.
    pub fn validate(&self) -> Result<(), VectorError> {
        if self.vector.len() != VECTOR_DIM {
            return Err(VectorError::Invalid(format!(
                "{} valores (esperado {VECTOR_DIM})",
                self.vector.len()
            )));
        }
        if let Some((i, v)) = self
            .vector
            .iter()
            .enumerate()
            .find(|(_, v)| !v.is_finite())
        {
            return Err(VectorError::Invalid(format!(
                "índice {i} não finito ({v})"
            )));
        }
        if self.block_norms.len() != BLOCK_COUNT {
            return Err(VectorError::Invalid(format!(
                "{} normas de bloco (esperado {BLOCK_COUNT})",
                self.block_norms.len()
            )));
        }
        if let Some((name, v)) = self
            .block_norms
            .iter()
            .find(|(_, v)| !v.is_finite() || **v < 0.0)
        {
            return Err(VectorError::Invalid(format!(
                "norma do bloco {name} inválida ({v})"
            )));
        }
        if self.cycle == 0 {
            return Err(VectorError::Invalid("cycle 0 (1-based)".into()));
        }
        for (name, value) in [
            ("loss_normalized", self.loss.loss_normalized),
            ("loss_total", self.loss.loss_total),
            ("operational_confidence", self.loss.operational_confidence),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(VectorError::Invalid(format!(
                    "{name} fora de [0,1] ou não finito ({value})"
                )));
            }
        }
        if !self.loss.false_self.dominance.is_finite()
            || !(0.0..=crate::loss::DOMINANCE_CAP).contains(&self.loss.false_self.dominance)
        {
            return Err(VectorError::Invalid(format!(
                "false_self_dominance inválido ({})",
                self.loss.false_self.dominance
            )));
        }
        if !self.ts.is_finite() || self.ts <= 0.0 {
            return Err(VectorError::Invalid(format!("ts inválido ({})", self.ts)));
        }
        if self.machine_id.trim().is_empty() {
            return Err(VectorError::Invalid("machine_id vazio".into()));
        }
        Ok(())
    }

    /// `‖z‖` medida do próprio vetor.
    pub fn l2_norm(&self) -> f64 {
        algebra::norm(&self.vector)
    }

    /// `sha256.vector`.
    pub fn sha256_vector(&self) -> String {
        sha256_vector(&self.vector)
    }

    /// `sha256.payload`.
    pub fn sha256_payload(&self) -> String {
        sha256_payload(u64::from(self.cycle), &self.vector)
    }

    /// `sha256.blocks`.
    pub fn sha256_blocks(&self) -> String {
        sha256_blocks(&self.block_norms)
    }

    /// Imagem exata do vetor em hex (`f64::to_le_bytes`, 464×16 dígitos).
    ///
    /// `vector` no JSON é a fonte canônica, mas um parser de f64 sem
    /// arredondamento exato (ex.: `serde_json` sem `float_roundtrip`) pode
    /// ler 1 ULP diferente. Este campo dá a identidade byte a byte que
    /// `sha256.vector` usa, verificável sem depender do parser.
    pub fn vector_le_hex(&self) -> String {
        let mut out = String::with_capacity(VECTOR_DIM * 16);
        for x in &self.vector {
            for b in x.to_le_bytes() {
                out.push_str(&format!("{b:02x}"));
            }
        }
        out
    }

    /// Coluna `mesh_vectors.vector_json` (array JSON dos 464 valores).
    pub fn vector_json(&self) -> String {
        serde_json::to_string(&self.vector).unwrap_or_else(|_| "[]".to_string())
    }

    /// `mesh_vectors.blocks_json`.
    pub fn blocks_json(&self) -> String {
        serde_json::to_string(&self.block_norms).unwrap_or_else(|_| "{}".to_string())
    }

    /// `mesh_vectors.contracts_json`.
    pub fn contracts_json(&self) -> String {
        self.contracts.to_json().to_string()
    }

    /// Documento do artefato `mesh_z_464.json`.
    pub fn to_document(&self) -> Value {
        json!({
            "schema": VECTOR_SCHEMA,
            "service": crate::service::SERVICE_NAME,
            "dim": VECTOR_DIM,
            "clinical_dim": CLINICAL_DIM,
            "regulatory_dim": REGULATORY_DIM,
            "blocks": BLOCK_COUNT,
            "cycle": self.cycle,
            "cycle_id": self.cycle_id,
            "run_id": self.run_id,
            "ts": self.ts,
            "published_at": self.published_at,
            "machine_id": self.machine_id,
            "machine_id_source": self.machine_source,
            "operator": self.operator,
            "vector": self.vector,
            "vector_f64_le_hex": self.vector_le_hex(),
            "block_norms": self.block_norms,
            "norms": {
                "l2": self.l2_norm(),
                "clinical": self.clinical_norm,
                "regulatory": self.regulatory_norm,
            },
            "contracts": self.contracts.to_json(),
            "loss": self.loss.to_json(),
            "sha256": {
                "vector": self.sha256_vector(),
                "payload": self.sha256_payload(),
                "blocks": self.sha256_blocks(),
            },
            "bytes": {
                "vector_f64_le": VECTOR_DIM * 8,
                "vector_json": self.vector_json().len(),
            },
            "surfaces": {
                "json": VECTOR_FILE,
                "sqlite": "mesh_vectors.vector_json",
                "parquet": "mesh_cycles.vector (fixed_size_list<f64,464>)",
                "metrics": "domain.vector",
            },
            "semantics": "z_t interno composto por StructuredState::compose (15 blocos canônicos: 9 clínicos + 6 regulatórios) sobre o estado evoluído pelo operador INRC do ciclo",
            "provenance": {
                "state_source": "structured_kilombo",
                "operator": self.operator,
                "anchor": "none (âncora local opcional, fail-open)",
            },
        })
    }

    /// Publica o artefato atomicamente (`.tmp` + fsync + rename + fsync do dir).
    pub fn write(&self, state_dir: &Path) -> Result<PathBuf, VectorError> {
        self.validate()?;
        let path = vector_path(state_dir);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(&self.to_document())?;
        let tmp = PathBuf::from(format!("{}.tmp", path.display()));
        {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(body.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&tmp, &path)?;
        if let Some(parent) = path.parent() {
            if let Ok(dir) = fs::File::open(parent) {
                let _ = dir.sync_all();
            }
        }
        Ok(path)
    }
}

// ---------------------------------------------------------------------------
// Leitura/verificação do artefato
// ---------------------------------------------------------------------------

/// Artefato `mesh_z_464.json` lido do disco (ou de um documento JSON).
#[derive(Debug, Clone)]
pub struct PublishedVector {
    /// `schema` declarado (quando presente).
    pub schema: Option<String>,
    /// Ciclo publicado.
    pub cycle: u64,
    /// `mesh_cycles.id` global (quando presente).
    pub cycle_id: Option<u64>,
    /// Run lógico.
    pub run_id: Option<String>,
    /// Epoch do ciclo.
    pub ts: Option<f64>,
    /// Identidade da máquina publicada.
    pub machine_id: Option<String>,
    /// Operador do ciclo.
    pub operator: Option<String>,
    /// Os 464 valores.
    pub vector: Vec<f64>,
    /// Imagem exata em hex do vetor (`f64::to_le_bytes`), quando publicada.
    pub vector_le_hex: Option<String>,
    /// Normas por bloco publicadas.
    pub block_norms: BTreeMap<String, f64>,
    /// Contratos publicados.
    pub contracts: Option<VectorContracts>,
    /// Metadado de loss/falso self publicado (objeto JSON cru).
    pub loss: Option<Value>,
    /// `sha256.vector` publicado.
    pub sha256_vector: Option<String>,
    /// `sha256.payload` publicado.
    pub sha256_payload: Option<String>,
}

impl PublishedVector {
    /// Parse do documento (aceita o formato do artefato; `vector`/`z`/`values`
    /// e objeto ou array direto, como o consumidor do workspace).
    pub fn from_document(root: &Value) -> Result<Self, VectorError> {
        let (arr, cycle, obj) = match root {
            Value::Array(a) => (a, None, None),
            Value::Object(o) => {
                let arr = o
                    .get("vector")
                    .or_else(|| o.get("z"))
                    .or_else(|| o.get("values"))
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        VectorError::Invalid(
                            "documento sem 'vector'/'z'/'values' (array de 464)".into(),
                        )
                    })?;
                (arr, o.get("cycle").and_then(Value::as_u64), Some(o))
            }
            _ => return Err(VectorError::Invalid("nem objeto nem array".into())),
        };
        let cycle = cycle.ok_or_else(|| {
            VectorError::Invalid("documento sem 'cycle' (a publicação é por ciclo)".into())
        })?;
        let mut vector = Vec::with_capacity(arr.len());
        for (i, v) in arr.iter().enumerate() {
            let x = v
                .as_f64()
                .ok_or_else(|| VectorError::Invalid(format!("índice {i} não é número")))?;
            if !x.is_finite() {
                return Err(VectorError::Invalid(format!("índice {i} não finito")));
            }
            vector.push(x);
        }
        if vector.len() != VECTOR_DIM {
            return Err(VectorError::Invalid(format!(
                "{} dimensões (esperado {VECTOR_DIM})",
                vector.len()
            )));
        }
        let block_norms = obj
            .and_then(|o| o.get("block_norms"))
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x)))
                    .collect::<BTreeMap<_, _>>()
            })
            .unwrap_or_default();
        let contracts = obj
            .and_then(|o| o.get("contracts"))
            .and_then(VectorContracts::from_json);
        Ok(Self {
            schema: obj
                .and_then(|o| o.get("schema"))
                .and_then(Value::as_str)
                .map(String::from),
            cycle,
            cycle_id: obj.and_then(|o| o.get("cycle_id")).and_then(Value::as_u64),
            run_id: obj
                .and_then(|o| o.get("run_id"))
                .and_then(Value::as_str)
                .map(String::from),
            ts: obj.and_then(|o| o.get("ts")).and_then(Value::as_f64),
            machine_id: obj
                .and_then(|o| o.get("machine_id"))
                .and_then(Value::as_str)
                .map(String::from),
            operator: obj
                .and_then(|o| o.get("operator"))
                .and_then(Value::as_str)
                .map(String::from),
            vector,
            vector_le_hex: obj
                .and_then(|o| o.get("vector_f64_le_hex"))
                .and_then(Value::as_str)
                .map(String::from),
            block_norms,
            contracts,
            loss: obj.and_then(|o| o.get("loss")).cloned(),
            sha256_vector: obj
                .and_then(|o| o.get("sha256"))
                .and_then(|s| s.get("vector"))
                .and_then(Value::as_str)
                .map(String::from),
            sha256_payload: obj
                .and_then(|o| o.get("sha256"))
                .and_then(|s| s.get("payload"))
                .and_then(Value::as_str)
                .map(String::from),
        })
    }

    /// Lê do disco.
    pub fn read(path: &Path) -> Result<Self, VectorError> {
        let raw = fs::read_to_string(path).map_err(|e| {
            VectorError::Io(std::io::Error::new(
                e.kind(),
                format!("{}: {e}", path.display()),
            ))
        })?;
        let root: Value = serde_json::from_str(&raw)?;
        Self::from_document(&root)
    }

    /// Decodifica `vector_f64_le_hex` nos bytes exatos do vetor.
    pub fn decoded_le_bytes(&self) -> Option<Vec<u8>> {
        let hex = self.vector_le_hex.as_deref()?;
        if hex.len() != VECTOR_DIM * 16 {
            return None;
        }
        let mut out = Vec::with_capacity(VECTOR_DIM * 8);
        for chunk in hex.as_bytes().chunks(2) {
            let s = std::str::from_utf8(chunk).ok()?;
            out.push(u8::from_str_radix(s, 16).ok()?);
        }
        Some(out)
    }

    /// `true` quando o hex publicado é exatamente `f64 LE` dos valores.
    pub fn hex_matches_values(&self) -> bool {
        match self.decoded_le_bytes() {
            Some(bytes) => {
                let expected: Vec<u8> = self
                    .vector
                    .iter()
                    .flat_map(|x| x.to_le_bytes())
                    .collect();
                bytes == expected
            }
            None => false,
        }
    }

    /// Recalcula e compara com os hashes publicados (quando presentes).
    pub fn verify(&self) -> Result<(), VectorError> {
        if let Some(expected) = &self.sha256_vector {
            let got = sha256_vector(&self.vector);
            if &got != expected {
                return Err(VectorError::HashMismatch(format!(
                    "vector publicado {expected} ≠ recalculado {got}"
                )));
            }
        }
        if let Some(expected) = &self.sha256_payload {
            let got = sha256_payload(self.cycle, &self.vector);
            if &got != expected {
                return Err(VectorError::HashMismatch(format!(
                    "payload publicado {expected} ≠ recalculado {got}"
                )));
            }
        }
        if self.vector_le_hex.is_some() && !self.hex_matches_values() {
            return Err(VectorError::HashMismatch(
                "vector_f64_le_hex não é o f64 LE dos valores publicados".into(),
            ));
        }
        Ok(())
    }

    /// `sha256.vector` recalculado dos valores lidos.
    pub fn recomputed_sha256_vector(&self) -> String {
        sha256_vector(&self.vector)
    }

    /// `sha256.vector` recalculado dos **bytes exatos** (`vector_f64_le_hex`),
    /// sem depender do parser de f64.
    pub fn sha256_from_le_hex(&self) -> Option<String> {
        let bytes = self.decoded_le_bytes()?;
        let mut h = Sha256::new();
        h.update(HASH_DOMAIN_VECTOR);
        h.update(&bytes);
        Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }

    /// `sha256.payload` recalculado dos valores lidos.
    pub fn recomputed_sha256_payload(&self) -> String {
        sha256_payload(self.cycle, &self.vector)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(cycle: u32, seed: f64) -> VectorPayload {
        let vector: Vec<f64> = (0..VECTOR_DIM)
            .map(|i| seed * ((i as f64 + 1.0) / 464.0))
            .collect();
        let mut blocks = BTreeMap::new();
        for spec in crate::structure::blocks() {
            let seg = &vector[spec.offset..spec.offset + spec.dim];
            blocks.insert(
                spec.name.to_string(),
                seg.iter().map(|x| x * x).sum::<f64>().sqrt(),
            );
        }
        VectorPayload {
            cycle,
            cycle_id: Some(i64::from(cycle)),
            run_id: "run-test".into(),
            ts: 1_765_000_000.0 + f64::from(cycle),
            machine_id: "omnimind-machine-v1:00000000000000000000000000000000".into(),
            machine_source: "local_stable_dmi".into(),
            operator: "R".into(),
            vector,
            block_norms: blocks,
            clinical_norm: 1.0,
            regulatory_norm: 1.0,
            contracts: VectorContracts {
                res_n2: 0.0,
                res_rc: 0.0,
                w_orth: 4.4e-15,
                norm_ratio: 1.0,
                n2_dev: 0.0,
                r2_dev: 0.0,
                c_fixed_point: 0.0,
                c_lipschitz: 0.7,
                ok: true,
            },
            loss: crate::loss::neutral_with_alpha(0.8),
            artifact_path: None,
            published_at: None,
        }
    }

    #[test]
    fn vector_has_464_finite_values_and_15_block_norms() {
        let p = payload(1, 0.5);
        p.validate().unwrap();
        assert_eq!(p.vector.len(), 464);
        assert!(p.block_norms.len() == 15);
        assert!(p.l2_norm() > 0.0);
        assert_eq!(p.sha256_vector().len(), 64);
        assert_eq!(p.sha256_vector(), sha256_vector(&p.vector));
        assert_ne!(p.sha256_vector(), p.sha256_payload());
    }

    #[test]
    fn document_roundtrip_preserves_values_and_hashes() {
        let p = payload(7, 0.75);
        let doc = p.to_document();
        let raw = serde_json::to_string(&doc).unwrap();
        let back = PublishedVector::from_document(&serde_json::from_str(&raw).unwrap()).unwrap();
        assert_eq!(back.cycle, 7);
        assert_eq!(back.vector.len(), 464);
        for (a, b) in p.vector.iter().zip(back.vector.iter()) {
            assert_eq!(a.to_bits(), b.to_bits(), "float divergente no JSON");
        }
        assert_eq!(back.block_norms, p.block_norms);
        assert_eq!(back.contracts.unwrap(), p.contracts);
        back.verify().unwrap();
        assert_eq!(back.recomputed_sha256_vector(), p.sha256_vector());
        assert_eq!(back.recomputed_sha256_payload(), p.sha256_payload());
        // Imagem byte a byte independente do parser de f64.
        assert!(back.hex_matches_values());
        assert_eq!(back.vector_le_hex.as_deref(), Some(p.vector_le_hex().as_str()));
        assert_eq!(back.vector_le_hex.as_ref().unwrap().len(), 464 * 16);
        assert_eq!(back.sha256_from_le_hex().unwrap(), p.sha256_vector());
    }

    #[test]
    fn rejects_wrong_length_and_non_finite() {
        let mut p = payload(1, 0.3);
        p.vector.pop();
        assert!(matches!(p.validate(), Err(VectorError::Invalid(_))));
        let mut p = payload(1, 0.3);
        p.vector[10] = f64::NAN;
        assert!(matches!(p.validate(), Err(VectorError::Invalid(_))));
        let doc = json!({"cycle": 1, "vector": vec![0.0; 463]});
        assert!(PublishedVector::from_document(&doc).is_err());
    }

    #[test]
    fn detects_tampered_vector() {
        let p = payload(2, 0.4);
        let mut doc = p.to_document();
        doc["vector"][5] = json!(999.0);
        let back = PublishedVector::from_document(&doc).unwrap();
        assert!(matches!(
            back.verify(),
            Err(VectorError::HashMismatch(_))
        ));
    }

    #[test]
    fn machine_identity_is_stable_and_hardware_based() {
        let a = machine_identity();
        let b = machine_identity();
        assert_eq!(a.id, b.id);
        assert!(!a.id.is_empty());
        if a.source == "local_stable_dmi" {
            assert!(a.id.starts_with("omnimind-machine-v1:"));
            assert_eq!(a.id.len(), "omnimind-machine-v1:".len() + 32);
            assert!(a.basis.iter().any(|b| b.starts_with("cpu.model=")));
        }
    }
}

// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! # omnimind-mesh — malha psicanalítica 464D nativa
//!
//! Porte Rust do `mesh_464d.py` (Klein-4 `{I, N, R, C}` sobre `R^464`),
//! com banco **próprio da máquina** (`state.sqlite` WAL + lake Parquet) e
//! serviço de runtime `omnimind-mesh-service`.
//!
//! Módulos:
//!
//! - [`algebra`]: matriz densa, QR por Householder, matriz ortogonal
//!   determinística (`seed_matrix`), desvio `max|AᵀA−I|`.
//! - [`mesh`]: [`Mesh464`] (operadores INRC lineares, `apply`/`orbit`,
//!   `project_64`/`project_464`, `verify`/`assert_contracts`, `to_list`).
//! - [`structure`]: estrutura canônica do kilombo
//!   (`SovereignPsychoanalyticMesh`) — 15 sub-redes, **464 = 368 clínicos +
//!   96 regulatórios**, operadores INRC por bloco (`N²=I`, `R²=I`,
//!   `C` = contração para o basal) e mapa clínico 10D.
//! - [`anchor`]: leitura *fail-open* de âncora em SQLite **local** — nunca o
//!   `acervo_hypergraph.sqlite` do i5.
//! - [`telemetry`]: CPU/GPU/RAM reais da máquina (`/proc`, `nvidia-smi`).
//! - [`store`]: `state.sqlite` (WAL, `synchronous=NORMAL`), `service_runs`,
//!   `service_metrics`, `mesh_cycles`, `mesh_vectors`.
//! - [`parquet_lake`]: partição Parquet por ciclo (com `vector`
//!   `fixed_size_list<f64,464>`), round-trip testado.
//! - [`vector`]: publicação do `z_464` interno por ciclo (artefato JSON
//!   atômico, linha em `mesh_vectors`, coluna Parquet, `domain.vector`).
//! - [`loss`]: contrato de loss/falso self do ciclo (`loss_local`,
//!   `loss_max`, `loss_normalized ∈ [0,1]`, dominância clampada, regime,
//!   confiança operacional e warnings), persistido em SQLite/Parquet/
//!   `metrics.json` e no metadado do `z_464`.
//! - [`service`]: CLI/serviço (`--ticks`, `--interval-ms`, `--state-dir`,
//!   `--once`, `--status`) e `metrics.json` no schema do RUNTIME_CONTRACT.
//!
//! Regra de ouro: cada máquina tem seu banco. Nada aqui importa baseline,
//! dados ou DB do i5; o estado é lido da máquina onde o serviço roda.

pub mod algebra;
pub mod anchor;
pub mod loss;
pub mod mesh;
pub mod parquet_lake;
pub mod service;
pub mod store;
pub mod structure;
pub mod telemetry;
pub mod vector;

pub use anchor::AnchorReading;
pub use loss as loss_contract;
pub use loss::{
    false_self_dominance, normalize_loss, FalseSelf, LossReport, DOMINANCE_CAP,
    DOMINANCE_COLLAPSE, DOMINANCE_SEVERE, EPS_ALPHA, LOSS_COLLAPSE_THRESHOLD, LOSS_MAX,
    LOSS_VAL_MAX, REGIME_COLLAPSE, REGIME_STABLE, WEIGHTS,
};
pub use mesh::{
    g12, g12_value, Mesh464, MeshError, MeshMetrics, Operator, DIM, PROJ_DIM, RESIDUAL_ATOL,
    SEED_P, SEED_W,
};
pub use parquet_lake::{LakeError, LakeSummary};
pub use service::{
    build_id, read_status, run, ServiceCommand, ServiceConfig, ServiceError, RunSummary,
    DB_FILE, DEFAULT_STATE_DIR, METRICS_FILE, SERVICE_NAME,
};
pub use store::{CycleRecord, StoreError};
pub use structure::{
    blocks, class_dim, BlockClass, BlockContracts, BlockSpec, CycleDrive, Geometry,
    StructuredMesh, StructuredState, CLINICAL_DIM, CLASSICAL_DIM, N_BLOCKS, REGULATORY_DIM,
    TOTAL_DIM, UnaryOp,
};
pub use telemetry::{CpuMeter, GpuSample, Telemetry};
pub use vector::{
    machine_identity, sha256_vector, vector_path, MachineId, PublishedVector, VectorContracts,
    VectorError, VectorPayload, VECTOR_DIM, VECTOR_FILE, VECTOR_SCHEMA,
};

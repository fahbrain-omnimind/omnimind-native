// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Estrutura canônica da malha 464D do kilombo
//! (`src/cognitive/psychoanalytic_mesh.py`, `SovereignPsychoanalyticMesh`).
//!
//! O vetor integrado tem **464 = 368 clínicos + 96 regulatórios**:
//!
//! | # | bloco | dim | classe | geometria |
//! |---|---|---|---|---|
//! | 1 | Freud (`z_F`) | 64 | clínico | vetor |
//! | 2 | Ferenczi (`z_Fe`, matriz 8×8) | 64 | clínico | matriz 8×8 |
//! | 3 | Klein (`z_K`) | 32 | clínico | vetor |
//! | 4 | Winnicott (`z_W = α·s_true + β·s_false`) | 32 | clínico | par de vetores |
//! | 5 | Dolto (`z_D`, matriz 8×8) | 64 | clínico | matriz 8×8 |
//! | 6 | Lacan (`z_L`, ponteiro significante) | 16 | clínico | simplex |
//! | 7 | Groddeck (`z_G`) | 32 | clínico | vetor (+ tensão somática) |
//! | 8 | Nasio Dor (`z_N` = E; B 32×32 interno) | 32 | clínico | vetor |
//! | 9 | Nasio Reversibilidade (`z_R`) | 32 | clínico | vetor |
//! | 10 | Incerteza epistêmica (`z_E`) | 16 | regulatório | vetor |
//! | 11 | Conflito de objetivos (`z_C`) | 16 | regulatório | vetor |
//! | 12 | Fadiga operacional (`z_OF`) | 16 | regulatório | vetor |
//! | 13 | Alívio/recuperação (`z_RR`) | 16 | regulatório | vetor |
//! | 14 | Alarme de confabulação (`z_CA`) | 16 | regulatório | vetor |
//! | 15 | Validação social (`z_SV`) | 16 | regulatório | vetor |
//!
//! Subgrupos históricos preservados: 272 clássicos (F,Fe,K,W,D,L) + 32
//! Groddeck + 64 Nasio = 368 clínicos; 64 meta (E,C,OF,RR) + 32 alarme
//! (CA,SV) = 96 regulatórios.
//!
//! Operadores INRC (Piaget) portados de `apply_inrc_to_submodels`:
//!
//! - `N` (negação/inversão, involutiva): `−x` em vetores, `1−x` em matrizes
//!   [0,1] (Ferenczi, Dolto), `flip` no ponteiro de Lacan, `1−t` na tensão
//!   somática, negação da polaridade de fantasia.
//! - `R` (reciprocidade, involutiva): transposição das matrizes 8×8,
//!   troca `s_true ↔ s_false` em Winnicott, transposição de índices
//!   pares/ímpares em Lacan, negação nos vetores que o kilombo nega
//!   (Klein, Groddeck, Nasio E, E/C/OF/RR/CA/SV, cone de Bergson).
//! - `C` (compensação, **contração afim para o basal**, não involutiva):
//!   `x ↦ a·x + (1−a)·basal` com `a < 1` (0.2–0.7); `nasio.E ↦ 0`,
//!   `lacan ↦ 0.3x + 0.7·e₀`, `nasio_rev` inalterado.
//!
//! Contratos verificados: `N² = I`, `R² = I`, `C(basal) = basal` e
//! `Lip(C) = max a ≤ 0.7 < 1` (logo `C^k → basal`). A dinâmica por ciclo é
//! um mapa limitado dirigido pela telemetria — o crate porta a álgebra, a
//! estrutura e os contratos, não o treino Torch do kilombo.

use crate::mesh::Operator;

/// Classe do bloco na partição canônica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockClass {
    /// Sub-rede clínica (9 blocos, 368 dims).
    Clinical,
    /// Sub-rede regulatória/meta/alarme (6 blocos, 96 dims).
    Regulatory,
}

/// Geometria do bloco (define como N e R agem).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Geometry {
    /// Vetor livre.
    Vector,
    /// Matriz 8×8 achatada (transposição em R).
    Matrix8,
    /// Ponteiro significante (simplex; flip em N, pares/ímpares em R).
    Simplex16,
    /// Par (s_true, s_false) — bloco Winnicott.
    Pair,
}

/// Operador unário aplicado por N ou R num bloco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// Identidade.
    Identity,
    /// `−x`.
    Negate,
    /// `1 − x`.
    Complement,
    /// `reverse(x)` (flip do ponteiro).
    Flip,
    /// Transposição de matriz 8×8 achatada.
    Transpose8,
    /// Transposição de índices pares/ímpares (Lacan).
    ParitySwap,
    /// Troca do par (s_true, s_false).
    PairSwap,
}

/// Basal (ponto fixo) da contração C.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Basal {
    /// Vetor zero.
    Zero,
    /// Constante em todas as coordenadas.
    Const(f64),
    /// One-hot na posição 0 (ponteiro de Lacan).
    OneHot0,
    /// Identidade (bloco não contraído — `nasio_rev.drive_vector`).
    Keep,
}

/// Especificação de um bloco.
#[derive(Debug, Clone, Copy)]
pub struct BlockSpec {
    /// Nome canônico do bloco.
    pub name: &'static str,
    /// Dimensão (soma = 464).
    pub dim: usize,
    /// Offset no vetor 464.
    pub offset: usize,
    /// Classe clínica/regulatória.
    pub class: BlockClass,
    /// Geometria.
    pub geometry: Geometry,
    /// Operador N.
    pub n_op: UnaryOp,
    /// Operador R.
    pub r_op: UnaryOp,
    /// Taxa `a` da contração C (`x ↦ a x + (1−a) basal`).
    pub c_rate: f64,
    /// Basal de C.
    pub c_basal: Basal,
}

const BLOCKS: [BlockSpec; 15] = [
    BlockSpec { name: "freud", dim: 64, offset: 0, class: BlockClass::Clinical, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Identity, c_rate: 0.3, c_basal: Basal::Zero },
    BlockSpec { name: "ferenczi", dim: 64, offset: 64, class: BlockClass::Clinical, geometry: Geometry::Matrix8, n_op: UnaryOp::Complement, r_op: UnaryOp::Transpose8, c_rate: 0.4, c_basal: Basal::Const(0.8) },
    BlockSpec { name: "klein", dim: 32, offset: 128, class: BlockClass::Clinical, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Negate, c_rate: 0.3, c_basal: Basal::Zero },
    BlockSpec { name: "winnicott", dim: 32, offset: 160, class: BlockClass::Clinical, geometry: Geometry::Pair, n_op: UnaryOp::Negate, r_op: UnaryOp::PairSwap, c_rate: 0.7, c_basal: Basal::Const(0.5) },
    BlockSpec { name: "dolto", dim: 64, offset: 192, class: BlockClass::Clinical, geometry: Geometry::Matrix8, n_op: UnaryOp::Complement, r_op: UnaryOp::Transpose8, c_rate: 0.7, c_basal: Basal::Const(0.5) },
    BlockSpec { name: "lacan", dim: 16, offset: 256, class: BlockClass::Clinical, geometry: Geometry::Simplex16, n_op: UnaryOp::Flip, r_op: UnaryOp::ParitySwap, c_rate: 0.3, c_basal: Basal::OneHot0 },
    BlockSpec { name: "groddeck", dim: 32, offset: 272, class: BlockClass::Clinical, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Negate, c_rate: 0.3, c_basal: Basal::Zero },
    BlockSpec { name: "nasio_pain", dim: 32, offset: 304, class: BlockClass::Clinical, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Negate, c_rate: 0.0, c_basal: Basal::Zero },
    BlockSpec { name: "nasio_rev", dim: 32, offset: 336, class: BlockClass::Clinical, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Negate, c_rate: 1.0, c_basal: Basal::Keep },
    BlockSpec { name: "epistemic", dim: 16, offset: 368, class: BlockClass::Regulatory, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Negate, c_rate: 0.3, c_basal: Basal::Zero },
    BlockSpec { name: "conflict", dim: 16, offset: 384, class: BlockClass::Regulatory, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Negate, c_rate: 0.3, c_basal: Basal::Zero },
    BlockSpec { name: "operational_fatigue", dim: 16, offset: 400, class: BlockClass::Regulatory, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Negate, c_rate: 0.3, c_basal: Basal::Zero },
    BlockSpec { name: "recovery_relief", dim: 16, offset: 416, class: BlockClass::Regulatory, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Negate, c_rate: 0.3, c_basal: Basal::Zero },
    BlockSpec { name: "confabulation_alarm", dim: 16, offset: 432, class: BlockClass::Regulatory, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Negate, c_rate: 0.3, c_basal: Basal::Zero },
    BlockSpec { name: "social_validation", dim: 16, offset: 448, class: BlockClass::Regulatory, geometry: Geometry::Vector, n_op: UnaryOp::Negate, r_op: UnaryOp::Negate, c_rate: 0.3, c_basal: Basal::Zero },
];

/// Dimensão total (464).
pub const TOTAL_DIM: usize = 464;
/// Dimensão clínica (368).
pub const CLINICAL_DIM: usize = 368;
/// Dimensão regulatória (96).
pub const REGULATORY_DIM: usize = 96;
/// Núcleo clássico F+Fe+K+W+D+L (272).
pub const CLASSICAL_DIM: usize = 272;
/// Número de sub-redes.
pub const N_BLOCKS: usize = 15;

/// Todos os blocos, na ordem canônica.
pub fn blocks() -> &'static [BlockSpec; 15] {
    &BLOCKS
}

/// Índice do bloco na ordem canônica.
pub fn block_index(name: &str) -> Option<usize> {
    BLOCKS.iter().position(|b| b.name == name)
}

/// Soma das dimensões de uma classe.
pub fn class_dim(class: BlockClass) -> usize {
    BLOCKS
        .iter()
        .filter(|b| b.class == class)
        .map(|b| b.dim)
        .sum()
}

/// Estado estruturado das 15 sub-redes.
///
/// `segments` guarda os 15 blocos do vetor 464 na ordem canônica; o bloco
/// Winnicott (índice 3) é mantido como par `s_true`/`s_false` e composto
/// com `α` no momento de [`StructuredState::compose`].
#[derive(Debug, Clone, PartialEq)]
pub struct StructuredState {
    /// 15 segmentos (o índice 3 é o par Winnicott, guardado em `winnicott`).
    segments: Vec<Vec<f64>>,
    /// `s_true` (32).
    pub winnicott_true: Vec<f64>,
    /// `s_false` (32).
    pub winnicott_false: Vec<f64>,
    /// Tensão somática do Groddeck (interna, fora do vetor 464).
    pub groddeck_tension: f64,
    /// Matriz de trilhamento (Bahnung) 32×32 (interna).
    pub nasio_b: Vec<f64>,
    /// Polaridade da fantasia (interna; R a fixa em −1, C em 0).
    pub nasio_rev_polarity: f64,
    /// Ansiedade kleiniana (usada no mapa 10D).
    pub klein_anxiety: f64,
    /// Divisão do sujeito lacaniano (entropia do ponteiro, bits).
    pub lacan_division: f64,
}

impl Default for StructuredState {
    fn default() -> Self {
        Self::zeros()
    }
}

impl StructuredState {
    /// Estado basal (todos os blocos no basal da contração C).
    pub fn basal() -> Self {
        let mut s = Self::zeros();
        for (idx, spec) in BLOCKS.iter().enumerate() {
            if spec.geometry == Geometry::Pair {
                continue;
            }
            s.segments[idx] = basal_vec(spec);
        }
        s.winnicott_true = vec![0.5; 32];
        s.winnicott_false = vec![0.0; 32];
        s.groddeck_tension = 0.0;
        s.nasio_b = vec![0.0; 32 * 32];
        s.nasio_rev_polarity = 0.0;
        s
    }

    /// Estado zero canônico (todos os blocos em zero; Winnicott em 0.5/0.0).
    pub fn zeros() -> Self {
        let mut segments = Vec::with_capacity(N_BLOCKS);
        for spec in BLOCKS.iter() {
            segments.push(vec![0.0; spec.dim]);
        }
        let mut s = Self {
            segments,
            winnicott_true: vec![0.5; 32],
            winnicott_false: vec![0.0; 32],
            groddeck_tension: 0.0,
            nasio_b: vec![0.0; 32 * 32],
            nasio_rev_polarity: 1.0,
            klein_anxiety: 0.0,
            lacan_division: 0.0,
        };
        // Lacan nasce one-hot (sujeito no primeiro significante).
        s.segments[5][0] = 1.0;
        s
    }

    /// Segmento do bloco `idx` (para Winnicott devolve o par achatado com
    /// α = 0.5; use [`Self::compose`] para o α real do ciclo).
    pub fn segment(&self, idx: usize) -> &[f64] {
        &self.segments[idx]
    }

    /// Segmento mutável.
    pub fn segment_mut(&mut self, idx: usize) -> &mut Vec<f64> {
        &mut self.segments[idx]
    }

    /// Injeta um segmento (dimensão verificada).
    pub fn set_segment(&mut self, idx: usize, values: Vec<f64>) {
        assert_eq!(values.len(), BLOCKS[idx].dim, "dimensão de segmento inválida");
        self.segments[idx] = values;
    }

    /// Bloco Winnicott composto: `α·s_true + (1−α)·s_false`.
    pub fn winnicott_blend(&self, alpha: f64) -> Vec<f64> {
        let a = alpha.clamp(0.0, 1.0);
        (0..32)
            .map(|i| a * self.winnicott_true[i] + (1.0 - a) * self.winnicott_false[i])
            .collect()
    }

    /// Compõe o vetor 464 canônico (`z_t` do kilombo).
    pub fn compose(&self, alpha: f64) -> Vec<f64> {
        let mut z = Vec::with_capacity(TOTAL_DIM);
        z.extend_from_slice(&self.segments[0]);
        z.extend_from_slice(&self.segments[1]);
        z.extend_from_slice(&self.segments[2]);
        z.extend_from_slice(&self.winnicott_blend(alpha));
        for idx in 4..N_BLOCKS {
            z.extend_from_slice(&self.segments[idx]);
        }
        debug_assert_eq!(z.len(), TOTAL_DIM);
        z
    }

    /// Norma L2 dos segmentos (sem o par Winnicott interno duplicado: usa o
    /// blend com α = 0.5).
    pub fn norm(&self) -> f64 {
        let mut acc = 0.0;
        for (idx, spec) in BLOCKS.iter().enumerate() {
            if spec.geometry == Geometry::Pair {
                acc += self
                    .winnicott_blend(0.5)
                    .iter()
                    .map(|v| v * v)
                    .sum::<f64>();
            } else {
                acc += self.segments[idx].iter().map(|v| v * v).sum::<f64>();
            }
        }
        acc.sqrt()
    }

    /// Norma de uma classe no vetor composto.
    pub fn class_norm(&self, class: BlockClass, alpha: f64) -> f64 {
        let mut acc = 0.0;
        for (idx, spec) in BLOCKS.iter().enumerate() {
            if spec.class != class {
                continue;
            }
            if spec.geometry == Geometry::Pair {
                acc += self
                    .winnicott_blend(alpha)
                    .iter()
                    .map(|v| v * v)
                    .sum::<f64>();
            } else {
                acc += self.segments[idx].iter().map(|v| v * v).sum::<f64>();
            }
        }
        acc.sqrt()
    }

    /// Parse de um vetor 464 nos 15 blocos (Winnicott: true = bloco, false = 0).
    pub fn from_composed(z: &[f64]) -> Option<Self> {
        if z.len() != TOTAL_DIM || !z.iter().all(|v| v.is_finite()) {
            return None;
        }
        let mut s = Self::zeros();
        for (idx, spec) in BLOCKS.iter().enumerate() {
            let slice = &z[spec.offset..spec.offset + spec.dim];
            if spec.geometry == Geometry::Pair {
                s.winnicott_true = slice.to_vec();
                s.winnicott_false = vec![0.0; 32];
            } else {
                s.segments[idx] = slice.to_vec();
            }
        }
        s.lacan_division = entropy_bits(&s.segments[5]);
        Some(s)
    }
}

fn basal_vec(spec: &BlockSpec) -> Vec<f64> {
    match spec.c_basal {
        Basal::Zero => vec![0.0; spec.dim],
        Basal::Const(v) => vec![v; spec.dim],
        Basal::OneHot0 => {
            let mut v = vec![0.0; spec.dim];
            v[0] = 1.0;
            v
        }
        Basal::Keep => vec![0.0; spec.dim],
    }
}

fn entropy_bits(p: &[f64]) -> f64 {
    let sum: f64 = p.iter().sum();
    if sum <= 1e-12 {
        return 0.0;
    }
    p.iter()
        .filter(|v| **v > 1e-12)
        .map(|v| {
            let q = v / sum;
            -q * q.log2()
        })
        .sum()
}

/// Aplica um operador unário a um segmento.
fn unary(op: UnaryOp, v: &[f64], dim: usize) -> Vec<f64> {
    match op {
        UnaryOp::Identity => v.to_vec(),
        UnaryOp::Negate => v.iter().map(|x| -x).collect(),
        UnaryOp::Complement => v.iter().map(|x| 1.0 - x).collect(),
        UnaryOp::Flip => v.iter().rev().cloned().collect(),
        UnaryOp::Transpose8 => {
            debug_assert_eq!(dim, 64);
            let mut out = vec![0.0; 64];
            for i in 0..8 {
                for j in 0..8 {
                    out[j * 8 + i] = v[i * 8 + j];
                }
            }
            out
        }
        UnaryOp::ParitySwap => {
            let mut out = v.to_vec();
            for i in 0..dim / 2 {
                out[2 * i] = v[2 * i + 1];
                out[2 * i + 1] = v[2 * i];
            }
            out
        }
        UnaryOp::PairSwap => v.to_vec(),
    }
}

/// Malha estruturada canônica (álgebra/estrutura do kilombo).
#[derive(Debug, Clone, Copy)]
pub struct StructuredMesh {
    /// Basal usado na composição inicial.
    pub holding_alpha: f64,
}

impl Default for StructuredMesh {
    fn default() -> Self {
        Self { holding_alpha: 0.8 }
    }
}

impl StructuredMesh {
    /// Malha com α de holding padrão.
    pub fn new() -> Self {
        Self::default()
    }

    /// Aplica `N` (negação involutiva por bloco).
    pub fn n(&self, s: &StructuredState) -> StructuredState {
        let mut out = s.clone();
        for (idx, spec) in BLOCKS.iter().enumerate() {
            if spec.geometry == Geometry::Pair {
                out.winnicott_true = unary(spec.n_op, &s.winnicott_true, 32);
                out.winnicott_false = unary(spec.n_op, &s.winnicott_false, 32);
            } else {
                out.segments[idx] = unary(spec.n_op, &s.segments[idx], spec.dim);
            }
        }
        out.groddeck_tension = 1.0 - s.groddeck_tension;
        out.nasio_b = s.nasio_b.iter().map(|v| 1.0 - v).collect();
        out.nasio_rev_polarity = -s.nasio_rev_polarity;
        out
    }

    /// Aplica `R` (reciprocidade involutiva por bloco).
    ///
    /// Como no kilombo, `nasio_rev.fantasy_polarity` é fixada em `−1` (não é
    /// involução; o escalar não entra no vetor 464).
    pub fn r(&self, s: &StructuredState) -> StructuredState {
        let mut out = s.clone();
        for (idx, spec) in BLOCKS.iter().enumerate() {
            if spec.geometry == Geometry::Pair {
                out.winnicott_true = s.winnicott_false.clone();
                out.winnicott_false = s.winnicott_true.clone();
            } else {
                out.segments[idx] = unary(spec.r_op, &s.segments[idx], spec.dim);
            }
        }
        out.groddeck_tension = s.groddeck_tension;
        out.nasio_b = transpose8x(32, &s.nasio_b);
        out.nasio_rev_polarity = -1.0;
        out
    }

    /// Aplica `C` (compensação: contração afim para o basal).
    pub fn c(&self, s: &StructuredState) -> StructuredState {
        let mut out = s.clone();
        for (idx, spec) in BLOCKS.iter().enumerate() {
            let f = |x: f64, basal: f64| spec.c_rate * x + (1.0 - spec.c_rate) * basal;
            if spec.geometry == Geometry::Pair {
                out.winnicott_true = s
                    .winnicott_true
                    .iter()
                    .map(|x| 0.7 * x + 0.15) // s_true: a=0.7, basal=0.5
                    .collect();
                out.winnicott_false = s.winnicott_false.iter().map(|x| 0.2 * x).collect();
                continue;
            }
            match spec.c_basal {
                Basal::Zero => out.segments[idx] = s.segments[idx].iter().map(|x| f(*x, 0.0)).collect(),
                Basal::Const(b) => out.segments[idx] = s.segments[idx].iter().map(|x| f(*x, b)).collect(),
                Basal::OneHot0 => {
                    let mut v = s.segments[idx].clone();
                    for x in v.iter_mut().take(spec.dim) {
                        *x *= 0.3;
                    }
                    v[0] += 0.7;
                    out.segments[idx] = v;
                }
                Basal::Keep => {}
            }
        }
        out.groddeck_tension = 0.3 * s.groddeck_tension;
        out.nasio_b = s.nasio_b.clone();
        out.nasio_rev_polarity = 0.0;
        out
    }

    /// Aplica um operador canônico.
    pub fn apply(&self, s: &StructuredState, op: Operator) -> StructuredState {
        match op {
            Operator::I => s.clone(),
            Operator::N => self.n(s),
            Operator::R => self.r(s),
            Operator::C => self.c(s),
        }
    }

    /// Órbita `op^k(s)` (iteração real; `N`/`R` têm período 1 ou 2).
    pub fn orbit(&self, s: &StructuredState, op: Operator, k: usize) -> StructuredState {
        let mut cur = s.clone();
        for _ in 0..k {
            cur = self.apply(&cur, op);
        }
        cur
    }

    /// Contratos de bloco sobre um estado de prova.
    pub fn contracts(&self, probe: &StructuredState) -> BlockContracts {
        let nn = self.n(&self.n(probe));
        let mut n2 = max_state_diff(probe, &nn);
        n2 = n2.max((probe.nasio_rev_polarity - nn.nasio_rev_polarity).abs());
        let r2 = max_state_diff(probe, &self.r(&self.r(probe)));
        let basal = StructuredState::basal();
        let fixed = max_state_diff(&basal, &self.c(&basal));

        // Lipschitz de C por bloco: só blocos realmente contraídos (a < 1 e
        // basal definido). `nasio_rev.drive_vector` é invariante sob C no
        // kilombo (C só zera `fantasy_polarity`, que não entra no vetor 464).
        let mut x = probe.clone();
        let mut y = StructuredState::basal();
        for (i, spec) in BLOCKS.iter().enumerate() {
            if spec.geometry == Geometry::Pair {
                continue;
            }
            for (j, v) in x.segments[i].iter_mut().enumerate() {
                *v = ((j as f64) * 0.37 + i as f64).sin();
            }
            for (j, v) in y.segments[i].iter_mut().enumerate() {
                *v = ((j as f64) * 0.11 + i as f64).cos();
            }
        }
        let cx = self.c(&x);
        let cy = self.c(&y);
        let mut lipschitz = 0.0f64;
        for (i, spec) in BLOCKS.iter().enumerate() {
            if spec.c_rate >= 1.0 || spec.c_basal == Basal::Keep {
                continue;
            }
            let dx = diff(&x.segments[i], &y.segments[i]);
            if dx <= 1e-12 {
                continue;
            }
            let dc = diff(&cx.segments[i], &cy.segments[i]);
            lipschitz = lipschitz.max(dc / dx);
        }
        let atol = 1e-9;
        BlockContracts {
            max_n2: n2,
            max_r2: r2,
            max_c_fixed_point: fixed,
            max_c_lipschitz: lipschitz,
            atol,
            n2_ok: n2 <= atol,
            r2_ok: r2 <= atol,
            c_ok: fixed <= atol && lipschitz <= 0.7 + 1e-9,
        }
    }

    /// Mapa clínico 10D do kilombo (`_map_mesh_to_10d`).
    pub fn map_10d(&self, s: &StructuredState, alpha: f64) -> [f64; 10] {
        let freud = mean_abs(&s.segments[0]);
        let ferenczi = mean(&s.segments[1]);
        let omega = mean_abs(&s.winnicott_true);
        let body = &s.segments[4];
        let num: f64 = body[2..6].iter().sum::<f64>() / 4.0;
        let den: f64 = body[0..2].iter().sum::<f64>() / 2.0;
        let theta = num / (den + 1e-6);
        let beta = 1.0 - alpha.clamp(0.0, 1.0);
        let upsilon = ((beta / (alpha + 1e-6)) / 4.0).tanh();
        let xi = s.groddeck_tension;
        let zeta = if s.segments[1].iter().any(|v| *v < 0.2) {
            0.0
        } else {
            1.0
        };
        let eta = s.segments[2].iter().map(|v| (v.abs() - 0.5).abs()).sum::<f64>() / 32.0;
        let kappa = if s.klein_anxiety > 0.4 { 1.0 } else { 0.0 };
        let lambda = (1.0 - s.lacan_division / 4.0).max(0.0);
        [freud, ferenczi, omega, theta, upsilon, xi, zeta, eta, kappa, lambda]
    }
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.iter().sum::<f64>() / v.len() as f64
}

fn mean_abs(v: &[f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.iter().map(|x| x.abs()).sum::<f64>() / v.len() as f64
}

fn transpose8x(n: usize, v: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            out[j * n + i] = v[i * n + j];
        }
    }
    out
}

/// Maior diferença absoluta entre dois estados (todos os campos).
pub fn max_state_diff(a: &StructuredState, b: &StructuredState) -> f64 {
    let mut m = 0.0f64;
    for idx in 0..N_BLOCKS {
        if BLOCKS[idx].geometry == Geometry::Pair {
            m = m.max(diff(&a.winnicott_true, &b.winnicott_true));
            m = m.max(diff(&a.winnicott_false, &b.winnicott_false));
        } else {
            m = m.max(diff(&a.segments[idx], &b.segments[idx]));
        }
    }
    m = m.max((a.groddeck_tension - b.groddeck_tension).abs());
    m = m.max(diff(&a.nasio_b, &b.nasio_b));
    m
}

fn diff(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b.iter())
        .fold(0.0f64, |acc, (x, y)| acc.max((x - y).abs()))
}

/// Contratos algébricos por bloco.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockContracts {
    /// `max|N²(s) − s|`.
    pub max_n2: f64,
    /// `max|R²(s) − s|` (exclui a polaridade de fantasia, que o kilombo
    /// atribui em vez de inverter).
    pub max_r2: f64,
    /// `max|C(basal) − basal|`.
    pub max_c_fixed_point: f64,
    /// Lipschitz empírico de `C` (deve ser ≤ 0.7).
    pub max_c_lipschitz: f64,
    /// Tolerância dos contratos.
    pub atol: f64,
    /// `N² = I`.
    pub n2_ok: bool,
    /// `R² = I`.
    pub r2_ok: bool,
    /// `C(basal)=basal` e `Lip(C) < 1`.
    pub c_ok: bool,
}

impl BlockContracts {
    /// Todos os contratos fechados.
    pub fn ok(&self) -> bool {
        self.n2_ok && self.r2_ok && self.c_ok
    }

    /// JSON das métricas.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "n2_dev": self.max_n2,
            "r2_dev": self.max_r2,
            "c_fixed_point_dev": self.max_c_fixed_point,
            "c_lipschitz": self.max_c_lipschitz,
            "atol": self.atol,
            "n2_ok": self.n2_ok,
            "r2_ok": self.r2_ok,
            "c_ok": self.c_ok,
        })
    }
}

/// Drive de um ciclo: telemetria da máquina + sinais das sub-redes.
#[derive(Debug, Clone, Default)]
pub struct CycleDrive {
    /// Excitação do FreudNet (64).
    pub excitation: Vec<f64>,
    /// Carga traumática (Ferenczi).
    pub trauma: f64,
    /// Agressão/inveja (Klein).
    pub aggression: f64,
    /// Holding (Winnicott) em [0,1].
    pub holding: f64,
    /// Handling (Winnicott).
    pub handling: f64,
    /// Espontaneidade (Winnicott, 32).
    pub spontaneity: Vec<f64>,
    /// Castração simboligênica (Dolto).
    pub castration: f64,
    /// Triangulação da lei (Dolto).
    pub triangulation: f64,
    /// Falta de objeto a (Lacan).
    pub lack: f64,
    /// Injúria somática (Nasio, 32).
    pub injury_somatic: Vec<f64>,
    /// Injúria psíquica (Nasio, 32).
    pub injury_psychic: Vec<f64>,
    /// Pulsão (Nasio-R, 32).
    pub drive_input: Vec<f64>,
    /// Sinais meta regulatórios (6): incerteza, conflito, fadiga, alívio,
    /// alarme, validação — todos em [0,1].
    pub meta: [f64; 6],
}

impl StructuredMesh {
    /// Evolui um ciclo: aplica o operador INRC e depois a dinâmica limitada
    /// dirigida pelo [`CycleDrive`]. Retorna o estado novo.
    pub fn evolve(
        &self,
        s: &StructuredState,
        drive: &CycleDrive,
        op: Operator,
    ) -> StructuredState {
        let mut st = self.apply(s, op);

        // Freud: tanh(0.8 z + 0.3 excitação).
        for i in 0..64 {
            let e = drive.excitation.get(i).copied().unwrap_or(0.0);
            st.segments[0][i] = (0.8 * st.segments[0][i] + 0.3 * e).tanh();
        }
        // Ferenczi: conectividade decai com trauma e reintegra para 0.8.
        let decay = (-1.5 * drive.trauma).exp();
        for v in st.segments[1].iter_mut() {
            let cur = (*v * decay).clamp(0.0, 1.0);
            *v = (cur + 0.05 * (0.8 - cur)).clamp(0.0, 1.0);
        }
        // Klein: tanh(0.8 z + 0.25 agressão).
        st.klein_anxiety = (drive.aggression - 0.3 + drive.trauma * 0.2).max(0.0);
        for v in st.segments[2].iter_mut() {
            *v = (0.8 * *v + 0.25 * drive.aggression).tanh();
        }
        // Winnicott: par com holding/handling.
        let a = drive.holding.clamp(0.0, 1.0);
        let b = 1.0 - a;
        for i in 0..32 {
            let sp = drive.spontaneity.get(i).copied().unwrap_or(0.0);
            st.winnicott_true[i] =
                (0.8 * st.winnicott_true[i] + a * sp + 0.1 * drive.handling).tanh();
            st.winnicott_false[i] =
                (0.7 * st.winnicott_false[i] + b * (sp * 3.0).sin()).tanh();
        }
        // Dolto: corpo puxa para 0.5 e triangulação empurra.
        for v in st.segments[4].iter_mut() {
            let cur = 0.9 * *v + 0.05 * (0.5 - *v);
            *v = (cur - drive.castration * 0.02 + drive.triangulation * 0.02).clamp(0.0, 1.0);
        }
        // Lacan: softmax sobre logits deslocados pela falta.
        let mut logits = st.segments[5].clone();
        for (i, v) in logits.iter_mut().enumerate() {
            *v = 0.7 * *v + if (6..10).contains(&i) { -drive.lack * 0.5 } else { 0.0 };
        }
        let max = logits.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let exps: Vec<f64> = logits.iter().map(|v| (v - max).exp()).collect();
        let sum: f64 = exps.iter().sum();
        st.segments[5] = exps.iter().map(|v| v / sum).collect();
        st.lacan_division = entropy_bits(&st.segments[5]);
        // Groddeck: tensão somática e latente.
        let conflict = (mean_abs(&st.segments[0]) + st.klein_anxiety + st.lacan_division / 4.0) / 3.0;
        st.groddeck_tension =
            (0.85 * st.groddeck_tension + 0.4 * conflict).clamp(0.0, 1.5);
        for v in st.segments[6].iter_mut() {
            *v = st.groddeck_tension.tanh();
        }
        // Nasio Dor: injúrias + excitação global.
        let global = mean_abs(&st.segments[0]);
        for i in 0..32 {
            let inj = drive.injury_somatic.get(i).copied().unwrap_or(0.0)
                + drive.injury_psychic.get(i).copied().unwrap_or(0.0);
            st.segments[7][i] = (0.8 * st.segments[7][i] + inj + 0.1 * global).tanh();
        }
        for v in st.nasio_b.iter_mut() {
            *v = (*v * 0.99).clamp(0.0, 1.0);
        }
        // Nasio Reversibilidade: polaridade da fantasia escala o drive.
        let pol = if st.nasio_rev_polarity == 0.0 { 1.0 } else { st.nasio_rev_polarity };
        for i in 0..32 {
            let d = drive.drive_input.get(i).copied().unwrap_or(0.0);
            st.segments[8][i] = (0.8 * st.segments[8][i] + d * pol).tanh();
        }
        // Seis sub-redes regulatórias: EMA limitada por tanh.
        let meta = [0.9, 0.85, 0.95, 0.8, 0.9, 0.9];
        for (k, m) in meta.iter().enumerate() {
            let idx = 9 + k;
            for v in st.segments[idx].iter_mut() {
                *v = (m * *v + drive.meta[k]).tanh();
            }
        }
        st
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decomposition_is_464_368_96() {
        assert_eq!(class_dim(BlockClass::Clinical), CLINICAL_DIM);
        assert_eq!(class_dim(BlockClass::Regulatory), REGULATORY_DIM);
        assert_eq!(CLINICAL_DIM + REGULATORY_DIM, TOTAL_DIM);
        let mut offset = 0;
        for spec in blocks() {
            assert_eq!(spec.offset, offset, "offset de {}", spec.name);
            offset += spec.dim;
        }
        assert_eq!(offset, 464);
        // Núcleo clássico 272 = F+Fe+K+W+D+L.
        let classical: usize = blocks().iter().take(6).map(|b| b.dim).sum();
        assert_eq!(classical, CLASSICAL_DIM);
        assert_eq!(blocks()[6].dim + blocks()[7].dim + blocks()[8].dim, 96);
    }

    #[test]
    fn compose_and_parse_roundtrip() {
        let mut s = StructuredState::zeros();
        for (idx, spec) in blocks().iter().enumerate() {
            if spec.geometry == Geometry::Pair {
                // Par idêntico: composição com qualquer α devolve o mesmo bloco.
                s.winnicott_true = (0..32).map(|i| 0.01 * (i as f64 + 3.0)).collect();
                s.winnicott_false = s.winnicott_true.clone();
                continue;
            }
            for (j, v) in s.segment_mut(idx).iter_mut().enumerate() {
                *v = 0.01 * (j as f64 + idx as f64);
            }
        }
        let z = s.compose(0.8);
        assert_eq!(z.len(), 464);
        let back = StructuredState::from_composed(&z).unwrap();
        // `from_composed` reconstrói o bloco Winnicott como (z, 0): com α = 1
        // a composição volta a ser exatamente z.
        assert_eq!(back.compose(1.0), z);
    }

    #[test]
    fn n_and_r_are_involutive_per_block() {
        let mesh = StructuredMesh::new();
        let mut s = StructuredState::zeros();
        for (idx, spec) in blocks().iter().enumerate() {
            if spec.geometry == Geometry::Pair {
                continue;
            }
            for (j, v) in s.segment_mut(idx).iter_mut().enumerate() {
                *v = ((j as f64) * 0.3 + idx as f64).sin();
            }
        }
        s.groddeck_tension = 0.37;
        s.nasio_b = (0..1024).map(|i| (i as f64 * 0.01).sin().abs()).collect();
        let c = mesh.contracts(&s);
        assert!(c.n2_ok, "N²: {}", c.max_n2);
        assert!(c.r2_ok, "R²: {}", c.max_r2);
        assert!(c.c_ok, "C: fixed={} lip={}", c.max_c_fixed_point, c.max_c_lipschitz);
        assert!(c.ok());
    }

    #[test]
    fn c_contracts_towards_basal() {
        let mesh = StructuredMesh::new();
        let s = StructuredState::zeros();
        let target = StructuredState::basal();
        let mut cur = s;
        for _ in 0..60 {
            cur = mesh.c(&cur);
        }
        // Winnicott: true converge a 0.5; false a 0. Lacan converge a e0.
        assert!(max_state_diff(&cur, &target) <= 1e-6);
    }

    #[test]
    fn operator_assignment_matches_kilombo() {
        // R do kilombo não toca o FreudNet; C zera o Nasio E.
        let mesh = StructuredMesh::new();
        let mut s = StructuredState::zeros();
        s.segments[0] = vec![0.5; 64];
        s.segments[7] = vec![0.4; 32];
        let r = mesh.r(&s);
        assert_eq!(r.segments[0], s.segments[0]);
        assert_eq!(r.segments[7], s.segments[7].iter().map(|v| -v).collect::<Vec<_>>());
        let c = mesh.c(&s);
        assert!(c.segments[7].iter().all(|v| *v == 0.0));
        assert!(c.segments[0].iter().all(|v| (*v - 0.15).abs() < 1e-12));
    }

    #[test]
    fn map_10d_is_finite_and_bounded() {
        let mesh = StructuredMesh::new();
        let s = StructuredState::zeros();
        let v = mesh.map_10d(&s, 0.8);
        assert_eq!(v.len(), 10);
        assert!(v.iter().all(|x| x.is_finite()));
        assert!(v[6] >= 0.0 && v[6] <= 1.0);
        assert!(v[9] >= 0.0);
    }
}

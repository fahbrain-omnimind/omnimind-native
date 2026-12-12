// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Porte nativo da malha psicanalítica 464D (`mesh_464d.py`) para Rust.
//!
//! A malha é o grupo de Klein `V4 = {I, N, R, C}` agindo em `R^464`:
//!
//! | operador | definição | contrato |
//! |---|---|---|
//! | `I` | `s` | identidade |
//! | `N` | `−s` | involução: `N(N(s)) = s` |
//! | `R` | `W·s` (W ortogonal) | isometria: `‖R(s)‖ = ‖s‖` |
//! | `C` | `−(W·s)` | `N∘R = C` e `N∘C = R` |
//!
//! Note que `R` é uma rotação genérica (`W` ortogonal mas não involutiva):
//! `R² ≠ I` e `C² = R²`; a única involução do grupo é `N`.
//!
//! Contratos formais verificados por [`Mesh464::assert_contracts`]:
//! `res_N2 = max|N(N(s))−s| ≤ 1e-9`, `res_RC = max|N(R(s))−C(s)| ≤ 1e-9`,
//! `w_orth = max|WᵀW−I| ≤ 1e-9`, `|norm_ratio−1| ≤ 1e-9`.
//!
//! A álgebra é *portada* — não há chamada a Python, nem leitura de banco do
//! i5. A âncora ([`Mesh464::read_anchor`]) lê apenas um SQLite **local**
//! configurado explicitamente (`--anchor-db` / `OMNI_MESH_ANCHOR_DB`) e é
//! *fail-open*: ausência devolve `None`, nunca inventa vetor.

use std::path::{Path, PathBuf};

use crate::algebra::{self, Mat};
use crate::anchor::{self, AnchorReading};

/// Dimensão da malha.
pub const DIM: usize = 464;
/// Dimensão da projeção latente.
pub const PROJ_DIM: usize = 64;
/// Semente canônica de `W` (0x20261102).
pub const SEED_W: u64 = 0x2026_1102;
/// Semente canônica de `X64` (0x20261103).
pub const SEED_P: u64 = 0x2026_1103;
/// Tolerância dos contratos formais (idêntica à referência Python).
pub const RESIDUAL_ATOL: f64 = 1e-9;

/// Erros da malha.
#[derive(Debug, thiserror::Error)]
pub enum MeshError {
    /// Vetor com dimensão diferente da esperada (equivalente ao `ValueError`).
    #[error("esperado vetor de dimensão {expected}, recebido {got}")]
    Dimension {
        /// Dimensão esperada.
        expected: usize,
        /// Dimensão recebida.
        got: usize,
    },
    /// Operador INRC desconhecido.
    #[error("operador INRC desconhecido {0:?}; esperado I, N, R ou C")]
    UnknownOperator(String),
    /// Passos de órbita negativos.
    #[error("passos de órbita k devem ser >= 0, recebido {0}")]
    NegativeOrbit(i64),
    /// Contrato algébrico violado.
    #[error("contrato da Mesh464 violado: {name}={value} > {atol}")]
    Contract {
        /// Nome do contrato.
        name: &'static str,
        /// Valor medido.
        value: f64,
        /// Tolerância.
        atol: f64,
    },
    /// Configuração inválida na construção.
    #[error("configuração inválida da malha: {0}")]
    Config(String),
}

/// Métricas de verificação (mesmas chaves da referência Python).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshMetrics {
    /// `max|N(N(s)) − s|`.
    pub res_n2: f64,
    /// `max|N(R(s)) − C(s)|`.
    pub res_rc: f64,
    /// `max|WᵀW − I|`.
    pub w_orth: f64,
    /// `‖R(s)‖ / (‖s‖ + 1e-12)`.
    pub norm_ratio: f64,
}

impl MeshMetrics {
    /// `true` quando todos os contratos estão dentro de [`RESIDUAL_ATOL`].
    pub fn contracts_ok(&self) -> bool {
        self.res_n2 <= RESIDUAL_ATOL
            && self.res_rc <= RESIDUAL_ATOL
            && self.w_orth <= RESIDUAL_ATOL
            && (self.norm_ratio - 1.0).abs() <= RESIDUAL_ATOL
    }

    /// Objeto JSON com as quatro chaves (formato do contrato de runtime).
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "res_N2": self.res_n2,
            "res_RC": self.res_rc,
            "w_orth": self.w_orth,
            "norm_ratio": self.norm_ratio,
        })
    }
}

/// Operadores INRC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    /// Identidade.
    I,
    /// Negação.
    N,
    /// Rotação ortogonal.
    R,
    /// Rotação + negação (`C = N∘R`).
    C,
}

impl Operator {
    /// Parse canônico (`"I" | "N" | "R" | "C"`).
    pub fn parse(op: &str) -> Result<Self, MeshError> {
        match op {
            "I" => Ok(Self::I),
            "N" => Ok(Self::N),
            "R" => Ok(Self::R),
            "C" => Ok(Self::C),
            other => Err(MeshError::UnknownOperator(other.to_string())),
        }
    }

    /// Nome canônico.
    pub fn name(self) -> &'static str {
        match self {
            Self::I => "I",
            Self::N => "N",
            Self::R => "R",
            Self::C => "C",
        }
    }
}

/// Malha 464D com operadores Klein-4 e âncora local opcional.
pub struct Mesh464 {
    dim: usize,
    proj_dim: usize,
    seed_w: u64,
    seed_p: u64,
    w: Mat,
    x64: Mat,
}

impl Mesh464 {
    /// Constrói a malha canônica 464D/64D com a semente canônica de `W`.
    pub fn new(seed_w: u64) -> Result<Self, MeshError> {
        Self::with_seeds(DIM, PROJ_DIM, seed_w, SEED_P)
    }

    /// Construção parametrizada (usada por testes de paridade em dimensão
    /// pequena e por variantes da malha).
    pub fn with_seeds(
        dim: usize,
        proj_dim: usize,
        seed_w: u64,
        seed_p: u64,
    ) -> Result<Self, MeshError> {
        if dim == 0 {
            return Err(MeshError::Config("dim deve ser > 0".into()));
        }
        if proj_dim == 0 || proj_dim > dim {
            return Err(MeshError::Config(format!(
                "proj_dim deve estar em 1..={dim}, recebido {proj_dim}"
            )));
        }
        let w = algebra::seed_matrix(dim, seed_w);
        let x64 = projection_basis(dim, proj_dim, seed_p);
        Ok(Self {
            dim,
            proj_dim,
            seed_w,
            seed_p,
            w,
            x64,
        })
    }

    /// Dimensão `N` (464 na malha canônica).
    pub fn dim(&self) -> usize {
        self.dim
    }

    /// Dimensão da projeção (64 na malha canônica).
    pub fn proj_dim(&self) -> usize {
        self.proj_dim
    }

    /// Semente de `W`.
    pub fn seed_w(&self) -> u64 {
        self.seed_w
    }

    /// Semente de `X64`.
    pub fn seed_p(&self) -> u64 {
        self.seed_p
    }

    /// Matriz `W` (`dim × dim`, ortogonal).
    pub fn w_matrix(&self) -> &Mat {
        &self.w
    }

    /// Matriz `X64` (`proj_dim × dim`, linhas ortonormais).
    pub fn projection_matrix(&self) -> &Mat {
        &self.x64
    }

    fn check(&self, s: &[f64]) -> Result<(), MeshError> {
        if s.len() != self.dim {
            return Err(MeshError::Dimension {
                expected: self.dim,
                got: s.len(),
            });
        }
        Ok(())
    }

    /// Operador `I`: cópia do vetor.
    pub fn i(&self, s: &[f64]) -> Result<Vec<f64>, MeshError> {
        self.check(s)?;
        Ok(s.to_vec())
    }

    /// Operador `N`: `−s`.
    pub fn n(&self, s: &[f64]) -> Result<Vec<f64>, MeshError> {
        self.check(s)?;
        Ok(s.iter().map(|v| -v).collect())
    }

    /// Operador `R`: `W·s`.
    pub fn r(&self, s: &[f64]) -> Result<Vec<f64>, MeshError> {
        self.check(s)?;
        Ok(self.w.mul_vec(s))
    }

    /// Operador `C`: `−(W·s)`.
    pub fn c(&self, s: &[f64]) -> Result<Vec<f64>, MeshError> {
        self.check(s)?;
        let w = self.w.mul_vec(s);
        Ok(w.iter().map(|v| -v).collect())
    }

    /// Aplica um operador por nome (`I`/`N`/`R`/`C`).
    pub fn apply(&self, s: &[f64], op: &str) -> Result<Vec<f64>, MeshError> {
        match Operator::parse(op)? {
            Operator::I => self.i(s),
            Operator::N => self.n(s),
            Operator::R => self.r(s),
            Operator::C => self.c(s),
        }
    }

    /// Aplica um operador já tipado.
    pub fn apply_op(&self, s: &[f64], op: Operator) -> Result<Vec<f64>, MeshError> {
        match op {
            Operator::I => self.i(s),
            Operator::N => self.n(s),
            Operator::R => self.r(s),
            Operator::C => self.c(s),
        }
    }

    /// Órbita `op^k(s)`.
    ///
    /// `N` usa o fechamento de paridade (`k` par → `I`, `k` ímpar → `N`) como
    /// na referência; os demais iteram `k` vezes.
    pub fn orbit(&self, s: &[f64], op: &str, k: i64) -> Result<Vec<f64>, MeshError> {
        if k < 0 {
            return Err(MeshError::NegativeOrbit(k));
        }
        let operator = Operator::parse(op)?;
        let cur = self.i(s)?;
        if operator == Operator::N {
            return if k % 2 == 0 { Ok(cur) } else { self.n(&cur) };
        }
        let mut cur = cur;
        for _ in 0..k {
            cur = self.apply_op(&cur, operator)?;
        }
        Ok(cur)
    }

    /// Projeta `R^464 → R^64`: `X64 · s`.
    pub fn project_64(&self, s464: &[f64]) -> Result<Vec<f64>, MeshError> {
        self.check(s464)?;
        Ok(self.x64.mul_vec(s464))
    }

    /// Sobe `R^64 → R^464` (lift): `X64ᵀ · x64`.
    ///
    /// Devolve `None` quando a dimensão é errada ou há valor não finito —
    /// mesmo contrato *fail-open* da referência (`project_464` → `None`).
    pub fn project_464(&self, x64: &[f64]) -> Option<Vec<f64>> {
        if x64.len() != self.proj_dim || !x64.iter().all(|v| v.is_finite()) {
            return None;
        }
        Some(self.x64.transpose().mul_vec(x64))
    }

    /// Erro de reconstrução da projeção: `max|s − X64ᵀ·X64·s|`.
    pub fn projection_residual(&self, s464: &[f64]) -> Result<f64, MeshError> {
        let p = self.project_64(s464)?;
        let lift = self
            .project_464(&p)
            .ok_or_else(|| MeshError::Config("projeção inválida".into()))?;
        Ok(algebra::max_abs_diff(s464, &lift))
    }

    /// Vetor de prova determinístico (`test_seed`) e as quatro métricas,
    /// exatamente como `Mesh464.verify(test_seed)` da referência.
    pub fn verify(&self, test_seed: u64) -> MeshMetrics {
        let mut rng = algebra::rng_from_seed(test_seed);
        let s = algebra::normal_vector(&mut rng, self.dim);
        let ns = self.n(&s).unwrap();
        let nns = self.n(&ns).unwrap();
        let res_n2 = algebra::max_abs_diff(&nns, &s);
        let nr = self.n(&self.r(&s).unwrap()).unwrap();
        let res_rc = algebra::max_abs_diff(&nr, &self.c(&s).unwrap());
        let w_orth = self.w.gram_identity_deviation();
        let nv = algebra::norm(&self.r(&s).unwrap());
        let norm_ratio = nv / (algebra::norm(&s) + 1e-12);
        MeshMetrics {
            res_n2,
            res_rc,
            w_orth,
            norm_ratio,
        }
    }

    /// Contratos sobre um vetor de estado concreto (usado por ciclo).
    pub fn contracts_for(&self, s: &[f64]) -> Result<MeshMetrics, MeshError> {
        self.check(s)?;
        let ns = self.n(s)?;
        let nns = self.n(&ns)?;
        let res_n2 = algebra::max_abs_diff(&nns, s);
        let nr = self.n(&self.r(s)?)?;
        let res_rc = algebra::max_abs_diff(&nr, &self.c(s)?);
        let norm_ratio = algebra::norm(&self.r(s)?) / (algebra::norm(s) + 1e-12);
        Ok(MeshMetrics {
            res_n2,
            res_rc,
            w_orth: self.w_orth(),
            norm_ratio,
        })
    }

    /// `max|WᵀW − I|` (recalculado a cada chamada; paralelo).
    pub fn w_orth(&self) -> f64 {
        self.w.gram_identity_deviation()
    }

    /// `assert_contracts`: `Err` se qualquer contrato exceder a tolerância.
    pub fn assert_contracts(&self) -> Result<MeshMetrics, MeshError> {
        let m = self.verify(12345);
        for (name, value) in [
            ("res_N2", m.res_n2),
            ("res_RC", m.res_rc),
            ("w_orth", m.w_orth),
        ] {
            if value > RESIDUAL_ATOL {
                return Err(MeshError::Contract {
                    name,
                    value,
                    atol: RESIDUAL_ATOL,
                });
            }
        }
        if (m.norm_ratio - 1.0).abs() > RESIDUAL_ATOL {
            return Err(MeshError::Contract {
                name: "norm_ratio",
                value: m.norm_ratio,
                atol: RESIDUAL_ATOL,
            });
        }
        Ok(m)
    }

    /// Vetor-base determinístico quando não há âncora local.
    ///
    /// `normalize(W[:,0] + W[:,1])` — derivado da própria malha, nunca de
    /// dado externo.
    pub fn basis_state(&self) -> Vec<f64> {
        let a = self.w.col(0);
        let b = self.w.col(1);
        let summed: Vec<f64> = a.iter().zip(b.iter()).map(|(x, y)| x + y).collect();
        algebra::normalize(&summed)
    }

    /// Lê a âncora local (fail-open, somente SQLite **desta** máquina).
    pub fn read_anchor(&self, db_path: Option<&Path>) -> Option<AnchorReading> {
        anchor::read_anchor(self.dim, db_path)
    }

    /// Caminho da âncora resolvido (explícito ou `OMNI_MESH_ANCHOR_DB`).
    pub fn anchor_db_path(db_path: Option<&Path>) -> Option<PathBuf> {
        anchor::resolve_anchor_db(db_path)
    }

    /// Lista de floats com a mesma formatação `%.12g` da referência Python
    /// (`to_list`): cada valor é arredondado a 12 dígitos significativos.
    pub fn to_list(&self, v: &[f64]) -> Vec<f64> {
        v.iter().map(|x| g12_value(*x)).collect()
    }
}

/// Base ortonormal da projeção: `X64 = Qᵀ` onde `Q` (`dim × proj_dim`) é a
/// QR reduzida de uma matriz gaussiana determinística.
pub fn projection_basis(dim: usize, proj_dim: usize, seed: u64) -> Mat {
    let mut rng = algebra::rng_from_seed(seed);
    let mut a = Mat::zeros(dim, proj_dim);
    for j in 0..proj_dim {
        let col = algebra::normal_vector(&mut rng, dim);
        for (i, v) in col.iter().enumerate() {
            a.set(i, j, *v);
        }
    }
    let (q, _r) = algebra::qr_reduced(&a);
    q.transpose()
}

/// Formata `x` como Python `"%.12g"`.
pub fn g12(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x.is_sign_negative() { "-inf".into() } else { "inf".into() };
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let neg = x.is_sign_negative();
    let a = x.abs();
    let sci = format!("{:.*e}", 11, a); // 12 dígitos significativos
    let (mant, exp_str) = sci.split_once('e').expect("notação científica");
    let exp: i32 = exp_str.parse().expect("expoente");
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let body = if (-4..12).contains(&exp) {
        // Notação fixa: o primeiro dígito fica na casa 10^exp.
        let int_len = exp + 1;
        if int_len <= 0 {
            format!("0.{}{}", "0".repeat((-int_len) as usize), digits)
        } else if int_len as usize >= digits.len() {
            let mut s = digits.clone();
            s.push_str(&"0".repeat(int_len as usize - digits.len()));
            s
        } else {
            let (head, tail) = digits.split_at(int_len as usize);
            format!("{head}.{tail}")
        }
    } else {
        let frac = digits[1..].trim_end_matches('0');
        let mant = if frac.is_empty() {
            digits[..1].to_string()
        } else {
            format!("{}.{}", &digits[..1], frac)
        };
        format!(
            "{mant}e{}{:02}",
            if exp < 0 { '-' } else { '+' },
            exp.abs()
        )
    };
    // Remove zeros à direita (parte fracionária) e ponto final — apenas na
    // notação fixa; na científica o expoente já foi formatado.
    let trimmed = if body.contains('e') {
        body
    } else if body.contains('.') {
        let t = body.trim_end_matches('0');
        t.trim_end_matches('.').to_string()
    } else {
        body
    };
    if neg {
        format!("-{trimmed}")
    } else {
        trimmed
    }
}

/// Valor `f64` correspondente a `g12` (o que `to_list` devolve após o
/// round-trip string→float da referência).
pub fn g12_value(x: f64) -> f64 {
    g12(x).parse::<f64>().unwrap_or(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_mesh_satisfies_group_identities() {
        let mesh = Mesh464::with_seeds(12, 4, 5, 6).unwrap();
        let mut rng = algebra::rng_from_seed(99);
        let s = algebra::normal_vector(&mut rng, 12);
        let id = mesh.i(&s).unwrap();
        assert_eq!(id, s);
        let n2 = mesh.n(&mesh.n(&s).unwrap()).unwrap();
        assert!(algebra::max_abs_diff(&n2, &s) <= 1e-12);
        let nr = mesh.n(&mesh.r(&s).unwrap()).unwrap();
        let c = mesh.c(&s).unwrap();
        assert_eq!(nr, c, "N∘R deve ser bit a bit igual a C");
        // N∘C = R (negação de C devolve a rotação).
        let nc = mesh.n(&mesh.c(&s).unwrap()).unwrap();
        assert_eq!(nc, mesh.r(&s).unwrap(), "N∘C deve ser R");
        assert!(mesh.w_matrix().gram_identity_deviation() <= 1e-12);
    }

    #[test]
    fn g12_matches_python_percent_g() {
        let cases = [
            (0.1, "0.1"),
            (1.0 / 3.0, "0.333333333333"),
            (2.0 / 3.0, "0.666666666667"),
            (1e-5, "1e-05"),
            (1e-4, "0.0001"),
            (123456789012345.0, "1.23456789012e+14"),
            (1e20, "1e+20"),
            (0.0, "0"),
            (-0.0, "-0"),
            (464.0, "464"),
            (1.5e300, "1.5e+300"),
            (0.9999999999999, "1"),
            (1234567890123.0, "1.23456789012e+12"),
            (1.2039485768493, "1.20394857685"),
            (-0.000123456789012345, "-0.000123456789012"),
        ];
        for (v, want) in cases {
            assert_eq!(g12(v), want, "g12({v:?})");
        }
    }

    #[test]
    fn to_list_roundtrips_to_12_significant_digits() {
        let vals = [0.1f64, 1.0 / 7.0, -3.141592653589793, 2.718281828459045e-9];
        let mesh = Mesh464::with_seeds(8, 2, 1, 2).unwrap();
        let out = mesh.to_list(&vals);
        for (src, dst) in vals.iter().zip(out.iter()) {
            assert_eq!(g12_value(*src), *dst);
            let s = g12(*src);
            assert_eq!(dst.to_string().parse::<f64>().unwrap(), s.parse::<f64>().unwrap());
        }
    }
}

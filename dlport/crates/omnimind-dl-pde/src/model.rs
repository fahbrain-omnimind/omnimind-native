//! Modelo reação-difusão de plâncton do artigo 10 (Gupta et al., 2020).
//!
//! As equações são as Eq. (5) do artigo, com os parâmetros da Eq. (29)/Tabela 1:
//!
//! ```text
//! du/dt = r1*u*(1 - u/K1) - alpha1*u*w/(m1 + u)
//! dv/dt = r2*v*(1 - v/K2) - alpha2*v*w/(m2 + v)
//! dw/dt = beta1*u*w/(m1 + u) - beta2*v*w/(m2 + v) - c*w
//! ```
//!
//! O modelo tem dois grupos de fitoplâncton (`u`, `v`) e um zooplâncton (`w`);
//! a Eq. (29) não contém um terceiro `r` de crescimento. Os parâmetros são
//! exigidos com provenance/hash: não há defaults numéricos "de memória".
//!
//! # Figuras
//!
//! * Fig. 1: `d3` em `{0.5, 0.6, 0.7}` (difusão do zooplâncton).
//! * Fig. 2: `d3 = 0.1`.
//!
//! Resultados de uma figura não podem rotular a outra; veja
//! [`validate_figure_metadata`](crate::turing::validate_figure_metadata).

use nalgebra::DMatrix;
use omnimind_dl_core::{DlError, Provenance, SourceId};
use omnimind_dl_dyn::Rhs;

pub const FIGURE1: &str = "Fig. 1";
pub const FIGURE2: &str = "Fig. 2";

/// Hash SHA-256 do texto canônico da Eq. (29)/Tabela 1 usado nos construtores
/// verificados. É o hash da fonte, não um parâmetro derivado.
pub const EQ29_SOURCE_SHA256: [u8; 32] = [
    0x3c, 0xea, 0x32, 0x6e, 0x58, 0xf8, 0xdc, 0xd6, 0x3e, 0xea, 0x53, 0x6a, 0x9f, 0x48, 0xd5, 0xbe,
    0x05, 0x51, 0x73, 0xc9, 0xcb, 0xe0, 0x23, 0x8a, 0x6a, 0xfd, 0x12, 0xe9, 0xac, 0x13, 0xbb, 0x87,
];

/// Números exatos da Eq. (29)/Tabela 1. Só `d3` muda entre Fig. 1 e Fig. 2.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(non_snake_case)]
pub struct Eq29Numeric {
    pub r1: f64,
    pub r2: f64,
    pub K1: f64,
    pub K2: f64,
    pub alpha1: f64,
    pub alpha2: f64,
    pub m1: f64,
    pub m2: f64,
    pub beta1: f64,
    pub beta2: f64,
    pub c: f64,
    pub d1: f64,
    pub d2: f64,
    pub d3: f64,
}

impl Eq29Numeric {
    /// Fig. 1: `d3 = 0.5` (o artigo também usa 0.6/0.7 na mesma figura).
    pub const FIGURE1: Self = Self {
        r1: 0.4632,
        r2: 0.4425,
        K1: 305.0,
        K2: 200.0,
        alpha1: 0.6625,
        alpha2: 0.435,
        m1: 45.0,
        m2: 30.0,
        beta1: 0.516,
        beta2: 0.198,
        c: 0.109,
        d1: 0.01,
        d2: 0.01,
        d3: 0.5,
    };

    /// Fig. 2: `d3 = 0.1`.
    pub const FIGURE2: Self = Self {
        r1: 0.4632,
        r2: 0.4425,
        K1: 305.0,
        K2: 200.0,
        alpha1: 0.6625,
        alpha2: 0.435,
        m1: 45.0,
        m2: 30.0,
        beta1: 0.516,
        beta2: 0.198,
        c: 0.109,
        d1: 0.01,
        d2: 0.01,
        d3: 0.1,
    };

    /// Valida finitude e positividade física de todos os parâmetros.
    pub fn validate(self) -> Result<(), DlError> {
        let fields: [(&'static str, f64); 14] = [
            ("r1", self.r1),
            ("r2", self.r2),
            ("K1", self.K1),
            ("K2", self.K2),
            ("alpha1", self.alpha1),
            ("alpha2", self.alpha2),
            ("m1", self.m1),
            ("m2", self.m2),
            ("beta1", self.beta1),
            ("beta2", self.beta2),
            ("c", self.c),
            ("d1", self.d1),
            ("d2", self.d2),
            ("d3", self.d3),
        ];
        for (name, value) in fields {
            if !value.is_finite() {
                return Err(DlError::InvalidInput {
                    field: name,
                    reason: "non-finite parameter",
                });
            }
            if value <= 0.0 {
                return Err(DlError::InvalidInput {
                    field: name,
                    reason: "non-positive parameter",
                });
            }
        }
        Ok(())
    }
}

/// Parâmetros do artigo 10 com metadados de figura e provenance.
#[derive(Debug, Clone)]
#[allow(non_snake_case)]
pub struct PlanktonParams {
    pub r1: f64,
    pub r2: f64,
    pub K1: f64,
    pub K2: f64,
    pub alpha1: f64,
    pub alpha2: f64,
    pub m1: f64,
    pub m2: f64,
    pub beta1: f64,
    pub beta2: f64,
    pub c: f64,
    pub d1: f64,
    pub d2: f64,
    pub d3: f64,
    /// "Fig. 1" (d3 0.5–0.7) ou "Fig. 2" (d3 0.1).
    pub figure_id: &'static str,
    /// Provenance obrigatória; `sha256` deve estar presente para construção verificada.
    pub provenance: Provenance,
}

impl PlanktonParams {
    /// Valida todos os numéricos (finitos e > 0) após mutações diretas.
    pub fn validate_numeric(&self) -> Result<(), DlError> {
        let fields: [(&'static str, f64); 14] = [
            ("r1", self.r1),
            ("r2", self.r2),
            ("K1", self.K1),
            ("K2", self.K2),
            ("alpha1", self.alpha1),
            ("alpha2", self.alpha2),
            ("m1", self.m1),
            ("m2", self.m2),
            ("beta1", self.beta1),
            ("beta2", self.beta2),
            ("c", self.c),
            ("d1", self.d1),
            ("d2", self.d2),
            ("d3", self.d3),
        ];
        for (name, value) in fields {
            if !value.is_finite() {
                return Err(DlError::InvalidInput {
                    field: name,
                    reason: "non-finite parameter",
                });
            }
            if value <= 0.0 {
                return Err(DlError::InvalidInput {
                    field: name,
                    reason: "non-positive parameter",
                });
            }
        }
        Ok(())
    }

    /// Constrói a partir de números e provenance. Exige hash de fonte e recusa
    /// provenance sintética. A figura é derivada de `d3` e validada.
    pub fn from_verified_source(
        numeric: Eq29Numeric,
        provenance: Provenance,
    ) -> Result<Self, DlError> {
        if provenance.sha256.is_none() {
            return Err(DlError::NotReconstructed {
                artifact: "PlanktonParams/source hash",
            });
        }
        if provenance.synthetic {
            return Err(DlError::SyntheticNotAllowed);
        }
        numeric.validate()?;

        let figure_id = match numeric.d3 {
            d if (d - 0.1).abs() <= 1e-12 => FIGURE2,
            d if (0.5..=0.7).contains(&d) => FIGURE1,
            _d => {
                return Err(DlError::InvalidInput {
                    field: "d3",
                    reason: "d3 must be 0.1 (Fig. 2) or 0.5/0.6/0.7 (Fig. 1)",
                })
            }
        };

        let p = Self {
            r1: numeric.r1,
            r2: numeric.r2,
            K1: numeric.K1,
            K2: numeric.K2,
            alpha1: numeric.alpha1,
            alpha2: numeric.alpha2,
            m1: numeric.m1,
            m2: numeric.m2,
            beta1: numeric.beta1,
            beta2: numeric.beta2,
            c: numeric.c,
            d1: numeric.d1,
            d2: numeric.d2,
            d3: numeric.d3,
            figure_id,
            provenance,
        };
        p.validate_figure_metadata()?;
        Ok(p)
    }

    /// Conjunto verificado da Fig. 1 (`d3 = 0.5`).
    pub fn eq29_figure1() -> Result<Self, DlError> {
        Self::from_verified_source(Eq29Numeric::FIGURE1, verified_provenance())
    }

    /// Conjunto verificado da Fig. 2 (`d3 = 0.1`).
    pub fn eq29_figure2() -> Result<Self, DlError> {
        Self::from_verified_source(Eq29Numeric::FIGURE2, verified_provenance())
    }

    /// Recusa figura incompatível com `d3` (F6.4).
    pub fn validate_figure_metadata(&self) -> Result<(), DlError> {
        match self.figure_id {
            FIGURE1 if (0.5..=0.7).contains(&self.d3) => Ok(()),
            FIGURE1 => Err(DlError::ContradictsSource {
                field: "figure_id/d3",
                source: "Gupta 2020 Fig. 1 (d3 in 0.5-0.7)",
            }),
            FIGURE2 if (self.d3 - 0.1).abs() <= 1e-12 => Ok(()),
            FIGURE2 => Err(DlError::ContradictsSource {
                field: "figure_id/d3",
                source: "Gupta 2020 Fig. 2 (d3 = 0.1)",
            }),
            other => Err(DlError::InvalidInput {
                field: "figure_id",
                reason: other,
            }),
        }
    }
}

/// Construtor verificado da Fig. 1 como função livre (conveniência de API).
pub fn eq29_figure1() -> Result<PlanktonParams, DlError> {
    PlanktonParams::eq29_figure1()
}

/// Construtor verificado da Fig. 2 como função livre (conveniência de API).
pub fn eq29_figure2() -> Result<PlanktonParams, DlError> {
    PlanktonParams::eq29_figure2()
}

fn verified_provenance() -> Provenance {
    Provenance {
        source: SourceId::Paper(
            "Gupta et al. 2020, IAEES Computational Ecology and Software 10(2):59-73",
        ),
        sha256: Some(EQ29_SOURCE_SHA256),
        // Eq. (29)/Tabela 1 e Fig. 1 no texto extraído do PDF.
        rows: Some(780..811),
        code_commit: None,
        synthetic: false,
    }
}

/// Lado direito do sistema de Eq. (5).
pub struct PlanktonRhs {
    pub p: PlanktonParams,
}

impl PlanktonRhs {
    pub fn new(p: PlanktonParams) -> Self {
        Self { p }
    }
}

impl Rhs for PlanktonRhs {
    fn rhs(&self, _t: f64, y: &[f64]) -> Result<Vec<f64>, DlError> {
        let [u, v, w] = unpack_state(y)?;
        Ok(vec![
            self.p.r1 * u * (1.0 - u / self.p.K1) - self.p.alpha1 * u * w / (self.p.m1 + u),
            self.p.r2 * v * (1.0 - v / self.p.K2) - self.p.alpha2 * v * w / (self.p.m2 + v),
            self.p.beta1 * u * w / (self.p.m1 + u)
                - self.p.beta2 * v * w / (self.p.m2 + v)
                - self.p.c * w,
        ])
    }

    fn jacobian(&self, _t: f64, y: &[f64]) -> Result<Vec<Vec<f64>>, DlError> {
        let y3 = unpack_state(y)?;
        let m = plankton_jacobian(&self.p, &y3)?;
        Ok((0..3)
            .map(|i| (0..3).map(|j| m[(i, j)]).collect())
            .collect())
    }
}

/// Avalia o lado direito para um estado `[u, v, w]`.
pub fn plankton_rhs(p: &PlanktonParams, y: &[f64]) -> Result<[f64; 3], DlError> {
    let [u, v, w] = unpack_state(y)?;
    Ok([
        p.r1 * u * (1.0 - u / p.K1) - p.alpha1 * u * w / (p.m1 + u),
        p.r2 * v * (1.0 - v / p.K2) - p.alpha2 * v * w / (p.m2 + v),
        p.beta1 * u * w / (p.m1 + u) - p.beta2 * v * w / (p.m2 + v) - p.c * w,
    ])
}

/// Autovalores/jacobiano do artigo (Eq. 17) em um equilíbrio `e = [u, v, w]`.
pub fn plankton_jacobian(p: &PlanktonParams, e: &[f64; 3]) -> Result<DMatrix<f64>, DlError> {
    let [u, v, w] = unpack_state(e)?;
    let a11 = p.r1 * (1.0 - 2.0 * u / p.K1) - p.alpha1 * w * p.m1 / (p.m1 + u).powi(2);
    let a13 = -p.alpha1 * u / (p.m1 + u);
    let a22 = p.r2 * (1.0 - 2.0 * v / p.K2) - p.alpha2 * w * p.m2 / (p.m2 + v).powi(2);
    let a23 = -p.alpha2 * v / (p.m2 + v);
    let a31 = p.beta1 * w * p.m1 / (p.m1 + u).powi(2);
    let a32 = -p.beta2 * w * p.m2 / (p.m2 + v).powi(2);
    let a33 = p.beta1 * u / (p.m1 + u) - p.beta2 * v / (p.m2 + v) - p.c;

    Ok(DMatrix::from_row_slice(
        3,
        3,
        &[a11, 0.0, a13, 0.0, a22, a23, a31, a32, a33],
    ))
}

fn unpack_state(y: &[f64]) -> Result<[f64; 3], DlError> {
    if y.len() != 3 {
        return Err(DlError::InvalidInput {
            field: "y",
            reason: "expected 3 state components (u, v, w)",
        });
    }
    let [u, v, w] = [y[0], y[1], y[2]];
    if [u, v, w].iter().any(|x| !x.is_finite()) {
        return Err(DlError::InvalidInput {
            field: "y",
            reason: "non-finite state",
        });
    }
    if [u, v, w].iter().any(|x| *x < 0.0) {
        return Err(DlError::InvalidInput {
            field: "y",
            reason: "negative population (unphysical)",
        });
    }
    Ok([u, v, w])
}

/// Todos os equilíbrios não negativos: E0, E1, E2, plano uv, E4 (quando existe)
/// e E5 (equilíbrio interior, quando existe).
pub fn plankton_equilibria(p: &PlanktonParams) -> Result<Vec<[f64; 3]>, DlError> {
    p.validate_figure_metadata()?;

    let mut eqs = vec![
        [0.0, 0.0, 0.0],
        [p.K1, 0.0, 0.0],
        [0.0, p.K2, 0.0],
        // Plano uv: (K1, K2, 0).
        [p.K1, p.K2, 0.0],
    ];

    // E4 no plano uw: u = c*m1/(beta1-c), w = (r1/alpha1)*u*(1 - u/K1).
    if p.beta1 > p.c && p.K1 * (p.beta1 - p.c) / p.c > p.m1 {
        let u = p.c * p.m1 / (p.beta1 - p.c);
        let w = (p.r1 / p.alpha1) * u * (1.0 - u / p.K1);
        if u > 0.0 && w > 0.0 && u < p.K1 {
            eqs.push([u, 0.0, w]);
        }
    }

    if let Some(e5) = interior_equilibrium(p) {
        eqs.push(e5);
    }

    Ok(eqs)
}

fn u1a(p: &PlanktonParams) -> Option<f64> {
    let disc = (p.m1 - p.K1).powi(2)
        - 4.0 * (p.K1 / (p.r1 * p.alpha2)) * (p.alpha1 * p.r2 * p.m2 - p.alpha2 * p.r1 * p.m1);
    if !disc.is_finite() || disc < 0.0 {
        return None;
    }
    Some((-(p.m1 - p.K1) + disc.sqrt()) / 2.0)
}

fn f1_f2(p: &PlanktonParams, u: f64, v: f64) -> [f64; 2] {
    let f1 = p.r1 * p.alpha2 * (1.0 - u / p.K1) * (p.m1 + u)
        - p.r2 * p.alpha1 * (1.0 - v / p.K2) * (p.m2 + v);
    let f2 = p.beta1 * u / (p.m1 + u) - p.beta2 * v / (p.m2 + v) - p.c;
    [f1, f2]
}

/// Resolve F1(u,v)=F2(u,v)=0 (Eqs. 7a/7b) e monta E5=(u*,v*,w*).
///
/// A existência unica exige `u1b < u1a` (Eqs. 11 e texto após 7b). Retorna
/// `None` quando o interior não existe; o chamador mantém os equilíbrios de
/// fronteira.
fn interior_equilibrium(p: &PlanktonParams) -> Option<[f64; 3]> {
    if p.beta1 <= p.c {
        return None;
    }
    let u1b = p.c * p.m1 / (p.beta1 - p.c);
    let u1a = u1a(p)?;
    if !(u1b < u1a) {
        return None;
    }

    let n = 60;
    let mut found: Option<[f64; 3]> = None;
    for i in 0..n {
        for j in 0..n {
            let u0 = p.K1 * ((i as f64) + 0.5) / n as f64;
            let v0 = p.K2 * ((j as f64) + 0.5) / n as f64;
            let Some([u, v]) = newtons_interior(p, u0, v0) else {
                continue;
            };
            let w = p.r1 * (1.0 - u / p.K1) * (p.m1 + u) / p.alpha1;
            if w <= 0.0 || !w.is_finite() {
                continue;
            }
            let f = f1_f2(p, u, v);
            let res_b = (p.r2 * (1.0 - v / p.K2) - p.alpha2 * w / (p.m2 + v)).abs();
            let res_c = (p.beta1 * u / (p.m1 + u) - p.beta2 * v / (p.m2 + v) - p.c).abs();
            if f[0].abs() < 1e-10 && f[1].abs() < 1e-10 && res_b < 1e-9 && res_c < 1e-9 {
                match found {
                    None => found = Some([u, v, w]),
                    Some(e) => {
                        // O artigo garante unicidade sob u1b < u1a; se houver
                        // mais de uma, mantém a primeira de resíduo menor.
                        if (e[0] - u).abs() > 1e-7 || (e[1] - v).abs() > 1e-7 {
                            let f2 = f1_f2(p, u, v);
                            let score = f2[0].abs() + f2[1].abs();
                            let e_score = {
                                let fe = f1_f2(p, e[0], e[1]);
                                fe[0].abs() + fe[1].abs()
                            };
                            if score < e_score {
                                found = Some([u, v, w]);
                            }
                        }
                    }
                }
            }
        }
    }
    found
}

fn newtons_interior(p: &PlanktonParams, mut u: f64, mut v: f64) -> Option<[f64; 2]> {
    let h = 1e-7;
    for _ in 0..80 {
        let f = f1_f2(p, u, v);
        if f[0].abs() < 1e-14 && f[1].abs() < 1e-14 {
            return Some([u, v]);
        }

        let f1p = f1_f2(p, u + h, v)[0];
        let f1m = f1_f2(p, u - h, v)[0];
        let f2p = f1_f2(p, u + h, v)[1];
        let f2m = f1_f2(p, u - h, v)[1];
        let j00 = (f1p - f1m) / (2.0 * h);
        let j10 = (f2p - f2m) / (2.0 * h);

        let f1p2 = f1_f2(p, u, v + h)[0];
        let f1m2 = f1_f2(p, u, v - h)[0];
        let f2p2 = f1_f2(p, u, v + h)[1];
        let f2m2 = f1_f2(p, u, v - h)[1];
        let j01 = (f1p2 - f1m2) / (2.0 * h);
        let j11 = (f2p2 - f2m2) / (2.0 * h);

        let det = j00 * j11 - j01 * j10;
        if !det.is_finite() || det.abs() < 1e-18 {
            return None;
        }
        let du = (j11 * f[0] - j01 * f[1]) / det;
        let dv = (-j10 * f[0] + j00 * f[1]) / det;
        u -= du;
        v -= dv;
        if !u.is_finite() || !v.is_finite() || u <= 0.0 || v <= 0.0 {
            return None;
        }
        if du.abs() < 1e-15 && dv.abs() < 1e-15 {
            let f2 = f1_f2(p, u, v);
            if f2[0].abs() < 1e-11 && f2[1].abs() < 1e-11 {
                return Some([u, v]);
            }
            return None;
        }
    }
    None
}

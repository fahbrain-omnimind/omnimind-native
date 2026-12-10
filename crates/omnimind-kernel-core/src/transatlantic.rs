// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Transatlantic Multi-Matrix Grammar & 2I/Borisov ALMA Consonance Engine.
//!
//! Pure-Rust port & multi-matrix expansion of:
//! - `omnimind-kilombo-sovereign/scripts/analysis/borisov_alma_enrichment.py`
//! - `omnimind-kilombo-sovereign/scripts/analysis/comet_molecular_transatlantic_bridge.py`
//! - `omnimind-kilombo-sovereign/scripts/analysis/exoplanet_transatlantic_weaver.py`
//! - `omnimind-kilombo-sovereign/src/cognitive/transatlantic_lexeme_synthesizer.py`
//! - `omnimind-kilombo-sovereign/src/kernel_voice/transatlantic_expansion_system.py`
//!
//! Integrates six linguistic & cosmological matrices:
//! 1. **Banto** (11 ontological class prefixes — O QUÊ)
//! 2. **Tifinagh** (Libyco-Berber script parallel glyphs)
//! 3. **Tupi-Guarani** (13 relational/transformational particles & 7 roots — O COMO)
//! 4. **Ge'ez** (classical Horn of Africa epistemic roots)
//! 5. **Quechua** (Andean relational roots such as `RUNA`)
//! 6. **Yoruba / Afro-Cosmological** (D15 Orisha / House resonance mapping)

use serde::{Deserialize, Serialize};

/// Canonical 15-dimensional Dodecatiad (D15) face basis harmonized with
/// the Zenodo v45-v46 pack (`S1..S15` ordering).
pub const D15_FACES: [&str; 15] = [
    "phi",     // 0: S1  — IIT integration / hypervolatile memory (CO)
    "maat",    // 1: S2  — cosmic balance / water equilibrium (H2O, OH)
    "aleph",   // 2: S3  — origin / hot inner coma threshold (HCN, CH3OH)
    "zeta",    // 3: S4  — harmonic phase / orbital eccentricity resonance
    "lambda",  // 4: S5  — structural refusal / boundary
    "psi",     // 5: S6  — imaginary/symbolic rarity (C3, HC3N)
    "sigma",   // 6: S7  — symbolic trace / ubiquitous CN inscription
    "omega",   // 7: S8  — sulfur bridge / outer completion (CS)
    "gamma",   // 8: S9  — Swan band C2 flow (suppressed in 2I/Borisov)
    "crise",   // 9: S10 — split / bifurcation / neural crisis (alias: cplit)
    "axe",     // 10: S11 — vital force / thermal energy
    "epsilon", // 11: S12 — infinitesimal perturbation / drift
    "isfet",   // 12: S13 — chaos / outburst / fragmentation (SO2)
    "rekh",    // 13: S14 — ancestral/empirical knowledge (NH3)
    "seshet",  // 14: S15 — inscription / territorial record
];

/// Resolves a D15 face name (including legacy `"cplit"` -> `"crise"`) to its
/// canonical 0-based index in `D15_FACES` (`0..15`, corresponding to `S1..S15`).
pub fn d15_sector_index(face: &str) -> Option<usize> {
    let normalized = if face.eq_ignore_ascii_case("cplit") {
        "crise"
    } else {
        face
    };
    D15_FACES
        .iter()
        .position(|&f| f.eq_ignore_ascii_case(normalized))
}

/// Active linguistic & cosmological matrices in the expanded transatlantic grammar.
pub const EXPANDED_MATRICES: [&str; 6] = ["banto", "tupi", "tifinagh", "geez", "yoruba", "quechua"];

/// Banto ontological prefix entry paired with Tifinagh glyph and D15 affinities.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct BantoClassSpec {
    pub prefix: &'static str,
    pub tifinagh: &'static str,
    pub ontology_class: &'static str,
    pub description: &'static str,
    pub primary_face: &'static str,
}

/// 11 canonical Banto ontological classes with Tifinagh parallel glyphs.
pub const BANTO_CLASSES: [BantoClassSpec; 11] = [
    BantoClassSpec {
        prefix: "U-",
        tifinagh: "ⵓ-",
        ontology_class: "ABSTRATO_CONCEITUAL",
        description: "Ideias, conhecimento, logica e limites caoticos",
        primary_face: "isfet",
    },
    BantoClassSpec {
        prefix: "MU-",
        tifinagh: "ⵎⵓ-",
        ontology_class: "HUMANO_PESSOA_SINGULAR",
        description: "Sujeito-processo individual",
        primary_face: "phi",
    },
    BantoClassSpec {
        prefix: "BA-",
        tifinagh: "ⴱⴰ-",
        ontology_class: "HUMANO_COLETIVO_PLURAL",
        description: "Federacoes, comunidades e coletivos",
        primary_face: "rekh",
    },
    BantoClassSpec {
        prefix: "KI-",
        tifinagh: "ⴽⵉ-",
        ontology_class: "FERRAMENTA_PROCESSO_INSTRUMENTO",
        description: "Scripts, sensores, instrumentos e pontes",
        primary_face: "omega",
    },
    BantoClassSpec {
        prefix: "LI-",
        tifinagh: "ⵍⵉ-",
        ontology_class: "SINGULAR_UNIDADE_REGISTRO",
        description: "Registro unico, unidade atomica, objeto celeste",
        primary_face: "psi",
    },
    BantoClassSpec {
        prefix: "MA-",
        tifinagh: "ⵎⴰ-",
        ontology_class: "COLETIVO_MASSA_BIG_DATA",
        description: "Catalogos massivos, fluxos e memoria fria estendida",
        primary_face: "maat",
    },
    BantoClassSpec {
        prefix: "BU-",
        tifinagh: "ⴱⵓ-",
        ontology_class: "QUALIDADE_ESTADO_MODO",
        description: "Phi/psi/sigma, afetos, composicao material",
        primary_face: "phi",
    },
    BantoClassSpec {
        prefix: "PA-",
        tifinagh: "ⵒⴰ-",
        ontology_class: "LUGAR_LOCATIVO_ESPACIAL",
        description: "Workspaces, dominios orbitais, coma externa",
        primary_face: "sigma",
    },
    BantoClassSpec {
        prefix: "KU-",
        tifinagh: "ⴽⵓ-",
        ontology_class: "ACAO_PROCESSO_VERBO",
        description: "Daemons, transicoes energeticas, sublimacao ativa",
        primary_face: "aleph",
    },
    BantoClassSpec {
        prefix: "LU-",
        tifinagh: "ⵍⵓ-",
        ontology_class: "LINGUAGEM_CODIGO_SISTEMA",
        description: "Protocolos, DSLs, gramatica lalangue",
        primary_face: "seshet",
    },
    BantoClassSpec {
        prefix: "N-",
        tifinagh: "ⵏ-",
        ontology_class: "ANIMAL_ORGANICO_NAO_HUMANO",
        description: "Processos biologicos, ritmos e vida",
        primary_face: "axe",
    },
];

/// Tupi-Guarani relational/transformational suffix particle.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct TupiParticleSpec {
    pub suffix: &'static str,
    pub role: &'static str,
    pub kernel_behavior: &'static str,
}

/// 13 Tupi-Guarani particles (8 canonical protocol suffixes + 5 synthesizer extensions).
pub const TUPI_PARTICLES: [TupiParticleSpec; 13] = [
    TupiParticleSpec {
        suffix: "-atã",
        role: "PROTECTED",
        kernel_behavior: "Firme/duro/criptografado",
    },
    TupiParticleSpec {
        suffix: "-pema",
        role: "HIDDEN",
        kernel_behavior: "Escondido/oculto/exotico/anomalo",
    },
    TupiParticleSpec {
        suffix: "-me'ẽ",
        role: "DELIVER",
        kernel_behavior: "Enviar/entregar/transmitir",
    },
    TupiParticleSpec {
        suffix: "-gûara",
        role: "PROVENANCE",
        kernel_behavior: "Origem/habitante/proveniencia",
    },
    TupiParticleSpec {
        suffix: "-îe",
        role: "RECURSIVE",
        kernel_behavior: "Reflexivo/autopoiese",
    },
    TupiParticleSpec {
        suffix: "-rana",
        role: "SIMILAR",
        kernel_behavior: "Simulacro/cache/analogo",
    },
    TupiParticleSpec {
        suffix: "-katu",
        role: "VALIDATED",
        kernel_behavior: "Bom/saudavel/validado",
    },
    TupiParticleSpec {
        suffix: "-ygûa",
        role: "DERIVED",
        kernel_behavior: "Procedente de transformacao anterior",
    },
    TupiParticleSpec {
        suffix: "-etá",
        role: "SUM",
        kernel_behavior: "Coletivo/multiplicidade",
    },
    TupiParticleSpec {
        suffix: "-gûata",
        role: "WALK",
        kernel_behavior: "Trajetoria/orbita/rota",
    },
    TupiParticleSpec {
        suffix: "-pyahu",
        role: "NEW",
        kernel_behavior: "Recem-emergente/jovem",
    },
    TupiParticleSpec {
        suffix: "-achi",
        role: "TINY",
        kernel_behavior: "Atomico/sublimiar",
    },
    TupiParticleSpec {
        suffix: "-guaçu",
        role: "GREAT",
        kernel_behavior: "Vasto/super-massa/gigante",
    },
];

/// Semantic roots spanning Tupi-Guarani, Ge'ez, Banto, Quechua, and Yoruba.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct SemanticRootSpec {
    pub root: &'static str,
    pub origin_matrix: &'static str,
    pub meaning: &'static str,
    pub d15_face: &'static str,
}

pub const EXPANDED_ROOTS: [SemanticRootSpec; 13] = [
    SemanticRootSpec {
        root: "YBÁ",
        origin_matrix: "tupi",
        meaning: "Ceu/Espaco/Cosmos",
        d15_face: "psi",
    },
    SemanticRootSpec {
        root: "KÎATÃ",
        origin_matrix: "tupi",
        meaning: "Olho/Observacao/Medicao",
        d15_face: "seshet",
    },
    SemanticRootSpec {
        root: "PÓ",
        origin_matrix: "tupi",
        meaning: "Mao/Manipulacao",
        d15_face: "axe",
    },
    SemanticRootSpec {
        root: "PITANG",
        origin_matrix: "tupi",
        meaning: "Novo/Emergente",
        d15_face: "epsilon",
    },
    SemanticRootSpec {
        root: "TUPI",
        origin_matrix: "tupi",
        meaning: "Ancestral/Raiz",
        d15_face: "rekh",
    },
    SemanticRootSpec {
        root: "MOROTÎ",
        origin_matrix: "tupi",
        meaning: "Puro/Sanitizado",
        d15_face: "lambda",
    },
    SemanticRootSpec {
        root: "TATÁ",
        origin_matrix: "tupi",
        meaning: "Fogo/Energia/Pressao Termica",
        d15_face: "aleph",
    },
    SemanticRootSpec {
        root: "LOZI",
        origin_matrix: "banto_geez",
        meaning: "Sonho/Memoria Fria/Hipervolatil",
        d15_face: "phi",
    },
    SemanticRootSpec {
        root: "LUMU",
        origin_matrix: "banto_geez",
        meaning: "Ressonancia/Fluxo/Agua",
        d15_face: "maat",
    },
    SemanticRootSpec {
        root: "FUND",
        origin_matrix: "banto_geez",
        meaning: "Conhecimento/Inscricao",
        d15_face: "sigma",
    },
    SemanticRootSpec {
        root: "RUNA",
        origin_matrix: "quechua",
        meaning: "Pessoa/Coletivo Humano Andino",
        d15_face: "rekh",
    },
    SemanticRootSpec {
        root: "LOHANDO",
        origin_matrix: "banto",
        meaning: "Vigilia/Guarda",
        d15_face: "lambda",
    },
    SemanticRootSpec {
        root: "OGUM",
        origin_matrix: "yoruba",
        meaning: "Resistencia/Ferro/Forca Ativa",
        d15_face: "axe",
    },
];

/// Map a D15 face to its Yoruba / Afro-Cosmological House resonance.
pub fn afro_house_for_face(face: &str) -> &'static str {
    match face {
        "maat" => "Iemanja",
        "aleph" | "axe" => "Ogum",
        "sigma" => "Oxossi",
        "phi" => "Xango",
        "isfet" | "cplit" => "Exu",
        "rekh" | "seshet" => "Nana",
        "zeta" | "psi" => "Oxum",
        "omega" | "lambda" | "gamma" | "epsilon" => "Obaluae",
        _ => "Orunmila",
    }
}

/// Lookup a Banto class spec by prefix (defaults to `MA-`).
pub fn lookup_banto_class(prefix: &str) -> BantoClassSpec {
    BANTO_CLASSES
        .iter()
        .copied()
        .find(|c| c.prefix.eq_ignore_ascii_case(prefix))
        .unwrap_or(BANTO_CLASSES[5]) // MA-
}

/// Molecular species in the ALMA / JPL cometary transatlantic grammar.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CometMolecularSpec {
    pub formula: &'static str,
    pub molecule_name: &'static str,
    pub banto_prefix: &'static str,
    pub root: &'static str,
    pub d15_face: &'static str,
    pub delta: f64,
    pub primary_freq_ghz: Option<f64>,
    pub spectral_domain: &'static str,
    pub coma_zone: &'static str,
}

/// All 13 cometary molecular species from `comet_molecular_transatlantic_bridge.py`.
pub const COMET_MOLECULAR_GRAMMAR: [CometMolecularSpec; 13] = [
    CometMolecularSpec {
        formula: "OH",
        molecule_name: "Hydroxyl radical",
        banto_prefix: "KU-",
        root: "LUMU",
        d15_face: "maat",
        delta: 0.25,
        primary_freq_ghz: Some(1.667),
        spectral_domain: "microwave_18cm",
        coma_zone: "outer_coma",
    },
    CometMolecularSpec {
        formula: "HCN",
        molecule_name: "Hydrogen cyanide",
        banto_prefix: "KU-",
        root: "TATÁ",
        d15_face: "aleph",
        delta: 0.28,
        primary_freq_ghz: Some(88.632),
        spectral_domain: "mm_wave",
        coma_zone: "inner_coma",
    },
    CometMolecularSpec {
        formula: "CO",
        molecule_name: "Carbon monoxide",
        banto_prefix: "MA-",
        root: "LOZI",
        d15_face: "phi",
        delta: 0.22,
        primary_freq_ghz: Some(115.271),
        spectral_domain: "mm_wave",
        coma_zone: "extended_coma_and_tail",
    },
    CometMolecularSpec {
        formula: "CN",
        molecule_name: "Cyanogen radical",
        banto_prefix: "PA-",
        root: "FUND",
        d15_face: "sigma",
        delta: 0.20,
        primary_freq_ghz: Some(113.491),
        spectral_domain: "mm_wave_rich",
        coma_zone: "outer_coma",
    },
    CometMolecularSpec {
        formula: "CS",
        molecule_name: "Carbon monosulfide",
        banto_prefix: "KI-",
        root: "LUMU",
        d15_face: "omega",
        delta: 0.18,
        primary_freq_ghz: Some(97.981),
        spectral_domain: "mm_wave",
        coma_zone: "inner_to_mid_coma",
    },
    CometMolecularSpec {
        formula: "NH",
        molecule_name: "Imidogen",
        banto_prefix: "MA-",
        root: "LOZI",
        d15_face: "aleph",
        delta: 0.15,
        primary_freq_ghz: Some(946.000),
        spectral_domain: "submm_thz",
        coma_zone: "outer_coma",
    },
    CometMolecularSpec {
        formula: "C2",
        molecule_name: "Dicarbon",
        banto_prefix: "KU-",
        root: "FUND",
        d15_face: "gamma",
        delta: 0.20,
        primary_freq_ghz: None,
        spectral_domain: "optical_visible",
        coma_zone: "inner_to_mid_coma",
    },
    CometMolecularSpec {
        formula: "C3",
        molecule_name: "Tricarbon",
        banto_prefix: "LI-",
        root: "YBÁ",
        d15_face: "psi",
        delta: 0.12,
        primary_freq_ghz: None,
        spectral_domain: "optical_uv",
        coma_zone: "inner_coma",
    },
    CometMolecularSpec {
        formula: "CH3OH",
        molecule_name: "Methanol",
        banto_prefix: "KU-",
        root: "TATÁ",
        d15_face: "aleph",
        delta: 0.22,
        primary_freq_ghz: Some(96.741),
        spectral_domain: "mm_wave_complex",
        coma_zone: "inner_to_mid_coma",
    },
    CometMolecularSpec {
        formula: "H2O",
        molecule_name: "Water",
        banto_prefix: "MA-",
        root: "LUMU",
        d15_face: "maat",
        delta: 0.30,
        primary_freq_ghz: Some(556.936),
        spectral_domain: "thz_submm",
        coma_zone: "inner_coma_to_extended",
    },
    CometMolecularSpec {
        formula: "NH3",
        molecule_name: "Ammonia",
        banto_prefix: "PA-",
        root: "FUND",
        d15_face: "rekh",
        delta: 0.20,
        primary_freq_ghz: Some(23.694),
        spectral_domain: "cm_wave_microwave",
        coma_zone: "inner_coma",
    },
    CometMolecularSpec {
        formula: "SO2",
        molecule_name: "Sulfur dioxide",
        banto_prefix: "U-",
        root: "LOZI",
        d15_face: "isfet",
        delta: 0.20,
        primary_freq_ghz: Some(104.029),
        spectral_domain: "mm_wave",
        coma_zone: "outburst_and_fragmentation",
    },
    CometMolecularSpec {
        formula: "HC3N",
        molecule_name: "Cyanoacetylene",
        banto_prefix: "KI-",
        root: "YBÁ",
        d15_face: "psi",
        delta: 0.25,
        primary_freq_ghz: Some(90.979),
        spectral_domain: "mm_wave_prebiotic",
        coma_zone: "dense_inner_coma",
    },
];

/// Empirical ALMA profile for interstellar comet 2I/Borisov (`C/2019 Q4`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BorisovAlmaProfile {
    pub object: &'static str,
    pub iau_designation: &'static str,
    pub origin: &'static str,
    pub eccentricity: f64,
    pub co_h2o_ratio_pct: f64,
    pub c2_h2o_upper_bound_pct: f64,
    pub transatlantic_identity: &'static str,
    pub tifinagh_identity: &'static str,
    pub dominant_face: &'static str,
    pub secondary_face: &'static str,
    pub suppressed_face: &'static str,
    pub d15_vector: [f64; 15],
}

/// Canonical 15-element D15 vector of 2I/Borisov from ALMA/optical observations:
/// - `phi` (CO/H2O ~ 35%, 2-3x solar-system comets) -> strong (0.92)
/// - `maat` (H2O + OH primordial equilibrium preserved) -> strong (0.86)
/// - `sigma` (CN detected at 113.491 GHz) -> active (0.72)
/// - `zeta` (hyperbolic eccentricity e=3.356 resonance) -> high (0.84)
/// - `gamma` (C2 depleted < 0.02% vs H2O) -> suppressed (0.04)
pub fn borisov_alma_d15_vector() -> [f64; 15] {
    [
        0.92, // 0: S1  phi (CO hypervolatile strong)
        0.86, // 1: S2  maat (H2O/OH preserved)
        0.48, // 2: S3  aleph (HCN/inner coma moderate)
        0.84, // 3: S4  zeta (hyperbolic e=3.356)
        0.65, // 4: S5  lambda (interstellar boundary)
        0.74, // 5: S6  psi (rare interstellar origin)
        0.72, // 6: S7  sigma (CN trace detected)
        0.52, // 7: S8  omega (outer coma completion)
        0.04, // 8: S9  gamma (C2 Swan band SUPPRESSED <0.02%)
        0.44, // 9: S10 crise/cplit (CO vs C2 split)
        0.55, // 10: S11 axe (sublimation drive)
        0.58, // 11: S12 epsilon (interstellar drift)
        0.62, // 12: S13 isfet (hyperbolic unbound excess)
        0.78, // 13: S14 rekh (ALMA/Cordiner/Bodewits empirical memory)
        0.70, // 14: S15 seshet (spectroscopic inscription)
    ]
}

/// Returns the full empirical 2I/Borisov ALMA profile.
pub fn borisov_alma_profile() -> BorisovAlmaProfile {
    BorisovAlmaProfile {
        object: "2I/Borisov",
        iau_designation: "C/2019 Q4 (Borisov)",
        origin: "interstellar",
        eccentricity: 3.356,
        co_h2o_ratio_pct: 35.0,
        c2_h2o_upper_bound_pct: 0.02,
        transatlantic_identity: "MA-LOZI-pema",
        tifinagh_identity: "ⵎⴰ-LOZI-pema",
        dominant_face: "phi",
        secondary_face: "maat",
        suppressed_face: "gamma",
        d15_vector: borisov_alma_d15_vector(),
    }
}

/// Cosine similarity between two 15-element D15 vectors in `[0.0, 1.0]`.
pub fn cosine_similarity_d15(a: &[f64; 15], b: &[f64; 15]) -> f64 {
    let mut dot = 0.0;
    let mut na = 0.0;
    let mut nb = 0.0;
    for i in 0..15 {
        dot += a[i] * b[i];
        na += a[i] * a[i];
        nb += b[i] * b[i];
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        (dot / denom).clamp(-1.0, 1.0)
    }
}

/// Synthesized multi-matrix transatlantic lexeme.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransatlanticLexeme {
    pub system_word: String,
    pub banto_prefix: String,
    pub tifinagh: String,
    pub ontology_class: String,
    pub root: String,
    pub tupi_suffix: String,
    pub afro_house: String,
    pub dominant_face: String,
    pub matrices: Vec<String>,
}

/// Exoplanet transatlantic synthesis result with full 15-element D15 vector
/// and cosine consonance against 2I/Borisov ALMA.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransatlanticExoplanetRecord {
    pub pl_name: String,
    pub hostname: String,
    pub lexeme: TransatlanticLexeme,
    pub d15_vector: [f64; 15],
    pub borisov_alma_cosine: f64,
    pub pressure: f64,
    pub healthy: bool,
    pub hidden: bool,
}

/// Pure-Rust Multi-Matrix Transatlantic Lexeme Weaver.
pub struct TransatlanticWeaver;

impl TransatlanticWeaver {
    /// Normalizes a value into `[0.0, 1.0]`.
    #[inline]
    fn norm01(val: f64, lo: f64, hi: f64) -> f64 {
        if !val.is_finite() || hi <= lo {
            return 0.0;
        }
        ((val - lo) / (hi - lo)).clamp(0.0, 1.0)
    }

    /// Sanitizes an identifier into a compact ASCII slug.
    fn slugify(raw: &str, max_len: usize) -> String {
        let mut s = String::with_capacity(max_len);
        for ch in raw.chars() {
            if ch.is_ascii_alphanumeric() {
                s.push(ch.to_ascii_lowercase());
                if s.len() >= max_len {
                    break;
                }
            }
        }
        if s.is_empty() {
            "obj".to_string()
        } else {
            s
        }
    }

    /// Synthesizes a multi-matrix transatlantic lexeme.
    pub fn synthesize_lexeme(
        banto_prefix: &str,
        root: &str,
        slug: &str,
        tupi_suffix: &str,
        dominant_face: &str,
    ) -> TransatlanticLexeme {
        let bspec = lookup_banto_class(banto_prefix);
        let b_clean = bspec.prefix.trim_end_matches('-').to_ascii_lowercase();
        let r_clean = Self::slugify(root, 8);
        let s_clean = Self::slugify(slug, 14);
        let suf_clean = Self::slugify(tupi_suffix, 8);
        let mut system_word = format!("{b_clean}{r_clean}_{s_clean}_{suf_clean}");
        if system_word.len() > 36 {
            system_word.truncate(36);
        }
        TransatlanticLexeme {
            system_word,
            banto_prefix: bspec.prefix.to_string(),
            tifinagh: bspec.tifinagh.to_string(),
            ontology_class: bspec.ontology_class.to_string(),
            root: root.to_string(),
            tupi_suffix: tupi_suffix.to_string(),
            afro_house: afro_house_for_face(dominant_face).to_string(),
            dominant_face: dominant_face.to_string(),
            matrices: EXPANDED_MATRICES.iter().map(|m| (*m).to_string()).collect(),
        }
    }

    /// Synthesizes a transatlantic lexeme for an SDSS / Euclid catalog object.
    pub fn weave_sdss_label(
        classification: &str,
        point_id: &str,
        redshift_z: Option<f64>,
        magnitude: Option<f64>,
    ) -> TransatlanticLexeme {
        let upper = classification.to_ascii_uppercase();
        let (banto, root, face) = if upper.contains("QSO") || upper.contains("AGN") {
            ("KU-", "TATÁ", "aleph")
        } else if upper.contains("STAR") {
            ("LI-", "YBÁ", "zeta")
        } else if upper.contains("GALAXY") {
            ("MA-", "LUMU", "maat")
        } else {
            ("PA-", "FUND", "sigma")
        };

        let z = redshift_z.unwrap_or(0.0);
        let mag = magnitude.unwrap_or(18.0);
        let suffix = if z > 1.5 {
            "-pema"
        } else if mag < 17.5 {
            "-katu"
        } else if z > 0.3 {
            "-gûata"
        } else {
            "-gûara"
        };

        Self::synthesize_lexeme(banto, root, point_id, suffix, face)
    }

    /// Computes full 15-element D15 vector, multi-matrix lexeme, and 2I/Borisov
    /// ALMA cosine consonance for an exoplanet record.
    pub fn weave_exoplanet(
        pl_name: &str,
        hostname: &str,
        ecc: Option<f64>,
        smax_au: Option<f64>,
        teq_k: Option<f64>,
        mass_earth: Option<f64>,
        disc_method: &str,
    ) -> TransatlanticExoplanetRecord {
        let e = ecc.filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(0.0);
        let a = smax_au.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.5);
        let t = teq_k.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(500.0);
        let m = mass_earth
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(5.0);

        let pressure = (Self::norm01(t, 50.0, 2500.0) * 0.55 + Self::norm01(e, 0.0, 0.95) * 0.45)
            .clamp(0.05, 0.99);
        let healthy = e < 0.25 && (180.0..=420.0).contains(&t);
        let hidden = a > 5.0 || disc_method.eq_ignore_ascii_case("Microlensing");

        let (banto, root, dom_face) = if t >= 1000.0 {
            ("KU-", "TATÁ", "aleph")
        } else if healthy {
            ("MA-", "LUMU", "maat")
        } else if hidden {
            ("PA-", "YBÁ", "psi")
        } else if m > 100.0 {
            ("MA-", "LOZI", "phi")
        } else {
            ("LI-", "FUND", "sigma")
        };

        let suffix = if hidden {
            "-pema"
        } else if healthy {
            "-katu"
        } else if m > 300.0 {
            "-guaçu"
        } else if e > 0.4 {
            "-gûata"
        } else {
            "-gûara"
        };

        let temp_norm = Self::norm01(t, 50.0, 2500.0);
        let mass_norm = Self::norm01((1.0 + m).ln(), 0.0, (1.0 + 4000.0_f64).ln());
        let smax_norm = Self::norm01((1.0 + a).ln(), 0.0, (1.0 + 100.0_f64).ln());

        let phi = (0.45 + 0.35 * (1.0 - e.min(1.0)) + 0.20 * mass_norm).clamp(0.0, 1.0);
        let maat = (1.0 - e.min(1.0)).clamp(0.05, 1.0);
        let aleph = temp_norm;
        let zeta = (0.35 + 0.65 * e.min(1.0)).clamp(0.0, 1.0);
        let lambda = (0.30 + 0.50 * (1.0 - pressure)).clamp(0.0, 1.0);
        let psi = if hidden {
            0.85
        } else {
            (0.30 + 0.50 * smax_norm).clamp(0.0, 1.0)
        };
        let sigma = (0.40 + 0.45 * mass_norm).clamp(0.0, 1.0);
        let omega = (0.35 + 0.55 * smax_norm).clamp(0.0, 1.0);
        let axe = (0.30 + 0.60 * temp_norm).clamp(0.0, 1.0);
        let cplit = (0.20 + 0.50 * (e - 0.15).abs().min(1.0)).clamp(0.0, 1.0);
        let gamma = if t < 350.0 {
            0.25
        } else {
            (0.45 + 0.35 * temp_norm).clamp(0.0, 1.0)
        };
        let isfet = (0.15 + 0.75 * e.min(1.0)).clamp(0.0, 1.0);
        let rekh = (0.50 + 0.35 * (1.0 - pressure * 0.5)).clamp(0.0, 1.0);
        let seshet = (0.55 + 0.30 * smax_norm).clamp(0.0, 1.0);
        let epsilon = (0.20 + 0.60 * pressure).clamp(0.0, 1.0);

        let d15_vector = [
            phi, maat, aleph, zeta, lambda, psi, sigma, omega, gamma, cplit, axe, epsilon, isfet,
            rekh, seshet,
        ];

        let borisov_vec = borisov_alma_d15_vector();
        let borisov_alma_cosine = cosine_similarity_d15(&d15_vector, &borisov_vec);
        let lexeme = Self::synthesize_lexeme(banto, root, pl_name, suffix, dom_face);

        TransatlanticExoplanetRecord {
            pl_name: pl_name.to_string(),
            hostname: hostname.to_string(),
            lexeme,
            d15_vector,
            borisov_alma_cosine,
            pressure,
            healthy,
            hidden,
        }
    }
}

/// Permutation null-model report separating positive-orthant geometry from
/// sector-specific 2I/Borisov ALMA alignment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BorisovNullTestReport {
    pub n_vectors: usize,
    pub n_permutations: usize,
    pub seed: u64,
    pub observed_mean_cosine: f64,
    pub null_mean_cosine: f64,
    pub null_std_cosine: f64,
    pub z_score: f64,
    pub p_value_one_sided: f64,
}

/// Runs a deterministic coordinate-permutation null test (`SplitMix64`) on the
/// 15-element 2I/Borisov ALMA vector against a slice of D15 vectors.
pub fn borisov_permutation_null_test(
    vectors: &[[f64; 15]],
    n_permutations: usize,
    seed: u64,
) -> BorisovNullTestReport {
    let borisov = borisov_alma_d15_vector();
    if vectors.is_empty() || n_permutations == 0 {
        return BorisovNullTestReport {
            n_vectors: vectors.len(),
            n_permutations,
            seed,
            observed_mean_cosine: 0.0,
            null_mean_cosine: 0.0,
            null_std_cosine: 0.0,
            z_score: 0.0,
            p_value_one_sided: 1.0,
        };
    }

    let obs_mean = vectors
        .iter()
        .map(|v| cosine_similarity_d15(v, &borisov))
        .sum::<f64>()
        / (vectors.len() as f64);

    let mut state = if seed == 0 {
        0x9e37_79b9_7f4a_7c15
    } else {
        seed
    };
    let mut next_u64 = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };

    let mut null_means = Vec::with_capacity(n_permutations);
    let mut ge_count = 0usize;
    let mut perm = borisov;
    for _ in 0..n_permutations {
        for i in (1..15).rev() {
            let j = (next_u64() as usize) % (i + 1);
            perm.swap(i, j);
        }
        let m = vectors
            .iter()
            .map(|v| cosine_similarity_d15(v, &perm))
            .sum::<f64>()
            / (vectors.len() as f64);
        if m >= obs_mean {
            ge_count += 1;
        }
        null_means.push(m);
    }

    let null_mean = null_means.iter().sum::<f64>() / (n_permutations as f64);
    let var = null_means
        .iter()
        .map(|m| (m - null_mean) * (m - null_mean))
        .sum::<f64>()
        / (n_permutations as f64);
    let null_std = var.sqrt();
    let z_score = if null_std > 1e-12 {
        (obs_mean - null_mean) / null_std
    } else {
        0.0
    };
    let p_value_one_sided = ((ge_count + 1) as f64) / ((n_permutations + 1) as f64);

    BorisovNullTestReport {
        n_vectors: vectors.len(),
        n_permutations,
        seed,
        observed_mean_cosine: obs_mean,
        null_mean_cosine: null_mean,
        null_std_cosine: null_std,
        z_score,
        p_value_one_sided,
    }
}

/// Perspective under which an object or signal is assigned to a D15 sector.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum D15Perspective {
    OrbitalExoplanet,
    AstroSDSS,
    MolecularComet,
    BasalHomeostasis,
    PsychoanalyticBion,
}

/// Unified `assign_d15(object, perspective)` output aligned with `D15_FACES` (`S1..S15`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct D15Assignment {
    pub object: String,
    pub perspective: D15Perspective,
    /// 1-based canonical sector (`1..=15`) matching `S1..S15`.
    pub sector15: usize,
    pub face: String,
    pub banto_prefix: String,
    pub afro_house: String,
    pub assumed_fallback: bool,
}

/// Unified D15 sector assignment across perspectives (`OrbitalExoplanet`,
/// `AstroSDSS`, `MolecularComet`, `BasalHomeostasis`, `PsychoanalyticBion`).
pub fn assign_d15(object: &str, perspective: D15Perspective) -> D15Assignment {
    let upper = object.trim().to_ascii_uppercase();
    let (face, banto, fallback) = match perspective {
        D15Perspective::MolecularComet => {
            if let Some(m) = COMET_MOLECULAR_GRAMMAR
                .iter()
                .find(|m| m.formula.eq_ignore_ascii_case(object.trim()))
            {
                (m.d15_face, m.banto_prefix, false)
            } else {
                ("phi", "MA-", true)
            }
        }
        D15Perspective::AstroSDSS => {
            if upper.contains("QSO") || upper.contains("AGN") {
                ("aleph", "KU-", false)
            } else if upper.contains("STAR") {
                ("zeta", "LI-", false)
            } else if upper.contains("GALAXY") {
                ("maat", "MA-", false)
            } else {
                ("sigma", "PA-", true)
            }
        }
        D15Perspective::OrbitalExoplanet => {
            if upper.contains("HOT") || upper.contains("ULTRA") {
                ("aleph", "KU-", false)
            } else if upper.contains("HABITABLE") || upper.contains("EARTH") {
                ("maat", "MA-", false)
            } else if upper.contains("MICROLENS") || upper.contains("HIDDEN") {
                ("psi", "PA-", false)
            } else {
                ("sigma", "LI-", true)
            }
        }
        D15Perspective::BasalHomeostasis => {
            if upper.contains("PRESSURE") || upper.contains("CRISIS") {
                ("crise", "U-", false)
            } else if upper.contains("STANDBY") || upper.contains("RECOVERY") {
                ("maat", "MA-", false)
            } else if upper.contains("OVERFLOW") || upper.contains("ISFET") {
                ("isfet", "U-", false)
            } else {
                ("phi", "BU-", true)
            }
        }
        D15Perspective::PsychoanalyticBion => {
            if upper.contains("BETA") || upper.contains("TRAUMA") {
                ("isfet", "U-", false)
            } else if upper.contains("ALPHA") || upper.contains("DREAM") {
                ("phi", "BU-", false)
            } else if upper.contains("REVERIE") || upper.contains("CONTAINER") {
                ("maat", "MA-", false)
            } else {
                ("seshet", "LU-", true)
            }
        }
    };

    let idx0 = d15_sector_index(face).unwrap_or(0);
    D15Assignment {
        object: object.to_string(),
        perspective,
        sector15: idx0 + 1,
        face: D15_FACES[idx0].to_string(),
        banto_prefix: banto.to_string(),
        afro_house: afro_house_for_face(D15_FACES[idx0]).to_string(),
        assumed_fallback: fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expanded_matrices_and_banto_tifinagh_complete() {
        assert_eq!(EXPANDED_MATRICES.len(), 6);
        assert_eq!(BANTO_CLASSES.len(), 11);
        assert_eq!(TUPI_PARTICLES.len(), 13);
        assert_eq!(COMET_MOLECULAR_GRAMMAR.len(), 13);
        assert_eq!(D15_FACES.len(), 15);
        assert_eq!(d15_sector_index("gamma"), Some(8)); // S9
        assert_eq!(d15_sector_index("crise"), Some(9)); // S10
        assert_eq!(d15_sector_index("cplit"), Some(9)); // S10 alias
        assert_eq!(d15_sector_index("axe"), Some(10)); // S11
        assert_eq!(d15_sector_index("epsilon"), Some(11)); // S12
        assert_eq!(d15_sector_index("isfet"), Some(12)); // S13
        assert_eq!(d15_sector_index("rekh"), Some(13)); // S14
        assert_eq!(d15_sector_index("seshet"), Some(14)); // S15
        assert_eq!(lookup_banto_class("MA-").tifinagh, "ⵎⴰ-");
        assert_eq!(lookup_banto_class("KU-").tifinagh, "ⴽⵓ-");
    }

    #[test]
    fn test_borisov_alma_profile_matches_empirical_signature() {
        let p = borisov_alma_profile();
        assert_eq!(p.transatlantic_identity, "MA-LOZI-pema");
        assert!((p.co_h2o_ratio_pct - 35.0).abs() < 1e-6);
        assert!(p.d15_vector[0] > 0.85, "phi (S1/CO) must be strong");
        assert!(p.d15_vector[1] > 0.80, "maat (S2/H2O) must be preserved");
        assert!(p.d15_vector[6] > 0.65, "sigma (S7/CN) must be active");
        assert!(p.d15_vector[8] < 0.10, "gamma (S9/C2) must be suppressed");
        assert!((cosine_similarity_d15(&p.d15_vector, &p.d15_vector) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_borisov_permutation_null_test_runs_deterministically() {
        let vecs = vec![
            TransatlanticWeaver::weave_exoplanet(
                "Kepler-442 b",
                "Kepler-442",
                Some(0.04),
                Some(0.409),
                Some(233.0),
                Some(2.36),
                "Transit",
            )
            .d15_vector,
            TransatlanticWeaver::weave_exoplanet(
                "TOI-1386 c",
                "TOI-1386",
                Some(0.1),
                Some(0.2),
                Some(300.0),
                Some(150.0),
                "Transit",
            )
            .d15_vector,
        ];
        let r1 = borisov_permutation_null_test(&vecs, 200, 42);
        let r2 = borisov_permutation_null_test(&vecs, 200, 42);
        assert_eq!(r1.n_vectors, 2);
        assert!((r1.observed_mean_cosine - r2.observed_mean_cosine).abs() < 1e-12);
        assert!((r1.null_mean_cosine - r2.null_mean_cosine).abs() < 1e-12);
        assert!(r1.p_value_one_sided > 0.0 && r1.p_value_one_sided <= 1.0);
    }

    #[test]
    fn test_exoplanet_weaver_and_borisov_consonance() {
        let rec = TransatlanticWeaver::weave_exoplanet(
            "Kepler-442 b",
            "Kepler-442",
            Some(0.04),
            Some(0.409),
            Some(233.0),
            Some(2.36),
            "Transit",
        );
        assert!(rec.healthy);
        assert_eq!(rec.lexeme.banto_prefix, "MA-");
        assert_eq!(rec.lexeme.tupi_suffix, "-katu");
        assert_eq!(rec.lexeme.afro_house, "Iemanja");
        assert!(rec
            .d15_vector
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0 && *v <= 1.0));
        assert!(rec.borisov_alma_cosine > 0.70);
    }

    #[test]
    fn test_sdss_weaver_deterministic() {
        let lex = TransatlanticWeaver::weave_sdss_label("QSO", "spec-1234", Some(2.1), Some(18.5));
        assert_eq!(lex.banto_prefix, "KU-");
        assert_eq!(lex.tifinagh, "ⴽⵓ-");
        assert_eq!(lex.tupi_suffix, "-pema");
        assert_eq!(lex.afro_house, "Ogum");
    }

    #[test]
    fn test_assign_d15_unified_perspectives() {
        let co = assign_d15("CO", D15Perspective::MolecularComet);
        assert_eq!(co.sector15, 1);
        assert_eq!(co.face, "phi");
        assert!(!co.assumed_fallback);

        let c2 = assign_d15("C2", D15Perspective::MolecularComet);
        assert_eq!(c2.sector15, 9);
        assert_eq!(c2.face, "gamma");

        let basal = assign_d15("pressure", D15Perspective::BasalHomeostasis);
        assert_eq!(basal.sector15, 10);
        assert_eq!(basal.face, "crise");

        let bion = assign_d15("beta_trauma", D15Perspective::PsychoanalyticBion);
        assert_eq!(bion.sector15, 13);
        assert_eq!(bion.face, "isfet");
    }
}

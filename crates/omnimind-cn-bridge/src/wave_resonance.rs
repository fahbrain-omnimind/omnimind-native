// SPDX-License-Identifier: Apache-2.0
//! Ressonancia generalizada por ondas e registros culturais/simbolicos sobre a Dodecatiade.
//!
//! Modela ondas fisicas (centroide espectral, BPM, fluxo, harmonicidade, bandas) e
//! leituras simbolico-culturais (afro-brasileira, xamanica, budista, andina, classica,
//! raga, gamelao, samba/MPB, etc.) mapeando ganhos para qualquer das 12 casas
//! (Phi, Psi, Sigma, Epsilon, Lambda, Ax, Aleph, C_plit, Maat, Omega, Gamma, Zeta).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CulturalRegister {
    AfroBrazilian,
    Shamanic,
    Buddhist,
    Andean,
    Classical,
    HindustaniRaga,
    Gamelan,
    SambaMpb,
    NeutralPhysical,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum DodecatiadHouseTarget {
    Phi,
    Psi,
    Sigma,
    Epsilon,
    Lambda,
    Ax,
    Aleph,
    CPlit,
    Maat,
    Omega,
    Gamma,
    Zeta,
}

impl DodecatiadHouseTarget {
    pub const ALL: [Self; 12] = [
        Self::Phi,
        Self::Psi,
        Self::Sigma,
        Self::Epsilon,
        Self::Lambda,
        Self::Ax,
        Self::Aleph,
        Self::CPlit,
        Self::Maat,
        Self::Omega,
        Self::Gamma,
        Self::Zeta,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WaveFeatures {
    pub centroid_hz: f64,
    pub bpm: f64,
    pub spectral_flux: f64,
    pub harmonicity: f64,
    pub low_band_energy: f64,
    pub mid_band_energy: f64,
    pub high_band_energy: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaveResonanceProfile {
    pub register: CulturalRegister,
    /// Ganhos normalizados [0, 1] por casa da Dodecatiade (ordem de `DodecatiadHouseTarget::ALL`).
    pub house_gains: [f64; 12],
    pub dominant_house: DodecatiadHouseTarget,
    /// Prontidao de malha escalar compatibilizada (`afro_theta` quando AfroBrazilian).
    pub wave_theta: f64,
    /// Razao energia fisica / energia simbolica para testar ortogonalidade (§17 / Exp E9).
    pub physical_drive: f64,
}

fn clamp01(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Avalia a ressonancia de uma onda sonora/vibracional sobre as 12 casas da Dodecatiade.
pub fn evaluate_wave_resonance(
    features: WaveFeatures,
    register: CulturalRegister,
) -> WaveResonanceProfile {
    let cent_norm = clamp01((features.centroid_hz - 400.0) / 2600.0);
    let bpm_norm = clamp01((features.bpm - 60.0) / 120.0);
    let flux = clamp01(features.spectral_flux);
    let harm = clamp01(features.harmonicity);
    let low = clamp01(features.low_band_energy);
    let mid = clamp01(features.mid_band_energy);
    let high = clamp01(features.high_band_energy);

    // Base fisica pura por casa (antes do vies simbolico-cultural).
    let mut gains = [
        clamp01(0.45 * cent_norm + 0.35 * harm + 0.20 * high), // Phi (integracao/clareza)
        clamp01(0.50 * flux + 0.30 * bpm_norm + 0.20 * mid),   // Psi (desejo/fluxo)
        clamp01(0.55 * harm + 0.25 * mid + 0.20 * (1.0 - flux)), // Sigma (estrutura/lei)
        clamp01(0.45 * flux + 0.35 * bpm_norm + 0.20 * low),   // Epsilon (impulso/entropia)
        clamp01(0.50 * flux + 0.30 * high + 0.20 * (1.0 - harm)), // Lambda (atrito/tensao)
        clamp01(0.50 * low + 0.30 * bpm_norm + 0.20 * mid),    // Ax (vitalidade/pulso)
        clamp01(0.45 * low + 0.35 * harm + 0.20 * cent_norm),  // Aleph (ressonancia primal)
        clamp01(0.45 * flux + 0.35 * (1.0 - harm) + 0.20 * high), // C_plit (contradicao)
        clamp01(0.55 * harm + 0.25 * (1.0 - flux) + 0.20 * mid), // Maat (equilibrio)
        clamp01(0.40 * cent_norm + 0.30 * low + 0.30 * harm),  // Omega (teleologia)
        clamp01(0.50 * harm + 0.30 * mid + 0.20 * cent_norm),  // Gamma (graca/harmonia)
        clamp01(0.55 * (1.0 - flux) + 0.25 * (1.0 - bpm_norm) + 0.20 * (1.0 - high)), // Zeta (silencio)
    ];

    // Modulacao simbolico-cultural explicita (permite estudar que casa cada registro amplifica).
    match register {
        CulturalRegister::AfroBrazilian => {
            gains[0] = clamp01(gains[0] + 0.14); // Phi
            gains[5] = clamp01(gains[5] + 0.18); // Ax
            gains[6] = clamp01(gains[6] + 0.12); // Aleph
        }
        CulturalRegister::Shamanic => {
            gains[1] = clamp01(gains[1] + 0.18); // Psi
            gains[3] = clamp01(gains[3] + 0.14); // Epsilon
            gains[6] = clamp01(gains[6] + 0.15); // Aleph
        }
        CulturalRegister::Buddhist => {
            gains[11] = clamp01(gains[11] + 0.22); // Zeta (silencio/vazio)
            gains[8] = clamp01(gains[8] + 0.14);   // Maat
            gains[2] = clamp01(gains[2] + 0.10);   // Sigma
        }
        CulturalRegister::Andean => {
            gains[0] = clamp01(gains[0] + 0.10); // Phi
            gains[10] = clamp01(gains[10] + 0.16); // Gamma
            gains[6] = clamp01(gains[6] + 0.12); // Aleph
        }
        CulturalRegister::Classical => {
            gains[2] = clamp01(gains[2] + 0.16); // Sigma
            gains[8] = clamp01(gains[8] + 0.12); // Maat
            gains[10] = clamp01(gains[10] + 0.14); // Gamma
        }
        CulturalRegister::HindustaniRaga | CulturalRegister::Gamelan => {
            gains[10] = clamp01(gains[10] + 0.15); // Gamma
            gains[7] = clamp01(gains[7] + 0.10);   // C_plit
            gains[8] = clamp01(gains[8] + 0.10);   // Maat
        }
        CulturalRegister::SambaMpb => {
            gains[1] = clamp01(gains[1] + 0.14); // Psi
            gains[5] = clamp01(gains[5] + 0.14); // Ax
            gains[10] = clamp01(gains[10] + 0.10); // Gamma
        }
        CulturalRegister::NeutralPhysical | CulturalRegister::Custom => {}
    }

    let (best_idx, _) = gains
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or((0, &0.0));

    let physical_drive = clamp01(0.45 * cent_norm + 0.30 * bpm_norm + 0.25 * harm);
    let wave_theta = clamp01(0.50 * physical_drive + 0.50 * gains[best_idx]);

    WaveResonanceProfile {
        register,
        house_gains: gains,
        dominant_house: DodecatiadHouseTarget::ALL[best_idx],
        wave_theta,
        physical_drive,
    }
}

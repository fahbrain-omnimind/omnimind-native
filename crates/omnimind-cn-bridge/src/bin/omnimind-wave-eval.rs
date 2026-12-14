// SPDX-License-Identifier: Apache-2.0
//! CLI `omnimind-wave-eval`: avalia `WaveFeatures` + `CulturalRegister` via `omnimind_cn_bridge`.

use std::io::{self, Read};

use omnimind_cn_bridge::{evaluate_wave_resonance, CulturalRegister, WaveFeatures};
use serde::Deserialize;

#[derive(Deserialize)]
struct EvalRequest {
    features: WaveFeatures,
    register: CulturalRegister,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input)?;
    let req: EvalRequest = serde_json::from_str(&input)?;
    let profile = evaluate_wave_resonance(req.features, req.register);
    println!("{}", serde_json::to_string(&profile)?);
    Ok(())
}

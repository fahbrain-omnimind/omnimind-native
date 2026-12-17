//! Public pure-Rust music resonance neural pipeline: acoustic features,
//! endogenous F3 controller, and ShadowParity mode.
//!
//! SPDX-License-Identifier: Apache-2.0

pub mod acoustic;
pub mod controller;
pub mod parity;
pub mod types;

pub use acoustic::{
    mel_htk, log_mel, spectral_centroid, rms, spectral_flux, kuramoto_r, beta_1f,
    stft,
};
pub use controller::{
    evaluate_endogenous_feedback, art_vigilance, F3Controller,
};
pub use parity::{
    ShadowParity, redact,
};
pub use types::*;

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;
    use ndarray::Array2;
    use proptest::prelude::*;

    const TEST_SR: u32 = 22050;
    const TEST_N_FFT: usize = 2048;
    const TEST_HOP_LENGTH: usize = 512;
    const TEST_N_MELS: usize = 64;

    fn generate_sine_wave(freq: f32, duration: f32, sr: u32) -> Vec<f32> {
        let n_samples = (duration * sr as f32) as usize;
        (0..n_samples).map(|i| {
            let t = i as f32 / sr as f32;
            (2.0 * std::f32::consts::PI * freq * t).sin()
        }).collect()
    }

    #[test]
    fn test_mel_htk_basic() {
        let fb = MelFilterBank::new(TEST_SR, TEST_N_FFT, TEST_N_MELS).unwrap();
        assert_eq!(fb.filters.len(), TEST_N_MELS);
        assert_eq!(fb.filters[0].len(), TEST_N_FFT / 2 + 1);
        for row in &fb.filters {
            let sum: f32 = row.iter().sum();
            assert!(sum > 0.0, "Filter bank row should have positive sum");
        }
    }

    #[test]
    fn test_mel_htk_edge_cases() {
        let fb = MelFilterBank::new(8000, 512, 1).unwrap();
        assert_eq!(fb.filters.len(), 1);
        
        let fb = MelFilterBank::new(192000, 4096, 128).unwrap();
        assert_eq!(fb.filters.len(), 128);
        
        let fb = MelFilterBank::new(44100, 1024, 40).unwrap();
        assert_eq!(fb.filters.len(), 40);
    }

    #[test]
    fn test_mel_htk_sr_clamping() {
        let fb_low = MelFilterBank::new(4000, 2048, 64).unwrap();
        let fb_high = MelFilterBank::new(384000, 2048, 64).unwrap();
        assert_eq!(fb_low.filters.len(), 64);
        assert_eq!(fb_high.filters.len(), 64);
    }

    #[test]
    fn test_log_mel_normalization() {
        let fb = MelFilterBank::new(TEST_SR, TEST_N_FFT, TEST_N_MELS).unwrap();
        let power = Array2::from_elem((TEST_N_FFT / 2 + 1, 100), 1.0f32);
        let mel = fb.apply(&power.view());
        let log_mel = log_mel(&mel.view(), 1.0);
        
        for col in log_mel.columns() {
            let l2_norm: f32 = col.mapv(|x| x * x).sum().sqrt();
            assert_relative_eq!(l2_norm, 1.0, epsilon = 1e-5);
            let mean: f32 = col.mean().unwrap();
            assert_relative_eq!(mean, 0.0, epsilon = 1e-5);
        }
    }

    #[test]
    fn test_log_mel_floor() {
        let fb = MelFilterBank::new(TEST_SR, TEST_N_FFT, TEST_N_MELS).unwrap();
        let power = Array2::from_elem((TEST_N_FFT / 2 + 1, 10), 1e-20f32);
        let mel = fb.apply(&power.view());
        let log_mel = log_mel(&mel.view(), 1.0);
        assert!(log_mel.iter().all(|&x| x.is_finite()));
    }

    #[test]
    fn test_spectral_centroid() {
        let freqs: Vec<f32> = (0..=TEST_N_FFT/2).map(|i| i as f32 * TEST_SR as f32 / TEST_N_FFT as f32).collect();
        let magnitude = Array2::from_elem((TEST_N_FFT / 2 + 1, 10), 1.0f32);
        let centroid = spectral_centroid(&magnitude.view(), &freqs);
        assert!((centroid - TEST_SR as f64 / 4.0).abs() < 100.0);
    }

    #[test]
    fn test_spectral_centroid_silence() {
        let freqs: Vec<f32> = (0..=TEST_N_FFT/2).map(|i| i as f32 * TEST_SR as f32 / TEST_N_FFT as f32).collect();
        let magnitude = Array2::from_elem((TEST_N_FFT / 2 + 1, 5), 0.0f32);
        let centroid = spectral_centroid(&magnitude.view(), &freqs);
        assert_eq!(centroid, 0.0);
    }

    #[test]
    fn test_rms() {
        let power = Array2::from_elem((TEST_N_FFT / 2 + 1, 10), 4.0f32);
        let rms_val = rms(&power.view());
        assert_relative_eq!(rms_val, 2.0, epsilon = 1e-6);
    }

    #[test]
    fn test_rms_silence() {
        let power = Array2::from_elem((TEST_N_FFT / 2 + 1, 10), 0.0f32);
        let rms_val = rms(&power.view());
        assert_eq!(rms_val, 0.0);
    }

    #[test]
    fn test_spectral_flux() {
        let _fb = MelFilterBank::new(TEST_SR, TEST_N_FFT, TEST_N_MELS).unwrap();
        let log_mel_data = Array2::from_shape_fn((TEST_N_MELS, 20), |(i, j)| {
            (i as f32 * 0.1 + j as f32 * 0.05).sin()
        });
        let flux = spectral_flux(&log_mel_data.view());
        assert_eq!(flux.len(), 19);
        assert!(flux.iter().all(|&x| x >= 0.0 && x.is_finite()));
    }

    #[test]
    fn test_spectral_flux_single_frame() {
        let log_mel_data = Array2::from_elem((TEST_N_MELS, 1), 0.5f32);
        let flux = spectral_flux(&log_mel_data.view());
        assert_eq!(flux.len(), 0);
    }

    #[test]
    fn test_kuramoto_r_basic() {
        let features = Array2::from_shape_fn((100, TEST_N_MELS), |(t, m)| {
            let phase = 2.0 * std::f32::consts::PI * (t as f32 / 20.0 + m as f32 / TEST_N_MELS as f32);
            phase.sin()
        });
        let r = kuramoto_r(&features.view(), 8);
        assert_eq!(r.len(), 8);
        assert!(r.iter().all(|&x| x >= 0.0 && x <= 1.0 && x.is_finite()));
    }

    #[test]
    fn test_kuramoto_r_perfect_sync() {
        let features = Array2::from_elem((50, 64), 1.0f32);
        let r = kuramoto_r(&features.view(), 8);
        assert!(r.iter().all(|&x| (x - 1.0).abs() < 1e-5));
    }

    #[test]
    fn test_kuramoto_r_edge_cases() {
        let features_short = Array2::from_elem((3, 64), 0.5f32);
        let r = kuramoto_r(&features_short.view(), 8);
        assert_eq!(r.len(), 8);
        
        let features_non_divisible = Array2::from_elem((10, 63), 0.5f32);
        let r = kuramoto_r(&features_non_divisible.view(), 8);
        assert_eq!(r.len(), 8);
    }

    #[test]
    fn test_beta_1f_audio_mode() {
        let rms_envelope: Vec<f32> = (0..1000).map(|i| {
            (2.0 * std::f32::consts::PI * 2.0 * i as f32 / 1000.0).sin().abs() * 0.1 + 0.05
        }).collect();
        let config = Beta1fConfig::audio(TEST_SR, TEST_HOP_LENGTH);
        let beta = beta_1f(&rms_envelope, &config);
        assert!(beta >= 0.0 && beta <= 3.0);
    }

    #[test]
    fn test_beta_1f_sample_all_mode() {
        let rms_envelope: Vec<f32> = (0..500).map(|i| {
            (2.0 * std::f32::consts::PI * 5.0 * i as f32 / 500.0).sin().abs() * 0.1 + 0.05
        }).collect();
        let config = Beta1fConfig::sample_all(TEST_SR, TEST_HOP_LENGTH);
        let beta = beta_1f(&rms_envelope, &config);
        assert!(beta >= 0.0 && beta <= 3.0);
    }

    #[test]
    fn test_beta_1f_short_signal() {
        let rms_envelope = vec![0.1f32; 9];
        let config = Beta1fConfig::audio(TEST_SR, TEST_HOP_LENGTH);
        let beta = beta_1f(&rms_envelope, &config);
        assert_eq!(beta, 0.0);
    }

    #[test]
    fn test_beta_1f_insufficient_bins() {
        let rms_envelope = vec![0.1f32; 20];
        let config = Beta1fConfig { lo_hz: 100.0, hi_hz: 200.0, min_bins: 100, frame_rate: 43.0 };
        let beta = beta_1f(&rms_envelope, &config);
        assert_eq!(beta, 0.0);
    }

    #[test]
    fn test_stft_basic() {
        let signal = generate_sine_wave(440.0, 1.0, TEST_SR);
        let stft_result = stft(&signal, TEST_N_FFT, TEST_HOP_LENGTH);
        assert!(!stft_result.is_empty());
        assert_eq!(stft_result[0].len(), TEST_N_FFT);
    }

    #[test]
    fn test_stft_frame_count() {
        let signal = generate_sine_wave(440.0, 1.0, TEST_SR);
        let expected_frames = ((signal.len() - TEST_N_FFT) / TEST_HOP_LENGTH) + 1;
        let stft_result = stft(&signal, TEST_N_FFT, TEST_HOP_LENGTH);
        assert_eq!(stft_result.len(), expected_frames);
    }

    #[test]
    fn test_stft_silence() {
        let signal = vec![0.0f32; 4096];
        let stft_result = stft(&signal, TEST_N_FFT, TEST_HOP_LENGTH);
        assert!(stft_result.iter().all(|frame| frame.iter().all(|&c| c.norm() < 1e-6)));
    }

    proptest! {
        #[test]
        fn test_mel_htk_properties(
            sr in 8000u32..192000,
            n_fft in prop::sample::select(vec![512, 1024, 2048, 4096]),
            n_mels in 1usize..128,
        ) {
            let fb = MelFilterBank::new(sr, n_fft, n_mels).unwrap();
            prop_assert_eq!(fb.filters.len(), n_mels);
            prop_assert_eq!(fb.filters[0].len(), n_fft / 2 + 1);
            for row in &fb.filters {
                let sum: f32 = row.iter().sum();
                prop_assert!(sum > 0.0);
            }
        }

        #[test]
        fn test_log_mel_l2_normalization(
            n_mels in 2usize..64,
            n_frames in 1usize..100,
        ) {
            let fb = MelFilterBank::new(TEST_SR, TEST_N_FFT, n_mels).unwrap();
            let power = Array2::from_elem((TEST_N_FFT / 2 + 1, n_frames), 1.0f32);
            let mel = fb.apply(&power.view());
            let log_mel = log_mel(&mel.view(), 1.0);
            
            for col in log_mel.columns() {
                let l2_norm: f32 = col.mapv(|x| x * x).sum().sqrt();
                prop_assert!((l2_norm - 1.0).abs() < 1e-4);
            }
        }
    }
    
    #[test]
    fn test_art_vigilance_without_reference() {
        let config = ArtVigilanceConfig::default();
        assert!(art_vigilance(0.3, None, &config));
        assert!(!art_vigilance(0.5, None, &config));
        assert!(!art_vigilance(0.45, None, &config));
    }

    #[test]
    fn test_art_vigilance_with_reference() {
        let config = ArtVigilanceConfig::default();
        let b_uniq = 0.6;
        let threshold = b_uniq * (1.0 - (1.0 - config.rho) * 0.45);
        assert!(art_vigilance(threshold - 0.01, Some(b_uniq), &config));
        assert!(!art_vigilance(threshold + 0.01, Some(b_uniq), &config));
    }

    #[test]
    fn test_art_vigilance_degenerate_flag() {
        let config = ArtVigilanceConfig { degenerate_flag: true, ..Default::default() };
        assert!(art_vigilance(1.0, None, &config));
        assert!(art_vigilance(0.0, Some(0.0), &config));
    }

    #[test]
    fn test_art_vigilance_custom_rho() {
        let config = ArtVigilanceConfig { rho: 0.3, ..Default::default() };
        assert!(art_vigilance(0.25, None, &config));
        assert!(!art_vigilance(0.35, None, &config));
    }

    #[test]
    fn test_evaluate_endogenous_feedback_baseline_missing() {
        let telemetry = Telemetry {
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
        };
        let feedback = evaluate_endogenous_feedback(&telemetry, None);
        assert_eq!(feedback.verdict, Verdict::Neutro);
        assert_eq!(feedback.reason, "baseline_missing");
        assert_relative_eq!(feedback.resonance_score, 0.0, epsilon = 1e-9);
    }

    #[test]
    fn test_evaluate_endogenous_feedback_ajuda() {
        let baseline = Telemetry {
            chi_eff_mean: 1.0,
            pr_traj: 1.0,
            svd_entropy_mean: 1.0,
            ipr_mean: 1.0,
            unique_ratio: 0.5,
            contract_drift: 0.0,
            kuramoto_r_music: 0.5,
            beta_1f: 1.0,
            centroid_hz: 1000.0,
            rms: 0.01,
        };
        let current = Telemetry {
            chi_eff_mean: 1.2,
            pr_traj: 1.1,
            svd_entropy_mean: 1.1,
            ipr_mean: 1.1,
            unique_ratio: 0.6,
            contract_drift: -0.05,
            kuramoto_r_music: 0.6,
            beta_1f: 1.1,
            centroid_hz: 1100.0,
            rms: 0.012,
        };
        let feedback = evaluate_endogenous_feedback(&current, Some(&baseline));
        assert_eq!(feedback.verdict, Verdict::Ajuda);
        assert!(feedback.resonance_score > 0.08);
    }

    #[test]
    fn test_evaluate_endogenous_feedback_atrapalha() {
        let baseline = Telemetry {
            chi_eff_mean: 1.0,
            pr_traj: 1.0,
            svd_entropy_mean: 1.0,
            ipr_mean: 1.0,
            unique_ratio: 0.5,
            contract_drift: 0.0,
            kuramoto_r_music: 0.5,
            beta_1f: 1.0,
            centroid_hz: 1000.0,
            rms: 0.01,
        };
        let current = Telemetry {
            chi_eff_mean: 0.5,
            pr_traj: 0.7,
            svd_entropy_mean: 0.7,
            ipr_mean: 0.7,
            unique_ratio: 0.3,
            contract_drift: 0.2,
            kuramoto_r_music: 0.3,
            beta_1f: 0.8,
            centroid_hz: 800.0,
            rms: 0.005,
        };
        let feedback = evaluate_endogenous_feedback(&current, Some(&baseline));
        assert_eq!(feedback.verdict, Verdict::Atrapalha);
        assert!(feedback.resonance_score < -0.18);
    }

    #[test]
    fn test_evaluate_endogenous_feedback_neutro() {
        let baseline = Telemetry {
            chi_eff_mean: 1.0,
            pr_traj: 1.0,
            svd_entropy_mean: 1.0,
            ipr_mean: 1.0,
            unique_ratio: 0.5,
            contract_drift: 0.0,
            kuramoto_r_music: 0.5,
            beta_1f: 1.0,
            centroid_hz: 1000.0,
            rms: 0.01,
        };
        let current = Telemetry {
            chi_eff_mean: 1.02,
            pr_traj: 1.01,
            svd_entropy_mean: 1.01,
            ipr_mean: 1.01,
            unique_ratio: 0.51,
            contract_drift: 0.0,
            kuramoto_r_music: 0.51,
            beta_1f: 1.01,
            centroid_hz: 1010.0,
            rms: 0.0101,
        };
        let feedback = evaluate_endogenous_feedback(&current, Some(&baseline));
        assert_eq!(feedback.verdict, Verdict::Neutro);
        assert!(feedback.resonance_score > -0.08 && feedback.resonance_score < 0.08);
    }

    #[test]
    fn test_evaluate_endogenous_feedback_or_coercion() {
        let baseline = Telemetry {
            chi_eff_mean: 1.0,
            pr_traj: 1.0,
            svd_entropy_mean: 1.0,
            ipr_mean: 1.0,
            unique_ratio: 0.5,
            contract_drift: 0.0,
            kuramoto_r_music: 0.5,
            beta_1f: 1.0,
            centroid_hz: 1000.0,
            rms: 0.01,
        };
        let current = Telemetry {
            chi_eff_mean: 0.0,
            pr_traj: 0.0,
            svd_entropy_mean: 0.0,
            ipr_mean: 0.0,
            unique_ratio: 0.0,
            contract_drift: 0.0,
            kuramoto_r_music: 0.0,
            beta_1f: 0.0,
            centroid_hz: 0.0,
            rms: 0.0,
        };
        let feedback = evaluate_endogenous_feedback(&current, Some(&baseline));
        assert!(feedback.delta_chi_eff.abs() > 0.0);
        assert!(feedback.delta_pr_traj.abs() > 0.0);
    }

    #[test]
    fn test_f3_controller_alpha_floor() {
        let mut config = F3ControllerConfig::default();
        config.alpha = 0.003;
        config.base_alpha = 0.003;
        let mut controller = F3Controller::new(config);
        
        for _ in 0..10 {
            controller.step(&Feedback {
                verdict: Verdict::Atrapalha,
                resonance_score: -0.5,
                ..Default::default()
            });
        }
        assert_relative_eq!(controller.alpha(), 0.003, epsilon = 1e-9);
    }

    #[test]
    fn test_f3_controller_alpha_ceiling() {
        let mut config = F3ControllerConfig::default();
        config.alpha = 0.025;
        config.base_alpha = 0.025;
        let mut controller = F3Controller::new(config);
        
        for _ in 0..10 {
            controller.step(&Feedback {
                verdict: Verdict::Ajuda,
                resonance_score: 0.5,
                ..Default::default()
            });
        }
        assert_relative_eq!(controller.alpha(), 0.025, epsilon = 1e-9);
    }

    #[test]
    fn test_f3_controller_alpha_adaptation_ajuda() {
        let mut config = F3ControllerConfig::default();
        config.alpha = 0.008;
        config.base_alpha = 0.008;
        let mut controller = F3Controller::new(config);
        
        controller.step(&Feedback {
            verdict: Verdict::Ajuda,
            resonance_score: 0.2,
            ..Default::default()
        });
        assert!(controller.alpha() > 0.008);
        assert!(controller.alpha() <= 0.025);
    }

    #[test]
    fn test_f3_controller_alpha_adaptation_atrapalha() {
        let mut config = F3ControllerConfig::default();
        config.alpha = 0.008;
        config.base_alpha = 0.008;
        let mut controller = F3Controller::new(config);
        
        controller.step(&Feedback {
            verdict: Verdict::Atrapalha,
            resonance_score: -0.2,
            ..Default::default()
        });
        assert!(controller.alpha() < 0.008);
        assert!(controller.alpha() >= 0.003);
    }

    #[test]
    fn test_f3_controller_alpha_adaptation_neutro() {
        let mut config = F3ControllerConfig::default();
        config.alpha = 0.015;
        config.base_alpha = 0.008;
        let mut controller = F3Controller::new(config);
        
        controller.step(&Feedback {
            verdict: Verdict::Neutro,
            resonance_score: 0.01,
            ..Default::default()
        });
        let expected = (0.015_f64 * 1.1).max(0.008).min(0.025);
        assert_relative_eq!(controller.alpha(), expected, epsilon = 1e-9);
    }

    #[test]
    fn test_f3_controller_base_alpha_clamping() {
        let mut config = F3ControllerConfig::default();
        config.base_alpha = 0.5;
        let controller = F3Controller::new(config);
        assert_relative_eq!(controller.base_alpha(), 0.25, epsilon = 1e-9);
        
        let mut config2 = F3ControllerConfig::default();
        config2.base_alpha = -0.1;
        let controller = F3Controller::new(config2);
        assert_relative_eq!(controller.base_alpha(), 0.0, epsilon = 1e-9);
    }

    #[test]
    fn test_f3_controller_state_serialization() {
        let mut config = F3ControllerConfig::default();
        config.alpha = 0.012;
        config.base_alpha = 0.008;
        let mut controller = F3Controller::new(config);
        
        controller.step(&Feedback {
            verdict: Verdict::Ajuda,
            resonance_score: 0.15,
            ..Default::default()
        });
        
        let state = controller.serialize();
        let restored = F3Controller::deserialize(&state).unwrap();
        assert_relative_eq!(restored.alpha(), controller.alpha(), epsilon = 1e-9);
        assert_relative_eq!(restored.base_alpha(), controller.base_alpha(), epsilon = 1e-9);
    }

    #[test]
    fn test_shadow_parity_basic() {
        let config = ParityConfig::default();
        let mut parity = ShadowParity::new(config);
        
        let rust_result = 0.123456f64;
        let py_result = 0.123457f64;
        let result = parity.compare("test_metric", rust_result, py_result, 1e-4);
        
        assert!(result.pass);
        assert!((result.abs_diff - 1e-6).abs() < 1e-10);
    }

    #[test]
    fn test_shadow_parity_failure() {
        let config = ParityConfig::default();
        let mut parity = ShadowParity::new(config);
        
        let rust_result = 0.1f64;
        let py_result = 0.5f64;
        let result = parity.compare("test_metric", rust_result, py_result, 1e-4);
        
        assert!(!result.pass);
        assert!(result.abs_diff > 1e-4);
    }

    #[test]
    fn test_shadow_parity_exact_match() {
        let config = ParityConfig::default();
        let mut parity = ShadowParity::new(config);
        
        let rust_result = 42.0f64;
        let py_result = 42.0f64;
        let result = parity.compare("test_metric", rust_result, py_result, 1e-9);
        
        assert!(result.pass);
        assert_eq!(result.abs_diff, 0.0);
        assert_eq!(result.rel_diff, 0.0);
    }

    #[test]
    fn test_shadow_parity_verdict_comparison() {
        let config = ParityConfig::default();
        let mut parity = ShadowParity::new(config);
        
        let rust_verdict = Verdict::Ajuda;
        let py_verdict = Verdict::Ajuda;
        let result = parity.compare_verdict("feedback", rust_verdict, py_verdict);
        
        assert!(result.pass);
        assert_eq!(result.rust_value, "ajuda");
        assert_eq!(result.py_value, "ajuda");
    }

    #[test]
    fn test_shadow_parity_verdict_mismatch() {
        let config = ParityConfig::default();
        let mut parity = ShadowParity::new(config);
        
        let rust_verdict = Verdict::Ajuda;
        let py_verdict = Verdict::Atrapalha;
        let result = parity.compare_verdict("feedback", rust_verdict, py_verdict);
        
        assert!(!result.pass);
    }

    #[test]
    fn test_shadow_parity_does_not_alter_production() {
        let config = ParityConfig::default();
        let mut parity = ShadowParity::new(config);
        
        let production_value = 0.5f64;
        let _ = parity.compare("test", production_value, 0.5001, 1e-3);
        
        assert_eq!(parity.production_value(), Some(production_value));
    }

    #[test]
    fn test_redact_removes_paths() {
        let config = RedactionConfig::default();
        let input = serde_json::json!({
            "path": "/content/omnimind-native/crates/omnimind-music-resonance/src/lib.rs",
            "home": "/home/user/.config",
            "tmp": "/tmp/omni_worker/data.json",
            "root": "/root/.local/share/omnimind",
            "normal": "this_stays"
        });
        let redacted = redact(&input, &config);
        
        let path_str = redacted["path"].as_str().unwrap();
        assert!(!path_str.contains("/content/"));
        assert!(!path_str.contains("/home/"));
        assert!(!path_str.contains("/tmp/omni"));
        assert!(!path_str.contains("/root/.local"));
        assert_eq!(redacted["normal"], "this_stays");
    }

    #[test]
    fn test_redact_removes_private_fields() {
        let config = RedactionConfig::default();
        let input = serde_json::json!({
            "track_path": "/private/track.wav",
            "session_id": "sess_abc123",
            "corpus_name": "private_corpus",
            "data": "keep_this"
        });
        let redacted = redact(&input, &config);
        
        assert!(redacted["track_path"].as_str().unwrap().contains("[REDACTED]"));
        assert!(redacted["session_id"].as_str().unwrap().contains("[REDACTED]"));
        assert!(redacted["corpus_name"].as_str().unwrap().contains("[REDACTED]"));
        assert_eq!(redacted["data"], "keep_this");
    }

    #[test]
    fn test_redact_nested_objects() {
        let config = RedactionConfig::default();
        let input = serde_json::json!({
            "outer": {
                "inner_path": "/content/secret/file.txt",
                "value": 42
            },
            "array": ["/home/user/file1", "/tmp/omni/file2", "safe"]
        });
        let redacted = redact(&input, &config);
        
        assert!(redacted["outer"]["inner_path"].as_str().unwrap().contains("[REDACTED]"));
        assert_eq!(redacted["outer"]["value"], 42);
        assert!(redacted["array"][0].as_str().unwrap().contains("[REDACTED]"));
        assert!(redacted["array"][1].as_str().unwrap().contains("[REDACTED]"));
        assert_eq!(redacted["array"][2], "safe");
    }

    #[test]
    fn test_redact_preserves_structure() {
        let config = RedactionConfig::default();
        let input = serde_json::json!({
            "null_field": null,
            "bool_field": true,
            "num_field": 3.14,
            "empty_obj": {},
            "empty_arr": []
        });
        let redacted = redact(&input, &config);
        
        assert_eq!(redacted, input);
    }
}
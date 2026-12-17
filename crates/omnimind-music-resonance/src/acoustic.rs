use crate::types::*;
use ndarray::{Array2, ArrayView2};
use rustfft::{FftPlanner, num_complex::Complex};
use std::f32::consts::PI;

impl MelFilterBank {
    pub fn new(sample_rate: u32, n_fft: usize, n_mels: usize) -> Result<Self, &'static str> {
        let sr = sample_rate.clamp(8000, 192000);
        let n_freqs = n_fft / 2 + 1;
        
        let mel_min = 0.0_f32;
        let mel_max = 2595.0 * (1.0 + sr as f32 / 2.0 / 700.0).log10();
        
        let mel_points: Vec<f32> = (0..n_mels + 2)
            .map(|i| mel_min + (mel_max - mel_min) * i as f32 / (n_mels + 1) as f32)
            .collect();
        
        let hz_points: Vec<f32> = mel_points.iter()
            .map(|&m| 700.0 * (10.0_f32.powf(m / 2595.0) - 1.0))
            .collect();
        
        let bin_points: Vec<usize> = hz_points.iter()
            .map(|&hz| ((n_fft as f32 + 1.0) * hz / sr as f32).floor() as usize)
            .collect();
        
        let mut filters = vec![vec![0.0_f32; n_freqs]; n_mels];
        
        for m in 0..n_mels {
            let left = bin_points[m];
            let center = bin_points[m + 1];
            let right = bin_points[m + 2];
            
            let left_f = left as f32;
            let center_f = center as f32;
            let right_f = right as f32;
            
            if center > left {
                for k in left..center {
                    if k < n_freqs {
                        filters[m][k] = (k as f32 - left_f) / (center_f - left_f);
                    }
                }
            } else if center == left && center < n_freqs {
                filters[m][center] = 1.0;
            }
            
            if right > center {
                for k in center..right {
                    if k < n_freqs {
                        filters[m][k] = (right_f - k as f32) / (right_f - center_f);
                    }
                }
            } else if right == center && center < n_freqs {
                filters[m][center] = 1.0;
            }
        }
        
        Ok(Self {
            filters,
            sample_rate: sr,
            n_fft,
            n_mels,
        })
    }
    
    pub fn apply(&self, power: &ArrayView2<f32>) -> Array2<f32> {
        let n_frames = power.ncols();
        let mut mel = Array2::zeros((self.n_mels, n_frames));
        
        for frame in 0..n_frames {
            for m in 0..self.n_mels {
                let mut sum = 0.0_f32;
                for k in 0..self.filters[m].len() {
                    sum += self.filters[m][k] * power[[k, frame]];
                }
                mel[[m, frame]] = sum;
            }
        }
        
        mel
    }
}

pub fn mel_htk(sample_rate: u32, n_fft: usize, n_mels: usize) -> Result<MelFilterBank, &'static str> {
    MelFilterBank::new(sample_rate, n_fft, n_mels)
}

pub fn log_mel(mel: &ArrayView2<f32>, mel_ref: f32) -> Array2<f32> {
    let (n_mels, n_frames) = mel.dim();
    let mut log_mel = Array2::zeros((n_mels, n_frames));
    
    for frame in 0..n_frames {
        let mut frame_sum = 0.0_f32;
        for m in 0..n_mels {
            let val = mel[[m, frame]].max(1e-9);
            let log_val = 10.0 * (val / mel_ref.max(1e-9)).log10();
            log_mel[[m, frame]] = log_val;
            frame_sum += log_val;
        }
        let frame_mean = frame_sum / n_mels as f32;
        
        let mut l2_norm = 0.0_f32;
        for m in 0..n_mels {
            let centered = log_mel[[m, frame]] - frame_mean;
            log_mel[[m, frame]] = centered;
            l2_norm += centered * centered;
        }
        l2_norm = l2_norm.sqrt().max(1e-9);
        
        for m in 0..n_mels {
            log_mel[[m, frame]] /= l2_norm;
        }
    }
    
    log_mel
}

pub fn spectral_centroid(magnitude: &ArrayView2<f32>, freqs: &[f32]) -> f64 {
    let (n_freqs, n_frames) = magnitude.dim();
    if n_frames == 0 || n_freqs == 0 {
        return 0.0;
    }
    
    let mut total_weighted = 0.0_f64;
    let mut total_magnitude = 0.0_f64;
    
    for frame in 0..n_frames {
        for freq_idx in 0..n_freqs {
            let mag = magnitude[[freq_idx, frame]] as f64;
            total_weighted += freqs[freq_idx] as f64 * mag;
            total_magnitude += mag;
        }
    }
    
    if total_magnitude > 0.0 {
        total_weighted / total_magnitude
    } else {
        0.0
    }
}

pub fn rms(power: &ArrayView2<f32>) -> f64 {
    let (n_freqs, n_frames) = power.dim();
    if n_frames == 0 || n_freqs == 0 {
        return 0.0;
    }
    
    let mut sum = 0.0_f64;
    let mut count = 0_usize;
    
    for frame in 0..n_frames {
        for freq_idx in 0..n_freqs {
            sum += power[[freq_idx, frame]] as f64;
            count += 1;
        }
    }
    
    if count > 0 {
        (sum / count as f64).sqrt()
    } else {
        0.0
    }
}

pub fn spectral_flux(log_mel: &ArrayView2<f32>) -> Vec<f32> {
    let (n_mels, n_frames) = log_mel.dim();
    if n_frames < 2 {
        return vec![];
    }
    
    let mut flux = Vec::with_capacity(n_frames - 1);
    
    for frame in 1..n_frames {
        let mut diff_sum = 0.0_f32;
        for m in 0..n_mels {
            let diff = log_mel[[m, frame]] - log_mel[[m, frame - 1]];
            diff_sum += diff * diff;
        }
        flux.push(diff_sum.sqrt());
    }
    
    flux
}

pub fn kuramoto_r(features: &ArrayView2<f32>, n_bands: usize) -> Vec<f64> {
    let (n_frames, n_mels) = features.dim();
    if n_frames == 0 || n_mels == 0 || n_bands == 0 {
        return vec![0.0; n_bands];
    }
    
    let band_size = (n_mels + n_bands - 1) / n_bands;
    let mut r_values = Vec::with_capacity(n_bands);
    
    for band in 0..n_bands {
        let start = band * band_size;
        let end = ((band + 1) * band_size).min(n_mels);
        
        if start >= end {
            r_values.push(0.0);
            continue;
        }
        
        let mut analytic_signals = Vec::new();
        
        for m in start..end {
            let mut signal: Vec<Complex<f32>> = (0..n_frames)
                .map(|t| Complex::new(features[[t, m]], 0.0))
                .collect();
            
            let mut planner = FftPlanner::new();
            let fft = planner.plan_fft_forward(n_frames);
            fft.process(&mut signal);
            
            for k in (n_frames / 2 + 1)..n_frames {
                signal[k] = Complex::new(0.0, 0.0);
            }
            
            let ifft = planner.plan_fft_inverse(n_frames);
            ifft.process(&mut signal);
            
            for t in 0..n_frames {
                signal[t] /= n_frames as f32;
            }
            
            analytic_signals.push(signal);
        }
        
        let mut r_sum = 0.0_f64;
        for t in 0..n_frames {
            let mut phase_sum = Complex::new(0.0, 0.0);
            for sig in &analytic_signals {
                let phase = sig[t].arg();
                phase_sum += Complex::new(phase.cos(), phase.sin());
            }
            let r = (phase_sum.norm() / analytic_signals.len() as f32) as f64;
            r_sum += r;
        }
        
        r_values.push(r_sum / n_frames as f64);
    }
    
    r_values
}

pub fn beta_1f(rms_envelope: &[f32], config: &Beta1fConfig) -> f64 {
    let n = rms_envelope.len();
    if n < 10 {
        return 0.0;
    }
    
    let frame_rate = config.frame_rate;
    let n_fft = n.next_power_of_two();
    
    let mut planner = FftPlanner::new();
    let fft = planner.plan_fft_forward(n_fft);
    
    let mut signal: Vec<Complex<f32>> = rms_envelope.iter()
        .map(|&x| Complex::new(x, 0.0))
        .chain(std::iter::repeat(Complex::new(0.0, 0.0)))
        .take(n_fft)
        .collect();
    
    fft.process(&mut signal);
    
    let n_bins = n_fft / 2 + 1;
    let mut psd = vec![0.0_f32; n_bins];
    for k in 0..n_bins {
        psd[k] = signal[k].norm_sqr() + 1e-12;
    }
    
    let freq_resolution = frame_rate / n_fft as f32;
    let lo_bin = ((config.lo_hz / freq_resolution) as usize).max(1);
    let hi_bin = ((config.hi_hz / freq_resolution) as usize).min(n_bins - 1);
    
    if hi_bin <= lo_bin || (hi_bin - lo_bin + 1) < config.min_bins {
        return 0.0;
    }
    
    let mut log_freqs = Vec::new();
    let mut log_psd = Vec::new();
    
    for k in lo_bin..=hi_bin {
        let freq = k as f32 * freq_resolution;
        log_freqs.push(freq.log10() as f64);
        log_psd.push(psd[k].log10() as f64);
    }
    
    let n_points = log_freqs.len();
    if n_points < 2 {
        return 0.0;
    }
    
    let sum_x: f64 = log_freqs.iter().sum();
    let sum_y: f64 = log_psd.iter().sum();
    let sum_xy: f64 = log_freqs.iter().zip(log_psd.iter()).map(|(x, y)| x * y).sum();
    let sum_x2: f64 = log_freqs.iter().map(|x| x * x).sum();
    
    let denom = n_points as f64 * sum_x2 - sum_x * sum_x;
    if denom.abs() < 1e-12 {
        return 0.0;
    }
    
    let slope = (n_points as f64 * sum_xy - sum_x * sum_y) / denom;
    let beta = (-slope).clamp(0.0, 3.0);
    
    (beta * 10000.0).round() / 10000.0
}

pub fn stft(signal: &[f32], n_fft: usize, hop_length: usize) -> Vec<Vec<Complex<f32>>> {
    if signal.len() < n_fft {
        return vec![];
    }
    
    let n_frames = (signal.len() - n_fft) / hop_length + 1;
    let mut planner = FftPlanner::new();
    let fft = planner.plan_fft_forward(n_fft);
    
    let mut frames = Vec::with_capacity(n_frames);
    
    for frame in 0..n_frames {
        let start = frame * hop_length;
        let mut windowed: Vec<Complex<f32>> = (0..n_fft)
            .map(|i| {
                let idx = start + i;
                let sample = if idx < signal.len() { signal[idx] } else { 0.0 };
                let window = 0.5 * (1.0 - (2.0 * PI * i as f32 / (n_fft - 1) as f32).cos());
                Complex::new(sample * window, 0.0)
            })
            .collect();
        
        fft.process(&mut windowed);
        frames.push(windowed);
    }
    
    frames
}

#[cfg(test)]
mod tests {
    use super::*;
    use ndarray::Array2;
    
    #[test]
    fn test_mel_filter_bank_creation() {
        let fb = MelFilterBank::new(22050, 2048, 64).unwrap();
        assert_eq!(fb.n_mels, 64);
        assert_eq!(fb.filters[0].len(), 1025);
    }
    
    #[test]
    fn test_log_mel_shape() {
        let fb = MelFilterBank::new(22050, 2048, 64).unwrap();
        let power = Array2::ones((1025, 100));
        let mel = fb.apply(&power.view());
        let log_mel = log_mel(&mel.view(), 1.0);
        assert_eq!(log_mel.dim(), (64, 100));
    }
}
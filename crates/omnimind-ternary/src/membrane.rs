//! Membrane encoder/decoder between native ternary substrates and `SharedWorkspace.write_module_state` (`float32[N]`).

use crate::trit::Trit;

/// Encodes a slice of `Trit`s into a normalized `f32` embedding of length `target_dim`
/// suitable for `SharedWorkspace.write_module_state(module_name, embedding: float32[N], ...)`.
///
/// - If `trits.len() < target_dim`, zero-pads (`0.0 = TRMU`).
/// - If `trits.len() > target_dim`, truncates to `target_dim`.
/// - When `l2_normalize` is `true` and the vector has non-zero norm, scales to unit L2 norm.
pub fn encode_trits_to_f32(trits: &[Trit], target_dim: usize, l2_normalize: bool) -> Vec<f32> {
    let mut out = vec![0.0f32; target_dim];
    let copy_len = trits.len().min(target_dim);
    for i in 0..copy_len {
        out[i] = trits[i].as_f32();
    }
    if l2_normalize {
        let norm_sq: f32 = out.iter().map(|&x| x * x).sum();
        if norm_sq > 0.0 {
            let inv_norm = 1.0 / norm_sq.sqrt();
            for x in &mut out {
                *x *= inv_norm;
            }
        }
    }
    out
}

/// Quantizes a `float32` embedding back into balanced `Trit`s using a symmetric dead-zone `threshold`.
///
/// Values in `[-threshold, +threshold]` map to `Trit::Zero` (`TRMU`).
pub fn decode_f32_to_trits(embedding: &[f32], threshold: f32) -> Vec<Trit> {
    let thresh = threshold.abs();
    embedding
        .iter()
        .map(|&v| {
            if v > thresh {
                Trit::Pos
            } else if v < -thresh {
                Trit::Neg
            } else {
                Trit::Zero
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_membrane_roundtrip() {
        let trits = [Trit::Pos, Trit::Zero, Trit::Neg, Trit::Pos];
        let emb = encode_trits_to_f32(&trits, 8, true);
        assert_eq!(emb.len(), 8);
        let norm: f32 = emb.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-6);

        let decoded = decode_f32_to_trits(&emb[..4], 0.2);
        assert_eq!(decoded, trits);
    }
}

//! Hamming `[7, 4, 3]` and `[15, 11, 3]` syndrome decoders for OmniMind fault/staleness localization.
//!
//! Validated in Exp-S2 (`[7,4,3]` over 7 rhizomatic channels / kernel organs) and
//! Exp-M (`[15,11,3]` over 15 D15 sectors): achieves 100% single-fault localization.

/// Result of a Hamming syndrome check over `N` channels (`N = 7` or `N = 15`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyndromeDiagnosis {
    /// Raw syndrome integer (`0` = healthy, `1..=N` = 1-based faulty channel index).
    pub syndrome: u8,
    /// 0-based index of the localized faulty channel, if `syndrome != 0`.
    pub faulty_channel: Option<usize>,
}

/// Computes the 3-bit Hamming `[7, 4, 3]` syndrome over 7 channel fault flags (`true` = anomalous/stale).
///
/// Uses standard 1-based column parity (`1..=7` in binary: bit 0 = col&1, bit 1 = col&2, bit 2 = col&4).
/// Any single-channel fault produces a unique non-zero syndrome `1..=7` locating `channel = syndrome - 1`.
#[inline]
pub fn diagnose_7_channels(faults: &[bool; 7]) -> SyndromeDiagnosis {
    let mut syn: u8 = 0;
    for (idx, &is_faulty) in faults.iter().enumerate() {
        if is_faulty {
            syn ^= (idx as u8) + 1;
        }
    }
    SyndromeDiagnosis {
        syndrome: syn,
        faulty_channel: if syn == 0 {
            None
        } else {
            Some((syn - 1) as usize)
        },
    }
}

/// Computes the 4-bit Hamming `[15, 11, 3]` syndrome over 15 D15 sector fault flags.
///
/// Any single-sector fault produces a unique non-zero syndrome `1..=15` locating `sector = syndrome - 1`.
#[inline]
pub fn diagnose_15_sectors(faults: &[bool; 15]) -> SyndromeDiagnosis {
    let mut syn: u8 = 0;
    for (idx, &is_faulty) in faults.iter().enumerate() {
        if is_faulty {
            syn ^= (idx as u8) + 1;
        }
    }
    SyndromeDiagnosis {
        syndrome: syn,
        faulty_channel: if syn == 0 {
            None
        } else {
            Some((syn - 1) as usize)
        },
    }
}

/// Encodes 4 data bits into a 7-bit systematic/standard-position Hamming `[7, 4, 3]` codeword.
/// Parity positions (1-based): 1, 2, 4. Data positions (1-based): 3, 5, 6, 7.
pub fn encode_hamming_7_4(data: [bool; 4]) -> [bool; 7] {
    let mut cw = [false; 7];
    cw[2] = data[0]; // pos 3
    cw[4] = data[1]; // pos 5
    cw[5] = data[2]; // pos 6
    cw[6] = data[3]; // pos 7
    cw[0] = cw[2] ^ cw[4] ^ cw[6]; // p1 covers 1,3,5,7
    cw[1] = cw[2] ^ cw[5] ^ cw[6]; // p2 covers 2,3,6,7
    cw[3] = cw[4] ^ cw[5] ^ cw[6]; // p4 covers 4,5,6,7
    cw
}

/// Decodes a possibly 1-bit-corrupted 7-bit Hamming `[7, 4, 3]` codeword, returning `(corrected_data, syndrome)`.
pub fn decode_hamming_7_4(mut cw: [bool; 7]) -> ([bool; 4], SyndromeDiagnosis) {
    let diag = diagnose_7_channels(&cw);
    if let Some(idx) = diag.faulty_channel {
        cw[idx] = !cw[idx];
    }
    ([cw[2], cw[4], cw[5], cw[6]], diag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_7_channel_single_fault_100_percent() {
        assert_eq!(diagnose_7_channels(&[false; 7]).faulty_channel, None);
        for ch in 0..7 {
            let mut f = [false; 7];
            f[ch] = true;
            let diag = diagnose_7_channels(&f);
            assert_eq!(diag.syndrome, (ch + 1) as u8);
            assert_eq!(diag.faulty_channel, Some(ch));
        }
    }

    #[test]
    fn test_15_sector_single_fault_100_percent() {
        assert_eq!(diagnose_15_sectors(&[false; 15]).faulty_channel, None);
        for sec in 0..15 {
            let mut f = [false; 15];
            f[sec] = true;
            let diag = diagnose_15_sectors(&f);
            assert_eq!(diag.syndrome, (sec + 1) as u8);
            assert_eq!(diag.faulty_channel, Some(sec));
        }
    }

    #[test]
    fn test_hamming_7_4_encode_decode_single_bit_flip() {
        for bits in 0u8..16 {
            let data = [
                (bits & 1) != 0,
                (bits & 2) != 0,
                (bits & 4) != 0,
                (bits & 8) != 0,
            ];
            let cw = encode_hamming_7_4(data);
            for flip in 0..7 {
                let mut corrupted = cw;
                corrupted[flip] = !corrupted[flip];
                let (decoded, diag) = decode_hamming_7_4(corrupted);
                assert_eq!(decoded, data);
                assert_eq!(diag.faulty_channel, Some(flip));
            }
        }
    }
}

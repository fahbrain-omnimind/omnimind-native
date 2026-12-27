use omnimind_dl_core::error::DlError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Multiplicity {
    None,
    Bonferroni,
    Holm,
}

pub fn adjust_pvalues(p: &[f64], method: Multiplicity) -> Result<Vec<f64>, DlError> {
    if p.is_empty() {
        return Ok(vec![]);
    }
    for &pi in p {
        if !pi.is_finite() || !(0.0..=1.0).contains(&pi) {
            return Err(DlError::InvalidInput {
                field: "p-value",
                reason: "must be finite and in [0, 1]",
            });
        }
    }

    let n = p.len();
    let mut adjusted = p.to_vec();

    match method {
        Multiplicity::None => {}
        Multiplicity::Bonferroni => {
            for aj in &mut adjusted {
                *aj = (*aj * (n as f64)).min(1.0);
            }
        }
        Multiplicity::Holm => {
            let mut sorted_idx: Vec<usize> = (0..n).collect();
            sorted_idx.sort_by(|&i, &j| p[i].total_cmp(&p[j]));
            for (rank, &i) in sorted_idx.iter().enumerate() {
                let h_adj = (p[i] * ((n - rank) as f64)).min(1.0);
                adjusted[i] = h_adj;
            }
            // Enforce monotonicity: adjusted[sorted[rank]] >= adjusted[sorted[rank - 1]]
            for rank in 1..sorted_idx.len() {
                let j = sorted_idx[rank];
                let k = sorted_idx[rank - 1];
                if adjusted[j] < adjusted[k] {
                    adjusted[j] = adjusted[k];
                }
            }
        }
    }

    Ok(adjusted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adjust_pvalues_rejects_non_finite_and_out_of_range() {
        for bad in [
            vec![f64::NAN, 0.2],
            vec![0.1, f64::INFINITY],
            vec![0.1, f64::NEG_INFINITY],
            vec![-0.01, 0.5],
            vec![0.5, 1.01],
        ] {
            for method in [Multiplicity::None, Multiplicity::Bonferroni, Multiplicity::Holm] {
                assert!(adjust_pvalues(&bad, method).is_err());
            }
        }
    }

    #[test]
    fn test_adjust_pvalues_holm_valid() {
        let out = adjust_pvalues(&[0.04, 0.01, 0.03], Multiplicity::Holm).unwrap();
        assert!((out[1] - 0.03).abs() < 1e-12);
        assert!((out[2] - 0.06).abs() < 1e-12);
        assert!((out[0] - 0.06).abs() < 1e-12);
    }
}

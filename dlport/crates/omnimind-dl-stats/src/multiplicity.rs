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
// SPDX-License-Identifier: Apache-2.0
//! Copeland aggregation over multiple MCDA rankings (article 13, section VI).
//!
//! For every pair of objects the number of methods ranking one above the other
//! is counted. A strict majority wins; a tie is an explicit `ties` entry and
//! contributes no win/loss to either object ("both lose" is recorded, never
//! applied silently).

use omnimind_dl_core::DlError;

/// Copeland result over `n` objects.
#[derive(Debug, Clone, PartialEq)]
pub struct RankingResult {
    /// `wins - losses` per object (ties contribute 0).
    pub scores: Vec<f64>,
    /// Objects in descending Copeland score; stable ties by ascending index.
    pub ranking: Vec<usize>,
    /// Explicit pairs (i, j) with equal win/loss counts across all methods.
    pub ties: Vec<(usize, usize)>,
}

/// Aggregate per-method rankings with Copeland.
///
/// Each inner `Vec` is one complete ranking of the objects, best first, using
/// 0-based object indices. All rankings must be permutations of `0..n` and
/// must share the same `n`.
pub fn copeland(rankings: &[Vec<usize>]) -> Result<RankingResult, DlError> {
    if rankings.is_empty() {
        return Err(DlError::InvalidInput {
            field: "rankings",
            reason: "at least one ranking is required",
        });
    }
    let n = rankings[0].len();
    if n == 0 {
        return Err(DlError::InvalidInput {
            field: "rankings",
            reason: "rankings must contain at least one object",
        });
    }
    for ranking in rankings.iter() {
        if ranking.len() != n {
            return Err(DlError::InvalidInput {
                field: "rankings",
                reason: "all rankings must have the same length",
            });
        }
        let mut seen = vec![false; n];
        for &obj in ranking {
            if obj >= n {
                return Err(DlError::InvalidInput {
                    field: "rankings",
                    reason: "object index out of range",
                });
            }
            if seen[obj] {
                return Err(DlError::InvalidInput {
                    field: "rankings",
                    reason: "ranking contains a duplicate object",
                });
            }
            seen[obj] = true;
        }
    }

    let m = rankings.len();
    let mut beats = vec![vec![0i32; n]; n];
    let mut ties = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            let mut wins_i = 0i32;
            for ranking in rankings {
                let pi = ranking
                    .iter()
                    .position(|&x| x == i)
                    .expect("validated permutation");
                let pj = ranking
                    .iter()
                    .position(|&x| x == j)
                    .expect("validated permutation");
                if pi < pj {
                    wins_i += 1;
                }
            }
            let wins_j = m as i32 - wins_i;
            if wins_i > wins_j {
                beats[i][j] = 1;
            } else if wins_j > wins_i {
                beats[j][i] = 1;
            } else {
                ties.push((i, j));
            }
        }
    }
    let mut scores = vec![0.0f64; n];
    for i in 0..n {
        let mut wins = 0i32;
        let mut losses = 0i32;
        for j in 0..n {
            if i == j {
                continue;
            }
            if beats[i][j] == 1 {
                wins += 1;
            } else if beats[j][i] == 1 {
                losses += 1;
            }
        }
        scores[i] = wins as f64 - losses as f64;
    }
    let mut ranking: Vec<usize> = (0..n).collect();
    ranking.sort_by(|&a, &b| {
        scores[b]
            .partial_cmp(&scores[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    Ok(RankingResult {
        scores,
        ranking,
        ties,
    })
}

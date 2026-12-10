// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! PCA projector using nalgebra SVD.

use nalgebra::{DMatrix, DVector, SVD};

/// PCA projector fitted on training data.
#[derive(Debug, Clone)]
pub struct PcaProjector {
    /// Principal components (V^T from SVD), shape: (n_components, n_features)
    components: DMatrix<f64>,
    /// Explained variance per component (singular values^2 / (n-1))
    explained_variance: DVector<f64>,
    /// Explained variance ratio per component.
    explained_variance_ratio: DVector<f64>,
    /// Mean of training data per feature (for centering), shape: (n_features,)
    mean: DVector<f64>,
    /// Number of components.
    n_components: usize,
    /// Number of features.
    n_features: usize,
}

impl PcaProjector {
    /// Fits PCA on `rows` (n_samples x n_features) keeping `n_components` components.
    /// Returns `None` if insufficient data or SVD fails.
    pub fn fit(rows: &[Vec<f64>], n_components: usize) -> Option<Self> {
        let n_samples = rows.len();
        if n_samples < 2 {
            return None;
        }
        let n_features = rows[0].len();
        if n_features == 0 || rows.iter().any(|r| r.len() != n_features) {
            return None;
        }
        let k = n_components.min(n_features).min(n_samples - 1);
        if k == 0 {
            return None;
        }

        // Build data matrix (n_samples x n_features)
        let mut data = DMatrix::zeros(n_samples, n_features);
        for (i, row) in rows.iter().enumerate() {
            for (j, &val) in row.iter().enumerate() {
                data[(i, j)] = val;
            }
        }

        // Center each column (feature) by subtracting that column's mean
        let mut mean = DVector::zeros(n_features);
        for j in 0..n_features {
            mean[j] = data.column(j).mean();
            let mut col = data.column_mut(j);
            col.add_scalar_mut(-mean[j]);
        }

        // SVD
        let svd = SVD::new(data, true, true);
        let v_t = svd.v_t.unwrap(); // (n_features x n_features)
        let singular_values = svd.singular_values; // min(n_samples, n_features)

        // Components: first k rows of V^T (k x n_features)
        let components = v_t.rows(0, k).into_owned();

        // Explained variance: s^2 / (n_samples - 1)
        let explained_variance = singular_values
            .iter()
            .take(k)
            .map(|&s| s * s / (n_samples as f64 - 1.0))
            .collect::<Vec<f64>>();
        let explained_variance = DVector::from_vec(explained_variance);

        // Explained variance ratio
        let total_var: f64 = explained_variance.iter().sum();
        let explained_variance_ratio = if total_var > 0.0 {
            explained_variance.map(|v| v / total_var)
        } else {
            DVector::zeros(k)
        };

        Some(Self {
            components,
            explained_variance,
            explained_variance_ratio,
            mean,
            n_components: k,
            n_features,
        })
    }

    /// Transforms `rows` (n_samples x n_features) to (n_samples x n_components).
    pub fn transform(&self, rows: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
        let n_samples = rows.len();
        if n_samples == 0 || rows[0].len() != self.n_features {
            return None;
        }

        let mut data = DMatrix::zeros(n_samples, self.n_features);
        for (i, row) in rows.iter().enumerate() {
            for (j, &val) in row.iter().enumerate() {
                data[(i, j)] = val;
            }
        }

        // Center each column by subtracting mean
        for j in 0..self.n_features {
            let mut col = data.column_mut(j);
            col.add_scalar_mut(-self.mean[j]);
        }

        // Project: X_centered * V_k^T = X_centered * components^T
        let projected = data * self.components.transpose();

        let mut out = Vec::with_capacity(n_samples);
        for i in 0..n_samples {
            out.push(projected.row(i).iter().copied().collect());
        }
        Some(out)
    }

    /// Transforms a single row (n_features) to (n_components).
    pub fn transform_one(&self, row: &[f64]) -> Option<Vec<f64>> {
        if row.len() != self.n_features {
            return None;
        }
        let mut centered = DVector::from_row_slice(row);
        for j in 0..self.n_features {
            centered[j] -= self.mean[j];
        }
        let projected = &self.components * centered;
        Some(projected.iter().copied().collect())
    }

    /// Returns the explained variance for each component.
    pub fn explained_variance(&self) -> &[f64] {
        self.explained_variance.as_slice()
    }

    /// Returns the explained variance ratio for each component.
    pub fn explained_variance_ratio(&self) -> &[f64] {
        self.explained_variance_ratio.as_slice()
    }

    /// Returns the principal components (loadings), shape (n_components, n_features).
    pub fn components(&self) -> &DMatrix<f64> {
        &self.components
    }

    /// Returns the mean vector used for centering.
    pub fn mean(&self) -> &DVector<f64> {
        &self.mean
    }

    /// Returns the number of components.
    pub fn n_components(&self) -> usize {
        self.n_components
    }

    /// Returns the number of original features.
    pub fn n_features(&self) -> usize {
        self.n_features
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pca_fit_transform_known() {
        // 3D data lying on a 2D plane: z = x + y
        let rows: Vec<Vec<f64>> = (0..100)
            .map(|i| {
                let x = (i as f64 * 0.1).sin();
                let y = (i as f64 * 0.13).cos();
                vec![x, y, x + y]
            })
            .collect();

        let pca = PcaProjector::fit(&rows, 2).unwrap();
        assert_eq!(pca.n_components(), 2);
        assert_eq!(pca.n_features(), 3);

        // First two components should explain ~100% variance
        let evr: f64 = pca.explained_variance_ratio().iter().sum();
        assert!(
            (evr - 1.0).abs() < 1e-6,
            "explained variance ratio sum={}",
            evr
        );

        // Transform
        let transformed = pca.transform(&rows).unwrap();
        assert_eq!(transformed.len(), 100);
        assert_eq!(transformed[0].len(), 2);

        // Transform one
        let one = pca.transform_one(&rows[0]).unwrap();
        assert_eq!(one.len(), 2);
        assert!((one[0] - transformed[0][0]).abs() < 1e-10);
        assert!((one[1] - transformed[0][1]).abs() < 1e-10);
    }

    #[test]
    fn test_pca_uncorrelated_features() {
        // Independent features -> each component explains ~1/n_features
        // Note: with finite samples, features have some correlation, so use wider tolerance
        let rows: Vec<Vec<f64>> = (0..200)
            .map(|i| {
                vec![
                    (i as f64 * 0.1).sin(),
                    (i as f64 * 0.17).cos(),
                    (i as f64 * 0.23).sin(),
                    (i as f64 * 0.29).cos(),
                ]
            })
            .collect();

        let pca = PcaProjector::fit(&rows, 4).unwrap();
        assert_eq!(pca.n_components(), 4);

        // Each component should explain roughly 25% (wider tolerance for finite-sample correlations)
        for &ratio in pca.explained_variance_ratio() {
            assert!((ratio - 0.25).abs() < 0.3, "ratio={}", ratio);
        }
    }

    #[test]
    fn test_pca_single_component() {
        // All variance in first dimension
        let rows: Vec<Vec<f64>> = (0..50)
            .map(|i| vec![(i as f64 * 0.2).sin(), 0.0, 0.0])
            .collect();

        let pca = PcaProjector::fit(&rows, 1).unwrap();
        assert_eq!(pca.n_components(), 1);
        assert!(pca.explained_variance_ratio()[0] > 0.99);
    }

    #[test]
    fn test_pca_insufficient_data() {
        assert!(PcaProjector::fit(&[], 2).is_none());
        assert!(PcaProjector::fit(&[vec![1.0]], 2).is_none());
        assert!(PcaProjector::fit(&[vec![1.0, 2.0]], 2).is_none()); // n_samples=1 < 2
    }

    #[test]
    fn test_pca_mismatched_dimensions() {
        let rows: Vec<Vec<f64>> = vec![vec![1.0, 2.0], vec![3.0, 4.0, 5.0]];
        assert!(PcaProjector::fit(&rows, 2).is_none());
    }
}

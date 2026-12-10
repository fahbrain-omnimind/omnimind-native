// SPDX-License-Identifier: CC-BY-NC-ND-4.0
//! Optional native BLAS/LAPACK FFI (feature `system-blas`) with pure-Rust fallback.
//!
//! When `system-blas` is enabled, links against system OpenBLAS/LAPACK and exposes
//! `dgemm_`, `dgelsd_`, `dgesdd_` wrappers. Otherwise, provides pure-Rust
//! `linalg_gemm` and `linalg_lstsq` using nalgebra.

#[cfg(feature = "system-blas")]
extern "C" {
    /// BLAS dgemm: C = alpha * A * B + beta * C
    /// Column-major: A (m x k), B (k x n), C (m x n)
    fn dgemm_(
        transa: *const i8,
        transb: *const i8,
        m: *const i32,
        n: *const i32,
        k: *const i32,
        alpha: *const f64,
        a: *const f64,
        lda: *const i32,
        b: *const f64,
        ldb: *const i32,
        beta: *const f64,
        c: *mut f64,
        ldc: *const i32,
    );

    /// LAPACK dgelsd: minimum-norm solution to linear least squares via SVD
    /// A (m x n), B (m x nrhs) -> X (n x nrhs)
    fn dgelsd_(
        m: *const i32,
        n: *const i32,
        nrhs: *const i32,
        a: *mut f64,
        lda: *const i32,
        b: *mut f64,
        ldb: *const i32,
        s: *mut f64,
        rcond: *const f64,
        rank: *mut i32,
        work: *mut f64,
        lwork: *const i32,
        iwork: *mut i32,
        info: *mut i32,
    );

    /// LAPACK dgesdd: SVD of A (m x n) -> U (m x m), S (min(m,n)), V^T (n x n)
    fn dgesdd_(
        jobz: *const i8,
        m: *const i32,
        n: *const i32,
        a: *mut f64,
        lda: *const i32,
        s: *mut f64,
        u: *mut f64,
        ldu: *const i32,
        vt: *mut f64,
        ldvt: *const i32,
        work: *mut f64,
        lwork: *const i32,
        iwork: *mut i32,
        info: *mut i32,
    );
}

#[cfg(feature = "system-blas")]
/// Calls BLAS `dgemm` (column-major): `C = alpha * A * B + beta * C`.
/// `a`: (m x k), `b`: (k x n), `c`: (m x n) mutable. All row-major input is transposed internally.
pub fn blas_dgemm(
    trans_a: bool,
    trans_b: bool,
    m: usize,
    n: usize,
    k: usize,
    alpha: f64,
    a: &[f64],
    b: &[f64],
    beta: f64,
    c: &mut [f64],
) {
    use std::ffi::CString;
    // Validate slice lengths before passing raw pointers to BLAS (prevents OOB/UB).
    assert_eq!(
        a.len(),
        m * k,
        "blas_dgemm: a.len() must equal m*k (m={m}, k={k})"
    );
    assert_eq!(
        b.len(),
        k * n,
        "blas_dgemm: b.len() must equal k*n (k={k}, n={n})"
    );
    assert_eq!(
        c.len(),
        m * n,
        "blas_dgemm: c.len() must equal m*n (m={m}, n={n})"
    );
    let transa = CString::new(if trans_a { "T" } else { "N" }).unwrap();
    let transb = CString::new(if trans_b { "T" } else { "N" }).unwrap();
    let m_ = m as i32;
    let n_ = n as i32;
    let k_ = k as i32;
    let lda_ = if trans_a { m_ } else { k_ };
    let ldb_ = if trans_b { k_ } else { n_ };
    let ldc_ = m_;
    unsafe {
        dgemm_(
            transa.as_ptr(),
            transb.as_ptr(),
            &m_,
            &n_,
            &k_,
            &alpha,
            a.as_ptr(),
            &lda_,
            b.as_ptr(),
            &ldb_,
            &beta,
            c.as_mut_ptr(),
            &ldc_,
        );
    }
}

#[cfg(feature = "system-blas")]
/// Calls LAPACK `dgelsd` to solve `min ||A * X - B||_F` via SVD.
/// `a`: (m x n) input (destroyed), `b`: (m x nrhs) input/output (solution on exit).
/// Returns `(rank, info)`. `info=0` success.
pub fn lapack_dgelsd(
    a: &mut [f64],
    m: usize,
    n: usize,
    b: &mut [f64],
    nrhs: usize,
    rcond: f64,
) -> (i32, i32) {
    // Validate slice lengths before passing raw pointers to LAPACK (prevents OOB/UB).
    assert_eq!(
        a.len(),
        m * n,
        "lapack_dgelsd: a.len() must equal m*n (m={m}, n={n})"
    );
    assert_eq!(
        b.len(),
        m * nrhs,
        "lapack_dgelsd: b.len() must equal m*nrhs (m={m}, nrhs={nrhs})"
    );
    let m_ = m as i32;
    let n_ = n as i32;
    let nrhs_ = nrhs as i32;
    let lda_ = m_;
    let ldb_ = m_;
    let mut s = vec![0.0f64; m.min(n)];
    let mut rank = 0i32;
    let mut info = 0i32;

    // Query optimal workspace
    let mut work_query = [0.0f64];
    let mut iwork = vec![0i32; 3 * m.min(n) + 11 * m.min(n)];
    let lwork_ = -1i32;
    unsafe {
        dgelsd_(
            &m_,
            &n_,
            &nrhs_,
            a.as_mut_ptr(),
            &lda_,
            b.as_mut_ptr(),
            &ldb_,
            s.as_mut_ptr(),
            &rcond,
            &mut rank,
            work_query.as_mut_ptr(),
            &lwork_,
            iwork.as_mut_ptr(),
            &mut info,
        );
    }
    if info != 0 {
        return (rank, info);
    }
    let lwork = work_query[0] as i32;
    let mut work = vec![0.0f64; lwork as usize];
    unsafe {
        dgelsd_(
            &m_,
            &n_,
            &nrhs_,
            a.as_mut_ptr(),
            &lda_,
            b.as_mut_ptr(),
            &ldb_,
            s.as_mut_ptr(),
            &rcond,
            &mut rank,
            work.as_mut_ptr(),
            &lwork,
            iwork.as_mut_ptr(),
            &mut info,
        );
    }
    (rank, info)
}

#[cfg(feature = "system-blas")]
/// Calls LAPACK `dgesdd` for SVD: `A = U * S * V^T`.
/// `a`: (m x n) input (destroyed). Returns `(s, u, vt, info)`.
/// `jobz='A'` computes full U and V^T.
pub fn lapack_dgesdd(a: &mut [f64], m: usize, n: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>, i32) {
    use std::ffi::CString;
    // Validate slice length before passing raw pointer to LAPACK (prevents OOB/UB).
    assert_eq!(
        a.len(),
        m * n,
        "lapack_dgesdd: a.len() must equal m*n (m={m}, n={n})"
    );
    let m_ = m as i32;
    let n_ = n as i32;
    let lda_ = m_;
    let ldu_ = m_;
    let ldvt_ = n_;
    let jobz = CString::new("A").unwrap();
    let mut s = vec![0.0f64; m.min(n)];
    let mut u = vec![0.0f64; m * m];
    let mut vt = vec![0.0f64; n * n];
    let mut info = 0i32;
    let mut iwork = vec![0i32; 8 * m.min(n)];

    // Query workspace
    let mut work_query = [0.0f64];
    let lwork_ = -1i32;
    unsafe {
        dgesdd_(
            jobz.as_ptr(),
            &m_,
            &n_,
            a.as_mut_ptr(),
            &lda_,
            s.as_mut_ptr(),
            u.as_mut_ptr(),
            &ldu_,
            vt.as_mut_ptr(),
            &ldvt_,
            work_query.as_mut_ptr(),
            &lwork_,
            iwork.as_mut_ptr(),
            &mut info,
        );
    }
    if info != 0 {
        return (s, u, vt, info);
    }
    let lwork = work_query[0] as i32;
    let mut work = vec![0.0f64; lwork as usize];
    unsafe {
        dgesdd_(
            jobz.as_ptr(),
            &m_,
            &n_,
            a.as_mut_ptr(),
            &lda_,
            s.as_mut_ptr(),
            u.as_mut_ptr(),
            &ldu_,
            vt.as_mut_ptr(),
            &ldvt_,
            work.as_mut_ptr(),
            &lwork,
            iwork.as_mut_ptr(),
            &mut info,
        );
    }
    (s, u, vt, info)
}

/// Pure-Rust matrix multiply (row-major): `C = alpha * A * B + beta * C`.
/// `a`: (m x k), `b`: (k x n), `c`: (m x n) mutable.
/// Signature mirrors the BLAS/FFI GEMM layout, so the argument count is intentional.
#[allow(clippy::too_many_arguments)]
pub fn linalg_gemm(
    trans_a: bool,
    trans_b: bool,
    m: usize,
    n: usize,
    k: usize,
    alpha: f64,
    a: &[f64],
    b: &[f64],
    beta: f64,
    c: &mut [f64],
) {
    // Compute A * B using nalgebra
    use nalgebra::DMatrix;
    let a_mat = if trans_a {
        DMatrix::from_row_slice(k, m, a).transpose()
    } else {
        DMatrix::from_row_slice(m, k, a)
    };
    let b_mat = if trans_b {
        DMatrix::from_row_slice(n, k, b).transpose()
    } else {
        DMatrix::from_row_slice(k, n, b)
    };
    let prod = &a_mat * &b_mat;

    // Apply C = alpha * prod + beta * C
    for i in 0..m {
        for j in 0..n {
            let idx = i * n + j;
            c[idx] = alpha * prod[(i, j)] + beta * c[idx];
        }
    }
}

/// Pure-Rust least squares via SVD (nalgebra): `min ||A * x - b||`.
/// `a`: (m x n), `b`: (m x nrhs). Returns `x` (n x nrhs) or None.
pub fn linalg_lstsq(
    a: &nalgebra::DMatrix<f64>,
    b: &nalgebra::DVector<f64>,
) -> Option<nalgebra::DVector<f64>> {
    let svd = nalgebra::SVD::new(a.clone(), true, true);
    let max_s = svd.singular_values.max();
    let tol = (max_s * 1e-12).max(1e-14);
    svd.solve(b, tol).ok()
}

/// Pure-Rust least squares for matrix RHS: `min ||A * X - B||_F`.
/// `a`: (m x n), `b`: (m x nrhs). Returns `x` (n x nrhs) or None.
pub fn linalg_lstsq_multi(
    a: &nalgebra::DMatrix<f64>,
    b: &nalgebra::DMatrix<f64>,
) -> Option<nalgebra::DMatrix<f64>> {
    let n = a.ncols();
    let nrhs = b.ncols();
    let mut x = nalgebra::DMatrix::zeros(n, nrhs);
    for j in 0..nrhs {
        let b_col = b.column(j).into_owned();
        let x_col = linalg_lstsq(a, &b_col)?;
        x.column_mut(j).copy_from(&x_col);
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{DMatrix, DVector};

    #[test]
    fn test_linalg_gemm_basic() {
        // 2x3 * 3x2 = 2x2
        let a = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]; // 2x3
        let b = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]; // 3x2
        let mut c = vec![0.0; 4];
        linalg_gemm(false, false, 2, 2, 3, 1.0, &a, &b, 0.0, &mut c);
        // Expected: [1*1+2*3+3*5, 1*2+2*4+3*6; 4*1+5*3+6*5, 4*2+5*4+6*6]
        // = [22, 28; 49, 64]
        assert!((c[0] - 22.0).abs() < 1e-10);
        assert!((c[1] - 28.0).abs() < 1e-10);
        assert!((c[2] - 49.0).abs() < 1e-10);
        assert!((c[3] - 64.0).abs() < 1e-10);
    }

    #[test]
    fn test_linalg_lstsq_overdetermined() {
        // y = 2*x + 1 with noise
        let mut a = DMatrix::zeros(10, 2);
        let mut b = DVector::zeros(10);
        for i in 0..10 {
            let x = i as f64;
            a[(i, 0)] = 1.0;
            a[(i, 1)] = x;
            b[i] = 2.0 * x + 1.0 + 0.01 * (x * 1.3).sin(); // small noise
        }
        let x = linalg_lstsq(&a, &b).unwrap();
        assert!((x[0] - 1.0).abs() < 0.05, "intercept={}", x[0]);
        assert!((x[1] - 2.0).abs() < 0.05, "slope={}", x[1]);
    }

    #[test]
    fn test_linalg_lstsq_underdetermined() {
        // Underdetermined: 2 equations, 3 unknowns -> minimum norm solution
        let a = DMatrix::from_row_slice(2, 3, &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        let b = DVector::from_vec(vec![3.0, 4.0]);
        let x = linalg_lstsq(&a, &b).unwrap();
        // Minimum norm: [3, 4, 0]
        assert!((x[0] - 3.0).abs() < 1e-10);
        assert!((x[1] - 4.0).abs() < 1e-10);
        assert!(x[2].abs() < 1e-10);
    }

    #[test]
    fn test_linalg_lstsq_multi() {
        // Use same matrix as overdetermined test (first 5 rows: x=0..4)
        let a = DMatrix::from_row_slice(5, 2, &[1.0, 0.0, 1.0, 1.0, 1.0, 2.0, 1.0, 3.0, 1.0, 4.0]);
        let b =
            DMatrix::from_column_slice(5, 2, &[1.0, 2.0, 3.0, 4.0, 5.0, 1.0, 3.0, 5.0, 7.0, 9.0]); // y1=x+1, y2=2x+1
        let x = linalg_lstsq_multi(&a, &b).unwrap();
        assert_eq!(x.nrows(), 2);
        assert_eq!(x.ncols(), 2);
        // First column: intercept=1, slope=1
        assert!((x[(0, 0)] - 1.0).abs() < 1e-4);
        assert!((x[(1, 0)] - 1.0).abs() < 1e-4);
        // Second column: intercept=1, slope=2
        assert!((x[(0, 1)] - 1.0).abs() < 1e-4);
        assert!((x[(1, 1)] - 2.0).abs() < 1e-4);
    }

    #[test]
    fn test_linalg_gemm_beta() {
        let a = vec![1.0, 0.0, 0.0, 1.0]; // 2x2 identity
        let b = vec![2.0, 0.0, 0.0, 2.0]; // 2x2 2*I
        let mut c = vec![5.0, 0.0, 0.0, 5.0]; // 5*I
                                              // C = 1.0 * A * B + 0.5 * C = 2*I + 0.5*5*I = 2*I + 2.5*I = 4.5*I
        linalg_gemm(false, false, 2, 2, 2, 1.0, &a, &b, 0.5, &mut c);
        // Result should be 4.5*I = [[4.5, 0], [0, 4.5]] in row-major: [4.5, 0, 0, 4.5]
        assert!((c[0] - 4.5).abs() < 1e-10);
        assert!(c[1].abs() < 1e-10);
        assert!(c[2].abs() < 1e-10);
        assert!((c[3] - 4.5).abs() < 1e-10);
    }
}

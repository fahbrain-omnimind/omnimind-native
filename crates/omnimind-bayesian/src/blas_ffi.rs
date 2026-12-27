// SPDX-License-Identifier: Apache-2.0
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

#[cfg_attr(not(feature = "system-blas"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DgemmParams {
    pub m: i32,
    pub n: i32,
    pub k: i32,
    pub lda: i32,
    pub ldb: i32,
    pub ldc: i32,
}

#[cfg_attr(not(feature = "system-blas"), allow(dead_code))]
pub(crate) fn validate_dgemm_inputs(
    trans_a: bool,
    trans_b: bool,
    m: usize,
    n: usize,
    k: usize,
    alpha: f64,
    a: &[f64],
    b: &[f64],
    beta: f64,
    c: &[f64],
) -> Result<DgemmParams, String> {
    if m == 0 || n == 0 || k == 0 {
        return Err(format!(
            "blas_dgemm: dimensions must be > 0 (m={m}, n={n}, k={k})"
        ));
    }
    let m_ = i32::try_from(m).map_err(|_| format!("blas_dgemm: m={m} overflows i32"))?;
    let n_ = i32::try_from(n).map_err(|_| format!("blas_dgemm: n={n} overflows i32"))?;
    let k_ = i32::try_from(k).map_err(|_| format!("blas_dgemm: k={k} overflows i32"))?;

    let a_expected = m
        .checked_mul(k)
        .ok_or_else(|| format!("blas_dgemm: m*k overflow (m={m}, k={k})"))?;
    let b_expected = k
        .checked_mul(n)
        .ok_or_else(|| format!("blas_dgemm: k*n overflow (k={k}, n={n})"))?;
    let c_expected = m
        .checked_mul(n)
        .ok_or_else(|| format!("blas_dgemm: m*n overflow (m={m}, n={n})"))?;

    if a.len() != a_expected {
        return Err(format!(
            "blas_dgemm: a.len()={} must equal m*k={a_expected}",
            a.len()
        ));
    }
    if b.len() != b_expected {
        return Err(format!(
            "blas_dgemm: b.len()={} must equal k*n={b_expected}",
            b.len()
        ));
    }
    if c.len() != c_expected {
        return Err(format!(
            "blas_dgemm: c.len()={} must equal m*n={c_expected}",
            c.len()
        ));
    }
    if !alpha.is_finite() || !beta.is_finite() {
        return Err("blas_dgemm: alpha and beta must be finite".to_string());
    }
    if a.iter().any(|x| !x.is_finite()) {
        return Err("blas_dgemm: matrix a contains non-finite value".to_string());
    }
    if b.iter().any(|x| !x.is_finite()) {
        return Err("blas_dgemm: matrix b contains non-finite value".to_string());
    }
    if c.iter().any(|x| !x.is_finite()) {
        return Err("blas_dgemm: matrix c contains non-finite value".to_string());
    }

    Ok(DgemmParams {
        m: m_,
        n: n_,
        k: k_,
        lda: if trans_a { k_ } else { m_ },
        ldb: if trans_b { n_ } else { k_ },
        ldc: m_,
    })
}

#[cfg_attr(not(feature = "system-blas"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DgelsdParams {
    pub m: i32,
    pub n: i32,
    pub nrhs: i32,
    pub lda: i32,
    pub ldb: i32,
    pub minmn: usize,
    pub min_lwork: usize,
    pub min_liwork: usize,
}

#[cfg_attr(not(feature = "system-blas"), allow(dead_code))]
pub(crate) fn dgelsd_min_workspace(m: usize, n: usize, nrhs: usize) -> Result<(usize, usize), String> {
    const SMLSIZ: usize = 25;
    let minmn = m.min(n);
    let nlvl = (usize::BITS - minmn.leading_zeros()) as usize;
    let smlsiz_p1_sq = (SMLSIZ + 1) * (SMLSIZ + 1);

    let min_lwork = minmn
        .checked_mul(12)
        .and_then(|v| v.checked_add(minmn.checked_mul(2 * SMLSIZ)?))
        .and_then(|v| v.checked_add(minmn.checked_mul(8)?.checked_mul(nlvl)?))
        .and_then(|v| v.checked_add(minmn.checked_mul(nrhs)?))
        .and_then(|v| v.checked_add(smlsiz_p1_sq))
        .ok_or_else(|| "lapack_dgelsd: min_lwork overflow".to_string())?
        .max(1);

    let min_liwork = minmn
        .checked_mul(3)
        .and_then(|v| v.checked_mul(nlvl.max(1)))
        .and_then(|v| v.checked_add(minmn.checked_mul(11)?))
        .ok_or_else(|| "lapack_dgelsd: min_liwork overflow".to_string())?
        .max(1);

    Ok((min_lwork, min_liwork))
}

#[cfg_attr(not(feature = "system-blas"), allow(dead_code))]
pub(crate) fn validate_dgelsd_inputs(
    a: &[f64],
    m: usize,
    n: usize,
    b: &[f64],
    nrhs: usize,
    rcond: f64,
) -> Result<DgelsdParams, String> {
    if m == 0 || n == 0 || nrhs == 0 {
        return Err(format!(
            "lapack_dgelsd: dimensions must be > 0 (m={m}, n={n}, nrhs={nrhs})"
        ));
    }
    let m_ = i32::try_from(m).map_err(|_| format!("lapack_dgelsd: m={m} overflows i32"))?;
    let n_ = i32::try_from(n).map_err(|_| format!("lapack_dgelsd: n={n} overflows i32"))?;
    let nrhs_ =
        i32::try_from(nrhs).map_err(|_| format!("lapack_dgelsd: nrhs={nrhs} overflows i32"))?;
    let ldb = m.max(n);
    let ldb_ = i32::try_from(ldb).map_err(|_| format!("lapack_dgelsd: ldb={ldb} overflows i32"))?;

    let a_expected = m
        .checked_mul(n)
        .ok_or_else(|| format!("lapack_dgelsd: m*n overflow (m={m}, n={n})"))?;
    if a.len() != a_expected {
        return Err(format!(
            "lapack_dgelsd: a.len()={} must equal m*n={a_expected}",
            a.len()
        ));
    }
    let b_min = ldb
        .checked_mul(nrhs)
        .ok_or_else(|| format!("lapack_dgelsd: ldb*nrhs overflow (ldb={ldb}, nrhs={nrhs})"))?;
    if b.len() < b_min {
        return Err(format!(
            "lapack_dgelsd: b.len()={} must be >= max(m,n)*nrhs={b_min}",
            b.len()
        ));
    }
    if !rcond.is_finite() {
        return Err("lapack_dgelsd: rcond must be finite".to_string());
    }
    if a.iter().any(|x| !x.is_finite()) {
        return Err("lapack_dgelsd: matrix a contains non-finite value".to_string());
    }
    if b[..b_min].iter().any(|x| !x.is_finite()) {
        return Err("lapack_dgelsd: matrix b contains non-finite value".to_string());
    }

    let (min_lwork, min_liwork) = dgelsd_min_workspace(m, n, nrhs)?;
    Ok(DgelsdParams {
        m: m_,
        n: n_,
        nrhs: nrhs_,
        lda: m_,
        ldb: ldb_,
        minmn: m.min(n),
        min_lwork,
        min_liwork,
    })
}

#[cfg_attr(not(feature = "system-blas"), allow(dead_code))]
pub(crate) fn validate_lwork_query_for(
    caller: &str,
    queried: f64,
    min_lwork: usize,
) -> Result<i32, String> {
    if !queried.is_finite() || queried < 1.0 {
        return Err(format!("{caller}: invalid lwork query result {queried}"));
    }
    let ceiled = queried.ceil();
    if ceiled > i32::MAX as f64 {
        return Err(format!("{caller}: queried lwork={ceiled} overflows i32"));
    }
    let lwork_usize = (ceiled as usize).max(min_lwork);
    i32::try_from(lwork_usize)
        .map_err(|_| format!("{caller}: lwork={lwork_usize} overflows i32"))
}

#[cfg_attr(not(feature = "system-blas"), allow(dead_code))]
pub(crate) fn validate_lwork_query(queried: f64, min_lwork: usize) -> Result<i32, String> {
    validate_lwork_query_for("lapack_dgelsd", queried, min_lwork)
}

#[cfg_attr(not(feature = "system-blas"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DgesddParams {
    pub m: i32,
    pub n: i32,
    pub lda: i32,
    pub ldu: i32,
    pub ldvt: i32,
    pub minmn: usize,
    pub u_len: usize,
    pub vt_len: usize,
    pub iwork_len: usize,
    pub min_lwork: usize,
}

#[cfg_attr(not(feature = "system-blas"), allow(dead_code))]
pub(crate) fn dgesdd_min_workspace(m: usize, n: usize) -> Result<usize, String> {
    let minmn = m.min(n);
    let maxmn = m.max(n);
    let minmn_sq = minmn
        .checked_mul(minmn)
        .ok_or_else(|| "lapack_dgesdd: minmn^2 overflow".to_string())?;
    let term1 = minmn_sq
        .checked_mul(3)
        .ok_or_else(|| "lapack_dgesdd: min_lwork overflow".to_string())?;
    let term2 = minmn_sq
        .checked_mul(4)
        .and_then(|v| v.checked_add(minmn.checked_mul(4)?))
        .ok_or_else(|| "lapack_dgesdd: min_lwork overflow".to_string())?;
    let min_lwork = term1
        .checked_add(maxmn.max(term2))
        .ok_or_else(|| "lapack_dgesdd: min_lwork overflow".to_string())?
        .max(1);
    Ok(min_lwork)
}

#[cfg_attr(not(feature = "system-blas"), allow(dead_code))]
pub(crate) fn validate_dgesdd_inputs(
    a: &[f64],
    m: usize,
    n: usize,
) -> Result<DgesddParams, String> {
    if m == 0 || n == 0 {
        return Err(format!(
            "lapack_dgesdd: dimensions must be > 0 (m={m}, n={n})"
        ));
    }
    let m_ = i32::try_from(m).map_err(|_| format!("lapack_dgesdd: m={m} overflows i32"))?;
    let n_ = i32::try_from(n).map_err(|_| format!("lapack_dgesdd: n={n} overflows i32"))?;

    let a_expected = m
        .checked_mul(n)
        .ok_or_else(|| format!("lapack_dgesdd: m*n overflow (m={m}, n={n})"))?;
    if a.len() != a_expected {
        return Err(format!(
            "lapack_dgesdd: a.len()={} must equal m*n={a_expected}",
            a.len()
        ));
    }
    let u_len = m
        .checked_mul(m)
        .ok_or_else(|| format!("lapack_dgesdd: m*m overflow (m={m})"))?;
    let vt_len = n
        .checked_mul(n)
        .ok_or_else(|| format!("lapack_dgesdd: n*n overflow (n={n})"))?;
    let minmn = m.min(n);
    let iwork_len = minmn
        .checked_mul(8)
        .ok_or_else(|| format!("lapack_dgesdd: 8*min(m,n) overflow (minmn={minmn})"))?;

    if a.iter().any(|x| !x.is_finite()) {
        return Err("lapack_dgesdd: matrix a contains non-finite value".to_string());
    }

    let min_lwork = dgesdd_min_workspace(m, n)?;
    Ok(DgesddParams {
        m: m_,
        n: n_,
        lda: m_,
        ldu: m_,
        ldvt: n_,
        minmn,
        u_len,
        vt_len,
        iwork_len,
        min_lwork,
    })
}

#[cfg(feature = "system-blas")]
/// Calls BLAS `dgemm` (column-major): `C = alpha * A * B + beta * C`.
/// `a`: (m x k), `b`: (k x n), `c`: (m x n) mutable.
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
) -> Result<(), String> {
    use std::ffi::CString;
    let p = validate_dgemm_inputs(trans_a, trans_b, m, n, k, alpha, a, b, beta, c)?;
    let transa = CString::new(if trans_a { "T" } else { "N" }).unwrap();
    let transb = CString::new(if trans_b { "T" } else { "N" }).unwrap();
    unsafe {
        dgemm_(
            transa.as_ptr(),
            transb.as_ptr(),
            &p.m,
            &p.n,
            &p.k,
            &alpha,
            a.as_ptr(),
            &p.lda,
            b.as_ptr(),
            &p.ldb,
            &beta,
            c.as_mut_ptr(),
            &p.ldc,
        );
    }
    Ok(())
}

#[cfg(feature = "system-blas")]
/// Calls LAPACK `dgelsd` (column-major) to solve `min ||A * X - B||_F` via SVD.
/// `a`: (m x n) input (destroyed), `b`: (max(m, n) x nrhs) input/output (solution `n x nrhs` on exit).
/// Returns `Ok(rank)` when `info == 0`, or `Err(...)` on invalid input or non-zero `info`.
pub fn lapack_dgelsd(
    a: &mut [f64],
    m: usize,
    n: usize,
    b: &mut [f64],
    nrhs: usize,
    rcond: f64,
) -> Result<i32, String> {
    let p = validate_dgelsd_inputs(a, m, n, b, nrhs, rcond)?;
    let mut s = vec![0.0f64; p.minmn];
    let mut rank = 0i32;
    let mut info = 0i32;

    // Query optimal workspace
    let mut work_query = [0.0f64];
    let mut iwork_query = [0i32];
    let lwork_query = -1i32;
    unsafe {
        dgelsd_(
            &p.m,
            &p.n,
            &p.nrhs,
            a.as_mut_ptr(),
            &p.lda,
            b.as_mut_ptr(),
            &p.ldb,
            s.as_mut_ptr(),
            &rcond,
            &mut rank,
            work_query.as_mut_ptr(),
            &lwork_query,
            iwork_query.as_mut_ptr(),
            &mut info,
        );
    }
    if info != 0 {
        return Err(format!("lapack_dgelsd: workspace query failed with info={info}"));
    }

    let lwork = validate_lwork_query(work_query[0], p.min_lwork)?;
    let mut work = vec![0.0f64; lwork as usize];
    let liwork = usize::try_from(iwork_query[0])
        .unwrap_or(0)
        .max(p.min_liwork);
    let mut iwork = vec![0i32; liwork];
    unsafe {
        dgelsd_(
            &p.m,
            &p.n,
            &p.nrhs,
            a.as_mut_ptr(),
            &p.lda,
            b.as_mut_ptr(),
            &p.ldb,
            s.as_mut_ptr(),
            &rcond,
            &mut rank,
            work.as_mut_ptr(),
            &lwork,
            iwork.as_mut_ptr(),
            &mut info,
        );
    }
    if info != 0 {
        return Err(format!("lapack_dgelsd: solve failed with info={info}"));
    }
    Ok(rank)
}

#[cfg(feature = "system-blas")]
/// Calls LAPACK `dgesdd` for SVD: `A = U * S * V^T`.
/// `a`: (m x n) input (destroyed). Returns `Ok((s, u, vt))` when `info == 0`,
/// or `Err(...)` on invalid input, workspace overflow, or non-zero `info`.
/// `jobz='A'` computes full U and V^T.
pub fn lapack_dgesdd(
    a: &mut [f64],
    m: usize,
    n: usize,
) -> Result<(Vec<f64>, Vec<f64>, Vec<f64>), String> {
    use std::ffi::CString;
    let p = validate_dgesdd_inputs(a, m, n)?;
    let jobz = CString::new("A").unwrap();
    let mut s = vec![0.0f64; p.minmn];
    let mut u = vec![0.0f64; p.u_len];
    let mut vt = vec![0.0f64; p.vt_len];
    let mut info = 0i32;
    let mut iwork = vec![0i32; p.iwork_len];

    // Query workspace
    let mut work_query = [0.0f64];
    let lwork_query = -1i32;
    unsafe {
        dgesdd_(
            jobz.as_ptr(),
            &p.m,
            &p.n,
            a.as_mut_ptr(),
            &p.lda,
            s.as_mut_ptr(),
            u.as_mut_ptr(),
            &p.ldu,
            vt.as_mut_ptr(),
            &p.ldvt,
            work_query.as_mut_ptr(),
            &lwork_query,
            iwork.as_mut_ptr(),
            &mut info,
        );
    }
    if info != 0 {
        return Err(format!("lapack_dgesdd: workspace query failed with info={info}"));
    }
    let lwork = validate_lwork_query_for("lapack_dgesdd", work_query[0], p.min_lwork)?;
    let mut work = vec![0.0f64; lwork as usize];
    unsafe {
        dgesdd_(
            jobz.as_ptr(),
            &p.m,
            &p.n,
            a.as_mut_ptr(),
            &p.lda,
            s.as_mut_ptr(),
            u.as_mut_ptr(),
            &p.ldu,
            vt.as_mut_ptr(),
            &p.ldvt,
            work.as_mut_ptr(),
            &lwork,
            iwork.as_mut_ptr(),
            &mut info,
        );
    }
    if info != 0 {
        return Err(format!("lapack_dgesdd: SVD failed with info={info}"));
    }
    Ok((s, u, vt))
}

/// Pure-Rust matrix multiply (row-major): `C = alpha * A * B + beta * C`.
/// `a`: (m x k), `b`: (k x n), `c`: (m x n) mutable.
/// Signature mirrors the BLAS/FFI GEMM layout, so the argument count is intentional.
#[allow(clippy::too_many_arguments)]
pub fn linalg_gemm(trans_a: bool, trans_b: bool, m: usize, n: usize, k: usize, alpha: f64, a: &[f64], b: &[f64], beta: f64, c: &mut [f64]) {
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
pub fn linalg_lstsq(a: &nalgebra::DMatrix<f64>, b: &nalgebra::DVector<f64>) -> Option<nalgebra::DVector<f64>> {
    let svd = nalgebra::SVD::new(a.clone(), true, true);
    let max_s = svd.singular_values.max();
    let tol = (max_s * 1e-12).max(1e-14);
    svd.solve(b, tol).ok()
}

/// Pure-Rust least squares for matrix RHS: `min ||A * X - B||_F`.
/// `a`: (m x n), `b`: (m x nrhs). Returns `x` (n x nrhs) or None.
pub fn linalg_lstsq_multi(a: &nalgebra::DMatrix<f64>, b: &nalgebra::DMatrix<f64>) -> Option<nalgebra::DMatrix<f64>> {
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
        let b = DMatrix::from_column_slice(5, 2, &[1.0, 2.0, 3.0, 4.0, 5.0, 1.0, 3.0, 5.0, 7.0, 9.0]); // y1=x+1, y2=2x+1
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

    #[test]
    fn test_dgemm_rejects_zero_and_overflow_dimensions() {
        let a = vec![1.0; 4];
        let b = vec![1.0; 4];
        let c = vec![0.0; 4];
        assert!(validate_dgemm_inputs(false, false, 0, 2, 2, 1.0, &[], &b, 0.0, &[]).is_err());
        assert!(validate_dgemm_inputs(false, false, 2, 0, 2, 1.0, &a, &[], 0.0, &[]).is_err());
        assert!(validate_dgemm_inputs(false, false, 2, 2, 0, 1.0, &[], &[], 0.0, &c).is_err());
        assert!(validate_dgemm_inputs(false, false, 2, 2, 2, 1.0, &a[..3], &b, 0.0, &c).is_err());

        let too_large = (i32::MAX as usize) + 1;
        assert!(validate_dgemm_inputs(false, false, too_large, 1, 1, 1.0, &[], &[], 0.0, &[]).is_err());
        assert!(validate_dgemm_inputs(false, false, usize::MAX, 2, 1, 1.0, &[], &[], 0.0, &[]).is_err());
    }

    #[test]
    fn test_dgelsd_rejects_zero_and_overflow_dimensions() {
        let a = vec![1.0; 4];
        let b = vec![1.0; 2];
        assert!(validate_dgelsd_inputs(&[], 0, 2, &b, 1, -1.0).is_err());
        assert!(validate_dgelsd_inputs(&[], 2, 0, &b, 1, -1.0).is_err());
        assert!(validate_dgelsd_inputs(&a, 2, 2, &[], 0, -1.0).is_err());
        assert!(validate_dgelsd_inputs(&a[..3], 2, 2, &b, 1, -1.0).is_err());
        assert!(validate_dgelsd_inputs(&a, 2, 2, &b[..1], 1, -1.0).is_err());

        let too_large = (i32::MAX as usize) + 1;
        assert!(validate_dgelsd_inputs(&[], too_large, 1, &[], 1, -1.0).is_err());
        assert!(validate_dgelsd_inputs(&[], usize::MAX, 2, &[], 1, -1.0).is_err());
    }

    #[test]
    fn test_ffi_validators_reject_nan_and_inf() {
        let ok = vec![1.0, 2.0, 3.0, 4.0];
        let nan_vec = vec![1.0, f64::NAN, 3.0, 4.0];
        let inf_vec = vec![1.0, f64::INFINITY, 3.0, 4.0];

        assert!(validate_dgemm_inputs(false, false, 2, 2, 2, f64::NAN, &ok, &ok, 0.0, &ok).is_err());
        assert!(validate_dgemm_inputs(false, false, 2, 2, 2, 1.0, &ok, &ok, f64::INFINITY, &ok).is_err());
        assert!(validate_dgemm_inputs(false, false, 2, 2, 2, 1.0, &nan_vec, &ok, 0.0, &ok).is_err());
        assert!(validate_dgemm_inputs(false, false, 2, 2, 2, 1.0, &ok, &inf_vec, 0.0, &ok).is_err());
        assert!(validate_dgemm_inputs(false, false, 2, 2, 2, 1.0, &ok, &ok, 0.0, &nan_vec).is_err());

        let b_ok = vec![1.0, 2.0];
        let b_nan = vec![1.0, f64::NAN];
        assert!(validate_dgelsd_inputs(&ok, 2, 2, &b_ok, 1, f64::NAN).is_err());
        assert!(validate_dgelsd_inputs(&inf_vec, 2, 2, &b_ok, 1, -1.0).is_err());
        assert!(validate_dgelsd_inputs(&ok, 2, 2, &b_nan, 1, -1.0).is_err());
    }

    #[test]
    fn test_dgelsd_lwork_query_respects_minimum_and_rejects_invalid() {
        let (min_lwork, min_liwork) = dgelsd_min_workspace(4, 3, 1).unwrap();
        assert!(min_lwork >= 1);
        assert!(min_liwork >= 1);

        assert!(validate_lwork_query(f64::NAN, min_lwork).is_err());
        assert!(validate_lwork_query(-1.0, min_lwork).is_err());
        assert!(validate_lwork_query(0.5, min_lwork).is_err());
        assert!(validate_lwork_query((i32::MAX as f64) + 100.0, min_lwork).is_err());

        // A small positive query (e.g. 1.0) must be clamped up to the LAPACK minimum.
        let clamped = validate_lwork_query(1.0, min_lwork).unwrap();
        assert_eq!(clamped as usize, min_lwork);

        // A larger valid query is preserved (ceiled).
        let large = validate_lwork_query((min_lwork + 17) as f64, min_lwork).unwrap();
        assert_eq!(large as usize, min_lwork + 17);
    }

    #[test]
    fn test_dgesdd_rejects_zero_and_overflow_dimensions() {
        let a = vec![1.0; 4];
        assert!(validate_dgesdd_inputs(&[], 0, 2).is_err());
        assert!(validate_dgesdd_inputs(&[], 2, 0).is_err());
        assert!(validate_dgesdd_inputs(&a[..3], 2, 2).is_err());

        let too_large = (i32::MAX as usize) + 1;
        assert!(validate_dgesdd_inputs(&[], too_large, 1).is_err());
        assert!(validate_dgesdd_inputs(&[], 1, too_large).is_err());
        assert!(validate_dgesdd_inputs(&[], usize::MAX, 2).is_err());
    }

    #[test]
    fn test_dgesdd_rejects_nan_and_inf() {
        let nan_vec = vec![1.0, f64::NAN, 3.0, 4.0];
        let inf_vec = vec![1.0, f64::INFINITY, 3.0, 4.0];
        let neg_inf_vec = vec![1.0, f64::NEG_INFINITY, 3.0, 4.0];

        assert!(validate_dgesdd_inputs(&nan_vec, 2, 2).is_err());
        assert!(validate_dgesdd_inputs(&inf_vec, 2, 2).is_err());
        assert!(validate_dgesdd_inputs(&neg_inf_vec, 2, 2).is_err());
    }

    #[test]
    fn test_dgesdd_lwork_query_respects_minimum_and_rejects_invalid() {
        let min_lwork = dgesdd_min_workspace(4, 3).unwrap();
        assert!(min_lwork >= 1);

        assert!(validate_lwork_query_for("lapack_dgesdd", f64::NAN, min_lwork).is_err());
        assert!(validate_lwork_query_for("lapack_dgesdd", -1.0, min_lwork).is_err());
        assert!(validate_lwork_query_for("lapack_dgesdd", 0.5, min_lwork).is_err());
        assert!(
            validate_lwork_query_for("lapack_dgesdd", (i32::MAX as f64) + 100.0, min_lwork)
                .is_err()
        );

        let clamped = validate_lwork_query_for("lapack_dgesdd", 1.0, min_lwork).unwrap();
        assert_eq!(clamped as usize, min_lwork);

        let large =
            validate_lwork_query_for("lapack_dgesdd", (min_lwork + 11) as f64, min_lwork).unwrap();
        assert_eq!(large as usize, min_lwork + 11);
    }

    #[test]
    fn test_well_conditioned_regression_case() {
        // Exact linear system: y = 3.0 * x0 - 2.0 * x1 + 1.0
        let a = DMatrix::from_row_slice(
            6,
            3,
            &[
                1.0, 0.0, 1.0,
                1.0, 1.0, 0.0,
                1.0, 2.0, 1.0,
                1.0, 3.0, 2.0,
                1.0, 4.0, 1.0,
                1.0, 5.0, 3.0,
            ],
        );
        let b = DVector::from_vec(vec![
            1.0 + 3.0 * 0.0 - 2.0 * 1.0,
            1.0 + 3.0 * 1.0 - 2.0 * 0.0,
            1.0 + 3.0 * 2.0 - 2.0 * 1.0,
            1.0 + 3.0 * 3.0 - 2.0 * 2.0,
            1.0 + 3.0 * 4.0 - 2.0 * 1.0,
            1.0 + 3.0 * 5.0 - 2.0 * 3.0,
        ]);
        let x = linalg_lstsq(&a, &b).unwrap();
        assert!((x[0] - 1.0).abs() < 1e-10);
        assert!((x[1] - 3.0).abs() < 1e-10);
        assert!((x[2] + 2.0).abs() < 1e-10);
    }
}

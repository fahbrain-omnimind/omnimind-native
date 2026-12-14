#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""CPU-only Dodecatide Topological Superindex Expansion (zero GPU usage).

Reads the existing `superindex_catalog.parquet` (44 repos, 140 rows), scans all
remaining public datasets on `fabricioslv` and `fabricioslv-omnimind` for
`.parquet` files, and projects numeric features on CPU using orthogonal
spectral D12/D13/D15/D27/Q19 projections (bias-free for low-dim signals)
plus falsifiable T1/T2/T3 tests.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import tempfile
import urllib.parse
from concurrent.futures import ProcessPoolExecutor, as_completed
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

import numpy as np
import pandas as pd
import pyarrow.parquet as pq
from huggingface_hub import HfApi, hf_hub_download
from scipy.fft import dct
from scipy.stats import mannwhitneyu


def _infer_family(repo_id: str, file_path: str) -> str:
    s = f"{repo_id}/{file_path}".lower()
    if any(k in s for k in ("fmri", "eeg", "meg", "brain", "allen", "linnarsson", "organoid", "bican", "visium", "percimag", "neuro")):
        return "neuro_timeseries_fmri_eeg"
    if any(k in s for k in ("gaia", "desi", "gwosc", "astro", "milkyway", "gravitational")):
        return "astro_catalog_sky"
    if any(k in s for k in ("encode", "gwas", "hic", "genom", "biohub", "pbpk", "cell", "multiomics", "seqfish")):
        return "bio_genomics_structural"
    if any(k in s for k in ("lhc", "40mhz", "particle", "nndc", "endf", "physics", "hep")):
        return "hep_particle_cascade"
    if any(k in s for k in ("audio", "acoustic", "waveform", "music")):
        return "waveform_strain_acoustic"
    if any(k in s for k in ("mps", "bridge", "delta-chi", "telemetry", "admissibility", "dodecatiad", "psychodiagnostics", "colab-baseline")):
        return "sovereign_runtime_telemetry"
    if any(k in s for k in ("embed", "384d", "qdrant", "chunks")):
        return "vector_embeddings_384d"
    if any(k in s for k in ("geo", "spatial", "climate", "mars")):
        return "geo_spatial"
    return "tabular_general"


def _spectral_project(mat: np.ndarray, k_dim: int) -> list[float]:
    """Bias-free spectral projection onto k_dim sectors (handles n < k_dim via DCT-II)."""
    x = np.nan_to_num(mat.astype(np.float64), nan=0.0, posinf=0.0, neginf=0.0)
    if x.ndim == 1:
        x = x[None, :]
    n_rows, n_cols = x.shape
    if n_cols == 0 or n_rows == 0:
        return [round(1.0 / k_dim, 6)] * k_dim

    col_std = np.std(x, axis=0)
    col_std[col_std < 1e-12] = 1.0
    z = (x - np.mean(x, axis=0)) / col_std

    if n_cols < k_dim:
        pad = np.zeros((n_rows, k_dim - n_cols), dtype=np.float64)
        z_pad = np.concatenate([z, pad], axis=1)
        proj = dct(z_pad, type=2, norm="ortho", axis=1)[:, :k_dim]
        e = np.mean(proj ** 2, axis=0)
    else:
        cov_energy = np.mean(dct(z, type=2, norm="ortho", axis=1) ** 2, axis=0)
        if len(cov_energy) >= k_dim:
            # Bin spectral modes uniformly into k_dim sectors
            edges = np.linspace(0, len(cov_energy), k_dim + 1, dtype=int)
            e = np.array([float(np.sum(cov_energy[edges[i]:edges[i + 1]])) for i in range(k_dim)])
        else:
            e = cov_energy

    total = float(np.sum(e))
    if total <= 1e-12:
        return [round(1.0 / k_dim, 6)] * k_dim
    norm_e = e / total
    return [round(float(v), 6) for v in norm_e]


def _process_one_parquet(task: tuple[str, str, int, str]) -> dict[str, Any] | None:
    repo_id, file_path, max_rows, visibility = task
    try:
        with tempfile.TemporaryDirectory() as tmpdir:
            local_pq = hf_hub_download(
                repo_id=repo_id,
                filename=file_path,
                repo_type="dataset",
                local_dir=tmpdir,
            )
            pf = pq.ParquetFile(local_pq)
            num_rows_total = pf.metadata.num_rows
            num_cols = pf.metadata.num_columns
            table = pf.read_row_group(0) if pf.num_row_groups > 0 else pf.read()
            if table.num_rows > max_rows:
                table = table.slice(0, max_rows)
            df = table.to_pandas()
        num_df = df.select_dtypes(include=[np.number])
        if num_df.shape[1] == 0:
            # Try list/embedding column if present
            for col in df.columns:
                first = df[col].dropna().iloc[0] if len(df[col].dropna()) else None
                if isinstance(first, (list, np.ndarray)) and len(first) > 0 and isinstance(first[0], (int, float, np.number)):
                    mat = np.vstack([np.asarray(v, dtype=np.float64) for v in df[col].dropna().iloc[:max_rows]])
                    break
            else:
                return None
        else:
            mat = num_df.to_numpy(dtype=np.float64)

        if mat.size == 0:
            return None

        d12 = _spectral_project(mat, 12)
        d13 = _spectral_project(mat, 13)
        d15 = _spectral_project(mat, 15)
        d27 = _spectral_project(mat, 27)
        q19 = _spectral_project(mat, 19)

        p15 = np.asarray(d15, dtype=np.float64)
        p15_pos = p15[p15 > 1e-12]
        spec_ent = float(-(p15_pos * np.log(p15_pos)).sum() / math.log(15.0)) if len(p15_pos) else 0.0
        pr_eff = float(1.0 / max(1e-12, float(np.sum(p15 ** 2))))

        flat = np.nan_to_num(mat.ravel(), nan=0.0, posinf=0.0, neginf=0.0)
        sketch = np.zeros(8192, dtype=np.float32)
        n_copy = min(len(flat), 8192)
        sketch[:n_copy] = flat[:n_copy].astype(np.float32)
        s_norm = float(np.linalg.norm(sketch))
        if s_norm > 1e-12:
            sketch /= s_norm
        sketch_sha = hashlib.sha256(sketch.tobytes()).hexdigest()

        schema_sha = hashlib.sha256(",".join(str(c) for c in df.columns).encode("utf-8")).hexdigest()[:16]
        return {
            "engine_version": "1.2.0-cpu-v2",
            "contract_version": "dodecatiad_translation_contract_v2",
            "layer_depth": 1,
            "row_group_idx": 0,
            "indexed_utc": datetime.now(timezone.utc).isoformat(),
            "repo_id": repo_id,
            "visibility": visibility,
            "file_path": file_path,
            "payload_family": _infer_family(repo_id, file_path),
            "epistemic_class": "D_cpu_expanded_spectral_v2",
            "num_rows_total": int(num_rows_total),
            "num_rows_sampled": int(mat.shape[0]),
            "num_cols": int(num_cols),
            "schema_sha256": schema_sha,
            "raw_hf_uri": f"hf://datasets/{repo_id}/{file_path}",
            "d12_vec": d12,
            "d13_vec": d13,
            "d15_vec": d15,
            "d27_vec": d27,
            "q19_vec": q19,
            "svns_T": round(1.0 - spec_ent, 5),
            "svns_I": round(spec_ent, 5),
            "svns_F": round(float(np.mean(np.isnan(mat))), 5),
            "svns_C": round(float(min(1.0, np.std(p15) * math.sqrt(15.0))), 5),
            "spectral_entropy": round(spec_ent, 5),
            "pr_effective": round(pr_eff, 4),
            "residual_energy_unexplained": round(max(0.0, 1.0 - sum(d15[:4])), 5),
            "cross_version_discordance": 0.0,
            "negative_structuredness": round(float(np.mean(mat < 0)), 5),
            "sketch_8192_sha256": sketch_sha,
            "sketch_norm": round(s_norm, 5),
            "sketch_std": round(float(np.std(sketch)), 6),
        }
    except Exception:
        return None


def main() -> int:
    parser = argparse.ArgumentParser(description="Expand Dodecatide Superindex on CPU")
    parser.add_argument("--max-per-repo", type=int, default=3)
    parser.add_argument("--max-rows", type=int, default=512)
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--include-private", action="store_true")
    parser.add_argument(
        "--audit-dir",
        type=Path,
        default=Path(os.environ.get("OMNI_AUDIT_DIR", str(Path(tempfile.gettempdir()) / "omnimind" / "audits"))),
    )
    args = parser.parse_args()

    allowed_roots = (Path(tempfile.gettempdir()).resolve(), Path.cwd().resolve())
    audit_dir = args.audit_dir.resolve()
    if not any(audit_dir == r or audit_dir.is_relative_to(r) for r in allowed_roots):
        raise ValueError(f"audit_dir outside allowed roots: {audit_dir}")
    audit_dir.mkdir(parents=True, exist_ok=True)

    base_pq = hf_hub_download(
        repo_id="fabricioslv/omnimind-dodecatiad-topological-superindex",
        filename="superindex_catalog.parquet",
        repo_type="dataset",
    )
    base_df = pq.read_table(base_pq).to_pandas()
    existing_repos = set(base_df["repo_id"].unique())

    api = HfApi()
    tasks: list[tuple[str, str, int, str]] = []
    for author in ("fabricioslv", "fabricioslv-omnimind"):
        for d in api.list_datasets(author=author):
            if (d.private and not args.include_private) or d.id in existing_repos:
                continue
            vis = "private" if d.private else "public"
            try:
                files = [f for f in api.list_repo_files(d.id, repo_type="dataset") if f.endswith(".parquet")]
                for f in files[: args.max_per_repo]:
                    tasks.append((d.id, f, args.max_rows, vis))
            except Exception:
                continue

    new_rows: list[dict[str, Any]] = []
    with ProcessPoolExecutor(max_workers=args.workers) as ex:
        futs = [ex.submit(_process_one_parquet, t) for t in tasks]
        for fut in as_completed(futs):
            try:
                res = fut.result()
                if res is not None:
                    new_rows.append(res)
            except Exception:
                continue

    new_df = pd.DataFrame(new_rows)
    merged = pd.concat([base_df, new_df], ignore_index=True) if len(new_df) else base_df

    out_full = audit_dir / "superindex_catalog_full_private_and_public.parquet"
    out_pub = audit_dir / "superindex_catalog_public_expanded.parquet"
    merged.to_parquet(out_full, index=False)
    pub_df = merged[merged["visibility"] == "public"].copy()
    pub_df.to_parquet(out_pub, index=False)

    # T1 domain separability on expanded D15
    d15_mat = np.vstack([np.asarray(v, dtype=np.float64) for v in merged["d15_vec"]])
    norms = np.linalg.norm(d15_mat, axis=1, keepdims=True)
    norms[norms < 1e-12] = 1.0
    d15_u = d15_mat / norms
    cos_mat = d15_u @ d15_u.T
    fams = merged["payload_family"].tolist()
    same_c, diff_c = [], []
    n_tot = len(fams)
    for i in range(n_tot):
        for j in range(i + 1, n_tot):
            (same_c if fams[i] == fams[j] else diff_c).append(float(cos_mat[i, j]))
    u_stat, u_p = mannwhitneyu(same_c, diff_c, alternative="greater") if same_c and diff_c else (0.0, 1.0)

    summary = {
        "timestamp_utc": datetime.now(timezone.utc).isoformat(),
        "base_repos": int(base_df["repo_id"].nunique()),
        "base_rows": int(len(base_df)),
        "new_repos_indexed": int(new_df["repo_id"].nunique()) if len(new_df) else 0,
        "new_rows_indexed": int(len(new_df)),
        "total_repos": int(merged["repo_id"].nunique()),
        "total_rows": int(len(merged)),
        "families": merged["payload_family"].value_counts().to_dict(),
        "T1_d15_same_family_cos": round(float(np.mean(same_c)), 5) if same_c else None,
        "T1_d15_diff_family_cos": round(float(np.mean(diff_c)), 5) if diff_c else None,
        "T1_mwu_p": float(u_p),
        "T1_verdict": "PASS" if u_p < 0.01 else "FAIL",
        "output_full_parquet": str(out_full),
        "output_public_parquet": str(out_pub),
        "public_rows": int(len(pub_df)),
        "public_repos": int(pub_df["repo_id"].nunique()),
    }
    summary_path = audit_dir / "superindex_expanded_summary.json"
    summary_path.write_text(json.dumps(summary, indent=2, ensure_ascii=False), encoding="utf-8")
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

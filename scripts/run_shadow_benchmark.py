#!/usr/bin/env python3
"""
Shadow-mode telemetry & benchmark runner for omnimind_native.
Logs empirical behavior into a temporary SQLite DB (/content/tmp_db/omnimind_shadow_telemetry.sqlite)
for later review and optional Hugging Face private repo sync.
"""
import json
import os
import sqlite3
import subprocess
import time
from pathlib import Path

import numpy as np
import pyarrow.parquet as pq
import omnimind_native

DB_PATH = Path("/content/tmp_db/omnimind_shadow_telemetry.sqlite")
DB_PATH.parent.mkdir(parents=True, exist_ok=True)


def init_db(conn: sqlite3.Connection) -> None:
    conn.execute(
        """
        CREATE TABLE IF NOT EXISTS vector_benchmarks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            ts_utc REAL NOT NULL,
            dataset TEXT NOT NULL,
            n_rows INTEGER NOT NULL,
            dim INTEGER NOT NULL,
            threshold REAL NOT NULL,
            prefilter_k INTEGER NOT NULL,
            build_ms REAL NOT NULL,
            f32_query_ms REAL NOT NULL,
            ternary_query_ms REAL NOT NULL,
            two_stage_ms REAL NOT NULL,
            recall_ternary_only REAL NOT NULL,
            recall_two_stage REAL NOT NULL
        )
        """
    )
    conn.execute(
        """
        CREATE TABLE IF NOT EXISTS shadow_cycles (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            ts_utc REAL NOT NULL,
            cycle INTEGER NOT NULL,
            cycle_type TEXT NOT NULL,
            action TEXT NOT NULL,
            trits_json TEXT NOT NULL,
            syndrome_7 INTEGER NOT NULL,
            kleene_gate TEXT NOT NULL,
            kernel_tryte_val INTEGER
        )
        """
    )
    conn.commit()


def two_stage_search(
    idx: omnimind_native.TernaryIndex,
    vecs: np.ndarray,
    query_vec: np.ndarray,
    prefilter_k: int,
    top_k: int,
) -> list[int]:
    cands = idx.search(query_vec.tolist(), prefilter_k)
    cand_ids = [i for i, _ in cands]
    if not cand_ids:
        return []
    sub = vecs[cand_ids]
    q_norm = np.linalg.norm(query_vec) + 1e-12
    s_norm = np.linalg.norm(sub, axis=1) + 1e-12
    sims = (sub @ query_vec) / (s_norm * q_norm)
    order = np.argsort(-sims)[:top_k]
    return [cand_ids[int(j)] for j in order]


def bench_dataset(
    conn: sqlite3.Connection,
    name: str,
    vecs: np.ndarray,
    threshold: float = 0.03,
    prefilter_k: int = 100,
    n_queries: int = 10,
) -> None:
    n, dim = vecs.shape
    flat = vecs.ravel().tolist()

    t0 = time.perf_counter()
    idx = omnimind_native.TernaryIndex(flat, dim, threshold=threshold)
    build_ms = (time.perf_counter() - t0) * 1000.0

    t_f32, t_tri, t_2s = 0.0, 0.0, 0.0
    rec_tri, rec_2s = [], []

    for qi in range(n_queries):
        q = vecs[qi]
        q_list = q.tolist()

        t1 = time.perf_counter()
        top_f32 = omnimind_native.topk_cosine_search(q_list, flat, dim, 10)
        t_f32 += (time.perf_counter() - t1) * 1000.0
        gt = {i for i, _ in top_f32}

        t2 = time.perf_counter()
        top_tri = idx.search(q_list, 10)
        t_tri += (time.perf_counter() - t2) * 1000.0
        rec_tri.append(len(gt & {i for i, _ in top_tri}) / 10.0)

        t3 = time.perf_counter()
        top_2s = two_stage_search(idx, vecs, q, prefilter_k, 10)
        t_2s += (time.perf_counter() - t3) * 1000.0
        rec_2s.append(len(gt & set(top_2s)) / 10.0)

    row = (
        time.time(),
        name,
        n,
        dim,
        threshold,
        prefilter_k,
        build_ms,
        t_f32 / n_queries,
        t_tri / n_queries,
        t_2s / n_queries,
        float(np.mean(rec_tri)),
        float(np.mean(rec_2s)),
    )
    conn.execute(
        """
        INSERT INTO vector_benchmarks
        (ts_utc, dataset, n_rows, dim, threshold, prefilter_k, build_ms, f32_query_ms, ternary_query_ms, two_stage_ms, recall_ternary_only, recall_two_stage)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        """,
        row,
    )
    conn.commit()
    print(
        f"[{name}] {n}x{dim}D | build={build_ms:.1f}ms | "
        f"f32={row[7]:.2f}ms | ternary={row[8]:.2f}ms (R@10={row[10]:.3f}) | "
        f"2stage(K={prefilter_k})={row[9]:.2f}ms (R@10={row[11]:.3f})"
    )


def fetch_qemu_kernel_ternary() -> dict | None:
    try:
        out = subprocess.check_output(
            [
                "ssh",
                "-o",
                "StrictHostKeyChecking=no",
                "-o",
                "ConnectTimeout=3",
                "-p",
                "22222",
                "-i",
                "/content/qemu_dkms/id_ed25519",
                "ubuntu@127.0.0.1",
                "cat /proc/omnimind/ternary_state",
            ],
            stderr=subprocess.DEVNULL,
            timeout=8,
        )
        return json.loads(out.decode("utf-8"))
    except Exception:
        return None


def main() -> None:
    conn = sqlite3.connect(DB_PATH)
    init_db(conn)

    # 1. Neuro/Bio Parquet (5,000 x 384D)
    tbl = pq.read_table(
        "/content/hf_data/omnimind-neuro-bio-parquets/bio_clinical_simulator_bridge_384_live.parquet"
    )
    vecs_384 = np.vstack(tbl["vector"].to_numpy(zero_copy_only=False)).astype(np.float32)
    bench_dataset(conn, "bio_clinical_bridge_384", vecs_384, threshold=0.03, prefilter_k=100, n_queries=10)

    # 2. BICAN Developing Brain NPZ (50,000 x 50D slice of 322k cells)
    npz = np.load(
        "/content/hf_data/omnimind-bican-developing-brain-npz/datasets/mendeley_8bhhk7c5n9_b10_temp/embeddings_and_topology.npz"
    )
    vecs_bican = npz["X_pca"][:50000].astype(np.float32)
    # Use adaptive threshold ~0.5 * std for PCA embeddings (larger scale than unit-norm 384D)
    thr_bican = float(np.std(vecs_bican) * 0.35)
    bench_dataset(conn, "bican_mendeley_xpca_50k", vecs_bican, threshold=thr_bican, prefilter_k=200, n_queries=5)

    # 3. Shadow SeptenaryNavigator + Kernel /proc/omnimind/ternary_state
    k_state = fetch_qemu_kernel_ternary()
    k_val = k_state.get("tryte_6_value") if k_state else None
    print("QEMU /proc/omnimind/ternary_state:", k_state)

    nav = omnimind_native.SeptenaryNavigator(seed=1337)
    for c in range(1, 22):
        res = nav.run_cycle(0.25)
        trits = nav.to_ternary_shadow(deadzone=0.1)
        faults = [t < 0 for t in trits]
        syn7, _ = omnimind_native.diagnose_hamming_7(faults)
        gate = "F" if any(faults) else "T"
        conn.execute(
            """
            INSERT INTO shadow_cycles
            (ts_utc, cycle, cycle_type, action, trits_json, syndrome_7, kleene_gate, kernel_tryte_val)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            """,
            (
                time.time(),
                res["cycle"],
                res["type"],
                res["action"],
                json.dumps(trits),
                syn7,
                gate,
                k_val,
            ),
        )
    conn.commit()
    print(f"Saved telemetry to {DB_PATH}")
    conn.close()


if __name__ == "__main__":
    main()

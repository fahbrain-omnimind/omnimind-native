import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))

import analyze_npz_archive as analyzer  # noqa: E402
import ops_telemetry as telemetry  # noqa: E402


def _npz(path: Path, vectors: np.ndarray, model: str = "erika-27b") -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    np.savez_compressed(
        path,
        vectors=vectors.astype(np.float16),
        model=model,
        ts="20261210T000000000000",
        task="chat",
    )


def _make_tree(root: Path) -> tuple[Path, Path]:
    active = root / "vectors"
    archive = root / "archive_npz" / "activation_vectors"
    _npz(active / "20261210T000001000001_erika_27b.npz", np.random.default_rng(1).normal(size=(4, 32)))
    _npz(archive / "20261210T000000000002_erika_27b.npz", np.random.default_rng(2).normal(size=(4, 32)))
    return active, archive


def test_analyzer_includes_active_and_archive_and_does_not_modify(tmp_path: Path) -> None:
    active, archive = _make_tree(tmp_path)
    before = {p: p.stat().st_mtime_ns for p in list(active.rglob("*.npz")) + list(archive.rglob("*.npz"))}
    out = tmp_path / "analysis"
    summary = analyzer.analyze(active, archive, out, None)
    assert summary["counts"]["active"] == 1
    assert summary["counts"]["archive"] == 1
    assert summary["counts"]["total"] == 2
    assert summary["counts"]["errors"] == 0
    rows = [json.loads(line) for line in (out / "npz_archive_analysis.jsonl").read_text().splitlines()]
    assert len(rows) == 2
    assert {row["source"] for row in rows} == {"active", "archive"}
    assert all("layers" in row["metrics"] for row in rows)
    after = {p: p.stat().st_mtime_ns for p in list(active.rglob("*.npz")) + list(archive.rglob("*.npz"))}
    assert before == after
    for row in rows:
        assert row["sha256"]
        assert row["metrics"]["n_layers"] == 4
        assert row["metrics"]["hidden_dim"] == 32


def test_telemetry_helpers(tmp_path: Path) -> None:
    active, archive = _make_tree(tmp_path)
    assert telemetry._npz_counts(active)["count"] == 1
    assert telemetry._npz_counts(archive)["count"] == 1

    log = tmp_path / "activations.jsonl"
    records = [
        {"ts": "2026-12-10T00:00:01+00:00", "model": "erika-27b", "mode": "chat", "task": "chat",
         "prompt_tokens": 10, "gen_tokens": 20,
         "motor_layer": {"motor_norm": 100.0},
         "mps_layer": {"chi_eff_mean": 5.0, "bond_dim_max_mean": 64.0},
         "step_traj": {"file": "/tmp/x.npz"}},
        {"ts": "2026-12-10T00:00:02+00:00", "model": "erika-27b", "mode": "chat", "task": "chat",
         "prompt_tokens": 30, "gen_tokens": 40,
         "motor_layer": {"motor_norm": 200.0},
         "mps_layer": {"chi_eff_mean": 7.0, "bond_dim_max_mean": 64.0},
         "step_traj": {"file": "/tmp/y.npz"}},
    ]
    log.write_text("\n".join(json.dumps(r) for r in records) + "\n", encoding="utf-8")
    summary = telemetry._feedback_summary(log, limit=10)
    assert summary["available"] is True
    assert summary["records"] == 2
    assert summary["mean_prompt_tokens"] == 20.0
    assert summary["mean_gen_tokens"] == 30.0
    assert summary["last"]["step_traj"] == "/tmp/y.npz"


def test_backup_latest_and_offline_snapshot(tmp_path: Path) -> None:
    active, archive = _make_tree(tmp_path)
    reports = tmp_path / "reports"
    reports.mkdir()
    (reports / "20261210T000000Z-valid.json").write_text(
        json.dumps({"status": "valid", "run_id": "run1", "remote": "/tmp/remote", "counts": {"files": 2}}),
        encoding="utf-8",
    )
    snapshot = telemetry.collect(
        http=False,
        probe=False,
        activation_log=tmp_path / "missing.jsonl",
        npz_active=active,
        npz_archive=archive,
        npz_analysis=tmp_path / "missing-summary.json",
        backup_reports=reports,
    )
    assert snapshot["schema"] == "omnimind-ops-telemetry-v1"
    assert snapshot["npz"]["active"]["count"] == 1
    assert snapshot["npz"]["archive"]["count"] == 1
    assert snapshot["backup"]["status"] == "valid"
    assert snapshot["backup"]["run_id"] == "run1"
    assert snapshot["feedback"]["available"] is False


def test_main_writes_snapshot_and_history(tmp_path: Path) -> None:
    active, archive = _make_tree(tmp_path)
    reports = tmp_path / "reports"
    reports.mkdir()
    out = tmp_path / "telemetry"
    code = telemetry.main([
        "--out-dir", str(out),
        "--offline",
        "--activation-limit", "1",
        "--npz-active", str(active),
        "--npz-archive", str(archive),
        "--npz-analysis", str(tmp_path / "missing-summary.json"),
        "--backup-reports", str(reports),
    ])
    assert code == 0
    latest = json.loads((out / "ops_telemetry_latest.json").read_text(encoding="utf-8"))
    history = [json.loads(line) for line in (out / "ops_telemetry.jsonl").read_text().splitlines()]
    assert latest["schema"] == "omnimind-ops-telemetry-v1"
    assert len(history) == 1
    assert latest["npz"]["active"]["count"] == 1
    assert latest["npz"]["archive"]["count"] == 1

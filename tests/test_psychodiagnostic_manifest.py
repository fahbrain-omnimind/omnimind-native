import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "batteries" / "psychodiagnostic_v10" / "manifest.json"


def load_manifest():
    return json.loads(MANIFEST.read_text(encoding="utf-8"))


def test_manifest_is_scaffold_only():
    data = load_manifest()
    assert data["status"] == "scaffold_only"
    assert data["execution"] == "not_started"
    assert data["scope"]["clinical_diagnosis"] is False
    assert data["scope"]["phi"] is False
    assert data["scope"]["execution"] is False
    assert data["scope"]["data_copied_into_repo"] is False
    assert "psicodiagnóstico novo" in " ".join(data["not_run"])


def test_v10_counts_and_instrument():
    v10 = load_manifest()["instruments"]["V10_UNIFIED"]
    assert v10["scenes"] == 20
    assert v10["rounds_per_scene"] == 5
    assert v10["v10_scenes_per_model"] == 100
    assert len(v10["cognitive_tests"]) == 4
    assert v10["cognitive_items"] == 40
    assert v10["rorschach_plans"] == 20
    assert v10["phases_max_words"] == [200, 150, 100]
    assert v10["canonical_runs"] == 127
    assert v10["scene_scores"] == 1564
    assert v10["rorschach_records"] == 5935
    assert v10["colab_v10_runs"] == 1360
    assert v10["colab_a100_runs"] == 1201
    assert v10["colab_kaggle_runs"] == 159
    assert v10["colab_cognitive_runs"] == 640
    assert v10["colab_rorschach_records"] == 6059


def test_v11_v12_gemma_coding_counts():
    data = load_manifest()
    v11 = data["instruments"]["V11_D10"]
    assert v11["episodes"] == "E0-E6"
    assert v11["episodes_recorded"] == 4258
    assert v11["judged"] == 3587
    assert v11["raw_estimated"] == 4900
    assert v11["exact_reconstructable"] is False
    assert v11["direct_component_sum"] == 4650

    v12 = data["instruments"]["V12_UNIFIED"]
    assert v12["runs"] == 17
    assert v12["completed"] == 12
    assert v12["quota_partial"] == 5
    assert v12["score_min"] == 71.8
    assert v12["score_max"] == 76.55
    assert v12["saturation_runs"] == 15
    assert v12["zero_quota_run"] == 1

    gemma = data["instruments"]["GEMMA4"]
    assert gemma["models"] == 4
    assert gemma["executions"] == 620
    assert gemma["v10_scenes"] == 1760
    assert gemma["cognitive_runs"] == 800
    assert gemma["rorschach_records"] == 5099
    assert gemma["judge_files"] == 36
    assert gemma["judge_coverage"] == {"A": "r1-r3", "B": "r1", "C": "r1-r5"}

    coding = data["instruments"]["CODING_OMNI_WORKER"]
    assert coding["tasks"] == 29
    assert coding["runs"] == 60
    assert coding["with_analyst"] == 50
    assert coding["without_analyst"] == 0
    assert coding["affective_safety_detections"] == 16
    assert coding["agent_runs"] == 288
    assert coding["models"]["E4B"]["agent_runs"] == 31
    assert coding["models"]["12B_QAT"]["agent_runs"] == 187
    assert coding["models"]["31B"]["agent_runs"] == 70


def test_caveats_and_no_clinical_claims():
    data = load_manifest()
    assert len(data["caveats"]) >= 7
    joined = " ".join(data["caveats"]).lower()
    assert "não é reconstituível" in joined or "nao e reconstituivel" in joined
    assert data["validation"]["preregistration"] is True
    assert data["validation"]["blind_independent_judges"] is True
    assert data["validation"]["authorization_required"]
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "batteries" / "coding_long_90k" / "manifest.json"


def load_manifest():
    return json.loads(MANIFEST.read_text(encoding="utf-8"))


def test_coding_manifest_proxy_run():
    data = load_manifest()
    assert data["status"] == "scaffold_only"
    assert data["execution"] == "proxy_run_erika_90k"
    assert data["context_tokens"] == 90000
    assert data["scope"]["clinical"] is False
    assert data["scope"]["phi"] is False
    last = data["last_run"]
    assert last["model"] == "erika-27b"
    assert last["prompt_tokens"] == 84365
    assert last["max_tokens"] == 4096
    assert last["completion_tokens"] == 1832
    assert last["elapsed_s"] == 183.372
    assert last["content_chars"] == 6111
    assert last["cached_prompt_tokens"] == 84361


def test_coding_tasks_and_pending():
    data = load_manifest()
    assert len(data["tasks"]) == 6
    assert {task["id"] for task in data["tasks"]} == {
        "review_fix",
        "performance",
        "refactor",
        "tests",
        "security",
        "data_pipeline",
    }
    joined = " ".join(data["not_run"])
    assert "aplicar/validar" in joined
    assert "Gemma local" in joined
    assert "psicodiagnóstica" in joined
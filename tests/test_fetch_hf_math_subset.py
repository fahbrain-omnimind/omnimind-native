import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

from fetch_hf_math_subset import _download, _select


def test_select_math_only_files():
    entries = [
        {"path": "acervo_livros_manifest.sqlite", "type": "file", "size": 1},
        {"path": "other.sqlite", "type": "file", "size": 1},
        {"path": "a/math/chunks.jsonl", "type": "file", "size": 1},
        {"path": "a/pdf/source.pdf", "type": "file", "size": 1},
        {"path": "a/math", "type": "directory"},
    ]
    manifest = _select(
        "fabricioslv/omnimind-acervo-livros", "manifest", entries
    )
    assert [e["path"] for e in manifest] == ["acervo_livros_manifest.sqlite"]

    math_files = _select("fabricioslv/neuro-system-engineering-mathematics", "math", entries)
    assert {e["path"] for e in math_files} == {"a/math/chunks.jsonl"}
    assert "other.sqlite" not in {e["path"] for e in math_files}


def test_download_skips_existing():
    target = Path("/tmp/omnimind_fetch_test_existing")
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text("already")
    try:
        assert _download("https://example.invalid/never", target, "") == 7
        assert target.read_text() == "already"
    finally:
        target.unlink()

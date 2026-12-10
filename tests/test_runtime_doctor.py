import importlib.util
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "runtime_doctor.py"


def _load_doctor():
    spec = importlib.util.spec_from_file_location("runtime_doctor_under_test", SCRIPT)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def test_parse_requirements_pins_comments_and_unpinned(tmp_path):
    doctor = _load_doctor()
    req = tmp_path / "requirements.txt"
    req.write_text(
        "# comment\n" "numpy==2.4.6  # pinned\n" "\n" "unpinned-package\n",
        encoding="utf-8",
    )
    parsed = doctor.parse_requirements(req)
    assert parsed[0] == {
        "name": "numpy",
        "version": "2.4.6",
        "pinned": True,
    }
    assert parsed[1]["name"] == "unpinned-package"
    assert parsed[1]["pinned"] is False


def test_runtime_requirements_include_lock_not_pyphi():
    doctor = _load_doctor()
    parsed = doctor.parse_requirements(ROOT / "requirements-runtime.txt")
    names = {item["name"].lower().replace("_", "-") for item in parsed}
    required = {
        "agent-client-protocol",
        "faiss-cpu",
        "fastapi",
        "huggingface-hub",
        "httpx",
        "numpy",
        "nvidia-ml-py",
        "pandas",
        "psutil",
        "pyarrow",
        "pydantic",
        "pytest",
        "pytest-asyncio",
        "ruff",
        "black",
        "safetensors",
        "sse-starlette",
        "sentence-transformers",
        "scipy",
        "scikit-learn",
        "torch",
        "tokenizers",
        "transformers",
        "bitsandbytes",
        "accelerate",
    }
    assert required <= names
    assert "pyphi" not in names
    assert "sfe-starlette" not in names
    assert all(item["pinned"] for item in parsed)


def test_pyphi_requirements_are_separate_and_pinned():
    doctor = _load_doctor()
    pyphi = doctor.parse_requirements(ROOT / "requirements-pyphi.txt")
    names = {item["name"].lower().replace("_", "-") for item in pyphi}
    assert {"pyphi", "numpy", "scipy"} <= names
    assert all(item["pinned"] for item in pyphi)
    runtime = doctor.parse_requirements(ROOT / "requirements-runtime.txt")
    runtime_names = {item["name"].lower().replace("_", "-") for item in runtime}
    assert "pyphi" not in runtime_names


def test_doctor_ok_for_installed_pins(tmp_path):
    doctor = _load_doctor()
    import numpy
    import pytest as pytest_pkg

    req = tmp_path / "requirements.txt"
    req.write_text(
        f"numpy=={numpy.__version__}\n" f"pytest=={pytest_pkg.__version__}\n",
        encoding="utf-8",
    )
    report = doctor.doctor(req)
    assert report["status"] == "ok", report["errors"]
    assert {item["name"] for item in report["packages"]} == {"numpy", "pytest"}
    assert all(item["status"] == "ok" for item in report["packages"])
    assert all(item["status"] == "ok" for item in report["imports"])


def test_doctor_fails_on_missing_and_mismatch(tmp_path):
    doctor = _load_doctor()
    req = tmp_path / "requirements.txt"
    req.write_text(
        "numpy==0.0.1\n" "definitely-not-installed-omnimind==1.0\n",
        encoding="utf-8",
    )
    report = doctor.doctor(req)
    assert report["status"] == "fail"
    assert any("mismatch" in error for error in report["errors"])
    assert any("missing" in error for error in report["errors"])
    assert any(item["status"] == "mismatch" for item in report["packages"])
    assert any(item["status"] == "missing" for item in report["packages"])

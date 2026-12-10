"""Hermetic tests for HF token resolution/validation (no network, no token output)."""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path
from typing import Self

import pytest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from knowledge import hf_auth


def _chmod_600(path: Path) -> None:
    path.chmod(0o600)


def test_env_token_precedence(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("HF_TOKEN", "hf_env_token_value")
    monkeypatch.setenv("HUGGING_FACE_HUB_TOKEN", "hf_alt_token_value")
    assert hf_auth.resolve_hf_token() == "hf_env_token_value"
    assert hf_auth.token_source() == "env:HF_TOKEN"


def test_cache_token_0600_used(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    monkeypatch.delenv("HF_TOKEN", raising=False)
    monkeypatch.delenv("HUGGING_FACE_HUB_TOKEN", raising=False)
    cache = tmp_path / ".cache" / "huggingface" / "token"
    cache.parent.mkdir(parents=True)
    cache.write_text("hf_cache_token_value\n", encoding="utf-8")
    _chmod_600(cache)
    monkeypatch.setattr(hf_auth, "TOKEN_FILES", (cache,))
    assert hf_auth.resolve_hf_token() == "hf_cache_token_value"
    assert hf_auth.token_source().startswith("cache:")


def test_cache_token_group_world_readable_refused(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    monkeypatch.delenv("HF_TOKEN", raising=False)
    monkeypatch.delenv("HUGGING_FACE_HUB_TOKEN", raising=False)
    cache = tmp_path / "token"
    cache.write_text("hf_insecure_token_value", encoding="utf-8")
    cache.chmod(0o644)
    monkeypatch.setattr(hf_auth, "TOKEN_FILES", (cache,))
    assert hf_auth.resolve_hf_token() is None
    assert hf_auth.token_source() == "none"


def test_cache_token_symlink_refused(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    monkeypatch.delenv("HF_TOKEN", raising=False)
    monkeypatch.delenv("HUGGING_FACE_HUB_TOKEN", raising=False)
    target = tmp_path / "target-token"
    target.write_text("hf_symlink_token_value", encoding="utf-8")
    target.chmod(0o600)
    link = tmp_path / "token"
    link.symlink_to(target)
    monkeypatch.setattr(hf_auth, "TOKEN_FILES", (link,))
    assert hf_auth.resolve_hf_token() is None


def test_validate_and_whoami_do_not_leak_token(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    seen: dict[str, str] = {}

    def fake_whoami(token: str, **kwargs):
        seen["token"] = token
        return {
            "name": "test-user",
            "type": "user",
            "orgs": [{"id": "o1", "name": "org"}],
            "isPro": True,
            "secret_should_not_appear": "hf_should_not_appear",
        }

    monkeypatch.setattr(hf_auth, "_whoami_request", fake_whoami)
    assert hf_auth.validate_hf_token("hf_test_token") is True
    profile = hf_auth.whoami("hf_test_token")
    assert profile["name"] == "test-user"
    assert profile["orgs"] == [{"id": "o1", "name": "org"}]
    assert "hf_test_token" not in json.dumps(profile)
    assert seen["token"] == "hf_test_token"  # passed in memory, never returned


def test_validate_false_on_auth_error(monkeypatch: pytest.MonkeyPatch) -> None:
    def boom(token: str, **kwargs):
        raise hf_auth.HfAuthError("whoami HTTP 401")

    monkeypatch.setattr(hf_auth, "_whoami_request", boom)
    assert hf_auth.validate_hf_token("hf_bad_token") is False


def test_cli_does_not_print_token(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("HF_TOKEN", "hf_should_not_print_me")
    proc = subprocess.run(
        [sys.executable, str(ROOT / "scripts" / "hf_auth.py")],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    assert proc.returncode == 0
    assert "hf_should_not_print_me" not in proc.stdout
    assert "hf_should_not_print_me" not in proc.stderr
    data = json.loads(proc.stdout)
    assert data["token_configured"] is True
    assert data["source"] == "env:HF_TOKEN"
    assert "valid" in data

def test_whoami_request_uses_huggingface_origin(monkeypatch: pytest.MonkeyPatch) -> None:
    captured: dict[str, str] = {}

    class FakeResponse:
        status = 200

        def read(self) -> bytes:
            return b'{"name":"tester","type":"user","orgs":[],"isPro":false}'

        def __enter__(self) -> Self:
            return self

        def __exit__(self, *exc: object) -> bool:
            return False

    class FakeOpener:
        def open(self, request, timeout=None):
            captured["url"] = request.full_url
            return FakeResponse()

    monkeypatch.setattr(hf_auth.urllib.request, "build_opener", lambda *a, **k: FakeOpener())
    profile = hf_auth.whoami("hf_test_token")
    assert captured["url"] == "https://huggingface.co/api/whoami-v2"
    assert profile["name"] == "tester"


def test_endpoint_validator_rejects_non_huggingface() -> None:
    for endpoint in (
        "https://evil.example",
        "http://huggingface.co",
        "https://huggingface.co:8443",
        "https://user:hunter2@huggingface.co",
        "https://huggingface.co/api",
        "https://huggingface.co/api?x=1",
        "https://huggingface.co/#frag",
    ):
        with pytest.raises(hf_auth.HfAuthError):
            hf_auth._validate_endpoint(endpoint)
    assert hf_auth._validate_endpoint("https://huggingface.co") == "https://huggingface.co"
    assert hf_auth._validate_endpoint("https://huggingface.co/") == "https://huggingface.co"

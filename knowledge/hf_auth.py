# SPDX-License-Identifier: CC-BY-NC-ND-4.0
"""Resolve HuggingFace tokens without printing, exporting, or logging them.

Resolution order:
  1. ``HF_TOKEN`` or ``HUGGING_FACE_HUB_TOKEN`` in the environment.
  2. The user's HuggingFace cache token
     (``~/.cache/huggingface/token`` or ``~/.huggingface/token``), only if it
     is a regular file, owned by the current user, not a symlink, and mode
     0600 (no group/other bits).

The token is returned in memory only. Callers must not include it in JSON,
logs, exceptions, manifests, or MCP responses. ``token_source()`` returns a
non-secret label for diagnostics. ``validate_hf_token`` performs a read-only
whoami request against huggingface.co with redirects disabled, so a token is
never sent to an arbitrary redirect target.
"""
from __future__ import annotations

import json
import os
import stat
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any
from urllib.parse import urlsplit

ENV_VARS = ("HF_TOKEN", "HUGGING_FACE_HUB_TOKEN")
DEFAULT_ENDPOINT = "https://huggingface.co"
TOKEN_FILES = (
    Path.home() / ".cache" / "huggingface" / "token",
    Path.home() / ".huggingface" / "token",
)


class HfAuthError(RuntimeError):
    """Raised when token validation fails or the endpoint is unusable."""


def _read_private_token(path: Path) -> str | None:
    try:
        st = path.lstat()
    except OSError:
        return None
    if stat.S_ISLNK(st.st_mode) or not stat.S_ISREG(st.st_mode):
        return None
    if st.st_uid != os.geteuid():
        return None
    if st.st_mode & 0o077:
        # Refuse group/world-readable token files: a leak would defeat the
        # purpose of keeping the token local.
        return None
    try:
        value = path.read_text(encoding="utf-8").strip()
    except OSError:
        return None
    return value or None


def resolve_hf_token() -> str | None:
    for name in ENV_VARS:
        value = os.environ.get(name, "").strip()
        if value:
            return value
    for path in TOKEN_FILES:
        value = _read_private_token(path)
        if value:
            return value
    return None


def token_source() -> str:
    for name in ENV_VARS:
        if os.environ.get(name, "").strip():
            return f"env:{name}"
    for path in TOKEN_FILES:
        try:
            st = path.lstat()
        except OSError:
            continue
        if stat.S_ISLNK(st.st_mode) or not stat.S_ISREG(st.st_mode):
            continue
        if st.st_uid != os.geteuid() or (st.st_mode & 0o077):
            continue
        if path.read_text(encoding="utf-8", errors="ignore").strip():
            try:
                label = str(path.expanduser().relative_to(Path.home()))
            except ValueError:
                label = path.name
            return f"cache:{label}"
    return "none"


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def _validate_endpoint(endpoint: str) -> str:
    """Restrict whoami calls to the Hugging Face origin (SSRF guard)."""
    parts = urlsplit(endpoint)
    try:
        port = parts.port
    except ValueError as exc:
        raise HfAuthError("endpoint has an invalid port") from exc
    if (
        parts.scheme != "https"
        or parts.hostname != "huggingface.co"
        or parts.username is not None
        or parts.password is not None
        or port not in (None, 443)
        or parts.path not in ("", "/")
        or parts.query
        or parts.fragment
    ):
        raise HfAuthError("endpoint must be https://huggingface.co with no user/port/path/query/fragment")
    return endpoint.rstrip("/")


def _whoami_request(token: str, endpoint: str = DEFAULT_ENDPOINT, timeout: float = 5.0) -> dict[str, Any]:
    url = _validate_endpoint(endpoint) + "/api/whoami-v2"
    request = urllib.request.Request(
        url,
        headers={
            "Authorization": f"Bearer {token}",
            "Accept": "application/json",
            "User-Agent": "omnimind-hf-auth/1",
        },
        method="GET",
    )
    opener = urllib.request.build_opener(_NoRedirect)
    try:
        with opener.open(request, timeout=timeout) as response:
            if response.status != 200:
                raise HfAuthError(f"whoami returned HTTP {response.status}")
            payload = json.loads(response.read().decode("utf-8"))
    except urllib.error.HTTPError as exc:
        # Never include the Authorization header or token in the error.
        raise HfAuthError(f"whoami HTTP {exc.code}") from None
    except (urllib.error.URLError, TimeoutError, json.JSONDecodeError, OSError) as exc:
        raise HfAuthError(f"whoami unavailable: {type(exc).__name__}") from None
    if not isinstance(payload, dict):
        raise HfAuthError("unexpected whoami response")
    return payload


def validate_hf_token(
    token: str | None = None,
    *,
    endpoint: str = DEFAULT_ENDPOINT,
    timeout: float = 5.0,
) -> bool:
    token = (token or resolve_hf_token() or "").strip()
    if not token:
        return False
    try:
        _whoami_request(token, endpoint=endpoint, timeout=timeout)
    except HfAuthError:
        return False
    return True


def whoami(
    token: str | None = None,
    *,
    endpoint: str = DEFAULT_ENDPOINT,
    timeout: float = 5.0,
) -> dict[str, Any]:
    """Return a small, non-secret whoami profile (name/type/orgs)."""
    token = (token or resolve_hf_token() or "").strip()
    if not token:
        raise HfAuthError("no HF token configured")
    data = _whoami_request(token, endpoint=endpoint, timeout=timeout)
    orgs = data.get("orgs") or []
    if isinstance(orgs, list):
        org_summary = [
            {
                "id": str(org.get("id", "")),
                "name": str(org.get("name", "") or org.get("username", "")),
            }
            for org in orgs
            if isinstance(org, dict)
        ][:100]
    else:
        org_summary = []
    return {
        "name": data.get("name") or data.get("fullname") or data.get("username"),
        "type": data.get("type"),
        "orgs": org_summary,
        "is_pro": bool(data.get("isPro")),
    }
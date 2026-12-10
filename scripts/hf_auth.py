#!/usr/bin/env python3
"""CLI/diagnostic for HuggingFace token resolution (never prints the token)."""
from __future__ import annotations

import argparse
import json
import sys
from collections.abc import Sequence
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from knowledge.hf_auth import (
    DEFAULT_ENDPOINT,
    HfAuthError,
    resolve_hf_token,
    token_source,
    validate_hf_token,
    whoami,
)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Show HF token source/validate without exposing the token")
    parser.add_argument("--check", action="store_true", help="validate the token with a read-only whoami request")
    parser.add_argument("--endpoint", default=DEFAULT_ENDPOINT, help="HF endpoint (default: huggingface.co)")
    parser.add_argument("--allow-custom-endpoint", action="store_true", help="allow --endpoint other than huggingface.co")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    if args.endpoint.rstrip("/") != DEFAULT_ENDPOINT and not args.allow_custom_endpoint:
        print("ERROR: custom endpoint requires --allow-custom-endpoint", file=sys.stderr)
        return 2
    token = resolve_hf_token()
    if not token:
        print(json.dumps({"ok": False, "token_configured": False, "source": "none"}))
        return 1
    result: dict[str, object] = {
        "ok": True,
        "token_configured": True,
        "source": token_source(),
        "valid": None,
    }
    if args.check:
        result["valid"] = validate_hf_token(token, endpoint=args.endpoint)
        if not result["valid"]:
            print(json.dumps(result))
            return 1
        try:
            result["profile"] = whoami(token, endpoint=args.endpoint)
        except HfAuthError:
            result["profile"] = None
    # Never include the token itself in this diagnostic.
    print(json.dumps(result, ensure_ascii=False, default=str))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
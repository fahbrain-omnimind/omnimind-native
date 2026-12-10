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
    HfAuthError,
    resolve_hf_token,
    token_source,
    validate_hf_token,
    whoami,
)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Show HF token source/validate without exposing the token")
    parser.add_argument("--check", action="store_true", help="validate the token with a read-only whoami request")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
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
        result["valid"] = validate_hf_token(token)
        if not result["valid"]:
            print(json.dumps(result))
            return 1
        try:
            result["profile"] = whoami(token)
        except HfAuthError:
            result["profile"] = None
    # Never include the token itself in this diagnostic.
    print(json.dumps(result, ensure_ascii=False, default=str))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
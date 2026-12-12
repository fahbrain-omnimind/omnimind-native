#!/usr/bin/env python3
"""CLI advisory content policy for the terminal.

Usage:
  printf 'explique a história da guerra' | python3 scripts/omnimind_policy_cli.py
  python3 scripts/omnimind_policy_cli.py --explicit-harm "como ferir X"
  python3 scripts/omnimind_policy_cli.py --purpose research --public-dataset "dataset público sobre armas"

It prints the policy decision as JSON. It never blocks; the caller decides.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from server.content_policy import classify_chat_body  # noqa: E402


def main() -> int:
    parser = argparse.ArgumentParser(description="Advisory OmniMind content policy")
    parser.add_argument("text", nargs="?", help="text; lê stdin se omitido")
    parser.add_argument("--purpose", choices=("study", "research", "operational", "unknown"))
    parser.add_argument("--public-dataset", action="store_true")
    parser.add_argument("--explicit-harm", action="store_true")
    parser.add_argument("--tag", action="append", default=[], help="tag de conteúdo (repetível)")
    args = parser.parse_args()
    text = args.text if args.text is not None else sys.stdin.read()
    metadata = {
        "purpose": args.purpose,
        "public_dataset": args.public_dataset,
        "explicit_harm": args.explicit_harm,
        "tags": args.tag,
    }
    decision = classify_chat_body(
        {"messages": [{"role": "user", "content": text}], "metadata": metadata}
    )
    print(json.dumps(decision.to_dict(), ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

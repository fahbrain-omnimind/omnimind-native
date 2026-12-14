#!/usr/bin/env python3
"""CLI/Agent Bus Bridge — non-text-raw lexeme, affect & learning emitter + homeostatic pulse reader.

Allows CLI agents (Hermes, OpenCode, Antigravity, etc.) to stay coupled to the
live OmniMind homeostatic runtime without persisting raw conversation text.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from mcp.omnimind_state_mcp import homeostatic_pulse_impl  # noqa: E402
from server.bus_client import publish_bus_event  # noqa: E402


def main() -> int:
    parser = argparse.ArgumentParser(description="CLI/Agent Bus Bridge (lexeme/affect/pulse)")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_emit = sub.add_parser("emit", help="Emit non-text-raw cli.interaction lexeme event to bus.sqlite")
    p_emit.add_argument("--agent", required=True, help="CLI agent id (e.g. hermes, opencode, antigravity)")
    p_emit.add_argument("--action", required=True, help="Action/operation executed")
    p_emit.add_argument("--lexeme", required=True, help="Symbolic lexeme/contract label (no raw text)")
    p_emit.add_argument("--affect-trit", type=int, default=0, choices=(-1, 0, 1))
    p_emit.add_argument("--epistemic-gain", type=float, default=0.5)
    p_emit.add_argument("--run-root", default=os.getenv("OMNIMIND_RUN_ROOT") or str(pathlib.Path.home() / ".local" / "share" / "omnimind" / "run"))

    p_pulse = sub.add_parser("pulse", help="Read live homeostatic pulse from bus.sqlite + subject_process")
    p_pulse.add_argument("--run-root", default=os.getenv("OMNIMIND_RUN_ROOT") or str(pathlib.Path.home() / ".local" / "share" / "omnimind" / "run"))

    args = parser.parse_args()
    if args.cmd == "pulse":
        print(json.dumps(homeostatic_pulse_impl(args.run_root), ensure_ascii=False, indent=2))
        return 0

    seq = publish_bus_event(
        topic="cli.interaction",
        origin=f"cli:{args.agent}",
        msg_type="lexeme_turn",
        payload={
            "agent": args.agent,
            "action": args.action,
            "lexeme": args.lexeme,
            "affect_trit": int(args.affect_trit),
            "epistemic_gain": round(max(0.0, min(1.0, float(args.epistemic_gain))), 4),
            "retention_tier": "ephemeral_basal",
        },
        run_root=pathlib.Path(args.run_root).expanduser(),
    )
    print(json.dumps({"ok": seq is not None, "bus_seq": seq, "topic": "cli.interaction"}, ensure_ascii=False))
    return 0 if seq is not None else 1


if __name__ == "__main__":
    raise SystemExit(main())

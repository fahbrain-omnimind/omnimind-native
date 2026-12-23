"""Runtime gate for sensitive modules declared in ``config/sensitive_modules.json``.

Modules such as ``interaction_tutelage`` (human-model interaction reading /
affect & comprehension telemetry) are strictly opt-in, default-disabled, and
require explicit consent. Without both opt-in env activation and consent,
the module stays disabled and only non-sensitive metadata is exposed.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any

ROOT = Path(os.getenv("OMNI_PROJECT_ROOT", Path(__file__).resolve().parents[1]))
SENSITIVE_CONFIG_PATH = ROOT / "config" / "sensitive_modules.json"

_TRUTHY = {"1", "true", "yes", "on"}


def _env_truthy(name: str) -> bool:
    return os.getenv(name, "").strip().lower() in _TRUTHY


def load_sensitive_modules_config() -> dict[str, Any]:
    if not SENSITIVE_CONFIG_PATH.is_file():
        return {
            "schema": "omnimind-sensitive-modules/v1",
            "modules": {
                "interaction_tutelage": {
                    "display_name": "Tutela de interação humano-modelo",
                    "default_enabled": False,
                    "env": "OMNI_COHABITATION_ENABLED",
                    "requires_consent": True,
                }
            },
        }
    return json.loads(SENSITIVE_CONFIG_PATH.read_text(encoding="utf-8"))


def evaluate_sensitive_module(name: str = "interaction_tutelage") -> dict[str, Any]:
    cfg = load_sensitive_modules_config()
    mod = (cfg.get("modules") or {}).get(name)
    if not isinstance(mod, dict):
        return {
            "module": name,
            "configured": False,
            "enabled": False,
            "status": "absent",
            "reason": "module_not_declared_in_config",
        }

    env_name = str(mod.get("env") or "OMNI_COHABITATION_ENABLED")
    default_enabled = bool(mod.get("default_enabled", False))
    requires_consent = bool(mod.get("requires_consent", True))
    env_active = _env_truthy(env_name)
    consent_granted = _env_truthy("OMNI_COHABITATION_CONSENT") or _env_truthy(
        f"OMNI_{name.upper()}_CONSENT"
    )

    if default_enabled or env_active:
        if requires_consent and not consent_granted:
            enabled = False
            status = "disabled_consent_required"
            reason = f"{env_name} set without explicit consent (OMNI_COHABITATION_CONSENT=1)"
        else:
            enabled = True
            status = "enabled_opt_in"
            reason = "opt_in_and_consent_verified"
    else:
        enabled = False
        status = "disabled_default"
        reason = f"opt-in disabled by default ({env_name} unset/false)"

    return {
        "module": name,
        "configured": True,
        "display_name": mod.get("display_name", name),
        "default_enabled": default_enabled,
        "env": env_name,
        "env_active": env_active,
        "requires_consent": requires_consent,
        "consent_granted": consent_granted,
        "enabled": enabled,
        "status": status,
        "reason": reason,
        "interventions_default": mod.get("interventions_default", "observe"),
    }


def is_module_enabled(name: str = "interaction_tutelage") -> bool:
    return bool(evaluate_sensitive_module(name).get("enabled", False))


def sensitive_modules_status() -> dict[str, Any]:
    cfg = load_sensitive_modules_config()
    names = list((cfg.get("modules") or {}).keys()) or ["interaction_tutelage"]
    return {
        "schema": cfg.get("schema", "omnimind-sensitive-modules/v1"),
        "config_path": str(SENSITIVE_CONFIG_PATH),
        "modules": {n: evaluate_sensitive_module(n) for n in names},
    }

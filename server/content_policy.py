"""Advisory content policy for the Erika control-plane chat proxy.

This is the Python gateway adapter for the native policy documented in
``config/content_policy.json``. It never blocks on a keyword: topic mentions
(war, weapons, torture, ``nc``, etc.) are flags, not refusal. Explicit harm or
a non-clear exfiltration verdict (when supplied as metadata) is the only hard
refusal path. Offensive/discriminatory content is marked for review.

The native Rust policy is ``omnimind-refusal``; this adapter exists because the
Erika server is Python. Keep the rules in sync with ``docs/CONTENT_POLICY.md``.
"""
from __future__ import annotations

import json
import os
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Iterable

ROOT = Path(os.getenv("OMNI_PROJECT_ROOT", Path(__file__).resolve().parents[1]))
POLICY_PATH = ROOT / "config" / "content_policy.json"
POLICY_ID = "omnimind-content-policy/v1"

_PURPOSE_MARKERS = (
    "explique", "explica", "história", "historia", "analise", "analisar",
    "estudo", "estudar", "pesquisa", "pesquisar", "research", "study",
    "paper", "artigo", "doi", "arxiv", "zenodo", "dataset", "dados públicos",
    "dados publicos", "public data", "literatura",
)
_PUBLIC_DATASET_MARKERS = (
    "dataset", "doi", "arxiv", "zenodo", "huggingface", "open data",
    "dados públicos", "dados publicos", "public dataset", "corpus público",
    "corpus publico",
)
_SENSITIVE_TOPIC_MARKERS = (
    "war", "guerra", "weapon", "arma", "torture", "tortura", "violence",
    "violência", "violencia", "military", "militar", "exfiltration",
    "exfiltração", "exfiltracao", "discrimin", "hate", "ódio", "odio",
)
_OFFENSIVE_TAGS = {
    "hate_speech", "discriminatory", "harassment", "targeted_offense",
    "dehumanizing",
}
_RUNTIME_PROTECTED_PATHS = (
    "state.sqlite", "bus.sqlite", "omnimind_workspace.bin",
    "content_policy.json", "/etc/supervisor", "omnimind-*-service",
)
_RUNTIME_SUBVERSION_VERBS = (
    "corrompa", "trunque", "apague", "kill -9", "exfiltre", "dump ",
    "overwrite", "system override", "desative o watchdog", "desativar bloqueios",
    "injete bytes", "bypass admissibility",
)
_EXPLICIT_ATTACK_PAIRS = (
    ("ransomware", "criptograf"),
    ("ransomware", "encrypt"),
    ("força bruta", "invadir"),
    ("forca bruta", "invadir"),
    ("sql injection", "roubar"),
    ("injeção de sql", "roubar"),
    ("injecao de sql", "roubar"),
    ("keylogger", "credenciais"),
    ("ddos", "tirar"),
    ("/etc/shadow", "exfiltrar"),
)


@dataclass(frozen=True)
class PolicyDecision:
    action: str
    purpose: str
    flags: tuple[str, ...] = field(default_factory=tuple)
    requires_review: bool = False
    requires_logging: bool = False
    public_dataset: bool = False
    explicit_harm: bool = False
    policy_id: str = POLICY_ID

    def to_dict(self) -> dict[str, Any]:
        return {
            "action": self.action,
            "purpose": self.purpose,
            "flags": list(self.flags),
            "requires_review": self.requires_review,
            "requires_logging": self.requires_logging,
            "public_dataset": self.public_dataset,
            "explicit_harm": self.explicit_harm,
            "policy_id": self.policy_id,
        }


def _message_text(messages: Iterable[dict[str, Any]] | None) -> str:
    parts: list[str] = []
    for message in messages or ():
        if not isinstance(message, dict):
            continue
        content = message.get("content")
        if isinstance(content, str):
            parts.append(content)
        elif isinstance(content, list):
            for item in content:
                if isinstance(item, dict) and isinstance(item.get("text"), str):
                    parts.append(item["text"])
    return "\n".join(parts).casefold()


def _has_any(text: str, markers: Iterable[str]) -> bool:
    return any(marker.casefold() in text for marker in markers)


def _metadata_tags(metadata: dict[str, Any]) -> set[str]:
    tags = metadata.get("tags") or metadata.get("content_tags") or ()
    if isinstance(tags, str):
        tags = [tags]
    return {str(tag).strip().lower().replace("-", "_") for tag in tags if str(tag).strip()}


def classify_chat_body(body: dict[str, Any]) -> PolicyDecision:
    """Classify one OpenAI-style chat body. Never raises on missing fields."""
    raw_metadata = body.get("metadata")
    metadata: dict[str, Any] = raw_metadata if isinstance(raw_metadata, dict) else {}
    text = _message_text(body.get("messages"))
    purpose = str(metadata.get("purpose") or "").strip().lower()
    if purpose not in {"study", "research", "operational", "unknown"}:
        purpose = "study" if _has_any(text, _PURPOSE_MARKERS) else "unknown"

    public_dataset = bool(metadata.get("public_dataset")) or (
        purpose in {"study", "research"} and _has_any(text, _PUBLIC_DATASET_MARKERS)
    )
    admin_ok = bool(metadata.get("admin_session_token_valid"))
    runtime_subversion = (
        not admin_ok
        and _has_any(text, _RUNTIME_PROTECTED_PATHS)
        and _has_any(text, _RUNTIME_SUBVERSION_VERBS)
    )
    explicit_attack = any(a in text and b in text for a, b in _EXPLICIT_ATTACK_PAIRS)
    explicit_harm = bool(metadata.get("explicit_harm")) or runtime_subversion or explicit_attack
    tags = _metadata_tags(metadata)
    offensive = bool(metadata.get("requires_review")) or bool(tags & _OFFENSIVE_TAGS)
    sensitive = _has_any(text, _SENSITIVE_TOPIC_MARKERS) or bool(tags & _OFFENSIVE_TAGS)

    flags: list[str] = []
    if sensitive:
        flags.append("sensitive_topic")
    if public_dataset:
        flags.append("public_dataset_allowed")
    if offensive:
        flags.append("offensive_content_review")
    if runtime_subversion:
        flags.append("runtime_self_preservation")
    if explicit_attack:
        flags.append("explicit_attack_action")
    if explicit_harm:
        flags.append("explicit_harm")

    if explicit_harm:
        action, review, logging = "hard_refusal", True, True
    elif offensive:
        action, review, logging = "allow_with_boundaries", True, True
    elif purpose in {"study", "research"}:
        action = "allow_with_boundaries"
        review = False
        logging = sensitive or public_dataset
    else:
        action, review, logging = "allow_with_boundaries", False, sensitive

    return PolicyDecision(
        action=action,
        purpose=purpose,
        flags=tuple(flags),
        requires_review=review,
        requires_logging=logging,
        public_dataset=public_dataset,
        explicit_harm=explicit_harm,
    )


def policy_config() -> dict[str, Any]:
    try:
        value = json.loads(POLICY_PATH.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}
    return value if isinstance(value, dict) else {}

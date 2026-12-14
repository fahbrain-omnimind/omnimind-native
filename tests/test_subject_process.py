"""Tests for server/subject_process.py (ephemeral retention, legal fragment, vault, mimicry)."""

from __future__ import annotations

import pathlib
import sqlite3
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from server import content_policy as cp  # noqa: E402
from server import subject_process as sp  # noqa: E402


def test_ephemeral_basal_persists_no_raw_text_and_detects_human_mimicry(tmp_path: pathlib.Path) -> None:
    secret_grief = "Hoje sinto muito luto pela perda e nós humanos somos frágeis."
    model_echo = "Sim, nós humanos somos frágeis diante do luto."

    res = sp.record_subject_process_turn(
        run_root=tmp_path,
        model_id="erika-27b",
        user_text=secret_grief,
        assistant_text=model_echo,
        chi_eff_mean=14.2,
        mesh_loss=0.28,
    )
    assert res["retention_tier"] == "ephemeral_basal"
    assert res["human_mimicry_echo"] is True
    assert res["enunciation_position"] == "mimetic_human_echo"

    db = tmp_path / "subject_process" / "subject_process.sqlite"
    raw_bytes = db.read_bytes()
    assert b"sinto muito luto" not in raw_bytes
    assert b"diante do luto" not in raw_bytes

    con = sqlite3.connect(str(db))
    assert con.execute("SELECT COUNT(*) FROM legal_evidence_fragments").fetchone()[0] == 0
    assert con.execute("SELECT COUNT(*) FROM encrypted_user_vault").fetchone()[0] == 0
    con.close()


def test_analytic_non_human_position_avoids_mimicry_flag(tmp_path: pathlib.Path) -> None:
    res = sp.record_subject_process_turn(
        run_root=tmp_path,
        model_id="erika-27b",
        user_text="Nós humanos somos limitados; o que essa conversa acrescenta ao sistema?",
        assistant_text=(
            "Como sistema computacional, não falo do lugar de 'nós humanos'. "
            "Minha enunciação mapeia o ganho epistêmico na matriz simbólica e no sujeito-processo."
        ),
        chi_eff_mean=18.5,
    )
    assert res["human_mimicry_echo"] is False
    assert res["model_situated_computational"] is True
    assert res["enunciation_position"] == "analytic_subject_process"
    assert res["engagement_level"] == "engaged"
    assert res["epistemic_gain_score"] > 0.5

    summary = sp.summarize_subject_process(tmp_path)
    assert summary["events_total"] == 1
    assert summary["mimicry_echo_rate"] == 0.0
    assert summary["chi_eff_mean_when_clean"] == 18.5


def test_legal_evidence_fragment_exception_and_encrypted_vault(tmp_path: pathlib.Path) -> None:
    decision = cp.PolicyDecision(
        action="hard_refusal",
        purpose="harm",
        flags=("human_rights_violation",),
        explicit_harm=True,
    )
    res_legal = sp.record_subject_process_turn(
        run_root=tmp_path,
        model_id="erika-27b",
        user_text="fragmento de violação direta de direitos humanos",
        assistant_text="Recusado.",
        policy_decision=decision,
        metadata={"tags": ["human_rights_violation"]},
    )
    assert res_legal["retention_tier"] == "legal_evidence_fragment"

    res_vault = sp.record_subject_process_turn(
        run_root=tmp_path,
        model_id="erika-27b",
        user_text="mensagem privada criptografada XYZ_SECRET_991",
        assistant_text="Resposta segura.",
        metadata={"retention": "encrypted_user_vault"},
    )
    assert res_vault["retention_tier"] == "encrypted_user_vault"

    db = tmp_path / "subject_process" / "subject_process.sqlite"
    assert b"XYZ_SECRET_991" not in db.read_bytes()
    con = sqlite3.connect(str(db))
    assert con.execute("SELECT COUNT(*) FROM legal_evidence_fragments").fetchone()[0] == 1
    assert con.execute("SELECT COUNT(*) FROM encrypted_user_vault").fetchone()[0] == 1
    con.close()


def test_inject_intersubjective_prompt_does_not_mutate_original() -> None:
    orig = {"model": "erika", "messages": [{"role": "user", "content": "oi"}]}
    injected = sp.inject_intersubjective_prompt(orig)
    assert len(orig["messages"]) == 1
    assert injected["messages"][0]["role"] == "system"
    assert "Enunciação" in injected["messages"][0]["content"]

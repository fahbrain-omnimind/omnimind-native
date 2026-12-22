import numpy as np
import pytest

from server.encrypted_unconscious import EncryptedUnconsciousLayer


def test_encrypted_unconscious_ckks_roundtrip_no_mock() -> None:
    layer = EncryptedUnconsciousLayer(security_level=128, max_memories=4)
    trauma = np.array([0.8, -0.4, 0.25, 0.5], dtype=np.float64)
    ciphertext = layer.repress_memory(trauma, {"axis": "tension_spike", "cycle": 1})

    assert isinstance(ciphertext, bytes)
    assert len(ciphertext) > 1000
    assert ciphertext != b"MOCK_ENCRYPTED_DATA"

    query = np.array([1.0, 0.5, 0.0, 0.2], dtype=np.float64)
    influence = layer.unconscious_influence(query)
    expected = float(np.dot(trauma, query))
    assert abs(influence - expected) < 1e-3

    st = layer.status()
    assert st["enabled"] is True
    assert st["mock"] is False
    assert st["stored_ciphertexts"] == 1
    assert st["audit_events"] == 1
    assert layer.audit_log[0]["accessible_to_ego"] is False


def test_calibrated_bands_and_inverted_polarity(tmp_path) -> None:
    from server import homeostatic_coupling as hc

    pos = hc.compute_band_modulated_sampling(run_root=tmp_path, base_temperature=0.7, base_top_p=0.95, gate=0.5)
    sham = hc.compute_band_modulated_sampling(run_root=tmp_path, base_temperature=0.7, base_top_p=0.95, gate=0.0)
    neg = hc.compute_band_modulated_sampling(run_root=tmp_path, base_temperature=0.7, base_top_p=0.95, gate=-0.5)

    assert sham["band"] == "sham_clamped"
    assert sham["applied_temperature"] == 0.7
    assert pos["active"] is True
    assert neg["band"].startswith("inverted_")
    assert round(pos["applied_temperature"] - 0.7, 4) == round(0.7 - neg["applied_temperature"], 4)

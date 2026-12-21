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

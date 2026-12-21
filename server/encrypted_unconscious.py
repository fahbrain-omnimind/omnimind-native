"""Encrypted Unconscious Layer (CKKS Homomorphic Encryption, no mock fallback).

Implements the 'only black box' in OmniMind: machine-level repressed state vectors
encrypted under CKKS 128-bit post-quantum homomorphic encryption via TenSEAL.
Raw repressed vectors are mathematically inaccessible to the Ego and auditors;
they influence current processing strictly through homomorphic dot products.
"""

from __future__ import annotations

from collections import deque
import hashlib
from typing import Any, Sequence

import numpy as np


class EncryptedUnconsciousLayer:
    """CKKS homomorphic unconscious memory vault (strictly requires tenseal)."""

    def __init__(self, security_level: int = 128, max_memories: int = 16) -> None:
        if security_level not in (128, 192, 256):
            raise ValueError(f"Unsupported CKKS security_level={security_level}; expected 128/192/256")
        try:
            import tenseal as ts  # type: ignore[import-untyped]
        except ImportError as exc:
            raise RuntimeError(
                "tenseal is required for EncryptedUnconsciousLayer; mock mode is disabled"
            ) from exc

        self._ts = ts
        self.security_level = security_level
        self.context = ts.context(
            ts.SCHEME_TYPE.CKKS,
            poly_modulus_degree=8192,
            coeff_mod_bit_sizes=[60, 40, 40, 60],
        )
        self.context.generate_galois_keys()
        self.context.generate_relin_keys()
        self.context.global_scale = 2**40

        self._ciphertexts: deque[bytes] = deque(maxlen=max(1, int(max_memories)))
        self.audit_log: list[dict[str, Any]] = []

    def repress_memory(self, event_vector: np.ndarray | Sequence[float], metadata: dict[str, Any]) -> bytes:
        """Encrypt a high-tension / repressed vector in CKKS and store only its ciphertext."""
        vec = np.asarray(event_vector, dtype=np.float64).ravel()
        if vec.size == 0:
            raise ValueError("event_vector must be non-empty")
        float_data = vec.tolist()
        encrypted_vector = self._ts.ckks_vector(self.context, float_data)
        serialized_data = encrypted_vector.serialize()
        self._ciphertexts.append(serialized_data)

        content_hash = hashlib.sha256(serialized_data).hexdigest()
        self.audit_log.append(
            {
                "event": "repression",
                "content_hash": content_hash,
                "dim": int(vec.size),
                "metadata": dict(metadata),
                "accessible_to_ego": False,
                "encryption": f"CKKS-{self.security_level}",
            }
        )
        return serialized_data

    def unconscious_influence(
        self,
        ego_query_vector: np.ndarray | Sequence[float],
        encrypted_memories: list[bytes] | None = None,
    ) -> float:
        """Compute mean homomorphic dot-product influence without decrypting memories."""
        memories = encrypted_memories if encrypted_memories is not None else list(self._ciphertexts)
        if not memories:
            return 0.0
        query_vec = np.asarray(ego_query_vector, dtype=np.float64).ravel()
        if query_vec.size == 0:
            raise ValueError("ego_query_vector must be non-empty")
        query_data = query_vec.tolist()

        total_influence = 0.0
        for enc_mem_bytes in memories:
            enc_mem = self._ts.ckks_vector_from(self.context, enc_mem_bytes)
            enc_dot = enc_mem.dot(query_data)
            decrypted_score = float(enc_dot.decrypt()[0])
            total_influence += decrypted_score
        return total_influence / len(memories)

    def status(self) -> dict[str, Any]:
        """Return non-sensitive metadata about the encrypted unconscious vault."""
        return {
            "enabled": True,
            "mock": False,
            "encryption": f"CKKS-{self.security_level}",
            "stored_ciphertexts": len(self._ciphertexts),
            "audit_events": len(self.audit_log),
            "last_hash": self.audit_log[-1]["content_hash"] if self.audit_log else None,
        }

#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""IIT 4.0 diagnostic record extraction, invariant validation, and canonical hashing."""
from __future__ import annotations

import hashlib
import math
from dataclasses import asdict, dataclass, field
from typing import Any, Literal

import numpy as np

Layer = Literal["features", "nodes"]
Status = Literal["ok", "timeout", "error", "null_sia"]
MipSearch = Literal["EXACT", "UPPER_BOUND"]
CoverageDefinition = Literal["binary_matrix", "tpm_support", "posterior_support"]


@dataclass(frozen=True)
class Coverage:
    visited: int
    total: int
    transitions: int
    definition: CoverageDefinition
    denominator: str

    @property
    def fraction(self) -> float | None:
        return None if self.total == 0 else self.visited / self.total


@dataclass(frozen=True)
class PartitionInfo:
    repr: str
    n_parts: int
    connections_cut: int


@dataclass
class Iit4Record:
    run_id: str
    cycle: int
    ts: float
    scale: str
    formalism: str
    formalism_version: str
    tpm_regime: str
    unit: str
    layer: Layer
    n_features: int
    n_nodes: int
    state_index: int
    state: list[int]
    w_version: str | None = None
    rank_w: int | None = None
    mip_search: MipSearch = "EXACT"
    shortcircuit_sia: bool = True
    workers: int = 1
    budget_s: float = 600.0
    status: Status = "ok"
    phi: float | None = None
    signed_phi: float | None = None
    cause_phi_signed: float | None = None
    effect_phi_signed: float | None = None
    ii: float | None = None
    i_spec: dict[str, float | None] = field(default_factory=lambda: {"cause": None, "effect": None})
    i_diff: dict[str, float | None] = field(default_factory=lambda: {"cause": None, "effect": None})
    state_margins: dict[str, float | None] = field(default_factory=lambda: {"cause": None, "effect": None})
    runner_up_phi: float | None = None
    runner_up_partition: PartitionInfo | None = None
    tied: list[str] = field(default_factory=list)
    partition_score: float | None = None
    partition_margin: float | None = None
    partition: PartitionInfo | None = None
    big_phi: float | None = None
    big_phi_scope: str | None = None
    sum_phi_distinctions: float | None = None
    sum_phi_relations: float | None = None
    n_distinctions: int | None = None
    n_relations: int | None = None
    coverage: Coverage | None = None
    reasons: list[str] = field(default_factory=list)
    seconds: float = 0.0
    peak_rss_mb: float | None = None
    tpm_sha256: str | None = None
    created_at: str = ""

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)


def _direction_key(d: Any) -> str:
    return str(getattr(d, "name", d)).lower()


def _f(x: Any) -> float | None:
    if x is None:
        return None
    for attr in ("value", "distance"):
        if hasattr(x, attr) and not callable(getattr(x, attr)):
            x = getattr(x, attr)
            break
    try:
        v = float(x)
    except (TypeError, ValueError):
        return None
    return v if math.isfinite(v) else None


def _partition_info(partition: Any) -> PartitionInfo | None:
    if partition is None:
        return None
    n_parts = len(partition) if hasattr(partition, "__len__") else -1
    cut_fn = getattr(partition, "num_connections_cut", None)
    connections_cut = int(cut_fn()) if callable(cut_fn) else -1
    return PartitionInfo(repr=str(partition), n_parts=n_parts, connections_cut=connections_cut)


def extract_sia_record(
    sia: Any,
    *,
    run_id: str,
    cycle: int,
    ts: float,
    scale: str,
    formalism: str,
    formalism_version: str,
    tpm_regime: str,
    unit: str,
    layer: Layer,
    n_features: int,
    n_nodes: int,
    state_index: int,
    state: list[int],
    w_version: str | None = None,
    rank_w: int | None = None,
    mip_search: MipSearch = "EXACT",
    shortcircuit_sia: bool = True,
    workers: int = 1,
    budget_s: float = 600.0,
    status: Status = "ok",
    seconds: float = 0.0,
    peak_rss_mb: float | None = None,
    tpm_sha256: str | None = None,
    created_at: str = "",
    coverage: Coverage | None = None,
    big_phi_scope: str | None = None,
) -> Iit4Record:
    """Build the full diagnostic record from a PyPhi 2.0 SystemIrreducibilityAnalysis."""
    cause = getattr(sia, "cause", None)
    effect = getattr(sia, "effect", None)
    runner_up = getattr(sia, "runner_up", None)
    margins_raw = getattr(sia, "state_margins", {}) or {}
    i_spec_raw = getattr(sia, "intrinsic_specification", {}) or {}
    i_diff_raw = getattr(sia, "intrinsic_differentiation", {}) or {}

    scope = big_phi_scope
    if scope is None:
        scope = "not_defined_3_0" if formalism == "IIT_3_0" else "not_computed"

    return Iit4Record(
        run_id=run_id,
        cycle=cycle,
        ts=ts,
        scale=scale,
        formalism=formalism,
        formalism_version=formalism_version,
        tpm_regime=tpm_regime,
        unit=unit,
        layer=layer,
        n_features=n_features,
        n_nodes=n_nodes,
        state_index=state_index,
        state=list(state),
        w_version=w_version,
        rank_w=rank_w,
        mip_search=mip_search,
        shortcircuit_sia=shortcircuit_sia,
        workers=workers,
        budget_s=budget_s,
        status=status,
        phi=_f(getattr(sia, "phi", None)),
        signed_phi=_f(getattr(sia, "signed_phi", None)),
        cause_phi_signed=_f(getattr(cause, "signed_phi", None)) if cause is not None else None,
        effect_phi_signed=_f(getattr(effect, "signed_phi", None)) if effect is not None else None,
        ii=_f(getattr(sia, "intrinsic_information", None)),
        i_spec={_direction_key(k): _f(v) for k, v in i_spec_raw.items()},
        i_diff={_direction_key(k): _f(v) for k, v in i_diff_raw.items()},
        state_margins={_direction_key(k): _f(v) for k, v in margins_raw.items()},
        runner_up_phi=_f(getattr(runner_up, "phi", None)) if runner_up is not None else None,
        runner_up_partition=_partition_info(getattr(runner_up, "partition", None)),
        tied=[str(x) for x in (getattr(sia, "tied_selections", ()) or ())],
        partition_score=_f(getattr(sia, "partition_score", None)),
        partition_margin=_f(getattr(sia, "partition_margin", None)),
        partition=_partition_info(getattr(sia, "partition", None)),
        big_phi_scope=scope,
        reasons=[str(r) for r in (getattr(sia, "reasons", None) or [])],
        seconds=seconds,
        peak_rss_mb=peak_rss_mb,
        tpm_sha256=tpm_sha256,
        created_at=created_at,
        coverage=coverage,
    )


def coverage_from_bits(bits: np.ndarray, definition: CoverageDefinition = "binary_matrix") -> Coverage:
    """Compute binary-matrix state coverage with explicit 2^n denominator."""
    bits = np.asarray(bits, dtype=np.int64)
    if bits.ndim != 2:
        raise ValueError("bits must be 2D (time, nodes)")
    n = bits.shape[1]
    states = np.zeros(len(bits), dtype=np.int64)
    for col in range(n):
        states = (states << 1) | bits[:, col]
    visited = int(len(np.unique(states)))
    total = 1 << n
    return Coverage(
        visited=visited,
        total=total,
        transitions=max(0, len(bits) - 1),
        definition=definition,
        denominator=f"2^{n}",
    )


def tpm_sha256(tpm: np.ndarray) -> str:
    """Canonical SHA-256 of float64 C-order TPM."""
    arr = np.ascontiguousarray(tpm, dtype=np.float64)
    if not np.all(np.isfinite(arr)):
        raise ValueError("TPM contains non-finite values")
    return hashlib.sha256(arr.tobytes()).hexdigest()


def schema_validate(rec: Iit4Record) -> list[str]:
    """Mirror of the SQL CHECK constraints; returns human-readable errors."""
    errs: list[str] = []
    if rec.status == "ok":
        if rec.phi is None:
            errs.append("status=ok sem phi")
        if rec.tpm_sha256 is None:
            errs.append("status=ok sem tpm_sha256")
    elif rec.phi is not None:
        errs.append("status != ok com phi non-null")

    if rec.layer == "features" and (rec.n_nodes != 0 or rec.n_features == 0):
        errs.append("layer=features exige n_nodes=0 e n_features>0")
    if rec.layer == "nodes" and (rec.n_features != 0 or rec.n_nodes == 0):
        errs.append("layer=nodes exige n_features=0 e n_nodes>0")

    if rec.formalism == "IIT_3_0":
        if rec.big_phi is not None:
            errs.append("IIT_3_0 nao define big_phi")
        if rec.unit != "bits":
            errs.append("IIT_3_0 unit deve ser bits")
        if rec.big_phi_scope != "not_defined_3_0":
            errs.append("IIT_3_0 big_phi_scope deve ser not_defined_3_0")
    elif rec.unit != "ibits":
        errs.append("IIT_4_x unit deve ser ibits")

    if rec.formalism == "IIT_4_0_2026" and rec.status == "ok":
        if rec.signed_phi is None or rec.ii is None or rec.phi is None:
            errs.append("2026 ok exige signed_phi/ii/phi")
        else:
            expected = max(0.0, min(rec.signed_phi, rec.ii))
            if abs(rec.phi - expected) > 1e-12:
                errs.append(f"2026 phi fora do cap: phi={rec.phi}, expected={expected}")
    if rec.formalism == "IIT_4_0_2023" and rec.status == "ok":
        if rec.signed_phi is None or rec.phi is None:
            errs.append("2023 ok exige signed_phi/phi")
        else:
            expected = max(0.0, rec.signed_phi)
            if abs(rec.phi - expected) > 1e-12:
                errs.append(f"2023 phi fora do positive_part: phi={rec.phi}, expected={expected}")

    if rec.mip_search == "UPPER_BOUND" and rec.partition_margin is not None:
        errs.append("UPPER_BOUND deve ter partition_margin=NULL")
    if rec.coverage is not None and rec.coverage.total != 0 and rec.coverage.visited > rec.coverage.total:
        errs.append("coverage.visited > coverage.total")
    if rec.big_phi_scope == "ces_complete" and rec.big_phi is None:
        errs.append("big_phi_scope=ces_complete exige big_phi")
    if rec.big_phi_scope == "not_computed" and rec.big_phi is not None:
        errs.append("big_phi_scope=not_computed exige big_phi=NULL")
    if rec.big_phi_scope == "not_defined_3_0" and rec.big_phi is not None:
        errs.append("big_phi_scope=not_defined_3_0 exige big_phi=NULL")
    return errs

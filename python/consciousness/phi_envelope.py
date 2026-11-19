"""
phi_envelope.py — Canonical Measurement Envelope, Unit Discipline, and
Materiality-Driven Multi-Channel Fusion for OmniMind Metrics.
=========================================================================

Layer 1 Foundation Contract (2026-11-15 Refactoring):
1. Explicit units (`MetricUnit`): no numeric value crosses module boundaries
   without declaring what it measures (`nats`, `bits_per_s`, `ratio_0_1`,
   `log10_sovereign_index`, `sovereign_control_units`, `celsius_body_mean`,
   `celsius_core_peak_ina`, etc.).
2. Prohibition of unit inference by magnitude: code MUST NOT guess whether a
   number is `nats` vs `ratio_0_1` by inspecting `if 0 <= x <= 1`.
3. Prohibition of silent sentinel fabrication: absent, skipped, or stalled
   signals return `PhiMeasurement.absent(...)` (`value=None`), never `0.001`
   or `51632.0`.
4. Materiality-driven weighting (`MaterialScaleTracker.fuse`): combines
   heterogeneous channels WITHOUT hardcoded magic weights (`0.70/0.15/0.15`,
   `0.20/0.40/0.40`) or arbitrary divisors (`6.0`, `100.0`). Weights and
   unbounded dynamic scales emerge endogenously from real observed channel
   dispersion (MAD/std), boundary saturation state, and non-default presence,
   falling back to symmetric MaxEnt uniform weights (1/K) on cold start.
"""

from __future__ import annotations

import math
import statistics
import time
from collections import deque
from dataclasses import dataclass, field
from enum import Enum
from typing import Any, Deque, Dict, Iterable, Mapping, Optional, Sequence, Tuple


class UnitConversionError(ValueError):
    """Raised when attempting an invalid or ambiguous unit conversion."""


class MetricUnit(str, Enum):
    """Canonical physical, information-theoretic, and control measurement units."""

    NATS = "nats"
    BITS = "bits"
    IBITS = "ibits"
    BITS_PER_S = "bits_per_s"
    RATIO_0_1 = "ratio_0_1"
    LOG10_SOVEREIGN_INDEX = "log10_sovereign_index"
    SOVEREIGN_CONTROL_UNITS = "sovereign_control_units"
    COMPOSITE_DIMENSIONLESS = "composite_dimensionless"
    CELSIUS_BODY_MEAN = "celsius_body_mean"
    CELSIUS_CORE_PEAK_INA = "celsius_core_peak_ina"
    KELVIN = "kelvin"
    JOULES = "joules"
    WATTS = "watts"
    HERTZ = "hertz"
    FLAG_0_100 = "flag_0_100"
    COUNT = "count"


class MeasurementStatus(str, Enum):
    """Lifecycle status of a single metric observation."""

    MEASURED = "measured"
    BOUNDED = "bounded"
    ABSENT = "absent"
    STALE = "stale"
    DEFAULTED = "defaulted"
    SKIPPED = "skipped"


_NON_NEGATIVE_UNITS = frozenset(
    {
        MetricUnit.NATS,
        MetricUnit.BITS,
        MetricUnit.IBITS,
        MetricUnit.BITS_PER_S,
        MetricUnit.SOVEREIGN_CONTROL_UNITS,
        MetricUnit.KELVIN,
        MetricUnit.JOULES,
        MetricUnit.WATTS,
        MetricUnit.HERTZ,
        MetricUnit.COUNT,
    }
)


def _validate_domain(metric_id: str, value: Optional[float], unit: MetricUnit, status: MeasurementStatus) -> Optional[float]:
    if value is None:
        if status == MeasurementStatus.MEASURED:
            raise ValueError(f"{metric_id}: value=None cannot carry status='measured'")
        return None
    numeric = float(value)
    if not math.isfinite(numeric):
        raise ValueError(f"{metric_id}: non-finite value {value!r} is forbidden; use PhiMeasurement.absent()")
    if unit == MetricUnit.RATIO_0_1 and not (0.0 <= numeric <= 1.0):
        raise ValueError(f"{metric_id}: unit='ratio_0_1' requires 0.0 <= value <= 1.0, got {numeric}")
    if unit == MetricUnit.FLAG_0_100 and not (0.0 <= numeric <= 100.0):
        raise ValueError(f"{metric_id}: unit='flag_0_100' requires 0.0 <= value <= 100.0, got {numeric}")
    if unit in _NON_NEGATIVE_UNITS and numeric < 0.0:
        raise ValueError(f"{metric_id}: unit={unit.value!r} requires value >= 0.0, got {numeric}")
    return numeric


@dataclass(frozen=True)
class PhiMeasurement:
    """Immutable, self-describing metric measurement envelope."""

    metric_id: str
    value: Optional[float]
    unit: MetricUnit
    producer: str
    source_generation: Optional[str] = None
    cycle: Optional[int] = None
    timestamp_epoch: float = field(default_factory=time.time)
    status: MeasurementStatus = MeasurementStatus.MEASURED
    status_reason: Optional[str] = None
    ceiling_hit: bool = False
    floor_hit: bool = False
    defaulted: bool = False
    metadata: Dict[str, Any] = field(default_factory=dict)

    def __post_init__(self) -> None:
        unit_coerced = self.unit if isinstance(self.unit, MetricUnit) else MetricUnit(str(self.unit))
        status_coerced = (
            self.status if isinstance(self.status, MeasurementStatus) else MeasurementStatus(str(self.status))
        )
        object.__setattr__(self, "unit", unit_coerced)
        object.__setattr__(self, "status", status_coerced)
        validated = _validate_domain(self.metric_id, self.value, unit_coerced, status_coerced)
        object.__setattr__(self, "value", validated)
        if not self.producer or not isinstance(self.producer, str):
            raise ValueError(f"{self.metric_id}: non-empty producer string is required")

    @classmethod
    def absent(
        cls,
        *,
        metric_id: str,
        unit: MetricUnit,
        producer: str,
        reason: str,
        status: MeasurementStatus = MeasurementStatus.ABSENT,
        source_generation: Optional[str] = None,
        cycle: Optional[int] = None,
        metadata: Optional[Mapping[str, Any]] = None,
    ) -> "PhiMeasurement":
        """Construct an explicit null/absent envelope without fabricating sentinels."""
        if status == MeasurementStatus.MEASURED:
            status = MeasurementStatus.ABSENT
        return cls(
            metric_id=metric_id,
            value=None,
            unit=unit,
            producer=producer,
            source_generation=source_generation,
            cycle=cycle,
            status=status,
            status_reason=reason,
            metadata=dict(metadata or {}),
        )

    @property
    def is_usable(self) -> bool:
        """True when measurement carries a real (non-absent, non-defaulted) numeric signal."""
        return (
            self.value is not None
            and not self.defaulted
            and self.status in (MeasurementStatus.MEASURED, MeasurementStatus.BOUNDED)
        )

    def to_dict(self) -> Dict[str, Any]:
        """Serialize to JSON-compatible dictionary."""
        return {
            "metric_id": self.metric_id,
            "value": self.value,
            "unit": self.unit.value,
            "producer": self.producer,
            "source_generation": self.source_generation,
            "cycle": self.cycle,
            "timestamp_epoch": self.timestamp_epoch,
            "status": self.status.value,
            "status_reason": self.status_reason,
            "ceiling_hit": self.ceiling_hit,
            "floor_hit": self.floor_hit,
            "defaulted": self.defaulted,
            "metadata": dict(self.metadata),
        }

    @classmethod
    def from_dict(cls, payload: Mapping[str, Any]) -> "PhiMeasurement":
        """Deserialize strictly from a dictionary representation."""
        return cls(
            metric_id=str(payload["metric_id"]),
            value=payload.get("value"),
            unit=MetricUnit(str(payload["unit"])),
            producer=str(payload["producer"]),
            source_generation=payload.get("source_generation"),
            cycle=payload.get("cycle"),
            timestamp_epoch=float(payload.get("timestamp_epoch", time.time())),
            status=MeasurementStatus(str(payload.get("status", MeasurementStatus.MEASURED.value))),
            status_reason=payload.get("status_reason"),
            ceiling_hit=bool(payload.get("ceiling_hit", False)),
            floor_hit=bool(payload.get("floor_hit", False)),
            defaulted=bool(payload.get("defaulted", False)),
            metadata=dict(payload.get("metadata") or {}),
        )


_LN2 = math.log(2.0)


def convert_phi_unit(
    measurement: PhiMeasurement,
    target_unit: MetricUnit,
    *,
    scale_bound: Optional[float] = None,
) -> PhiMeasurement:
    """Convert purely by declared `measurement.unit` — never by numeric magnitude."""
    if measurement.unit == target_unit:
        return measurement
    if measurement.value is None:
        return PhiMeasurement.absent(
            metric_id=measurement.metric_id,
            unit=target_unit,
            producer=measurement.producer,
            reason=measurement.status_reason or "absent_before_conversion",
            status=measurement.status,
            source_generation=measurement.source_generation,
            cycle=measurement.cycle,
            metadata={**measurement.metadata, "converted_from": measurement.unit.value},
        )

    v = measurement.value
    src = measurement.unit
    converted: Optional[float] = None

    if src == MetricUnit.NATS and target_unit == MetricUnit.BITS:
        converted = v / _LN2
    elif src == MetricUnit.BITS and target_unit == MetricUnit.NATS:
        converted = v * _LN2
    elif src == MetricUnit.NATS and target_unit == MetricUnit.RATIO_0_1:
        if scale_bound is None or scale_bound <= 0.0:
            raise UnitConversionError(
                "Converting nats -> ratio_0_1 requires an explicit positive scale_bound"
            )
        converted = max(0.0, min(1.0, v / scale_bound))
    elif src == MetricUnit.RATIO_0_1 and target_unit == MetricUnit.NATS:
        if scale_bound is None or scale_bound <= 0.0:
            raise UnitConversionError(
                "Converting ratio_0_1 -> nats requires an explicit positive scale_bound"
            )
        converted = v * scale_bound
    elif src in (MetricUnit.CELSIUS_BODY_MEAN, MetricUnit.CELSIUS_CORE_PEAK_INA) and target_unit == MetricUnit.KELVIN:
        converted = v + 273.15
    else:
        raise UnitConversionError(
            f"Unsupported or ontologically distinct unit conversion: {src.value} -> {target_unit.value}"
        )

    return PhiMeasurement(
        metric_id=measurement.metric_id,
        value=converted,
        unit=target_unit,
        producer=measurement.producer,
        source_generation=measurement.source_generation,
        cycle=measurement.cycle,
        timestamp_epoch=measurement.timestamp_epoch,
        status=measurement.status,
        status_reason=measurement.status_reason,
        ceiling_hit=measurement.ceiling_hit,
        floor_hit=measurement.floor_hit,
        defaulted=measurement.defaulted,
        metadata={**measurement.metadata, "converted_from": src.value},
    )


def validate_external_phi_source(
    *,
    payload_producer: Optional[str],
    payload_generation: Optional[str],
    consumer_id: str,
    last_seen_generation: Optional[str] = None,
) -> Tuple[bool, str]:
    """
    Break L1/L2 self-reingestion loops: reject payloads produced by the consumer
    itself or missing/repeated generation tags.
    """
    if not payload_producer:
        return False, "missing_producer_identity"
    if payload_producer == consumer_id:
        return False, "rejected_self_producer"
    if not payload_generation:
        return False, "missing_source_generation"
    if last_seen_generation is not None and payload_generation == last_seen_generation:
        return False, "stale_repeated_generation"
    return True, "accepted_external_generation"


@dataclass(frozen=True)
class ChannelObservation:
    """Single declared input channel for materiality-driven fusion."""

    name: str
    raw_value: Optional[float]
    unit: MetricUnit
    status: MeasurementStatus = MeasurementStatus.MEASURED
    defaulted: bool = False
    domain_min: float = 0.0
    domain_max: Optional[float] = None
    scale_transform: str = "linear"  # "linear" or "log10"
    ceiling_hit: bool = False
    floor_hit: bool = False
    freshness_s: Optional[float] = None
    cadence_s: Optional[float] = None


@dataclass(frozen=True)
class MaterialFusionResult:
    """Output of materiality-driven fusion with full live weight transparency."""

    value: Optional[float]
    unit: MetricUnit
    weights: Dict[str, float]
    normalized_channels: Dict[str, float]
    active_channels: Tuple[str, ...]
    excluded_channels: Dict[str, str]
    status: MeasurementStatus
    status_reason: Optional[str]
    materiality_method: str

    def to_dict(self) -> Dict[str, Any]:
        return {
            "value": self.value,
            "unit": self.unit.value,
            "weights": dict(self.weights),
            "normalized_channels": dict(self.normalized_channels),
            "active_channels": list(self.active_channels),
            "excluded_channels": dict(self.excluded_channels),
            "status": self.status.value,
            "status_reason": self.status_reason,
            "materiality_method": self.materiality_method,
        }


class MaterialScaleTracker:
    """
    Maintains real empirical channel histories and computes:
    1. Dimensionless [0, 1] normalization from each channel's declared domain
       ceiling (e.g., `log10(1 + PHI_NATS_ABSOLUTE_CEILING)`) or observed
       empirical upper fence when no analytical ceiling exists — ZERO magic
       divisors such as `/6.0` or `/100.0`.
    2. Endogenous weights derived from each channel's actual dynamic activity
       (rolling dispersion vs saturation pinning and freshness), falling back to
       symmetric MaxEnt `1/K` weighting before variance accumulates — ZERO
       arbitrary hardcoded weights (`0.70/0.15/0.15`, `0.20/0.40/0.40`).
    """

    def __init__(self, window_size: int = 128) -> None:
        if window_size < 4:
            raise ValueError("window_size must be >= 4")
        self.window_size = window_size
        self._histories: Dict[str, Deque[float]] = {}
        self._saturation_hits: Dict[str, Deque[int]] = {}

    def _buffer(self, name: str) -> Deque[float]:
        buf = self._histories.get(name)
        if buf is None:
            buf = deque(maxlen=self.window_size)
            self._histories[name] = buf
        return buf

    def _sat_buffer(self, name: str) -> Deque[int]:
        buf = self._saturation_hits.get(name)
        if buf is None:
            buf = deque(maxlen=self.window_size)
            self._saturation_hits[name] = buf
        return buf

    def normalize_channel(self, obs: ChannelObservation) -> float:
        """Map an active observation onto [0, 1] using material bounds only."""
        assert obs.raw_value is not None
        val = float(obs.raw_value)
        buf = self._buffer(obs.name)
        sat_buf = self._sat_buffer(obs.name)
        buf.append(val)
        sat_buf.append(1 if (obs.ceiling_hit or obs.floor_hit) else 0)

        if obs.unit == MetricUnit.RATIO_0_1:
            return max(0.0, min(1.0, val))

        shifted = max(0.0, val - obs.domain_min)

        if obs.domain_max is not None and obs.domain_max > obs.domain_min:
            span = obs.domain_max - obs.domain_min
            if obs.scale_transform == "log10":
                denom = math.log10(1.0 + span)
                return max(0.0, min(1.0, math.log10(1.0 + shifted) / denom)) if denom > 0.0 else 0.0
            return max(0.0, min(1.0, shifted / span))

        # No analytical ceiling declared: normalize against live observed empirical range.
        observed_shifted = [max(0.0, x - obs.domain_min) for x in buf]
        upper = max(observed_shifted) if observed_shifted else shifted
        if upper <= 0.0:
            return 0.0
        if obs.scale_transform == "log10":
            denom = math.log10(1.0 + upper)
            return max(0.0, min(1.0, math.log10(1.0 + shifted) / denom)) if denom > 0.0 else 0.0
        return max(0.0, min(1.0, shifted / upper))

    def _channel_activity_score(self, obs: ChannelObservation) -> float:
        """Compute endogenous materiality weight factor from real observed dispersion."""
        buf = self._histories.get(obs.name)
        sat_buf = self._saturation_hits.get(obs.name)
        if not buf or len(buf) < 2:
            # Cold-start symmetry: equal prior across real channels
            activity = 1.0
        else:
            vals = list(buf)
            med = statistics.median(vals)
            abs_devs = [abs(x - med) for x in vals]
            mad = statistics.median(abs_devs)
            span = max(vals) - min(vals)
            if span <= 1e-12:
                # Stuck/frozen signal gets minimal residual presence unless all are constant
                activity = 0.0
            else:
                # Normalized dynamic richness in (0, 1] bounded via MAD + range spread
                spread_scale = max(abs(med), span, 1e-9)
                normalized_disp = (mad if mad > 0.0 else span * 0.5) / spread_scale
                activity = min(1.0, max(1e-3, normalized_disp))

        # Taper influence if channel is chronically saturated at clamp boundaries
        if sat_buf:
            sat_ratio = sum(sat_buf) / len(sat_buf)
            anti_sat = max(0.05, 1.0 - 0.8 * sat_ratio)
        else:
            anti_sat = 1.0

        # Freshness attenuation relative to the channel's own cadence when declared
        if obs.freshness_s is not None and obs.cadence_s is not None and obs.cadence_s > 0.0:
            age_ratio = max(0.0, obs.freshness_s) / obs.cadence_s
            freshness = math.exp(-max(0.0, age_ratio - 1.0)) if age_ratio > 1.0 else 1.0
        else:
            freshness = 1.0

        return activity * anti_sat * freshness

    def fuse(self, observations: Sequence[ChannelObservation]) -> MaterialFusionResult:
        """Fuse active channels strictly by endogenous materiality."""
        excluded: Dict[str, str] = {}
        active_obs: list[ChannelObservation] = []
        norm_values: Dict[str, float] = {}

        for obs in observations:
            if obs.raw_value is None:
                excluded[obs.name] = f"absent:{obs.status.value}"
                continue
            if not math.isfinite(float(obs.raw_value)):
                excluded[obs.name] = "non_finite"
                continue
            if obs.defaulted or obs.status in (MeasurementStatus.ABSENT, MeasurementStatus.DEFAULTED, MeasurementStatus.SKIPPED):
                excluded[obs.name] = f"ineligible:{obs.status.value}"
                continue
            norm_values[obs.name] = self.normalize_channel(obs)
            active_obs.append(obs)

        if not active_obs:
            return MaterialFusionResult(
                value=None,
                unit=MetricUnit.RATIO_0_1,
                weights={},
                normalized_channels={},
                active_channels=(),
                excluded_channels=excluded,
                status=MeasurementStatus.ABSENT,
                status_reason="all_channels_absent_or_defaulted",
                materiality_method="endogenous_mad_dispersion_anti_saturation",
            )

        raw_scores = {obs.name: self._channel_activity_score(obs) for obs in active_obs}
        total_score = sum(raw_scores.values())
        if total_score <= 0.0:
            # All active channels are either cold-start or simultaneously constant: symmetric MaxEnt 1/K
            n_active = float(len(active_obs))
            weights = {obs.name: 1.0 / n_active for obs in active_obs}
            method = "symmetric_maxent_uniform_cold_or_flat"
        else:
            weights = {name: score / total_score for name, score in raw_scores.items()}
            method = "endogenous_mad_dispersion_anti_saturation"

        fused = sum(weights[obs.name] * norm_values[obs.name] for obs in active_obs)
        fused = max(0.0, min(1.0, fused))

        any_bounded = any(obs.status == MeasurementStatus.BOUNDED or obs.ceiling_hit for obs in active_obs)
        return MaterialFusionResult(
            value=fused,
            unit=MetricUnit.RATIO_0_1,
            weights=weights,
            normalized_channels=norm_values,
            active_channels=tuple(obs.name for obs in active_obs),
            excluded_channels=excluded,
            status=MeasurementStatus.BOUNDED if any_bounded else MeasurementStatus.MEASURED,
            status_reason="bounded_channel_present" if any_bounded else None,
            materiality_method=method,
        )


@dataclass(frozen=True)
class CalibrationReport:
    """Deterministic probability/confidence calibration assessment (ECE + Temperature Scaling)."""

    ece: float
    brier_score: float
    max_calibration_error: float
    n_samples: int
    n_bins: int
    temperature: float
    threshold: float
    passed: bool


def _validate_prob_outcome_pairs(
    confidences: Sequence[float],
    outcomes: Sequence[float],
) -> Tuple[Tuple[float, ...], Tuple[float, ...]]:
    if len(confidences) != len(outcomes):
        raise ValueError(
            f"Length mismatch: confidences={len(confidences)} != outcomes={len(outcomes)}"
        )
    if not confidences:
        raise ValueError("Calibration requires at least one confidence/outcome pair")
    probs = tuple(max(1e-7, min(1.0 - 1e-7, float(p))) for p in confidences)
    ys = tuple(1.0 if float(y) >= 0.5 else 0.0 for y in outcomes)
    return probs, ys


def compute_expected_calibration_error(
    confidences: Sequence[float],
    outcomes: Sequence[float],
    *,
    n_bins: int = 10,
) -> float:
    """Compute Expected Calibration Error (ECE) over equal-width confidence bins in [0, 1]."""
    if n_bins <= 0:
        raise ValueError(f"n_bins must be positive, got {n_bins}")
    probs, ys = _validate_prob_outcome_pairs(confidences, outcomes)
    n = len(probs)
    ece = 0.0
    for b in range(n_bins):
        lo = b / n_bins
        hi = (b + 1) / n_bins
        if b == n_bins - 1:
            indices = [i for i, p in enumerate(probs) if lo <= p <= hi]
        else:
            indices = [i for i, p in enumerate(probs) if lo <= p < hi]
        if not indices:
            continue
        avg_conf = sum(probs[i] for i in indices) / len(indices)
        avg_acc = sum(ys[i] for i in indices) / len(indices)
        ece += (len(indices) / n) * abs(avg_acc - avg_conf)
    return float(ece)


def _sigmoid(x: float) -> float:
    if x >= 0.0:
        z = math.exp(-x)
        return 1.0 / (1.0 + z)
    z = math.exp(x)
    return z / (1.0 + z)


def calibrate_temperature_scaling(
    logits_or_probs: Sequence[float],
    outcomes: Sequence[float],
    *,
    are_logits: bool = True,
    t_min: float = 0.1,
    t_max: float = 10.0,
) -> Tuple[float, Tuple[float, ...]]:
    """
    Fit scalar temperature T > 0 minimizing negative log-likelihood on calibration pairs
    using coarse log-grid + golden-section search (dependency-free).
    """
    if len(logits_or_probs) != len(outcomes) or not logits_or_probs:
        raise ValueError("Non-empty equal-length logits_or_probs and outcomes required")
    ys = tuple(1.0 if float(y) >= 0.5 else 0.0 for y in outcomes)
    if are_logits:
        logits = tuple(float(v) for v in logits_or_probs)
    else:
        logits = tuple(
            math.log(max(1e-7, min(1.0 - 1e-7, float(v))) / (1.0 - max(1e-7, min(1.0 - 1e-7, float(v)))))
            for v in logits_or_probs
        )

    def nll(temp: float) -> float:
        total = 0.0
        inv_t = 1.0 / max(1e-4, temp)
        for z, y in zip(logits, ys):
            p = max(1e-9, min(1.0 - 1e-9, _sigmoid(z * inv_t)))
            total -= y * math.log(p) + (1.0 - y) * math.log(1.0 - p)
        return total / len(logits)

    # Coarse log-spaced scan
    grid_n = 48
    log_lo, log_hi = math.log(t_min), math.log(t_max)
    best_idx = 0
    best_loss = float("inf")
    grid = [math.exp(log_lo + (log_hi - log_lo) * i / (grid_n - 1)) for i in range(grid_n)]
    for idx, t in enumerate(grid):
        loss = nll(t)
        if loss < best_loss:
            best_loss = loss
            best_idx = idx

    # Golden-section refinement around best grid bracket
    lo = grid[max(0, best_idx - 1)]
    hi = grid[min(grid_n - 1, best_idx + 1)]
    phi_inv = (math.sqrt(5.0) - 1.0) / 2.0
    c = hi - phi_inv * (hi - lo)
    d = lo + phi_inv * (hi - lo)
    fc, fd = nll(c), nll(d)
    for _ in range(30):
        if fc < fd:
            hi, d, fd = d, c, fc
            c = hi - phi_inv * (hi - lo)
            fc = nll(c)
        else:
            lo, c, fc = c, d, fd
            d = lo + phi_inv * (hi - lo)
            fd = nll(d)
    best_t = 0.5 * (lo + hi)
    scaled_probs = tuple(_sigmoid(z / best_t) for z in logits)
    return float(best_t), scaled_probs


def validate_calibration_gate(
    confidences: Sequence[float],
    outcomes: Sequence[float],
    *,
    ece_threshold: float = 0.05,
    n_bins: int = 10,
    apply_temperature_scaling: bool = False,
    are_logits: bool = False,
) -> CalibrationReport:
    """Validate empirical confidence calibration against the strict ECE < 0.05 gate."""
    temperature = 1.0
    if apply_temperature_scaling:
        temperature, eval_probs = calibrate_temperature_scaling(
            confidences, outcomes, are_logits=are_logits
        )
        probs, ys = _validate_prob_outcome_pairs(eval_probs, outcomes)
    elif are_logits:
        probs, ys = _validate_prob_outcome_pairs(
            tuple(_sigmoid(float(z)) for z in confidences), outcomes
        )
    else:
        probs, ys = _validate_prob_outcome_pairs(confidences, outcomes)

    ece = compute_expected_calibration_error(probs, ys, n_bins=n_bins)
    brier = sum((p - y) ** 2 for p, y in zip(probs, ys)) / len(probs)
    max_ce = 0.0
    for b in range(n_bins):
        lo = b / n_bins
        hi = (b + 1) / n_bins
        indices = [
            i for i, p in enumerate(probs)
            if (lo <= p <= hi if b == n_bins - 1 else lo <= p < hi)
        ]
        if indices:
            avg_conf = sum(probs[i] for i in indices) / len(indices)
            avg_acc = sum(ys[i] for i in indices) / len(indices)
            max_ce = max(max_ce, abs(avg_acc - avg_conf))

    return CalibrationReport(
        ece=float(ece),
        brier_score=float(brier),
        max_calibration_error=float(max_ce),
        n_samples=len(probs),
        n_bins=n_bins,
        temperature=float(temperature),
        threshold=float(ece_threshold),
        passed=bool(ece < ece_threshold),
    )


__all__ = [
    "CalibrationReport",
    "ChannelObservation",
    "MaterialFusionResult",
    "MaterialScaleTracker",
    "MeasurementStatus",
    "MetricUnit",
    "PhiMeasurement",
    "UnitConversionError",
    "calibrate_temperature_scaling",
    "compute_expected_calibration_error",
    "convert_phi_unit",
    "validate_calibration_gate",
    "validate_external_phi_source",
]

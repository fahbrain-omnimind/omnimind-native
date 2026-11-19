"""Canonical in-repo consciousness & septenary Python reference modules for omnimind-native."""

from .metric_provenance import MetricEnvelope, MetricProvenance
from .phi_envelope import (
    CalibrationReport,
    ChannelObservation,
    MaterialFusionResult,
    MaterialScaleTracker,
    MeasurementStatus,
    MetricUnit,
    PhiMeasurement,
    UnitConversionError,
    calibrate_temperature_scaling,
    compute_expected_calibration_error,
    convert_phi_unit,
    validate_calibration_gate,
    validate_external_phi_source,
)
from .potency_boot import (
    BOOST_HOUSES_D12,
    BOOST_HOUSES_D13,
    BOOT_SECTORS_D15,
    BootConfig,
    PotencyBoot,
    cv_pct,
    cv_pct_log,
    zscore,
)
from .running_normalizer import RunningNormalizer, RunningStats
from .septenary_logic import SeptenaryNavigator, SeptenaryState

__all__ = [
    "BOOST_HOUSES_D12",
    "BOOST_HOUSES_D13",
    "BOOT_SECTORS_D15",
    "BootConfig",
    "CalibrationReport",
    "ChannelObservation",
    "MaterialFusionResult",
    "MaterialScaleTracker",
    "MeasurementStatus",
    "MetricEnvelope",
    "MetricProvenance",
    "MetricUnit",
    "PhiMeasurement",
    "PotencyBoot",
    "RunningNormalizer",
    "RunningStats",
    "SeptenaryNavigator",
    "SeptenaryState",
    "UnitConversionError",
    "calibrate_temperature_scaling",
    "compute_expected_calibration_error",
    "convert_phi_unit",
    "cv_pct",
    "cv_pct_log",
    "validate_calibration_gate",
    "validate_external_phi_source",
    "zscore",
]

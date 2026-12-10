//! Canonical pressure classification for slice 0/1.
//!
//! Native thresholds are used: critical psi>50 / load_ratio>=2.0 /
//! mem_avail_ratio<=0.12 / swap_ratio>=0.75 / temp>85; moderate psi>20 /
//! load_ratio>=1.2 / mem_avail_ratio<=0.20 / swap_ratio>=0.50 / temp>70.
//! Missing data is Unknown, not zero. `swap_gib` uses the legacy 28/20 GB
//! thresholds only when no swap_ratio is supplied.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressureLevel {
    Unknown,
    Normal,
    Moderate,
    Critical,
}

impl PressureLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            PressureLevel::Unknown => "unknown",
            PressureLevel::Normal => "normal",
            PressureLevel::Moderate => "moderate",
            PressureLevel::Critical => "critical",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PressureInput {
    pub psi: Option<f64>,
    pub swap_gib: Option<f64>,
    pub swap_ratio: Option<f64>,
    pub temp_c: Option<f64>,
    pub tjmax_c: Option<f64>,
    pub load_ratio: Option<f64>,
    pub mem_avail_ratio: Option<f64>,
}

fn finite(value: Option<f64>) -> Option<f64> {
    value.filter(|value| value.is_finite())
}

pub fn canonical_pressure(input: &PressureInput) -> PressureLevel {
    let has_any = [
        input.psi,
        input.swap_gib,
        input.swap_ratio,
        input.temp_c,
        input.tjmax_c,
        input.load_ratio,
        input.mem_avail_ratio,
    ]
    .iter()
    .any(|value| finite(*value).is_some());

    if !has_any {
        return PressureLevel::Unknown;
    }

    let swap_critical = match (finite(input.swap_ratio), finite(input.swap_gib)) {
        (Some(ratio), _) => ratio >= 0.75,
        (None, Some(gib)) => gib > 28.0,
        (None, None) => false,
    };
    let swap_moderate = match (finite(input.swap_ratio), finite(input.swap_gib)) {
        (Some(ratio), _) => ratio >= 0.50,
        (None, Some(gib)) => gib > 20.0,
        (None, None) => false,
    };

    let critical = finite(input.psi).map(|value| value > 50.0).unwrap_or(false)
        || finite(input.load_ratio)
            .map(|value| value >= 2.0)
            .unwrap_or(false)
        || finite(input.mem_avail_ratio)
            .map(|value| value <= 0.12)
            .unwrap_or(false)
        || swap_critical
        || finite(input.temp_c)
            .map(|value| value > 85.0)
            .unwrap_or(false);

    if critical {
        return PressureLevel::Critical;
    }

    let moderate = finite(input.psi).map(|value| value > 20.0).unwrap_or(false)
        || finite(input.load_ratio)
            .map(|value| value >= 1.2)
            .unwrap_or(false)
        || finite(input.mem_avail_ratio)
            .map(|value| value <= 0.20)
            .unwrap_or(false)
        || swap_moderate
        || finite(input.temp_c)
            .map(|value| value > 70.0)
            .unwrap_or(false);

    if moderate {
        PressureLevel::Moderate
    } else {
        PressureLevel::Normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_data_is_unknown() {
        assert_eq!(
            canonical_pressure(&PressureInput::default()),
            PressureLevel::Unknown
        );
    }

    #[test]
    fn normal_and_moderate() {
        assert_eq!(
            canonical_pressure(&PressureInput {
                psi: Some(10.0),
                ..PressureInput::default()
            }),
            PressureLevel::Normal
        );
        assert_eq!(
            canonical_pressure(&PressureInput {
                psi: Some(30.0),
                ..PressureInput::default()
            }),
            PressureLevel::Moderate
        );
    }

    #[test]
    fn critical_and_missing_sensor_do_not_fall_to_zero() {
        assert_eq!(
            canonical_pressure(&PressureInput {
                psi: Some(60.0),
                ..PressureInput::default()
            }),
            PressureLevel::Critical
        );
        assert_eq!(
            canonical_pressure(&PressureInput {
                psi: Some(10.0),
                temp_c: None,
                ..PressureInput::default()
            }),
            PressureLevel::Normal
        );
    }

    #[test]
    fn swap_gib_fallback() {
        assert_eq!(
            canonical_pressure(&PressureInput {
                swap_gib: Some(29.0),
                ..PressureInput::default()
            }),
            PressureLevel::Critical
        );
        assert_eq!(
            canonical_pressure(&PressureInput {
                swap_gib: Some(21.0),
                ..PressureInput::default()
            }),
            PressureLevel::Moderate
        );
    }
}

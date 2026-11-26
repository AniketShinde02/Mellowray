use std::fmt;

/// Structured domain errors for PrismShield's display, persistence, and lifecycle layers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrismError {
    DisplayEnumFailed(String),
    GammaUnsupported { device: String, reason: String },
    HdrOrAcmBlocked { device: String, reason: String },
    GammaApplyFailed { device: String, reason: String },
    ReadbackMismatch { device: String },
    BaselineMissing { device: String },
    DdcUnsupported(String),
    PersistenceError(String),
    ValidationError(String),
    HotkeyError(String),
    StartupError(String),
}

impl fmt::Display for PrismError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DisplayEnumFailed(msg) => write!(f, "Display enumeration failed: {msg}"),
            Self::GammaUnsupported { device, reason } => {
                write!(f, "Gamma LUT unsupported on {device}: {reason}")
            }
            Self::HdrOrAcmBlocked { device, reason } => {
                write!(f, "HDR or color management active on {device}: {reason}")
            }
            Self::GammaApplyFailed { device, reason } => {
                write!(f, "Gamma write failed on {device}: {reason}")
            }
            Self::ReadbackMismatch { device } => {
                write!(
                    f,
                    "Display {device} read-back did not match applied ramp (another tool or Windows calibration may have overridden it)"
                )
            }
            Self::BaselineMissing { device } => {
                write!(f, "Original baseline ramp was not captured for {device}")
            }
            Self::DdcUnsupported(msg) => write!(f, "DDC/CI unavailable: {msg}"),
            Self::PersistenceError(msg) => write!(f, "Config persistence error: {msg}"),
            Self::ValidationError(msg) => write!(f, "Validation error: {msg}"),
            Self::HotkeyError(msg) => write!(f, "Hotkey registration error: {msg}"),
            Self::StartupError(msg) => write!(f, "Windows startup preference error: {msg}"),
        }
    }
}

impl std::error::Error for PrismError {}

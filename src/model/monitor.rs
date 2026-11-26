use serde::{Deserialize, Serialize};

pub type MonitorId = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectorType {
    Internal,
    Hdmi,
    DisplayPort,
    Dvi,
    Vga,
    Unknown,
}

impl ConnectorType {
    /// Conservative connector label matching only what Windows reports.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Internal => "Built-in eDP",
            Self::Hdmi => "HDMI",
            Self::DisplayPort => "DisplayPort",
            Self::Dvi => "DVI",
            Self::Vga => "VGA",
            Self::Unknown => "External",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorGeometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub is_primary: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ColorManagementInfo {
    pub advanced_color_supported: bool,
    pub advanced_color_enabled: bool,
    pub wide_color_enforced: bool,
    pub sdr_white_level_nits: Option<f32>,
}

impl ColorManagementInfo {
    /// Returns true when Windows HDR or Auto Color Management makes `SetDeviceGammaRamp`
    /// undefined or blocked.
    pub fn blocks_legacy_gamma(&self) -> bool {
        self.advanced_color_enabled || self.wide_color_enforced
    }

    pub fn summary(&self) -> String {
        if self.advanced_color_enabled {
            "HDR active (legacy gamma LUT disabled)".to_string()
        } else if self.wide_color_enforced {
            "Auto Color Management (ACM) active".to_string()
        } else {
            "Standard SDR".to_string()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayCapabilityState {
    Supported,
    Applying,
    AppliedBestEffort { readback_verified: bool },
    SoftwareOverlayActive { reason: String },
    HdrOrAcmBlocked { reason: String },
    Unsupported { reason: String },
    TemporarilyUnavailable { reason: String },
    ApplyFailed { reason: String },
    Unknown,
}

impl DisplayCapabilityState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Supported => "Gamma LUT Ready",
            Self::Applying => "Applying",
            Self::AppliedBestEffort {
                readback_verified: true,
            } => "Applied (Gamma LUT)",
            Self::AppliedBestEffort {
                readback_verified: false,
            } => "Applied (Unverified LUT)",
            Self::SoftwareOverlayActive { .. } => "Software Overlay",
            Self::HdrOrAcmBlocked { .. } => "Blocked by HDR / ACM",
            Self::Unsupported { .. } => "Unsupported",
            Self::TemporarilyUnavailable { .. } => "Unavailable",
            Self::ApplyFailed { .. } => "Apply failed",
            Self::Unknown => "Unknown",
        }
    }

    pub fn backend_name(&self) -> &'static str {
        match self {
            Self::Supported | Self::Applying | Self::AppliedBestEffort { .. } => "Gamma LUT",
            Self::SoftwareOverlayActive { .. } => "Software Overlay",
            Self::HdrOrAcmBlocked { .. } => "Windows-managed / unavailable",
            Self::Unsupported { .. }
            | Self::TemporarilyUnavailable { .. }
            | Self::ApplyFailed { .. }
            | Self::Unknown => "Unsupported",
        }
    }

    pub fn is_actively_filtering(&self) -> bool {
        matches!(
            self,
            Self::AppliedBestEffort { .. } | Self::SoftwareOverlayActive { .. }
        )
    }

    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::SoftwareOverlayActive { reason }
            | Self::HdrOrAcmBlocked { reason }
            | Self::Unsupported { reason }
            | Self::TemporarilyUnavailable { reason }
            | Self::ApplyFailed { reason } => Some(reason.as_str()),
            _ => None,
        }
    }

    pub fn is_blocked_or_error(&self) -> bool {
        matches!(
            self,
            Self::HdrOrAcmBlocked { .. } | Self::Unsupported { .. } | Self::ApplyFailed { .. }
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HardwareBrightnessSupport {
    #[default]
    NotProbed,
    DdcCi {
        min: u32,
        current: u32,
        max: u32,
    },
    Unsupported {
        reason: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub id: MonitorId,
    pub friendly_name: String,
    pub gdi_device_name: String,
    pub manufacturer_id: u16,
    pub product_code_id: u16,
    pub connector: ConnectorType,
    pub geometry: MonitorGeometry,
    pub color_mgmt: ColorManagementInfo,
    pub capability: DisplayCapabilityState,
    pub ddc_brightness: HardwareBrightnessSupport,
    pub ddc_contrast: HardwareBrightnessSupport,
    pub baseline_captured: bool,
    pub is_cloned: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorFilterConfig {
    pub enabled: bool,
    pub preset_id: String,
    pub intensity: f32,
    pub r_gain: f32,
    pub g_gain: f32,
    pub b_gain: f32,
    pub gamma: f32,
    pub brightness: f32,
    pub black_lift: f32,
    pub tint_hue: f32,
    pub tint_strength: f32,
    #[serde(default)]
    pub highlight_soften: f32,
    #[serde(default)]
    pub cct: Option<f32>,
    #[serde(default)]
    pub duv: Option<f32>,
    pub hardware_brightness: Option<u8>,
}

impl Default for MonitorFilterConfig {
    fn default() -> Self {
        // Default to calibrated Planckian 5800K Daylight Shield (clean everyday sweet spot).
        Self {
            enabled: true,
            preset_id: "daylight_shield".to_string(),
            intensity: 0.55,
            r_gain: 1.00,
            g_gain: 0.93,
            b_gain: 0.82,
            gamma: 1.00,
            brightness: 0.98,
            black_lift: 0.00,
            tint_hue: 145.0,
            tint_strength: 0.00,
            highlight_soften: 0.04,
            cct: Some(5800.0),
            duv: Some(-0.0005),
            hardware_brightness: None,
        }
    }
}

impl MonitorFilterConfig {
    /// Clamps every numerical parameter and strips NaN/Inf values so external JSON or math
    /// edge cases can never produce unsafe or unreadable ramps.
    pub fn sanitized(mut self) -> Self {
        let finite_or = |v: f32, fallback: f32, min: f32, max: f32| -> f32 {
            if v.is_finite() {
                v.clamp(min, max)
            } else {
                fallback
            }
        };

        self.intensity = finite_or(self.intensity, 0.55, 0.0, 1.0);
        self.r_gain = finite_or(self.r_gain, 1.0, 0.35, 1.0);
        self.g_gain = finite_or(self.g_gain, 1.0, 0.35, 1.0);
        self.b_gain = finite_or(self.b_gain, 1.0, 0.25, 1.0);
        self.gamma = finite_or(self.gamma, 1.0, 0.70, 1.50);
        self.brightness = finite_or(self.brightness, 1.0, 0.35, 1.0);
        self.black_lift = finite_or(self.black_lift, 0.0, 0.0, 0.12);
        self.tint_hue = if self.tint_hue.is_finite() {
            self.tint_hue.rem_euclid(360.0)
        } else {
            145.0
        };
        self.tint_strength = finite_or(self.tint_strength, 0.0, 0.0, 0.45);
        self.highlight_soften = finite_or(self.highlight_soften, 0.0, 0.0, 0.25);
        self.cct = self.cct.map(|k| {
            if k.is_finite() {
                k.clamp(2700.0, 6500.0)
            } else {
                5800.0
            }
        });
        self.duv = self.duv.map(|d| {
            if d.is_finite() {
                d.clamp(-0.004, 0.003)
            } else {
                0.0
            }
        });
        self.hardware_brightness = self.hardware_brightness.map(|b| b.min(100));
        if self.preset_id.trim().is_empty() {
            self.preset_id = "custom".to_string();
        }
        self
    }

    pub fn matches_preset_params(&self, p: &super::PresetDef) -> bool {
        (self.r_gain - p.r_gain).abs() < 0.005
            && (self.g_gain - p.g_gain).abs() < 0.005
            && (self.b_gain - p.b_gain).abs() < 0.005
            && (self.gamma - p.gamma).abs() < 0.005
            && (self.brightness - p.brightness).abs() < 0.005
            && (self.black_lift - p.black_lift).abs() < 0.005
            && (self.tint_strength - p.tint_strength).abs() < 0.005
            && (self.tint_strength < 0.005 || (self.tint_hue - p.tint_hue).abs() < 0.5)
    }
}

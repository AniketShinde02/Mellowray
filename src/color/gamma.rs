use crate::model::MonitorFilterConfig;

/// Represents a 256-entry, 16-bit hardware gamma lookup table (LUT).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GammaRamp {
    pub red: [u16; 256],
    pub green: [u16; 256],
    pub blue: [u16; 256],
}

impl Default for GammaRamp {
    fn default() -> Self {
        Self::identity()
    }
}

impl GammaRamp {
    /// Pure 1:1 linear identity ramp (0..=65535).
    /// Note: prefer restoring each monitor's captured baseline rather than forcing linear identity,
    /// except for explicit emergency reset.
    pub fn identity() -> Self {
        let mut ramp = Self {
            red: [0; 256],
            green: [0; 256],
            blue: [0; 256],
        };
        for (i, slot) in (0..256).enumerate() {
            let val = ((i as f32 / 255.0) * 65535.0).round() as u16;
            ramp.red[slot] = val;
            ramp.green[slot] = val;
            ramp.blue[slot] = val;
        }
        ramp
    }

    /// Computes a curve relative to a 1:1 identity baseline (used for curve plots and tests).
    pub fn from_config(config: &MonitorFilterConfig) -> Self {
        Self::from_config_with_baseline(config, &Self::identity())
    }

    /// Computes a safe, monotonic 256-point gamma LUT relative to `baseline`.
    /// - When disabled, `preset_id == "off"`, or `intensity <= 0.0`, returns `*baseline` untouched.
    /// - Intermediate intensities smoothly interpolate in linear light between `*baseline` and the full-strength target.
    pub fn from_config_with_baseline(config: &MonitorFilterConfig, baseline: &Self) -> Self {
        let cfg = config.clone().sanitized();
        if !cfg.enabled || cfg.preset_id == "off" || cfg.intensity <= 0.0001 {
            return *baseline;
        }

        let (tint_r, tint_g, tint_b) = if cfg.tint_strength > 0.001 {
            hue_to_rgb_weights(cfg.tint_hue)
        } else {
            (1.0, 1.0, 1.0)
        };
        let tint_mix = cfg.tint_strength.clamp(0.0, 0.45);

        let (wp_r, wp_g, wp_b) = if let Some(k) = cfg.cct {
            let duv = cfg.duv.unwrap_or(0.0);
            let [r, g, b] = cct_duv_to_linear_rgb(k, duv);
            (r * cfg.r_gain, g * cfg.g_gain, b * cfg.b_gain)
        } else {
            (cfg.r_gain, cfg.g_gain, cfg.b_gain)
        };

        // Adaptive Luminance & Glare Comfort:
        // As filter strength increases above 35%, gently attenuate peak luminance and increase highlight roll-off
        // so that higher filter strengths (e.g. 60-70%) preserve a calm, low-emission screen without harsh glare.
        let strength_factor = ((cfg.intensity - 0.35) / 0.65).clamp(0.0, 1.0);
        let comfort_damping = 1.0 - (0.12 * strength_factor);
        let eff_brightness = (cfg.brightness * comfort_damping).clamp(0.20, 1.0);
        let eff_highlight_soften = (cfg.highlight_soften + 0.08 * strength_factor).clamp(0.0, 0.25);

        let mut full_target = Self {
            red: [0; 256],
            green: [0; 256],
            blue: [0; 256],
        };

        for i in 0..256 {
            let base_r = baseline.red[i] as f32 / 65535.0;
            let base_g = baseline.green[i] as f32 / 65535.0;
            let base_b = baseline.blue[i] as f32 / 65535.0;

            full_target.red[i] = compute_channel_word(
                base_r,
                cfg.gamma,
                wp_r,
                eff_brightness,
                cfg.black_lift,
                eff_highlight_soften,
                tint_r,
                tint_mix,
            );
            full_target.green[i] = compute_channel_word(
                base_g,
                cfg.gamma,
                wp_g,
                eff_brightness,
                cfg.black_lift,
                eff_highlight_soften,
                tint_g,
                tint_mix,
            );
            full_target.blue[i] = compute_channel_word(
                base_b,
                cfg.gamma,
                wp_b,
                eff_brightness,
                cfg.black_lift,
                eff_highlight_soften,
                tint_b,
                tint_mix,
            );
        }

        // Enforce readability safety floor on peak white (at least one channel >= 0.38).
        let min_word = (0.38_f32 * 65535.0_f32).round() as u16;
        let peak = full_target.red[255]
            .max(full_target.green[255])
            .max(full_target.blue[255]);
        if peak < min_word {
            let scale = min_word as f32 / peak.max(1) as f32;
            for i in 0..256 {
                full_target.red[i] = (full_target.red[i] as f32 * scale).round() as u16;
                full_target.green[i] = (full_target.green[i] as f32 * scale).round() as u16;
                full_target.blue[i] = (full_target.blue[i] as f32 * scale).round() as u16;
            }
        }

        // Enforce strict non-decreasing monotonicity per channel.
        enforce_monotonic(&mut full_target.red);
        enforce_monotonic(&mut full_target.green);
        enforce_monotonic(&mut full_target.blue);

        if cfg.intensity >= 0.9999 {
            full_target
        } else {
            baseline.lerp(&full_target, cfg.intensity)
        }
    }

    /// Linearly interpolates between `self` and `target`.
    pub fn lerp(&self, target: &Self, t: f32) -> Self {
        let t = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let mut out = Self {
            red: [0; 256],
            green: [0; 256],
            blue: [0; 256],
        };

        for i in 0..256 {
            out.red[i] = (self.red[i] as f32 * (1.0 - t) + target.red[i] as f32 * t).round() as u16;
            out.green[i] =
                (self.green[i] as f32 * (1.0 - t) + target.green[i] as f32 * t).round() as u16;
            out.blue[i] =
                (self.blue[i] as f32 * (1.0 - t) + target.blue[i] as f32 * t).round() as u16;
        }

        out
    }

    pub fn is_monotonic(&self) -> bool {
        (1..256).all(|i| {
            self.red[i] >= self.red[i - 1]
                && self.green[i] >= self.green[i - 1]
                && self.blue[i] >= self.blue[i - 1]
        })
    }

    /// Cautious read-back check allowing minor GPU DAC quantization (`tolerance` in 16-bit units).
    pub fn matches_approx(&self, other: &Self, tolerance: u16) -> bool {
        let tol = i32::from(tolerance);
        (0..256).all(|i| {
            (i32::from(self.red[i]) - i32::from(other.red[i])).abs() <= tol
                && (i32::from(self.green[i]) - i32::from(other.green[i])).abs() <= tol
                && (i32::from(self.blue[i]) - i32::from(other.blue[i])).abs() <= tol
        })
    }

    /// Deterministic checksum for diagnostics display.
    pub fn digest(&self) -> u32 {
        let mut hash: u32 = 2166136261;
        for i in (0..256).step_by(4) {
            for &v in &[self.red[i], self.green[i], self.blue[i]] {
                hash ^= u32::from(v);
                hash = hash.wrapping_mul(16777619);
            }
        }
        hash
    }
}

fn enforce_monotonic(arr: &mut [u16; 256]) {
    for i in 1..256 {
        if arr[i] < arr[i - 1] {
            arr[i] = arr[i - 1];
        }
    }
}

/// Standard piecewise sRGB to linear light transfer function (IEC 61966-2-1).
#[inline]
pub fn srgb_to_linear(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// Standard piecewise linear light to sRGB transfer function (IEC 61966-2-1).
#[inline]
pub fn linear_to_srgb(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// Gentle highlight roll-off (anti-glare for peak pure white without lifting dark-mode blacks).
/// Compresses top end (lin > 0.75) smoothly via cubic Hermite knee while leaving lin <= 0.75 untouched.
#[inline]
pub fn apply_highlight_soften(lin: f32, soften: f32) -> f32 {
    let s = soften.clamp(0.0, 0.25);
    if s <= 0.0001 || lin <= 0.75 {
        lin
    } else {
        let t = (lin - 0.75) / 0.25;
        let max_reduction = s * 0.85;
        let factor = 1.0 - (t * t * (3.0 - 2.0 * t)) * max_reduction;
        lin * factor
    }
}

/// Calculates normalized linear sRGB channel multipliers from correlated color temperature (CCT in K)
/// and Duv (-0.004..=+0.003) using CIE daylight and Planckian locus color science.
#[allow(clippy::excessive_precision)]
pub fn cct_duv_to_linear_rgb(kelvin: f32, duv: f32) -> [f32; 3] {
    let duv = duv.clamp(-0.004, 0.003);
    let t = kelvin.clamp(2700.0, 6500.0);

    if (t - 6500.0).abs() < 1.0 && duv.abs() < 1e-4 {
        return [1.0, 1.0, 1.0];
    }

    // Chromaticity coordinates on CIE Daylight / Planckian locus
    let (x, y) = if t >= 4000.0 {
        let x = -4.6070e9 / (t * t * t) + 2.9678e6 / (t * t) + 0.09911e3 / t + 0.244063;
        let y = -3.000 * (x * x) + 2.870 * x - 0.275;
        (x, y)
    } else {
        let x = -0.2661239e9 / (t * t * t) - 0.2343580e6 / (t * t) + 0.8776956e3 / t + 0.179910;
        let y = -3.000 * (x * x) + 2.870 * x - 0.275;
        (x, y)
    };

    // CIE 1960 UCS (u, v)
    let denom = -2.0 * x + 12.0 * y + 3.0;
    let u = 4.0 * x / denom;
    let v = 6.0 * y / denom;

    // Shift along isotherm by duv
    let v_shifted = v + duv;
    let u_shifted = u;

    // Back to xy
    let denom_p = 2.0 * u_shifted - 8.0 * v_shifted + 4.0;
    let x_p = 3.0 * u_shifted / denom_p;
    let y_p = 2.0 * v_shifted / denom_p;

    // XYZ (Y = 1.0)
    let big_x = x_p / y_p.max(1e-5);
    let big_y = 1.0_f32;
    let big_z = (1.0 - x_p - y_p) / y_p.max(1e-5);

    // Standard ITU-R BT.709 XYZ to linear sRGB matrix
    let r = 3.2404542 * big_x - 1.5371385 * big_y - 0.4985314 * big_z;
    let g = -0.9692660 * big_x + 1.8760108 * big_y + 0.0415560 * big_z;
    let b = 0.0556434 * big_x - 0.2040259 * big_y + 1.0572252 * big_z;

    let peak = r.max(g).max(b).max(1e-4);
    [
        (r / peak).clamp(0.0, 1.0),
        (g / peak).clamp(0.0, 1.0),
        (b / peak).clamp(0.0, 1.0),
    ]
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn compute_channel_word(
    base_norm: f32,
    gamma: f32,
    gain: f32,
    brightness: f32,
    black_lift: f32,
    highlight_soften: f32,
    tint_weight: f32,
    tint_mix: f32,
) -> u16 {
    let x = base_norm.clamp(0.0, 1.0);
    // Convert to linear light
    let base_lin = srgb_to_linear(x);

    // Apply gentle highlight roll-off (compresses peak white, leaves darks untouched)
    let soft_lin = apply_highlight_soften(base_lin, highlight_soften);

    // Apply linear multipliers and software brightness
    let mut v = soft_lin * gain * brightness;

    // Subtle contrast / gamma adjustment in linear light
    let inv_gamma = 1.0 / gamma.clamp(0.1, 3.0);
    if v > 0.0 {
        v = v.powf(inv_gamma);
    }

    // Black floor lift only if explicitly requested (0.0 default keeps IDEs crisp black)
    if black_lift > 0.0 {
        v = black_lift + v * (1.0 - black_lift);
    }

    // Tint mix in linear space
    if tint_mix > 0.0 {
        let tinted = v * tint_weight;
        v = v * (1.0 - tint_mix) + tinted * tint_mix;
    }

    // Convert back from linear light to sRGB
    let srgb_out = linear_to_srgb(v);
    (srgb_out.clamp(0.0, 1.0) * 65535.0_f32).round() as u16
}

fn hue_to_rgb_weights(hue_degrees: f32) -> (f32, f32, f32) {
    let h = hue_degrees.rem_euclid(360.0) / 60.0;
    let x = 1.0 - (h.rem_euclid(2.0) - 1.0).abs();

    let (r, g, b) = match h as i32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };

    let min_boost = 0.65;
    (
        min_boost + r * (1.0 - min_boost),
        min_boost + g * (1.0 - min_boost),
        min_boost + b * (1.0 - min_boost),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identity_ramp() {
        let ramp = GammaRamp::identity();
        assert_eq!(ramp.red[0], 0);
        assert_eq!(ramp.green[0], 0);
        assert_eq!(ramp.blue[0], 0);
        assert_eq!(ramp.red[255], 65535);
        assert_eq!(ramp.green[255], 65535);
        assert_eq!(ramp.blue[255], 65535);
        assert!(ramp.is_monotonic());
    }

    #[test]
    fn test_off_and_zero_intensity_restore_exact_baseline() {
        let mut custom_baseline = GammaRamp::identity();
        for i in 0..256 {
            custom_baseline.red[i] = ((custom_baseline.red[i] as f32) * 0.91).round() as u16;
            custom_baseline.blue[i] = ((custom_baseline.blue[i] as f32) * 0.96).round() as u16;
        }

        let off_cfg = MonitorFilterConfig {
            enabled: true,
            preset_id: "off".to_string(),
            intensity: 1.0,
            ..Default::default()
        };
        assert_eq!(
            GammaRamp::from_config_with_baseline(&off_cfg, &custom_baseline),
            custom_baseline
        );

        let zero_intensity_cfg = MonitorFilterConfig {
            enabled: true,
            preset_id: "mint_relief".to_string(),
            intensity: 0.0,
            ..Default::default()
        };
        assert_eq!(
            GammaRamp::from_config_with_baseline(&zero_intensity_cfg, &custom_baseline),
            custom_baseline
        );

        let disabled_cfg = MonitorFilterConfig {
            enabled: false,
            preset_id: "warm_night".to_string(),
            intensity: 1.0,
            ..Default::default()
        };
        assert_eq!(
            GammaRamp::from_config_with_baseline(&disabled_cfg, &custom_baseline),
            custom_baseline
        );
    }

    #[test]
    fn test_bluelight_shield_channel_order() {
        let config = MonitorFilterConfig {
            enabled: true,
            preset_id: "bluelight_shield".to_string(),
            intensity: 1.0,
            r_gain: 0.97,
            g_gain: 0.95,
            b_gain: 0.78,
            gamma: 1.03,
            brightness: 0.96,
            black_lift: 0.0,
            tint_hue: 145.0,
            tint_strength: 0.05,
            hardware_brightness: None,
            ..Default::default()
        };

        let ramp = GammaRamp::from_config(&config);
        assert!(ramp.is_monotonic());
        assert!(ramp.blue[255] < ramp.red[255]);
        assert!(ramp.blue[255] < ramp.green[255]);
    }

    #[test]
    fn test_mint_relief_formula() {
        let config = MonitorFilterConfig {
            enabled: true,
            preset_id: "mint_relief".to_string(),
            intensity: 1.0,
            r_gain: 0.94,
            g_gain: 0.98,
            b_gain: 0.82,
            gamma: 1.01,
            brightness: 0.94,
            black_lift: 0.00,
            tint_hue: 145.0,
            tint_strength: 0.08,
            highlight_soften: 0.06,
            cct: Some(5600.0),
            duv: Some(0.0020),
            hardware_brightness: None,
        };

        let ramp = GammaRamp::from_config(&config);
        assert!(ramp.is_monotonic());
        assert!(ramp.blue[255] < ramp.green[255]);
        assert!(ramp.green[255] <= ramp.red[255]);
    }

    #[test]
    fn test_adaptive_luminance_comfort_at_high_intensity() {
        let base_config = MonitorFilterConfig {
            enabled: true,
            preset_id: "daylight_shield".to_string(),
            intensity: 0.35,
            brightness: 0.65,
            r_gain: 1.00,
            g_gain: 0.93,
            b_gain: 0.82,
            gamma: 1.00,
            black_lift: 0.00,
            tint_hue: 145.0,
            tint_strength: 0.00,
            highlight_soften: 0.04,
            cct: Some(5800.0),
            duv: Some(-0.0005),
            hardware_brightness: None,
        };

        let ramp_35 = GammaRamp::from_config(&base_config);

        let mut high_intensity_config = base_config.clone();
        high_intensity_config.intensity = 0.70;

        let ramp_70 = GammaRamp::from_config(&high_intensity_config);

        assert!(ramp_70.is_monotonic());
        assert!(ramp_70.red[255] <= ramp_35.red[255]);
        assert!(ramp_70.green[255] <= ramp_35.green[255]);
        assert!(ramp_70.blue[255] <= ramp_35.blue[255]);
    }

    #[test]
    fn test_readability_safety_clamp_and_nan_guard() {
        let config = MonitorFilterConfig {
            enabled: true,
            preset_id: "custom".to_string(),
            intensity: f32::NAN,
            r_gain: 0.01,
            g_gain: f32::INFINITY,
            b_gain: -5.0,
            gamma: 0.1,
            brightness: 0.02,
            black_lift: -0.5,
            tint_hue: f32::NAN,
            tint_strength: 2.0,
            hardware_brightness: None,
            ..Default::default()
        };

        let ramp = GammaRamp::from_config(&config);
        assert!(ramp.is_monotonic());
        let min_word = (0.35_f32 * 65535.0_f32).round() as u16;
        let peak = ramp.red[255].max(ramp.green[255]).max(ramp.blue[255]);
        assert!(peak >= min_word - 10);
    }

    #[test]
    fn test_intensity_interpolation_continuity() {
        let base = GammaRamp::identity();
        let cfg_half = MonitorFilterConfig {
            enabled: true,
            preset_id: "warm_night".to_string(),
            intensity: 0.5,
            r_gain: 1.0,
            g_gain: 0.84,
            b_gain: 0.62,
            gamma: 1.0,
            brightness: 0.90,
            black_lift: 0.0,
            tint_hue: 35.0,
            tint_strength: 0.25,
            hardware_brightness: None,
            ..Default::default()
        };
        let cfg_full = MonitorFilterConfig {
            intensity: 1.0,
            ..cfg_half.clone()
        };

        let r_half = GammaRamp::from_config_with_baseline(&cfg_half, &base);
        let r_full = GammaRamp::from_config_with_baseline(&cfg_full, &base);
        assert!(r_half.blue[255] < base.blue[255]);
        assert!(r_half.blue[255] > r_full.blue[255]);
    }

    #[test]
    fn test_planckian_cct_d65_white_point() {
        let rgb_d65 = cct_duv_to_linear_rgb(6500.0, 0.0);
        assert!((rgb_d65[0] - 1.0).abs() < 1e-3);
        assert!((rgb_d65[1] - 1.0).abs() < 1e-3);
        assert!((rgb_d65[2] - 1.0).abs() < 1e-3);
    }

    #[test]
    fn test_planckian_preset_monotonicity_and_channel_order() {
        for (k, duv) in [
            (5800.0, -0.0005),
            (5300.0, -0.0010),
            (4800.0, -0.0005),
            (4100.0, -0.0010),
            (3300.0, 0.0000),
        ] {
            let [r, g, b] = cct_duv_to_linear_rgb(k, duv);
            assert!(
                b < g && g <= r,
                "At {k}K, channel order B < G <= R must hold (no green spike)"
            );

            let cfg = MonitorFilterConfig {
                enabled: true,
                preset_id: format!("{k}"),
                intensity: 1.0,
                r_gain: 1.0,
                g_gain: 1.0,
                b_gain: 1.0,
                gamma: 1.0,
                brightness: 1.0,
                black_lift: 0.0,
                tint_hue: 0.0,
                tint_strength: 0.0,
                highlight_soften: 0.06,
                cct: Some(k),
                duv: Some(duv),
                hardware_brightness: None,
            };
            let ramp = GammaRamp::from_config(&cfg);
            assert!(ramp.is_monotonic(), "Ramp at {k}K must be monotonic");
            assert!(ramp.blue[255] < ramp.green[255]);
            assert!(ramp.green[255] <= ramp.red[255]);
        }
    }

    #[test]
    fn test_highlight_soften_preserves_dark_mode_blacks() {
        let soft_black = apply_highlight_soften(0.0, 0.20);
        assert_eq!(soft_black, 0.0, "Black at 0.0 must be 100% untouched");

        let dark_ide = 0.08_f32; // ~#101512
        let soft_dark = apply_highlight_soften(dark_ide, 0.20);
        assert_eq!(
            soft_dark, dark_ide,
            "Dark IDE backgrounds must not be softened"
        );

        let peak_white = 1.0_f32;
        let softened_white = apply_highlight_soften(peak_white, 0.15);
        assert!(softened_white < peak_white, "Pure white must be softened");
        assert!(
            softened_white > 0.85,
            "Softening must remain gentle and readable"
        );
    }

    #[test]
    fn test_filter_strength_persistence_55_percent() {
        let mut cfg = MonitorFilterConfig {
            enabled: true,
            preset_id: "daylight_shield".to_string(),
            intensity: 0.55,
            ..Default::default()
        };

        // Simulate toggling protection Off
        let base = GammaRamp::identity();
        cfg.enabled = false;
        let ramp_off = GammaRamp::from_config_with_baseline(&cfg, &base);
        assert_eq!(ramp_off, base, "Protection Off must restore baseline");
        assert_eq!(
            cfg.intensity, 0.55,
            "Intensity 55% must be preserved when Off"
        );

        // Simulate toggling protection On
        cfg.enabled = true;
        let ramp_on = GammaRamp::from_config_with_baseline(&cfg, &base);
        assert_ne!(ramp_on, base, "Protection On must apply active filter");
        assert_eq!(
            cfg.intensity, 0.55,
            "Intensity 55% must be retained on resume"
        );
    }
}

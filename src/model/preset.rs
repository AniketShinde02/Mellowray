use serde::{Deserialize, Serialize};

use super::MonitorFilterConfig;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PresetDef {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub is_builtin: bool,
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
    pub preview_rgb: [u8; 3],
}

impl PresetDef {
    pub fn apply_to(&self, target: &mut MonitorFilterConfig, preserve_intensity: bool) {
        target.preset_id = self.id.clone();
        target.r_gain = self.r_gain;
        target.g_gain = self.g_gain;
        target.b_gain = self.b_gain;
        target.gamma = self.gamma;
        target.black_lift = self.black_lift;
        target.tint_hue = self.tint_hue;
        target.tint_strength = self.tint_strength;
        target.highlight_soften = self.highlight_soften;
        target.cct = self.cct;
        target.duv = self.duv;

        // Preserve low emitting brightness:
        // If user calibrated brightness below default (e.g. 60-70%), scale relative to preset
        // rather than blindly resetting to 0.95-0.98.
        if target.brightness < 0.95 && self.id != "off" {
            let preset_factor = (self.brightness / 0.94).clamp(0.70, 1.0);
            target.brightness = (target.brightness * preset_factor).clamp(0.35, 1.0);
        } else {
            target.brightness = self.brightness;
        }

        if self.id == "off" {
            target.intensity = 0.0;
        } else if !preserve_intensity || target.intensity < 0.01 {
            target.intensity = 0.55;
        }
    }

    pub fn sanitized(mut self) -> Self {
        let clamp = |v: f32, def: f32, lo: f32, hi: f32| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                def
            }
        };
        self.r_gain = clamp(self.r_gain, 1.0, 0.35, 1.0);
        self.g_gain = clamp(self.g_gain, 1.0, 0.35, 1.0);
        self.b_gain = clamp(self.b_gain, 1.0, 0.20, 1.0);
        self.gamma = clamp(self.gamma, 1.0, 0.70, 1.50);
        self.brightness = clamp(self.brightness, 1.0, 0.35, 1.0);
        self.black_lift = clamp(self.black_lift, 0.0, 0.0, 0.12);
        self.tint_hue = if self.tint_hue.is_finite() {
            self.tint_hue.rem_euclid(360.0)
        } else {
            145.0
        };
        self.tint_strength = clamp(self.tint_strength, 0.0, 0.0, 0.45);
        self.highlight_soften = clamp(self.highlight_soften, 0.0, 0.0, 0.25);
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
        self.preview_rgb = compute_preview_rgb(
            self.r_gain,
            self.g_gain,
            self.b_gain,
            self.brightness,
            self.black_lift,
            self.tint_hue,
            self.tint_strength,
        );
        self
    }
}

pub fn compute_preview_rgb(
    r_gain: f32,
    g_gain: f32,
    b_gain: f32,
    brightness: f32,
    black_lift: f32,
    tint_hue: f32,
    tint_strength: f32,
) -> [u8; 3] {
    let (tr, tg, tb) = if tint_strength > 0.001 {
        hue_to_rgb_weights_preview(tint_hue)
    } else {
        (1.0, 1.0, 1.0)
    };
    let mix = tint_strength.clamp(0.0, 0.45);
    let ch = |gain: f32, tw: f32| -> u8 {
        let mut v = gain * brightness;
        v = black_lift + v * (1.0 - black_lift);
        v = v * (1.0 - mix) + (v * tw) * mix;
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    [ch(r_gain, tr), ch(g_gain, tg), ch(b_gain, tb)]
}

fn hue_to_rgb_weights_preview(hue_degrees: f32) -> (f32, f32, f32) {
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

pub fn builtin_presets() -> Vec<PresetDef> {
    vec![
        PresetDef {
            id: "off".into(),
            name: "Off (Native)".into(),
            tagline: "Captured Baseline".into(),
            description: "Restores this monitor's captured OS/calibration gamma ramp untouched."
                .into(),
            is_builtin: true,
            r_gain: 1.00,
            g_gain: 1.00,
            b_gain: 1.00,
            gamma: 1.00,
            brightness: 1.00,
            black_lift: 0.00,
            tint_hue: 0.0,
            tint_strength: 0.0,
            highlight_soften: 0.00,
            cct: Some(6500.0),
            duv: Some(0.0000),
            preview_rgb: [255, 255, 255],
        },
        PresetDef {
            id: "daylight_shield".into(),
            name: "Daylight Shield".into(),
            tagline: "Calibrated Planckian 5800K".into(),
            description:
                "Crisp, zero-yellow everyday eye-comfort calibrated to 5800K with gentle highlight roll-off. Preserves daytime alertness while softening white-page glare."
                    .into(),
            is_builtin: true,
            r_gain: 1.00,
            g_gain: 0.93,
            b_gain: 0.82,
            gamma: 1.00,
            brightness: 0.94,
            black_lift: 0.00,
            tint_hue: 145.0,
            tint_strength: 0.00,
            highlight_soften: 0.04,
            cct: Some(5800.0),
            duv: Some(-0.0005),
            preview_rgb: compute_preview_rgb(1.00, 0.93, 0.82, 0.94, 0.00, 145.0, 0.00),
        },
        PresetDef {
            id: "deep_focus".into(),
            name: "Deep Focus".into(),
            tagline: "Extended Coding 5300K".into(),
            description:
                "All-day 6–12 hr coding comfort. Softens harsh white documents and browser glare with 8% highlight roll-off while keeping dark-mode IDEs 100% sharp."
                    .into(),
            is_builtin: true,
            r_gain: 1.00,
            g_gain: 0.87,
            b_gain: 0.69,
            gamma: 1.02,
            brightness: 0.90,
            black_lift: 0.00,
            tint_hue: 145.0,
            tint_strength: 0.00,
            highlight_soften: 0.08,
            cct: Some(5300.0),
            duv: Some(-0.0010),
            preview_rgb: compute_preview_rgb(1.00, 0.87, 0.69, 0.90, 0.00, 145.0, 0.00),
        },
        // paper_comfort preset updated below in Mellowray v0.3 section (tightened science)
        PresetDef {
            id: "evening_winddown".into(),
            name: "Evening Wind-Down".into(),
            tagline: "Pre-Sleep Circadian 4100K".into(),
            description:
                "Warm pre-sleep circadian relaxation (Brown et al. 2022). Substantially attenuates melanopic blue light before bedtime."
                    .into(),
            is_builtin: true,
            r_gain: 1.00,
            g_gain: 0.69,
            b_gain: 0.38,
            gamma: 1.00,
            brightness: 0.84,
            black_lift: 0.00,
            tint_hue: 35.0,
            tint_strength: 0.00,
            highlight_soften: 0.12,
            cct: Some(4100.0),
            duv: Some(-0.0010),
            preview_rgb: compute_preview_rgb(1.00, 0.69, 0.38, 0.84, 0.00, 35.0, 0.00),
        },
        PresetDef {
            id: "late_night".into(),
            name: "Late-Night Circadian".into(),
            tagline: "Deep Late-Night 3300K".into(),
            description:
                "Deep late-night focus with maximum short-wavelength blue attenuation. Eliminates harsh retinal glare in dark working environments."
                    .into(),
            is_builtin: true,
            r_gain: 1.00,
            g_gain: 0.55,
            b_gain: 0.21,
            gamma: 1.00,
            brightness: 0.76,
            black_lift: 0.00,
            tint_hue: 35.0,
            tint_strength: 0.00,
            highlight_soften: 0.14,
            cct: Some(3300.0),
            duv: Some(0.0000),
            preview_rgb: compute_preview_rgb(1.00, 0.55, 0.21, 0.76, 0.00, 35.0, 0.00),
        },
        PresetDef {
            id: "mint_relief".into(),
            name: "Mint Relief".into(),
            tagline: "Calibrated Soft Sage".into(),
            description:
                "Subtle, non-fluorescent sage tint with Planckian +0.002 Duv balance. Relaxes ciliary muscle tension during reading sessions."
                    .into(),
            is_builtin: true,
            r_gain: 0.94,
            g_gain: 0.98,
            b_gain: 0.82,
            gamma: 1.01,
            brightness: 0.92,
            black_lift: 0.00,
            tint_hue: 145.0,
            tint_strength: 0.08,
            highlight_soften: 0.06,
            cct: Some(5600.0),
            duv: Some(0.0020),
            preview_rgb: compute_preview_rgb(0.94, 0.98, 0.82, 0.92, 0.00, 145.0, 0.08),
        },
        // --- Mellowray v0.3 additions ---
        // Paper Comfort — tightened science: 0.18 soften, cleaner highlights
        PresetDef {
            id: "paper_comfort".into(),
            name: "Paper Comfort".into(),
            tagline: "Warm Matte Reading 4800K".into(),
            description:
                "Matte paper reading for PDFs and documentation. 18% highlight roll-off removes screen glare while keeping dark-mode blacks clean and crisp."
                    .into(),
            is_builtin: true,
            r_gain: 1.00,
            g_gain: 0.80,
            b_gain: 0.56,
            gamma: 0.98,
            brightness: 0.88,
            black_lift: 0.00,
            tint_hue: 50.0,
            tint_strength: 0.00,
            highlight_soften: 0.18, // tightened from 0.16
            cct: Some(4800.0),
            duv: Some(-0.0003), // slightly warmer Duv
            preview_rgb: compute_preview_rgb(1.00, 0.80, 0.56, 0.88, 0.00, 50.0, 0.00),
        },
        // Classic Paper — Kindle-like warm e-ink emulation 4600K
        PresetDef {
            id: "classic_paper".into(),
            name: "Classic Paper".into(),
            tagline: "Kindle / E-Ink Warmth 4600K".into(),
            description:
                "Emulates the warm, low-glare feel of Kindle e-ink displays (4600K, Duv +0.003). Slight warm floor lift simulates paper texture. Ideal for long reading sessions and night study."
                    .into(),
            is_builtin: true,
            r_gain: 0.98,
            g_gain: 0.78,
            b_gain: 0.50,
            gamma: 0.97,
            brightness: 0.86,
            black_lift: 0.005, // subtle paper floor — warms deepest blacks slightly
            tint_hue: 40.0,    // warm amber-paper hue
            tint_strength: 0.03,
            highlight_soften: 0.20, // maximum comfortable compression
            cct: Some(4600.0),
            duv: Some(0.0030), // positive Duv for warm yellowish tint (Kindle feel)
            preview_rgb: compute_preview_rgb(0.98, 0.78, 0.50, 0.86, 0.005, 40.0, 0.03),
        },
    ]
}

pub fn normalize_legacy_preset_id(id: &str) -> &str {
    match id {
        "bluelight_shield" => "daylight_shield",
        "bluelight_max" => "deep_focus",
        "paper_matte" => "paper_comfort",
        "cool_slate" => "deep_focus",
        "warm_night" => "evening_winddown",
        other => other,
    }
}

pub fn find_preset_with_custom<'a>(
    id: &str,
    builtins: &'a [PresetDef],
    custom: &'a [PresetDef],
) -> Option<&'a PresetDef> {
    let normalized = normalize_legacy_preset_id(id);
    builtins
        .iter()
        .chain(custom.iter())
        .find(|p| p.id == id || p.id == normalized)
}

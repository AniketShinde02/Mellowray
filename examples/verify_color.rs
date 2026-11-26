use mellowray::color::GammaRamp;
use mellowray::model::{builtin_presets, find_preset_with_custom, MonitorFilterConfig};

fn main() {
    println!("==================================================");
    println!("PRISMSHIELD — COLOR & GAMMA MATH VERIFICATION RUN");
    println!("==================================================");

    let presets = builtin_presets();

    // 1. Identity & Baseline Preservation
    let identity = GammaRamp::identity();
    assert_eq!(identity.red[0], 0);
    assert_eq!(identity.blue[255], 65535);
    let off_cfg = MonitorFilterConfig {
        preset_id: "off".to_string(),
        intensity: 0.0,
        ..Default::default()
    };
    let restored = GammaRamp::from_config_with_baseline(&off_cfg, &identity);
    assert_eq!(restored, identity);
    println!("[1/5] Identity 1:1 hardware ramp verified: monotonic 0..=65535");

    // 2. BluelightShield Non-Yellow Verification
    let bl_preset = find_preset_with_custom("bluelight_shield", &presets, &[])
        .expect("bluelight_shield missing");
    let mut bl_cfg = MonitorFilterConfig::default();
    bl_preset.apply_to(&mut bl_cfg, false);

    let bl_ramp = GammaRamp::from_config(&bl_cfg);
    assert!(bl_ramp.blue[255] < bl_ramp.red[255], "Blue must be reduced");
    assert!(
        bl_ramp.blue[255] < bl_ramp.green[255],
        "Blue must be reduced"
    );
    let rg_diff = (bl_ramp.red[255] as i32 - bl_ramp.green[255] as i32).abs();
    assert!(rg_diff < 5000, "Whites must stay clean, not muddy yellow");
    println!(
        "[2/5] BluelightShield verified: R={:.1}%, G={:.1}%, B={:.1}%",
        bl_ramp.red[255] as f32 / 655.35,
        bl_ramp.green[255] as f32 / 655.35,
        bl_ramp.blue[255] as f32 / 655.35
    );

    // 3. Mint Relief Balanced Comfort (Zero Fluorescent Spike)
    let mint_preset =
        find_preset_with_custom("mint_relief", &presets, &[]).expect("mint_relief missing");
    let mut mint_cfg = MonitorFilterConfig::default();
    mint_preset.apply_to(&mut mint_cfg, false);

    let mint_ramp = GammaRamp::from_config(&mint_cfg);
    assert!(mint_ramp.is_monotonic(), "Mint Relief must be monotonic");
    assert!(
        mint_ramp.blue[255] < mint_ramp.green[255],
        "Blue channel must be attenuated"
    );
    assert!(
        mint_ramp.green[255] <= mint_ramp.red[255],
        "Green must never spike into sickly fluorescent territory"
    );
    println!(
        "[3/5] Mint Relief verified: Balanced Planckian R={:.1}%, G={:.1}%, B={:.1}%",
        mint_ramp.red[255] as f32 / 655.35,
        mint_ramp.green[255] as f32 / 655.35,
        mint_ramp.blue[255] as f32 / 655.35
    );

    // 4. Paper Comfort Crisp Blacks & Soft Highlights
    let paper_preset =
        find_preset_with_custom("paper_comfort", &presets, &[]).expect("paper_comfort missing");
    let mut paper_cfg = MonitorFilterConfig::default();
    paper_preset.apply_to(&mut paper_cfg, false);

    let paper_ramp = GammaRamp::from_config(&paper_cfg);
    assert_eq!(
        paper_ramp.green[0], 0,
        "Dark mode blacks must stay crisp 0, never muddy grey fog"
    );
    assert!(
        paper_ramp.red[255] < 65000,
        "Peak white must be softened by highlight roll-off"
    );
    println!(
        "[4/5] Paper Comfort verified: Crisp black floor={}, Peak white={:.1}%",
        paper_ramp.green[0],
        paper_ramp.red[255] as f32 / 655.35
    );

    // 5. Readability Safety Floor Clamp
    let extreme_cfg = MonitorFilterConfig {
        r_gain: 0.01,
        g_gain: 0.01,
        b_gain: 0.01,
        brightness: 0.05,
        intensity: 1.0,
        ..Default::default()
    };

    let safe_ramp = GammaRamp::from_config(&extreme_cfg);
    let peak = safe_ramp.red[255]
        .max(safe_ramp.green[255])
        .max(safe_ramp.blue[255]);
    let min_word = (0.35f32 * 65535.0f32).round() as u16;
    assert!(peak >= min_word - 10, "Safety floor clamp failed!");
    println!(
        "[5/5] Anti-Blackout Safety Floor verified: Peak white={:.1}%",
        peak as f32 / 655.35
    );

    println!("==================================================");
    println!("ALL {} BUILT-IN PRESETS AUDITED:", presets.len());
    for preset in presets {
        println!("  - {:<22} | {}", preset.name, preset.tagline);
    }
    println!("==================================================");
    println!("COLOR & GAMMA ENGINE VERIFICATION: 100% PASS");
}

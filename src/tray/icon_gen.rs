const EMBLEM_64_BYTES: &[u8] = include_bytes!("../../assets/brand/mellowray-icon.png");

/// Generates crisp anti-aliased RGBA emblems for the PrismShield window, tray icon,
/// and installer icon by decoding the official Emerald Crystal Leaf Emblem asset,
/// with a mathematical SDF procedural fallback.
pub fn generate_prism_icon_rgba(size: u32) -> Vec<u8> {
    if let Ok(img) = image::load_from_memory(EMBLEM_64_BYTES) {
        let rgba = img.to_rgba8();
        if size == 64 {
            return rgba.into_raw();
        }
        let resized =
            image::imageops::resize(&rgba, size, size, image::imageops::FilterType::Lanczos3);
        return resized.into_raw();
    }

    generate_procedural_icon_rgba(size)
}

/// Fallback procedural SDF rounded shield with faceted emerald highlight.
pub fn generate_procedural_icon_rgba(size: u32) -> Vec<u8> {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;

    for y in 0..size {
        for x in 0..size {
            let nx = (x as f32 + 0.5) / s * 2.0 - 1.0; // -1..1
            let ny = (y as f32 + 0.5) / s * 2.0 - 1.0;

            // Rounded shield SDF approximation: flat top curve, tapered lower shield point.
            let top_y = -0.82;
            let bot_y = 0.88;
            let half_w = if ny < 0.05 {
                0.76
            } else {
                let t = ((ny - 0.05) / (bot_y - 0.05)).clamp(0.0, 1.0);
                0.76 * (1.0 - t * t * 0.92)
            };

            let dx = nx.abs() - half_w;
            let dy_top = top_y - ny;
            let dy_bot = ny - bot_y;
            let dist = dx.max(dy_top).max(dy_bot);

            // Smooth anti-aliased edge
            let alpha = ((-dist * s * 0.45) + 0.5).clamp(0.0, 1.0);

            if alpha > 0.01 {
                // Deep emerald-forest base with faceted prism highlight on the upper-left.
                let facet = if nx + ny * 0.45 < 0.0 { 1.0 } else { 0.72 };
                let rim = if dist > -0.10 { 1.18 } else { 1.0 };

                let r = (24.0_f32 * facet * rim + 14.0).clamp(0.0, 255.0) as u8;
                let g = (178.0_f32 * facet * rim + 18.0).clamp(0.0, 255.0) as u8;
                let b = (122.0_f32 * facet * rim + 16.0).clamp(0.0, 255.0) as u8;

                // Inner crisp prism diamond cutout accent
                let diamond = (nx.abs() * 1.45 + (ny - 0.02).abs()).abs();
                let (fr, fg, fb) = if diamond < 0.34 {
                    let inner_blend = ((0.34 - diamond) * 5.0).clamp(0.0, 1.0);
                    (
                        (r as f32 * (1.0 - inner_blend) + 235.0 * inner_blend) as u8,
                        (g as f32 * (1.0 - inner_blend) + 252.0 * inner_blend) as u8,
                        (b as f32 * (1.0 - inner_blend) + 244.0 * inner_blend) as u8,
                    )
                } else {
                    (r, g, b)
                };

                let idx = ((y * size + x) * 4) as usize;
                rgba[idx] = fr;
                rgba[idx + 1] = fg;
                rgba[idx + 2] = fb;
                rgba[idx + 3] = (alpha * 255.0).round() as u8;
            }
        }
    }

    rgba
}

pub fn generate_egui_icon() -> egui::IconData {
    let size = 64u32;
    egui::IconData {
        rgba: generate_prism_icon_rgba(size),
        width: size,
        height: size,
    }
}

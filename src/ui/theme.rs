use egui::{pos2, Color32, Context, FontData, FontFamily, Painter, Pos2, Rect, Stroke};
use elegance::{
    egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily},
    Accent, Palette, Theme, Typography,
};

use crate::model::ThemeMode;

const GEIST_FONT_BYTES: &[u8] = include_bytes!("../../assets/fonts/Geist-Regular.ttf");
const BRAND_EMBLEM_BYTES: &[u8] = include_bytes!("../../assets/brand/mellowray-icon.png");

/// Builds the paired Mellowray palette (`ObsidianForest` dark or `BotanicalPaper` light).
pub fn prism_palette(mode: ThemeMode) -> Palette {
    match mode {
        ThemeMode::ObsidianForest => Palette {
            is_dark: true,
            bg: Color32::from_rgb(0x09, 0x0F, 0x0E),
            card: Color32::from_rgb(0x10, 0x1A, 0x18),
            input_bg: Color32::from_rgb(0x0C, 0x14, 0x12),
            border: Color32::from_rgb(0x1E, 0x30, 0x2C),
            text: Color32::from_rgb(0xED, 0xF2, 0xEF),
            text_muted: Color32::from_rgb(0x91, 0xA3, 0x9C),
            text_faint: Color32::from_rgb(0x5B, 0x6E, 0x67),
            blue: Color32::from_rgb(0x2E, 0x8B, 0xC0),
            blue_hover: Color32::from_rgb(0x22, 0x70, 0x9E),
            green: Color32::from_rgb(0x29, 0xC7, 0x82),
            green_hover: Color32::from_rgb(0x20, 0xA7, 0x6C),
            red: Color32::from_rgb(0xE0, 0x52, 0x52),
            red_hover: Color32::from_rgb(0xBE, 0x3E, 0x3E),
            purple: Color32::from_rgb(0x88, 0x6C, 0xD4),
            purple_hover: Color32::from_rgb(0x70, 0x55, 0xB8),
            amber: Color32::from_rgb(0xE5, 0xA0, 0x32),
            amber_hover: Color32::from_rgb(0xC2, 0x82, 0x1E),
            focus: Color32::from_rgb(0x29, 0xC7, 0x82),
            success: Color32::from_rgb(0x34, 0xD3, 0x99),
            danger: Color32::from_rgb(0xF8, 0x71, 0x71),
            warning: Color32::from_rgb(0xFB, 0xBF, 0x24),
        },
        ThemeMode::BotanicalPaper => Palette {
            is_dark: false,
            bg: Color32::from_rgb(0xF3, 0xF2, 0xEC),
            card: Color32::from_rgb(0xFB, 0xFA, 0xF6),
            input_bg: Color32::from_rgb(0xE9, 0xED, 0xE5),
            border: Color32::from_rgb(0xD5, 0xDC, 0xCF),
            text: Color32::from_rgb(0x1E, 0x2B, 0x23),
            text_muted: Color32::from_rgb(0x56, 0x64, 0x5A),
            text_faint: Color32::from_rgb(0x7A, 0x88, 0x7E),
            blue: Color32::from_rgb(0x28, 0x63, 0x9C),
            blue_hover: Color32::from_rgb(0x1E, 0x4F, 0x7E),
            green: Color32::from_rgb(0x31, 0x6A, 0x4B),
            green_hover: Color32::from_rgb(0x25, 0x53, 0x3A),
            red: Color32::from_rgb(0xB8, 0x3A, 0x3A),
            red_hover: Color32::from_rgb(0x96, 0x2B, 0x2B),
            purple: Color32::from_rgb(0x63, 0x4C, 0xA8),
            purple_hover: Color32::from_rgb(0x50, 0x3B, 0x8C),
            amber: Color32::from_rgb(0xA8, 0x78, 0x3E),
            amber_hover: Color32::from_rgb(0x8A, 0x61, 0x2E),
            focus: Color32::from_rgb(0x31, 0x6A, 0x4B),
            success: Color32::from_rgb(0x2B, 0x74, 0x4E),
            danger: Color32::from_rgb(0xB8, 0x3A, 0x3A),
            warning: Color32::from_rgb(0xA8, 0x78, 0x3E),
        },
    }
}

pub fn prism_theme(mode: ThemeMode) -> Theme {
    let mut theme = Theme::slate();
    theme.palette = prism_palette(mode);
    theme.typography = Typography {
        heading: 18.0,
        body: 13.0,
        button: 13.0,
        label: 12.0,
        small: 11.0,
        monospace: 11.5,
    };
    theme.card_radius = 12.0;
    theme.control_radius = 8.0;
    theme.card_padding = 14.0;
    theme.control_padding_x = 12.0;
    theme.control_padding_y = 6.0;
    theme
}

/// Registers Geist + Phosphor Regular/Fill fonts cleanly once, and installs the paired elegance theme.
pub fn install_prism_fonts_and_theme(ctx: &Context, mode: ThemeMode, reduce_motion: bool) {
    let installed_flag = egui::Id::unique("mellowray_fonts_registered");
    let already = ctx.data(|d| d.get_temp::<bool>(installed_flag).unwrap_or(false));
    if !already {
        ctx.add_font(FontInsert::new(
            "geist-regular",
            FontData::from_static(GEIST_FONT_BYTES),
            vec![InsertFontFamily {
                family: FontFamily::Proportional,
                priority: FontPriority::Highest,
            }],
        ));

        // Register Phosphor Regular & Fill fallback glyphs after Geist.
        ctx.add_font(FontInsert::new(
            "phosphor-regular",
            FontData::from_static(egui_phosphor::Variant::Regular.font_bytes()),
            vec![
                InsertFontFamily {
                    family: FontFamily::Proportional,
                    priority: FontPriority::Lowest,
                },
                InsertFontFamily {
                    family: FontFamily::Name("phosphor-regular".into()),
                    priority: FontPriority::Highest,
                },
            ],
        ));
        ctx.add_font(FontInsert::new(
            "phosphor-fill",
            FontData::from_static(egui_phosphor::Variant::Fill.font_bytes()),
            vec![InsertFontFamily {
                family: FontFamily::Name("phosphor-fill".into()),
                priority: FontPriority::Highest,
            }],
        ));

        ctx.data_mut(|d| d.insert_temp(installed_flag, true));
    }

    prism_theme(mode).install(ctx);
    ctx.all_styles_mut(|s| {
        s.animation_time = if reduce_motion { 0.0 } else { 0.08 };
    });
}

pub fn sidebar_fill(palette: &Palette) -> Color32 {
    if palette.is_dark {
        Color32::from_rgb(0x0D, 0x15, 0x13)
    } else {
        Color32::from_rgb(0x23, 0x37, 0x2C)
    }
}

pub fn sidebar_text(palette: &Palette) -> Color32 {
    if palette.is_dark {
        palette.text
    } else {
        Color32::from_rgb(0xF3, 0xF5, 0xF0)
    }
}

pub fn sidebar_muted(palette: &Palette) -> Color32 {
    if palette.is_dark {
        palette.text_muted
    } else {
        Color32::from_rgb(0xAD, 0xBF, 0xB3)
    }
}

pub fn sidebar_border(palette: &Palette) -> Color32 {
    if palette.is_dark {
        palette.border
    } else {
        Color32::from_rgb(0x32, 0x4C, 0x3E)
    }
}

pub fn primary_accent() -> Accent {
    Accent::Green
}

pub fn get_or_load_brand_texture(ctx: &Context) -> egui::TextureId {
    #[allow(deprecated)]
    let id = egui::Id::new("mellowray_brand_texture_handle");
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return handle.id();
    }
    let color_image = if let Ok(img) = image::load_from_memory(BRAND_EMBLEM_BYTES) {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba.into_raw())
    } else {
        let rgba = crate::tray::generate_prism_icon_rgba(64);
        egui::ColorImage::from_rgba_unmultiplied([64, 64], &rgba)
    };
    let tex = ctx.load_texture(
        "mellowray_emblem",
        color_image,
        egui::TextureOptions::LINEAR,
    );
    let tex_id = tex.id();
    ctx.data_mut(|d| d.insert_temp(id, tex));
    tex_id
}

/// Paints the official Mellowray Prism Mark emblem into `rect`.
pub fn paint_prism_emblem(painter: &Painter, rect: Rect, _accent: Color32, _is_dark_surface: bool) {
    let tex_id = get_or_load_brand_texture(painter.ctx());
    painter.image(
        tex_id,
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// Fallback geometric vector emblem
pub fn paint_procedural_emblem(
    painter: &Painter,
    rect: Rect,
    accent: Color32,
    is_dark_surface: bool,
) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.44;

    let top = pos2(c.x, c.y - r);
    let left_top = pos2(c.x - r * 0.82, c.y - r * 0.46);
    let left_mid = pos2(c.x - r * 0.72, c.y + r * 0.25);
    let bot = pos2(c.x, c.y + r);
    let right_mid = pos2(c.x + r * 0.72, c.y + r * 0.25);
    let right_top = pos2(c.x + r * 0.82, c.y - r * 0.46);

    let shell_fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36);
    painter.add(egui::Shape::convex_polygon(
        vec![top, right_top, right_mid, bot, left_mid, left_top],
        shell_fill,
        Stroke::new(1.5, accent),
    ));

    // Inner prism facet line
    let inner_color = if is_dark_surface {
        Color32::from_rgb(0xD9, 0xFA, 0xEA)
    } else {
        Color32::from_rgb(0xE8, 0xF8, 0xEF)
    };
    let d = r * 0.42;
    painter.add(egui::Shape::convex_polygon(
        vec![
            pos2(c.x, c.y - d),
            pos2(c.x + d * 0.85, c.y + d * 0.15),
            pos2(c.x, c.y + d * 0.85),
            pos2(c.x - d * 0.85, c.y + d * 0.15),
        ],
        Color32::from_rgba_unmultiplied(inner_color.r(), inner_color.g(), inner_color.b(), 45),
        Stroke::new(1.2, inner_color),
    ));
}

pub fn greeting_for_hour(hour: u8) -> &'static str {
    match hour {
        5..=11 => "Good Morning",
        12..=16 => "Good Afternoon",
        17..=21 => "Good Evening",
        _ => "Late Session",
    }
}

pub fn format_duration_hm(seconds: u64) -> String {
    let mins = seconds / 60;
    let h = mins / 60;
    let m = mins % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m")
    }
}

pub fn channel_colors(is_dark: bool) -> (Color32, Color32, Color32) {
    if is_dark {
        (
            Color32::from_rgb(0xEE, 0x6B, 0x6B),
            Color32::from_rgb(0x34, 0xD3, 0x99),
            Color32::from_rgb(0x52, 0xB8, 0xF5),
        )
    } else {
        (
            Color32::from_rgb(0xC9, 0x3B, 0x3B),
            Color32::from_rgb(0x1E, 0x87, 0x56),
            Color32::from_rgb(0x1E, 0x6D, 0xB8),
        )
    }
}

pub fn phosphor_glyph(glyph: &str, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(glyph)
        .family(FontFamily::Name("phosphor-regular".into()))
        .size(size)
        .color(color)
}

pub fn ph_char(glyph: &str) -> char {
    glyph.chars().next().unwrap_or('•')
}

pub fn phosphor_fill_glyph(glyph: &str, size: f32, color: Color32) -> egui::RichText {
    egui::RichText::new(glyph)
        .family(FontFamily::Name("phosphor-fill".into()))
        .size(size)
        .color(color)
}

pub fn pos_lerp(a: Pos2, b: Pos2, t: f32) -> Pos2 {
    pos2(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

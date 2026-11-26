use egui::{pos2, vec2, Color32, CornerRadius, Rect, Response, Sense, Stroke, StrokeKind, Ui};
use egui_phosphor::variants::{fill as ph_fill, regular as ph};
use elegance::{Accent, Badge, BadgeTone, Button, ButtonSize, Slider, Switch, Theme};

use crate::model::{
    ConnectorType, DisplayCapabilityState, MonitorFilterConfig, MonitorInfo, PresetDef,
};

use super::theme::phosphor_glyph;

#[allow(clippy::too_many_arguments)]
pub fn nav_rail_button(
    ui: &mut Ui,
    collapsed: bool,
    active: bool,
    icon_regular: &str,
    icon_fill: &str,
    label: &str,
    sidebar_fg: Color32,
    sidebar_muted: Color32,
    accent: Color32,
) -> Response {
    let width = ui.available_width();
    let height = 36.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    let hover_t = ui
        .ctx()
        .animate_bool_responsive(response.id.with("hover"), response.hovered());
    let active_t = ui
        .ctx()
        .animate_bool_responsive(response.id.with("active"), active);

    let bg = if active {
        Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 34)
    } else if hover_t > 0.01 {
        Color32::from_rgba_unmultiplied(255, 255, 255, (16.0 * hover_t) as u8)
    } else {
        Color32::TRANSPARENT
    };

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(8), bg);

    if active_t > 0.05 {
        let bar_h = 16.0 * active_t;
        let bar = Rect::from_center_size(pos2(rect.min.x + 3.0, rect.center().y), vec2(3.0, bar_h));
        painter.rect_filled(bar, CornerRadius::same(2), accent);
    }

    let icon_color = if active {
        accent
    } else if response.hovered() {
        sidebar_fg
    } else {
        sidebar_muted
    };
    let text_color = if active || response.hovered() {
        sidebar_fg
    } else {
        sidebar_muted
    };

    let icon_str = if active { icon_fill } else { icon_regular };
    let icon_galley = ui.painter().layout_no_wrap(
        icon_str.to_string(),
        egui::FontId::new(
            16.5,
            egui::FontFamily::Name(
                if active {
                    "phosphor-fill"
                } else {
                    "phosphor-regular"
                }
                .into(),
            ),
        ),
        icon_color,
    );

    if collapsed {
        let pos = pos2(
            rect.center().x - icon_galley.size().x * 0.5,
            rect.center().y - icon_galley.size().y * 0.5,
        );
        painter.galley(pos, icon_galley, icon_color);
    } else {
        let icon_pos = pos2(
            rect.min.x + 12.0,
            rect.center().y - icon_galley.size().y * 0.5,
        );
        painter.galley(icon_pos, icon_galley, icon_color);

        let text_galley = ui.painter().layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(13.0),
            text_color,
        );
        let text_pos = pos2(
            rect.min.x + 36.0,
            rect.center().y - text_galley.size().y * 0.5,
        );
        painter.galley(text_pos, text_galley, text_color);
    }

    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(1.0),
            CornerRadius::same(8),
            Stroke::new(1.5, accent),
            StrokeKind::Inside,
        );
    }

    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if collapsed {
        response.on_hover_text(label)
    } else {
        response
    }
}

pub fn capability_badge(ui: &mut Ui, cap: &DisplayCapabilityState) {
    let (label, tone) = match cap {
        DisplayCapabilityState::Supported => ("Gamma LUT", BadgeTone::Ok),
        DisplayCapabilityState::Applying => ("Applying", BadgeTone::Info),
        DisplayCapabilityState::AppliedBestEffort {
            readback_verified: true,
        } => ("Gamma LUT Active", BadgeTone::Ok),
        DisplayCapabilityState::AppliedBestEffort {
            readback_verified: false,
        } => ("Gamma LUT (Unverified)", BadgeTone::Warning),
        DisplayCapabilityState::SoftwareOverlayActive { .. } => {
            ("Software Overlay", BadgeTone::Info)
        }
        DisplayCapabilityState::HdrOrAcmBlocked { .. } => ("HDR / ACM active", BadgeTone::Warning),
        DisplayCapabilityState::Unsupported { .. } => ("Unsupported", BadgeTone::Danger),
        DisplayCapabilityState::TemporarilyUnavailable { .. } => {
            ("Unavailable", BadgeTone::Warning)
        }
        DisplayCapabilityState::ApplyFailed { .. } => ("Apply failed", BadgeTone::Danger),
        DisplayCapabilityState::Unknown => ("Probing", BadgeTone::Neutral),
    };

    let resp = ui.add(Badge::new(label, tone));
    if let Some(detail) = cap.detail() {
        resp.on_hover_text(detail);
    }
}

pub fn connector_icon(connector: ConnectorType) -> &'static str {
    match connector {
        ConnectorType::Internal => ph::LAPTOP,
        ConnectorType::Hdmi | ConnectorType::DisplayPort => ph::MONITOR,
        ConnectorType::Dvi | ConnectorType::Vga | ConnectorType::Unknown => ph::DESKTOP,
    }
}

pub fn preset_icon(id: &str) -> &'static str {
    match id {
        "off" => ph::CIRCLE,
        "daylight_shield" | "bluelight_shield" => ph::SHIELD_CHECK,
        "deep_focus" | "bluelight_max" => ph::SHIELD_PLUS,
        "mint_relief" => ph::LEAF,
        "paper_comfort" | "paper_matte" | "classic_paper" => ph::BOOK_OPEN,
        "evening_winddown" | "cool_slate" => ph::CODE,
        "late_night" | "warm_night" => ph::MOON,
        _ => ph::SLIDERS_HORIZONTAL,
    }
}

pub fn preset_tile(ui: &mut Ui, preset: &PresetDef, selected: bool, width: f32) -> Response {
    let theme = Theme::current(ui.ctx());
    let p = &theme.palette;
    let height = 74.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());

    let hover_t = ui
        .ctx()
        .animate_bool_responsive(response.id.with("h"), response.hovered());

    let bg = if selected {
        if !p.is_dark {
            Color32::from_rgb(0xE1, 0xEB, 0xDD)
        } else {
            p.depth_tint(p.card, 0.06)
        }
    } else if hover_t > 0.01 {
        p.depth_tint(p.card, 0.03 * hover_t)
    } else {
        p.card
    };

    let stroke = if selected {
        Stroke::new(1.5, p.focus)
    } else if response.hovered() {
        Stroke::new(1.0, p.text_faint)
    } else {
        Stroke::new(1.0, p.border)
    };

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(10), bg);
    painter.rect_stroke(rect, CornerRadius::same(10), stroke, StrokeKind::Inside);

    // Real computed tint swatch dot
    let swatch = Color32::from_rgb(
        preset.preview_rgb[0],
        preset.preview_rgb[1],
        preset.preview_rgb[2],
    );
    let dot_center = pos2(rect.min.x + 17.0, rect.min.y + 17.0);
    painter.circle_filled(dot_center, 6.5, swatch);
    painter.circle_stroke(dot_center, 6.5, Stroke::new(1.0, p.border));

    // Icon next to swatch
    let icon_g = ui.painter().layout_no_wrap(
        preset_icon(&preset.id).to_string(),
        egui::FontId::new(13.0, egui::FontFamily::Name("phosphor-regular".into())),
        if selected { p.focus } else { p.text_muted },
    );
    painter.galley(
        pos2(rect.min.x + 30.0, rect.min.y + 10.5),
        icon_g,
        p.text_muted,
    );

    if selected {
        let check_g = ui.painter().layout_no_wrap(
            ph_fill::CHECK_CIRCLE.to_string(),
            egui::FontId::new(15.0, egui::FontFamily::Name("phosphor-fill".into())),
            p.focus,
        );
        painter.galley(pos2(rect.max.x - 24.0, rect.min.y + 9.0), check_g, p.focus);
    } else if !preset.is_builtin {
        let badge_g = ui.painter().layout_no_wrap(
            "Custom".to_string(),
            egui::FontId::proportional(10.0),
            p.text_faint,
        );
        painter.galley(
            pos2(rect.max.x - badge_g.size().x - 10.0, rect.min.y + 10.0),
            badge_g,
            p.text_faint,
        );
    }

    let name_g = ui.painter().layout(
        preset.name.clone(),
        egui::FontId::proportional(12.5),
        p.text,
        width - 22.0,
    );
    painter.galley(pos2(rect.min.x + 11.0, rect.min.y + 28.0), name_g, p.text);

    let tag_g = ui.painter().layout(
        preset.tagline.clone(),
        egui::FontId::proportional(10.5),
        p.text_muted,
        width - 22.0,
    );
    painter.galley(
        pos2(rect.min.x + 11.0, rect.min.y + 45.0),
        tag_g,
        p.text_muted,
    );

    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(2.0),
            CornerRadius::same(9),
            Stroke::new(1.5, p.focus),
            StrokeKind::Inside,
        );
    }

    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, &preset.name)
    });
    response.on_hover_text(&preset.description)
}

/// Renders a compact, selectable monitor card with real status, live tint bar, and per-display switch.
pub fn monitor_card(
    ui: &mut Ui,
    index: usize,
    monitor: &MonitorInfo,
    cfg: &mut MonitorFilterConfig,
    selected: bool,
    width: f32,
) -> (bool, bool) {
    let theme = Theme::current(ui.ctx());
    let p = &theme.palette;

    let mut clicked_select = false;
    let mut toggled_enable = false;

    let stroke = if selected {
        Stroke::new(1.5, p.focus)
    } else {
        Stroke::new(1.0, p.border)
    };
    let fill = if selected {
        p.depth_tint(p.card, 0.05)
    } else {
        p.card
    };

    let frame = egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(12));

    let inner_w = (width - 24.0).max(160.0);
    let resp = frame.show(ui, |ui| {
        ui.set_min_width(inner_w);
        ui.set_max_width(inner_w);
        ui.horizontal(|ui| {
            ui.set_max_width(inner_w);
            ui.label(phosphor_glyph(
                connector_icon(monitor.connector),
                15.0,
                if selected { p.focus } else { p.text_muted },
            ));
            let title = if monitor.friendly_name.len() > 22 {
                format!("{}...", &monitor.friendly_name[..20])
            } else {
                monitor.friendly_name.clone()
            };
            if ui
                .add(
                    egui::Label::new(
                        egui::RichText::new(format!("#{} {}", index + 1, title))
                            .size(13.0)
                            .strong()
                            .color(p.text),
                    )
                    .sense(Sense::click()),
                )
                .clicked()
            {
                clicked_select = true;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let sw = ui.add(
                    Switch::new(
                        &mut cfg.enabled,
                        format!("Filter {}", monitor.friendly_name),
                    )
                    .hide_label()
                    .accent(super::theme::primary_accent())
                    .enabled(!monitor.color_mgmt.blocks_legacy_gamma()),
                );
                if sw.changed() {
                    toggled_enable = true;
                }
            });
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let hz = if monitor.geometry.refresh_rate > 0 {
                format!(" • {} Hz", monitor.geometry.refresh_rate)
            } else {
                String::new()
            };
            let primary = if monitor.geometry.is_primary {
                " • Primary"
            } else {
                ""
            };
            let meta = format!(
                "{} • {}×{}{}{}",
                monitor.connector.label(),
                monitor.geometry.width,
                monitor.geometry.height,
                hz,
                primary
            );
            if ui
                .add(
                    egui::Label::new(egui::RichText::new(meta).size(11.0).color(p.text_muted))
                        .sense(Sense::click()),
                )
                .clicked()
            {
                clicked_select = true;
            }
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            capability_badge(ui, &monitor.capability);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(Button::new("Select").outline().size(ButtonSize::Small))
                    .clicked()
                {
                    clicked_select = true;
                }
            });
        });

        ui.add_space(6.0);
        // Live computed tint bar
        let bar_w = ui.available_width();
        let (bar_rect, bar_resp) = ui.allocate_exact_size(vec2(bar_w, 5.0), Sense::click());
        if bar_resp.clicked() {
            clicked_select = true;
        }
        let bar_color = if monitor.color_mgmt.blocks_legacy_gamma() {
            p.warning
        } else if cfg.enabled && cfg.preset_id != "off" && cfg.intensity > 0.01 {
            let eff_i = cfg.intensity;
            let r = ((1.0 - (1.0 - cfg.r_gain) * eff_i)
                * (1.0 - (1.0 - cfg.brightness) * eff_i)
                * 245.0)
                .clamp(60.0, 255.0) as u8;
            let g = ((1.0 - (1.0 - cfg.g_gain) * eff_i)
                * (1.0 - (1.0 - cfg.brightness) * eff_i)
                * 245.0)
                .clamp(60.0, 255.0) as u8;
            let b = ((1.0 - (1.0 - cfg.b_gain) * eff_i)
                * (1.0 - (1.0 - cfg.brightness) * eff_i)
                * 245.0)
                .clamp(40.0, 255.0) as u8;
            Color32::from_rgb(r, g, b)
        } else {
            p.border
        };
        ui.painter()
            .rect_filled(bar_rect, CornerRadius::same(3), bar_color);
    });

    if resp.response.interact(Sense::click()).clicked() {
        clicked_select = true;
    }

    (clicked_select, toggled_enable)
}

/// Precision slider row with label, tabular numeric readout, elegance Slider, and discoverable Reset button.
pub fn precision_slider_row(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_value: f32,
    unit_fmt: impl Fn(f32) -> String,
    accent: Accent,
) -> bool {
    let theme = Theme::current(ui.ctx());
    let p = &theme.palette;
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).size(12.5).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let is_default = (*value - default_value).abs() < 0.005;
            if !is_default
                && ui
                    .add(
                        Button::icon(elegance::glyphs::REFRESH, format!("Reset {label}"))
                            .outline()
                            .size(ButtonSize::Small),
                    )
                    .on_hover_text(format!("Reset {label} to default"))
                    .clicked()
            {
                *value = default_value;
                changed = true;
            }
            ui.label(
                egui::RichText::new(unit_fmt(*value))
                    .monospace()
                    .size(11.5)
                    .color(p.text_muted),
            );
        });
    });

    if ui
        .add(Slider::new(value, range).accent(accent).step(0.01))
        .changed()
    {
        changed = true;
    }

    changed
}

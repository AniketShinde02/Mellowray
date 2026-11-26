use egui::{vec2, CornerRadius, RichText, Stroke, Ui};
use egui_phosphor::variants::regular as ph;
use elegance::{Accent, Button, ButtonSize, Modal, TextInput, Theme};

use crate::model::{compute_preview_rgb, AppConfig, MonitorId, MonitorInfo, PresetDef};
use crate::ui::components::{preset_icon, preset_tile};
use crate::ui::theme::{ph_char, phosphor_glyph};
use crate::ui::views::home_view::apply_preset_with_link;

pub struct PresetsViewState {
    pub inspected_id: String,
    pub create_modal_open: bool,
    pub new_name: String,
    pub new_tagline: String,
    pub new_description: String,
    pub error_msg: Option<String>,
}

impl Default for PresetsViewState {
    fn default() -> Self {
        Self {
            inspected_id: "bluelight_shield".to_string(),
            create_modal_open: false,
            new_name: String::new(),
            new_tagline: "Custom Display Mode".to_string(),
            new_description: "Saved from current monitor LUT calibration.".to_string(),
            error_msg: None,
        }
    }
}

pub enum PresetsAction {
    None,
    ConfigEdited { smooth: bool },
}

pub fn render_presets_view(
    ui: &mut Ui,
    state: &mut PresetsViewState,
    config: &mut AppConfig,
    monitors: &[MonitorInfo],
    selected_monitor_id: &MonitorId,
    all_presets: &[PresetDef],
) -> PresetsAction {
    let mut action = PresetsAction::None;
    let theme = Theme::current(ui.ctx());
    let p = theme.palette.clone();
    let avail_w = ui.available_width();

    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Presets Library")
                    .size(16.0)
                    .strong()
                    .color(p.text),
            );
            ui.label(
                RichText::new("Built-in calibrated curves plus your custom saved LUT presets.")
                    .size(12.0)
                    .color(p.text_muted),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    Button::icon_text(ph_char(ph::PLUS), "Create Custom")
                        .accent(Accent::Green)
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                state.create_modal_open = true;
                state.error_msg = None;
            }
        });
    });

    ui.add_space(12.0);

    let tile_gap = 10.0;
    let cols = if avail_w >= 610.0 {
        4
    } else if avail_w >= 460.0 {
        3
    } else {
        2
    };
    let tile_w = ((avail_w - tile_gap * (cols as f32 - 1.0)) / cols as f32).max(140.0);

    let active_preset_id = config
        .active_profile()
        .and_then(|prof| prof.per_monitor.get(selected_monitor_id))
        .map(|c| c.preset_id.clone())
        .unwrap_or_else(|| "bluelight_shield".to_string());

    for row in all_presets.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tile_gap;
            for preset in row {
                let is_active = preset.id == active_preset_id;
                if preset_tile(ui, preset, is_active, tile_w).clicked() {
                    state.inspected_id = preset.id.clone();
                    apply_preset_with_link(config, monitors, selected_monitor_id, preset);
                    action = PresetsAction::ConfigEdited { smooth: true };
                }
            }
        });
        ui.add_space(8.0);
    }

    ui.add_space(12.0);

    // Inspected preset detail panel
    if let Some(inspected) = all_presets
        .iter()
        .find(|pr| pr.id == state.inspected_id)
        .or_else(|| all_presets.iter().find(|pr| pr.id == active_preset_id))
    {
        let card_inner_w = (avail_w - 28.0).max(200.0);
        egui::Frame::new()
            .fill(p.card)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width(card_inner_w);
                ui.set_max_width(card_inner_w);
                ui.horizontal(|ui| {
                    let swatch = egui::Color32::from_rgb(
                        inspected.preview_rgb[0],
                        inspected.preview_rgb[1],
                        inspected.preview_rgb[2],
                    );
                    let (badge_rect, _) =
                        ui.allocate_exact_size(vec2(38.0, 38.0), egui::Sense::hover());
                    ui.painter().rect(
                        badge_rect,
                        CornerRadius::same(10),
                        swatch.gamma_multiply(0.22),
                        Stroke::new(1.0, p.green.gamma_multiply(0.5)),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        preset_icon(&inspected.id),
                        egui::FontId::new(18.0, egui::FontFamily::Name("phosphor-regular".into())),
                        p.text,
                    );

                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&inspected.name)
                                .size(15.0)
                                .strong()
                                .color(p.text),
                        );
                        ui.label(RichText::new(&inspected.tagline).size(12.0).color(p.green));
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !inspected.is_builtin
                            && ui
                                .add(
                                    Button::icon_text(ph_char(ph::TRASH), "Delete")
                                        .accent(Accent::Red)
                                        .outline()
                                        .size(ButtonSize::Small),
                                )
                                .clicked()
                        {
                            config.custom_presets.retain(|cp| cp.id != inspected.id);
                            state.inspected_id = "bluelight_shield".to_string();
                            action = PresetsAction::ConfigEdited { smooth: false };
                        }
                        if ui
                            .add(
                                Button::new("Apply to All Displays")
                                    .accent(Accent::Green)
                                    .size(ButtonSize::Small),
                            )
                            .clicked()
                        {
                            if let Some(prof) = config.active_profile_mut() {
                                for m in monitors {
                                    let entry = prof.per_monitor.entry(m.id.clone()).or_default();
                                    inspected.apply_to(entry, true);
                                }
                            }
                            action = PresetsAction::ConfigEdited { smooth: true };
                        }
                    });
                });

                ui.add_space(8.0);
                ui.label(
                    RichText::new(&inspected.description)
                        .size(12.5)
                        .color(p.text_muted),
                );
                ui.add_space(10.0);

                let chip_items = [
                    ("Red", format!("{:.0}%", inspected.r_gain * 100.0)),
                    ("Green", format!("{:.0}%", inspected.g_gain * 100.0)),
                    ("Blue", format!("{:.0}%", inspected.b_gain * 100.0)),
                    ("Gamma", format!("{:.2}", inspected.gamma)),
                    (
                        "Brightness",
                        format!("{:.0}%", inspected.brightness * 100.0),
                    ),
                    (
                        "Black Lift",
                        format!("{:.1}%", inspected.black_lift * 100.0),
                    ),
                    (
                        "Tint",
                        if inspected.tint_strength > 0.005 {
                            format!(
                                "{:.0}° @ {:.0}%",
                                inspected.tint_hue,
                                inspected.tint_strength * 100.0
                            )
                        } else {
                            "None".to_string()
                        },
                    ),
                ];
                let chip_cols = if card_inner_w >= 540.0 { 4 } else { 3 };
                for chunk in chip_items.chunks(chip_cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        for (lbl, val) in chunk {
                            param_chip(ui, &p, lbl, val.clone());
                        }
                    });
                    ui.add_space(6.0);
                }
            });
    }

    // Create Custom Preset Modal
    if state.create_modal_open {
        let mut open = state.create_modal_open;
        let mut do_save = false;
        Modal::new("create_custom_preset_modal", &mut open)
            .heading("Save Custom Preset")
            .subtitle("Captures the currently selected monitor's active RGB, gamma, brightness, and tint settings.")
            .max_width(430.0)
            .footer(|ui| {
                if ui
                    .add(Button::new("Save Preset").accent(Accent::Green).size(ButtonSize::Small))
                    .clicked()
                {
                    do_save = true;
                }
                if ui
                    .add(Button::new("Cancel").outline().size(ButtonSize::Small))
                    .clicked()
                {
                    state.create_modal_open = false;
                }
            })
            .show(ui.ctx(), |ui| {
                ui.add(
                    TextInput::new(&mut state.new_name)
                        .label("Preset Name")
                        .hint("e.g. Evening Obsidian"),
                );
                ui.add_space(8.0);
                ui.add(
                    TextInput::new(&mut state.new_tagline)
                        .label("Short Tagline")
                        .hint("e.g. Soft warm reading mode"),
                );
                ui.add_space(8.0);
                ui.add(
                    TextInput::new(&mut state.new_description)
                        .label("Description"),
                );
                if let Some(err) = &state.error_msg {
                    ui.add_space(6.0);
                    ui.label(RichText::new(err).size(11.5).color(p.danger));
                }
            });

        if !open {
            state.create_modal_open = false;
        }
        if do_save {
            let trimmed = state.new_name.trim();
            if trimmed.is_empty() {
                state.error_msg = Some("Preset name cannot be empty.".to_string());
            } else {
                let base_cfg = config
                    .active_profile()
                    .and_then(|prof| prof.per_monitor.get(selected_monitor_id))
                    .cloned()
                    .unwrap_or_default();
                let slug: String = trimmed
                    .to_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect();
                let id = format!("custom_{}_{}", slug, config.custom_presets.len() + 1);
                let new_preset = PresetDef {
                    id: id.clone(),
                    name: trimmed.to_string(),
                    tagline: state.new_tagline.trim().to_string(),
                    description: state.new_description.trim().to_string(),
                    is_builtin: false,
                    r_gain: base_cfg.r_gain,
                    g_gain: base_cfg.g_gain,
                    b_gain: base_cfg.b_gain,
                    gamma: base_cfg.gamma,
                    brightness: base_cfg.brightness,
                    black_lift: base_cfg.black_lift,
                    tint_hue: base_cfg.tint_hue,
                    tint_strength: base_cfg.tint_strength,
                    highlight_soften: base_cfg.highlight_soften,
                    cct: base_cfg.cct,
                    duv: base_cfg.duv,
                    preview_rgb: compute_preview_rgb(
                        base_cfg.r_gain,
                        base_cfg.g_gain,
                        base_cfg.b_gain,
                        base_cfg.brightness,
                        base_cfg.black_lift,
                        base_cfg.tint_hue,
                        base_cfg.tint_strength,
                    ),
                }
                .sanitized();

                config.custom_presets.push(new_preset.clone());
                apply_preset_with_link(config, monitors, selected_monitor_id, &new_preset);
                state.inspected_id = id;
                state.new_name.clear();
                state.create_modal_open = false;
                action = PresetsAction::ConfigEdited { smooth: false };
            }
        }
    }

    action
}

fn param_chip(ui: &mut Ui, p: &elegance::Palette, label: &str, value: String) {
    egui::Frame::new()
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(9, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(phosphor_glyph(
                    ph::CHECK_CIRCLE,
                    11.0,
                    p.green,
                )));
                ui.label(
                    RichText::new(format!("{label}: "))
                        .size(11.0)
                        .color(p.text_muted),
                );
                ui.label(RichText::new(value).size(11.0).strong().color(p.text));
            });
        });
}

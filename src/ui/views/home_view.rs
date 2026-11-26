use std::collections::HashMap;

use egui::{vec2, Pos2, RichText, Stroke, Ui};
use egui_phosphor::variants::regular as ph;
use elegance::{Accent, Button, ButtonSize, Card, SegmentedControl, SegmentedSize, Select, Theme};

use crate::color::GammaRamp;
use crate::model::{AppConfig, LinkMode, MonitorFilterConfig, MonitorId, MonitorInfo, PresetDef};
use crate::ui::components::{
    capability_badge, monitor_card, precision_slider_row, preset_icon, preset_tile,
};
use crate::ui::lut_graph::{render_lut_graph, LutPlotMode};
use crate::ui::theme::{format_duration_hm, ph_char, phosphor_glyph};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeNavTarget {
    Displays,
    Presets,
}

pub enum HomeAction {
    None,
    EditMonitor(MonitorId),
    ConfigEdited { smooth: bool },
    EmergencyReset,
    IdentifyScreens,
    Navigate(HomeNavTarget),
}

#[allow(clippy::too_many_arguments)]
pub fn render_home_view(
    ui: &mut Ui,
    config: &mut AppConfig,
    monitors: &[MonitorInfo],
    baselines: &HashMap<MonitorId, GammaRamp>,
    selected_monitor_id: &mut MonitorId,
    all_presets: &[PresetDef],
    lut_mode: &mut LutPlotMode,
    foreground_app: Option<&str>,
) -> HomeAction {
    let mut action = HomeAction::None;
    let theme = Theme::current(ui.ctx());
    let p = theme.palette.clone();
    let avail_w = ui.available_width();

    // Ensure selected monitor resolves sensibly.
    if !monitors.is_empty() && !monitors.iter().any(|m| &m.id == selected_monitor_id) {
        *selected_monitor_id = monitors[0].id.clone();
    }

    let selected_info = monitors.iter().find(|m| &m.id == selected_monitor_id);

    // Read active monitor filter config snapshot for summary cards.
    let mut current_cfg = config
        .active_profile()
        .and_then(|prof| prof.per_monitor.get(selected_monitor_id))
        .cloned()
        .unwrap_or_default();

    let supported_count = monitors
        .iter()
        .filter(|m| !m.color_mgmt.blocks_legacy_gamma() || m.capability.is_actively_filtering())
        .count();
    let active_filtered_count = monitors
        .iter()
        .filter(|m| {
            if (m.color_mgmt.blocks_legacy_gamma() && !m.capability.is_actively_filtering())
                || !config.master_enabled
            {
                return false;
            }
            let c = config
                .active_profile()
                .and_then(|prof| prof.per_monitor.get(&m.id))
                .cloned()
                .unwrap_or_default();
            c.enabled && c.preset_id != "off" && c.intensity > 0.01
        })
        .count();

    // -------------------------------------------------------------------------
    // ROW 1: Active Preset Card + Measured Activity & Link Mode Card
    // -------------------------------------------------------------------------
    let active_preset = all_presets
        .iter()
        .find(|pr| pr.id == current_cfg.preset_id)
        .or_else(|| all_presets.first());

    let preset_options: Vec<(String, String)> = all_presets
        .iter()
        .map(|pr| (pr.id.clone(), pr.name.clone()))
        .collect();

    let two_col = avail_w >= 610.0;
    let gap = 12.0;

    if two_col {
        let left_w = ((avail_w - gap) * 0.57).max(320.0);
        let right_w = (avail_w - gap - left_w).max(220.0);
        ui.horizontal_top(|ui| {
            ui.set_min_width(avail_w);
            ui.allocate_ui_with_layout(
                vec2(left_w, 10.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    render_active_preset_card(
                        ui,
                        &p,
                        &mut current_cfg,
                        active_preset,
                        &preset_options,
                        all_presets,
                        config,
                        selected_monitor_id,
                        &mut action,
                    );
                },
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                vec2(right_w, 10.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    render_session_summary_card(
                        ui,
                        &p,
                        config,
                        monitors.len(),
                        supported_count,
                        active_filtered_count,
                        foreground_app,
                        &mut action,
                    );
                },
            );
        });
    } else {
        render_active_preset_card(
            ui,
            &p,
            &mut current_cfg,
            active_preset,
            &preset_options,
            all_presets,
            config,
            selected_monitor_id,
            &mut action,
        );
        ui.add_space(12.0);
        render_session_summary_card(
            ui,
            &p,
            config,
            monitors.len(),
            supported_count,
            active_filtered_count,
            foreground_app,
            &mut action,
        );
    }

    ui.add_space(12.0);

    // -------------------------------------------------------------------------
    // ROW 2: Presets Strip (Responsive Grid)
    // -------------------------------------------------------------------------
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(ph::STACK, 15.0, p.green)));
            ui.label(RichText::new("Presets").size(14.0).strong().color(p.text));
            ui.label(
                RichText::new(format!("({} available)", all_presets.len()))
                    .size(11.5)
                    .color(p.text_muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(Button::new("View All").outline().size(ButtonSize::Small))
                    .clicked()
                {
                    action = HomeAction::Navigate(HomeNavTarget::Presets);
                }
            });
        });
        ui.add_space(8.0);

        let inner_w = ui.available_width().max(200.0);
        let tile_gap = 8.0;
        let cols = if inner_w >= 610.0 {
            4
        } else if inner_w >= 460.0 {
            3
        } else {
            2
        };
        let tile_w = ((inner_w - tile_gap * (cols as f32 - 1.0)) / cols as f32).max(140.0);

        // Display first 8 presets on Home so grid stays compact and balanced.
        let shown: Vec<&PresetDef> = all_presets.iter().take(8).collect();
        for row in shown.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tile_gap;
                for preset in row {
                    let selected = current_cfg.preset_id == preset.id;
                    if preset_tile(ui, preset, selected, tile_w).clicked() {
                        apply_preset_with_link(config, monitors, selected_monitor_id, preset);
                        action = HomeAction::ConfigEdited { smooth: true };
                    }
                }
            });
            ui.add_space(6.0);
        }
    });

    ui.add_space(12.0);

    // -------------------------------------------------------------------------
    // ROW 3: Connected Displays + Live 256-LUT Graph
    // -------------------------------------------------------------------------
    if avail_w >= 640.0 {
        let left_w = ((avail_w - gap) * 0.52).max(290.0);
        let right_w = (avail_w - gap - left_w).max(260.0);
        ui.horizontal_top(|ui| {
            ui.set_min_width(avail_w);
            ui.allocate_ui_with_layout(
                vec2(left_w, 10.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    render_displays_strip_card(
                        ui,
                        &p,
                        config,
                        monitors,
                        selected_monitor_id,
                        &mut action,
                    );
                },
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                vec2(right_w, 10.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    render_lut_card(ui, &p, &current_cfg, selected_info, baselines, lut_mode);
                },
            );
        });
    } else {
        render_displays_strip_card(ui, &p, config, monitors, selected_monitor_id, &mut action);
        ui.add_space(12.0);
        render_lut_card(ui, &p, &current_cfg, selected_info, baselines, lut_mode);
    }

    ui.add_space(12.0);

    // -------------------------------------------------------------------------
    // ROW 4: Quick Fine Adjust Strip
    // -------------------------------------------------------------------------
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(
                ph::SLIDERS_HORIZONTAL,
                15.0,
                p.green,
            )));
            ui.label(
                RichText::new("Quick Adjust")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
            if let Some(m) = selected_info {
                ui.label(
                    RichText::new(format!(
                        "— {}",
                        if config.link_mode == LinkMode::AllControls {
                            "All Linked Displays".to_string()
                        } else {
                            m.friendly_name.clone()
                        }
                    ))
                    .size(11.5)
                    .color(p.text_muted),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        Button::new("Emergency Reset")
                            .outline()
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    action = HomeAction::EmergencyReset;
                }
                if ui
                    .add(Button::new("Full Tuning").outline().size(ButtonSize::Small))
                    .clicked()
                {
                    action = HomeAction::Navigate(HomeNavTarget::Displays);
                }
            });
        });
        ui.add_space(8.0);

        // Refresh mutable snapshot before quick sliders.
        let mut edit_cfg = config
            .active_profile()
            .and_then(|prof| prof.per_monitor.get(selected_monitor_id))
            .cloned()
            .unwrap_or_default();

        let mut edited = false;
        let inner_w = ui.available_width().max(220.0);
        if inner_w >= 540.0 {
            let col_w = (inner_w - 12.0) * 0.5;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(col_w, 10.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        edited |= precision_slider_row(
                            ui,
                            "Brightness",
                            &mut edit_cfg.brightness,
                            0.35..=1.0,
                            0.96,
                            |v| format!("{:.0}%", v * 100.0),
                            Accent::Green,
                        );
                        ui.add_space(6.0);
                        edited |= precision_slider_row(
                            ui,
                            "Gamma",
                            &mut edit_cfg.gamma,
                            0.70..=1.50,
                            1.00,
                            |v| format!("{v:.2}"),
                            Accent::Green,
                        );
                    },
                );
                ui.add_space(12.0);
                ui.allocate_ui_with_layout(
                    vec2(col_w, 10.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        edited |= precision_slider_row(
                            ui,
                            "Blue Reduction",
                            &mut edit_cfg.b_gain,
                            0.25..=1.0,
                            1.0,
                            |v| format!("{:.0}%", v * 100.0),
                            Accent::Sky,
                        );
                        ui.add_space(6.0);
                        edited |= precision_slider_row(
                            ui,
                            "Tint Hue",
                            &mut edit_cfg.tint_hue,
                            0.0..=360.0,
                            145.0,
                            |v| format!("{v:.0}°"),
                            Accent::Amber,
                        );
                    },
                );
            });
        } else {
            edited |= precision_slider_row(
                ui,
                "Brightness",
                &mut edit_cfg.brightness,
                0.35..=1.0,
                0.96,
                |v| format!("{:.0}%", v * 100.0),
                Accent::Green,
            );
            ui.add_space(4.0);
            edited |= precision_slider_row(
                ui,
                "Gamma",
                &mut edit_cfg.gamma,
                0.70..=1.50,
                1.00,
                |v| format!("{v:.2}"),
                Accent::Green,
            );
            ui.add_space(4.0);
            edited |= precision_slider_row(
                ui,
                "Blue Channel",
                &mut edit_cfg.b_gain,
                0.25..=1.0,
                1.0,
                |v| format!("{:.0}%", v * 100.0),
                Accent::Sky,
            );
            ui.add_space(4.0);
            edited |= precision_slider_row(
                ui,
                "Tint Hue",
                &mut edit_cfg.tint_hue,
                0.0..=360.0,
                145.0,
                |v| format!("{v:.0}°"),
                Accent::Amber,
            );
        }

        if edited {
            write_monitor_config_with_link(config, monitors, selected_monitor_id, edit_cfg);
            action = HomeAction::ConfigEdited { smooth: false };
        }
    });

    action
}

#[allow(clippy::too_many_arguments)]
fn render_active_preset_card(
    ui: &mut Ui,
    p: &elegance::Palette,
    current_cfg: &mut MonitorFilterConfig,
    active_preset: Option<&PresetDef>,
    preset_options: &[(String, String)],
    all_presets: &[PresetDef],
    config: &mut AppConfig,
    selected_monitor_id: &MonitorId,
    action: &mut HomeAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_min_height(126.0);
        let mut selected_preset_id = current_cfg.preset_id.clone();

        ui.horizontal(|ui| {
            // Soft circular preset halo
            let (halo_rect, _) = ui.allocate_exact_size(vec2(44.0, 44.0), egui::Sense::hover());
            let tint = active_preset.map_or(p.green, |pr| {
                egui::Color32::from_rgb(pr.preview_rgb[0], pr.preview_rgb[1], pr.preview_rgb[2])
            });
            ui.painter()
                .circle_filled(halo_rect.center(), 22.0, p.green.gamma_multiply(0.16));
            ui.painter().circle_stroke(
                halo_rect.center(),
                21.5,
                Stroke::new(1.0, p.green.gamma_multiply(0.45)),
            );
            let glyph = preset_icon(&selected_preset_id);
            ui.painter().text(
                halo_rect.center(),
                egui::Align2::CENTER_CENTER,
                glyph,
                egui::FontId::new(20.0, egui::FontFamily::Name("phosphor-regular".into())),
                if selected_preset_id == "off" {
                    p.text_muted
                } else {
                    tint
                },
            );

            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("ACTIVE PRESET")
                        .size(10.0)
                        .strong()
                        .color(p.text_muted),
                );
                let select_resp = ui.add(
                    Select::new("home_preset_select", &mut selected_preset_id)
                        .options(preset_options.iter().cloned())
                        .width(210.0)
                        .size(ButtonSize::Small),
                );
                if select_resp.changed() {
                    if let Some(chosen) = all_presets.iter().find(|pr| pr.id == selected_preset_id)
                    {
                        chosen.apply_to(current_cfg, true);
                        // Persist immediately across active profile according to link mode is handled by caller if edited.
                        let link_mode = config.link_mode;
                        if let Some(prof) = config.active_profile_mut() {
                            if link_mode != LinkMode::Off {
                                for v in prof.per_monitor.values_mut() {
                                    chosen.apply_to(v, true);
                                }
                            }
                            prof.per_monitor
                                .insert(selected_monitor_id.clone(), current_cfg.clone());
                        }
                        *action = HomeAction::ConfigEdited { smooth: true };
                    }
                }
                let tagline = active_preset
                    .map(|pr| pr.tagline.as_str())
                    .unwrap_or("Custom LUT tuning");
                ui.label(RichText::new(tagline).size(11.5).color(p.text_muted));
            });
        });

        ui.add_space(10.0);

        let mut strength_pct = (current_cfg.intensity * 100.0).round();
        let slider_resp = ui.add(
            elegance::PercentSlider::new(&mut strength_pct)
                .label("Filter Strength")
                .accent(Accent::Green)
                .show_ticks(true),
        );
        if slider_resp.changed() {
            current_cfg.intensity = (strength_pct / 100.0).clamp(0.0, 1.0);
            let link_mode = config.link_mode;
            if let Some(prof) = config.active_profile_mut() {
                if link_mode == LinkMode::AllControls {
                    for v in prof.per_monitor.values_mut() {
                        v.intensity = current_cfg.intensity;
                    }
                }
                prof.per_monitor
                    .insert(selected_monitor_id.clone(), current_cfg.clone());
            }
            *action = HomeAction::ConfigEdited { smooth: false };
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_session_summary_card(
    ui: &mut Ui,
    p: &elegance::Palette,
    config: &mut AppConfig,
    total_monitors: usize,
    supported_monitors: usize,
    active_filtered_count: usize,
    foreground_app: Option<&str>,
    action: &mut HomeAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_min_height(126.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("ACTIVE TODAY (MEASURED)")
                        .size(10.0)
                        .strong()
                        .color(p.text_muted),
                );
                ui.label(
                    RichText::new(format_duration_hm(config.measured_active_seconds_today))
                        .size(22.0)
                        .strong()
                        .color(p.text),
                );
                let coverage_text = if total_monitors == 0 {
                    "No monitors detected".to_string()
                } else {
                    format!(
                        "{active_filtered_count}/{supported_monitors} SDR displays filtered ({total_monitors} total)"
                    )
                };
                ui.label(RichText::new(coverage_text).size(11.0).color(p.text_muted));
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                // Honest coverage ring indicator
                let frac = if supported_monitors > 0 {
                    active_filtered_count as f32 / supported_monitors as f32
                } else {
                    0.0
                };
                let (ring_rect, _) = ui.allocate_exact_size(vec2(46.0, 46.0), egui::Sense::hover());
                let center = ring_rect.center();
                let radius = 18.0;
                ui.painter().circle_stroke(
                    center,
                    radius,
                    Stroke::new(4.0, p.border),
                );
                if frac > 0.0 {
                    let steps = (frac * 28.0).round().max(2.0) as usize;
                    let mut pts = Vec::with_capacity(steps + 1);
                    for i in 0..=steps {
                        let t = i as f32 / steps as f32;
                        let angle = -std::f32::consts::FRAC_PI_2
                            + t * frac * std::f32::consts::TAU;
                        pts.push(Pos2::new(
                            center.x + radius * angle.cos(),
                            center.y + radius * angle.sin(),
                        ));
                    }
                    ui.painter()
                        .add(egui::Shape::line(pts, Stroke::new(4.0, p.green)));
                }
                ui.painter().text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    format!("{active_filtered_count}/{supported_monitors}"),
                    egui::FontId::new(10.5, egui::FontFamily::Proportional),
                    p.text,
                );
            });
        });

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Multi-Monitor").size(11.5).color(p.text_muted));
            let mut link_idx = match config.link_mode {
                LinkMode::Off => 0,
                LinkMode::PresetsOnly => 1,
                LinkMode::AllControls => 2,
            };
            if ui
                .add(
                    SegmentedControl::new(&mut link_idx, ["Independent", "Presets", "All"])
                        .size(SegmentedSize::Small)
                        .accent(Accent::Green),
                )
                .changed()
            {
                config.link_mode = match link_idx {
                    1 => LinkMode::PresetsOnly,
                    2 => LinkMode::AllControls,
                    _ => LinkMode::Off,
                };
                *action = HomeAction::ConfigEdited { smooth: false };
            }
        });

        if let Some(app_name) = foreground_app {
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("Focused window: {app_name}"))
                    .size(11.0)
                    .color(p.text_faint),
            );
        }
    });
}

fn render_displays_strip_card(
    ui: &mut Ui,
    p: &elegance::Palette,
    config: &mut AppConfig,
    monitors: &[MonitorInfo],
    selected_monitor_id: &mut MonitorId,
    action: &mut HomeAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_min_height(200.0);
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(ph::MONITOR, 15.0, p.green)));
            ui.label(
                RichText::new("Connected Displays")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        Button::icon_text(ph_char(ph::SCAN), "Identify")
                            .outline()
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    *action = HomeAction::IdentifyScreens;
                }
            });
        });
        ui.add_space(8.0);

        if monitors.is_empty() {
            ui.label(
                RichText::new("No active displays reported yet. Click Refresh in Displays view.")
                    .size(12.0)
                    .color(p.text_muted),
            );
            return;
        }

        let card_w = ui.available_width().max(200.0);
        for (idx, mon) in monitors.iter().enumerate() {
            let selected = *selected_monitor_id == mon.id;
            let mut mcfg = config
                .active_profile()
                .and_then(|prof| prof.per_monitor.get(&mon.id))
                .cloned()
                .unwrap_or_default();
            let prev_enabled = mcfg.enabled;

            let (clicked, toggled) = monitor_card(ui, idx, mon, &mut mcfg, selected, card_w);
            if clicked {
                *selected_monitor_id = mon.id.clone();
                if mon.color_mgmt.blocks_legacy_gamma() {
                    *action = HomeAction::EditMonitor(mon.id.clone());
                }
            }
            if toggled || mcfg.enabled != prev_enabled {
                write_monitor_config_with_link(config, monitors, &mon.id, mcfg);
                *action = HomeAction::ConfigEdited { smooth: true };
            }
            if idx + 1 < monitors.len() {
                ui.add_space(6.0);
            }
        }
    });
}

fn render_lut_card(
    ui: &mut Ui,
    p: &elegance::Palette,
    cfg: &MonitorFilterConfig,
    selected_info: Option<&MonitorInfo>,
    baselines: &HashMap<MonitorId, GammaRamp>,
    lut_mode: &mut LutPlotMode,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.set_min_height(200.0);
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(
                ph::WAVE_SINE,
                15.0,
                p.green,
            )));
            ui.label(
                RichText::new("Gamma Curve")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(mon) = selected_info {
                    capability_badge(ui, &mon.capability);
                }
            });
        });
        ui.add_space(6.0);

        let fallback = GammaRamp::identity();
        let baseline = selected_info
            .and_then(|m| baselines.get(&m.id))
            .unwrap_or(&fallback);

        render_lut_graph(ui, cfg, baseline, lut_mode, 168.0);
    });
}

pub fn apply_preset_with_link(
    config: &mut AppConfig,
    monitors: &[MonitorInfo],
    selected_monitor_id: &MonitorId,
    preset: &PresetDef,
) {
    let link_mode = config.link_mode;
    if let Some(prof) = config.active_profile_mut() {
        for m in monitors {
            if link_mode != LinkMode::Off || &m.id == selected_monitor_id {
                let entry = prof.per_monitor.entry(m.id.clone()).or_default();
                preset.apply_to(entry, true);
            }
        }
        let entry = prof
            .per_monitor
            .entry(selected_monitor_id.clone())
            .or_default();
        preset.apply_to(entry, true);
    }
}

pub fn write_monitor_config_with_link(
    config: &mut AppConfig,
    monitors: &[MonitorInfo],
    selected_monitor_id: &MonitorId,
    updated: MonitorFilterConfig,
) {
    let link_mode = config.link_mode;
    if let Some(prof) = config.active_profile_mut() {
        if link_mode == LinkMode::AllControls {
            for m in monitors {
                prof.per_monitor.insert(m.id.clone(), updated.clone());
            }
        }
        prof.per_monitor
            .insert(selected_monitor_id.clone(), updated);
    }
}

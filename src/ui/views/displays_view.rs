use std::collections::HashMap;

use egui::{vec2, RichText, Ui};
use egui_phosphor::variants::regular as ph;
use elegance::{
    Accent, Button, ButtonSize, Callout, CalloutTone, Card, SegmentedControl, SegmentedSize,
    Select, Switch, Theme,
};

use crate::color::GammaRamp;
use crate::model::{
    AppConfig, HardwareBrightnessSupport, LinkMode, MonitorFilterConfig, MonitorId, MonitorInfo,
    PresetDef,
};
use crate::ui::components::{capability_badge, monitor_card, precision_slider_row};
use crate::ui::lut_graph::{render_lut_graph, LutPlotMode};
use crate::ui::theme::{ph_char, phosphor_glyph};
use crate::ui::views::home_view::{apply_preset_with_link, write_monitor_config_with_link};

#[derive(Default)]
pub struct DisplaysViewState {
    pub filter_test_open: bool,
    pub filter_test_preview_baseline: bool,
}

pub enum DisplaysAction {
    None,
    RefreshMonitors,
    IdentifyScreens,
    OpenNightLight,
    ToggleFilterTestBaseline(bool),
    RestoreMonitor(MonitorId),
    ConfigEdited { smooth: bool },
    ProbeDdc(MonitorId),
    SetDdcBrightness { monitor_id: MonitorId, value: u32 },
    SetDdcContrast { monitor_id: MonitorId, value: u32 },
}

#[allow(clippy::too_many_arguments)]
pub fn render_displays_view(
    ui: &mut Ui,
    state: &mut DisplaysViewState,
    config: &mut AppConfig,
    monitors: &[MonitorInfo],
    baselines: &HashMap<MonitorId, GammaRamp>,
    selected_monitor_id: &mut MonitorId,
    all_presets: &[PresetDef],
    lut_mode: &mut LutPlotMode,
) -> DisplaysAction {
    let mut action = DisplaysAction::None;
    let theme = Theme::current(ui.ctx());
    let p = theme.palette.clone();
    let avail_w = ui.available_width();

    if !monitors.is_empty() && !monitors.iter().any(|m| &m.id == selected_monitor_id) {
        *selected_monitor_id = monitors[0].id.clone();
    }

    // Header actions
    ui.label(
        RichText::new("Displays & LUT Calibration")
            .size(16.0)
            .strong()
            .color(p.text),
    );
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let mut link_idx = match config.link_mode {
            LinkMode::Off => 0,
            LinkMode::PresetsOnly => 1,
            LinkMode::AllControls => 2,
        };
        if ui
            .add(
                SegmentedControl::new(&mut link_idx, ["Independent", "Link Presets", "Link All"])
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
            action = DisplaysAction::ConfigEdited { smooth: false };
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    Button::icon_text(ph_char(ph::ARROWS_CLOCKWISE), "Refresh")
                        .outline()
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                action = DisplaysAction::RefreshMonitors;
            }
            if ui
                .add(
                    Button::icon_text(ph_char(ph::SCAN), "Identify")
                        .outline()
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                action = DisplaysAction::IdentifyScreens;
            }
            if ui
                .add(
                    Button::icon_text(ph_char(ph::EYE), "Filter Test")
                        .outline()
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                state.filter_test_open = true;
            }
        });
    });

    ui.add_space(12.0);

    if monitors.is_empty() {
        Callout::new(CalloutTone::Warning)
            .title("No displays reported")
            .body("Windows did not return any active desktop monitor handles. Click Refresh to re-enumerate.")
            .show(ui, |_| {});
        return action;
    }

    // Responsive display selector cards row
    let card_gap = 12.0;
    let cols = if avail_w >= 760.0 {
        3.min(monitors.len()).max(1)
    } else if avail_w >= 480.0 {
        2.min(monitors.len()).max(1)
    } else {
        1
    };
    let card_w = ((avail_w - card_gap * (cols as f32 - 1.0)) / cols as f32).max(210.0);

    for chunk in monitors.chunks(cols) {
        if cols == 1 {
            let mon = &chunk[0];
            let idx = monitors.iter().position(|m| m.id == mon.id).unwrap_or(0);
            let selected = *selected_monitor_id == mon.id;
            let mut mcfg = config
                .active_profile()
                .and_then(|prof| prof.per_monitor.get(&mon.id))
                .cloned()
                .unwrap_or_default();
            let (clicked, toggled) = monitor_card(ui, idx, mon, &mut mcfg, selected, avail_w);
            if clicked {
                *selected_monitor_id = mon.id.clone();
            }
            if toggled {
                write_monitor_config_with_link(config, monitors, &mon.id, mcfg);
                action = DisplaysAction::ConfigEdited { smooth: true };
            }
        } else {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = card_gap;
                for (offset, mon) in chunk.iter().enumerate() {
                    let idx = monitors
                        .iter()
                        .position(|m| m.id == mon.id)
                        .unwrap_or(offset);
                    let selected = *selected_monitor_id == mon.id;
                    let mut mcfg = config
                        .active_profile()
                        .and_then(|prof| prof.per_monitor.get(&mon.id))
                        .cloned()
                        .unwrap_or_default();

                    ui.allocate_ui_with_layout(
                        vec2(card_w, 10.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let (clicked, toggled) =
                                monitor_card(ui, idx, mon, &mut mcfg, selected, card_w);
                            if clicked {
                                *selected_monitor_id = mon.id.clone();
                            }
                            if toggled {
                                write_monitor_config_with_link(config, monitors, &mon.id, mcfg);
                                action = DisplaysAction::ConfigEdited { smooth: true };
                            }
                        },
                    );
                }
            });
        }
        ui.add_space(8.0);
    }

    let Some(sel_mon) = monitors.iter().find(|m| &m.id == selected_monitor_id) else {
        return action;
    };

    // Clone / HDR / ACM honest notices
    if sel_mon.is_cloned {
        Callout::new(CalloutTone::Info)
            .multiline()
            .tinted()
            .title("Duplicate / Cloned desktop topology detected")
            .body("Windows mirrors outputs sharing this GDI surface; one software gamma ramp applies to the cloned desktop group.")
            .show(ui, |_| {});
        ui.add_space(8.0);
    }

    if sel_mon.color_mgmt.blocks_legacy_gamma() {
        let is_overlay = matches!(
            sel_mon.capability,
            crate::model::DisplayCapabilityState::SoftwareOverlayActive { .. }
        );
        let (tone, title, body) = if is_overlay {
            (
                CalloutTone::Info,
                "Windows HDR / ACM active — Software Overlay Fallback Active",
                format!(
                    "{}. Hardware GDI gamma LUT is disabled by Windows, so Mellowray is applying an approximate click-through DWM Software Overlay tint (does not affect exclusive fullscreen or DRM video).",
                    sel_mon.color_mgmt.summary()
                ),
            )
        } else {
            (
                CalloutTone::Warning,
                "Blocked by Windows HDR / Auto Color Management",
                format!(
                    "{}. Windows disables legacy SetDeviceGammaRamp while HDR or ACM is active. Enable Software Overlay fallback in Settings or use Windows Night Light.",
                    sel_mon.color_mgmt.summary()
                ),
            )
        };
        Callout::new(tone)
            .multiline()
            .tinted()
            .title(title)
            .body(body)
            .show(ui, |ui| {
                if ui
                    .add(
                        Button::icon_text(ph_char(ph::SUN_HORIZON), "Open Windows Night Light")
                            .outline()
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    action = DisplaysAction::OpenNightLight;
                }
            });
        ui.add_space(8.0);
    }

    let mut cfg = config
        .active_profile()
        .and_then(|prof| prof.per_monitor.get(&sel_mon.id))
        .cloned()
        .unwrap_or_default();

    let fallback = GammaRamp::identity();
    let baseline = baselines.get(&sel_mon.id).unwrap_or(&fallback);

    let gap = 12.0;
    if avail_w >= 640.0 {
        let left_w = ((avail_w - gap) * 0.48).max(260.0);
        let right_w = (avail_w - gap - left_w).max(280.0);
        ui.horizontal_top(|ui| {
            ui.set_min_width(avail_w);
            ui.allocate_ui_with_layout(
                vec2(left_w, 10.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    render_lut_and_hardware_column(
                        ui,
                        &p,
                        sel_mon,
                        &cfg,
                        baseline,
                        lut_mode,
                        &mut action,
                    );
                },
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                vec2(right_w, 10.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    render_tuning_column(
                        ui,
                        &p,
                        config,
                        monitors,
                        sel_mon,
                        &mut cfg,
                        all_presets,
                        &mut action,
                    );
                },
            );
        });
    } else {
        render_tuning_column(
            ui,
            &p,
            config,
            monitors,
            sel_mon,
            &mut cfg,
            all_presets,
            &mut action,
        );
        ui.add_space(12.0);
        render_lut_and_hardware_column(ui, &p, sel_mon, &cfg, baseline, lut_mode, &mut action);
    }

    if state.filter_test_open {
        let mut open = state.filter_test_open;
        let mut toggle_baseline = None;
        elegance::Modal::new("filter_test_modal", &mut open)
            .heading("Visual Filter Verification")
            .subtitle("Compare neutral white, greyscale steps, and colour patches with your active filter vs. baseline. This visual patch does not measure light spectrum.")
            .max_width(470.0)
            .footer(|ui| {
                let lbl = if state.filter_test_preview_baseline {
                    "Show Filtered"
                } else {
                    "Compare Baseline (Before)"
                };
                if ui
                    .add(Button::new(lbl).accent(Accent::Green).size(ButtonSize::Small))
                    .clicked()
                {
                    let next = !state.filter_test_preview_baseline;
                    state.filter_test_preview_baseline = next;
                    toggle_baseline = Some(next);
                }
                if ui
                    .add(Button::new("Close").outline().size(ButtonSize::Small))
                    .clicked()
                {
                    state.filter_test_open = false;
                }
            })
            .show(ui.ctx(), |ui| {
                ui.label(
                    RichText::new(format!(
                        "Active backend on {}: {} ({})",
                        sel_mon.friendly_name,
                        sel_mon.capability.backend_name(),
                        sel_mon.capability.label()
                    ))
                    .size(12.0)
                    .color(p.text_muted),
                );
                ui.add_space(10.0);
                let swatches: [(&str, egui::Color32); 6] = [
                    ("Pure White", egui::Color32::WHITE),
                    ("50% Grey", egui::Color32::from_gray(128)),
                    ("Charcoal", egui::Color32::from_gray(36)),
                    ("Red", egui::Color32::from_rgb(220, 60, 60)),
                    ("Green", egui::Color32::from_rgb(60, 195, 95)),
                    ("Blue", egui::Color32::from_rgb(65, 130, 235)),
                ];
                ui.horizontal_wrapped(|ui| {
                    for (name, col) in swatches {
                        ui.vertical(|ui| {
                            let (r, _) = ui.allocate_exact_size(vec2(64.0, 42.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, egui::CornerRadius::same(6), col);
                            ui.painter().rect_stroke(
                                r,
                                egui::CornerRadius::same(6),
                                egui::Stroke::new(1.0, p.border),
                                egui::StrokeKind::Inside,
                            );
                            ui.label(RichText::new(name).size(10.5).color(p.text_muted));
                        });
                    }
                });
                ui.add_space(8.0);
                ui.label(
                    RichText::new("The quick brown fox jumps over the lazy dog — 1234567890 (Readability check)")
                        .size(13.0)
                        .color(p.text),
                );
            });
        if !open {
            state.filter_test_open = false;
        }
        if !state.filter_test_open && state.filter_test_preview_baseline {
            state.filter_test_preview_baseline = false;
            action = DisplaysAction::ToggleFilterTestBaseline(false);
        } else if let Some(b) = toggle_baseline {
            action = DisplaysAction::ToggleFilterTestBaseline(b);
        }
    }

    action
}

#[allow(clippy::too_many_arguments)]
fn render_lut_and_hardware_column(
    ui: &mut Ui,
    p: &elegance::Palette,
    mon: &MonitorInfo,
    cfg: &MonitorFilterConfig,
    baseline: &GammaRamp,
    lut_mode: &mut LutPlotMode,
    action: &mut DisplaysAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(
                ph::CHART_LINE,
                15.0,
                p.green,
            )));
            ui.label(
                RichText::new("Live Gamma LUT")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                capability_badge(ui, &mon.capability);
            });
        });
        ui.add_space(6.0);
        render_lut_graph(ui, cfg, baseline, lut_mode, 210.0);
    });

    ui.add_space(12.0);

    // Hardware DDC/CI Card
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(ph::SUN, 15.0, p.amber)));
            ui.label(RichText::new("Hardware Backlight (DDC/CI)").size(14.0).strong().color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(Button::new("Probe DDC/CI").outline().size(ButtonSize::Small))
                    .clicked()
                {
                    *action = DisplaysAction::ProbeDdc(mon.id.clone());
                }
            });
        });
        ui.add_space(6.0);

        match &mon.ddc_brightness {
            HardwareBrightnessSupport::NotProbed => {
                ui.label(
                    RichText::new("Not yet probed for this monitor. Click Probe DDC/CI to check hardware luminance support.")
                        .size(11.5)
                        .color(p.text_muted),
                );
            }
            HardwareBrightnessSupport::Unsupported { reason } => {
                ui.label(
                    RichText::new(format!(
                        "Hardware DDC/CI unavailable ({reason}). Built-in laptop panels typically use Windows/WMI backlight rather than VCP DDC/CI; use software brightness above."
                    ))
                    .size(11.5)
                    .color(p.text_muted),
                );
            }
            HardwareBrightnessSupport::DdcCi { min, current, max } => {
                let mut val = *current as f32;
                let lo = *min as f32;
                let hi = (*max).max(*min + 1) as f32;
                let mut changed = precision_slider_row(
                    ui,
                    "Monitor Backlight",
                    &mut val,
                    lo..=hi,
                    (*current) as f32,
                    |v| format!("{v:.0}"),
                    Accent::Amber,
                );
                if changed {
                    *action = DisplaysAction::SetDdcBrightness {
                        monitor_id: mon.id.clone(),
                        value: val.round() as u32,
                    };
                }
                if let HardwareBrightnessSupport::DdcCi {
                    min: c_min,
                    current: c_cur,
                    max: c_max,
                } = &mon.ddc_contrast
                {
                    ui.add_space(6.0);
                    let mut cval = *c_cur as f32;
                    let clo = *c_min as f32;
                    let chi = (*c_max).max(*c_min + 1) as f32;
                    changed = precision_slider_row(
                        ui,
                        "Monitor Contrast",
                        &mut cval,
                        clo..=chi,
                        (*c_cur) as f32,
                        |v| format!("{v:.0}"),
                        Accent::Sky,
                    );
                    if changed {
                        *action = DisplaysAction::SetDdcContrast {
                            monitor_id: mon.id.clone(),
                            value: cval.round() as u32,
                        };
                    }
                }
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_tuning_column(
    ui: &mut Ui,
    p: &elegance::Palette,
    config: &mut AppConfig,
    monitors: &[MonitorInfo],
    sel_mon: &MonitorInfo,
    cfg: &mut MonitorFilterConfig,
    all_presets: &[PresetDef],
    action: &mut DisplaysAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&sel_mon.friendly_name)
                    .size(14.5)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        Button::new("Restore Baseline")
                            .outline()
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    *action = DisplaysAction::RestoreMonitor(sel_mon.id.clone());
                }
                if ui
                    .add(
                        Switch::new(&mut cfg.enabled, "Enable display filter")
                            .hide_label()
                            .accent(Accent::Green),
                    )
                    .changed()
                {
                    write_monitor_config_with_link(config, monitors, &sel_mon.id, cfg.clone());
                    *action = DisplaysAction::ConfigEdited { smooth: true };
                }
            });
        });
        ui.add_space(2.0);
        ui.label(
            RichText::new(format!(
                "{} • {}×{} @ {} Hz • {}",
                sel_mon.connector.label(),
                sel_mon.geometry.width,
                sel_mon.geometry.height,
                sel_mon.geometry.refresh_rate,
                sel_mon.color_mgmt.summary()
            ))
            .size(11.0)
            .color(p.text_muted),
        );

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        let mut pid = cfg.preset_id.clone();
        let options: Vec<(String, String)> = all_presets
            .iter()
            .map(|pr| (pr.id.clone(), pr.name.clone()))
            .collect();
        if ui
            .add(
                Select::new("display_preset_select", &mut pid)
                    .label("Base Preset")
                    .options(options)
                    .width(230.0)
                    .size(ButtonSize::Small),
            )
            .changed()
        {
            if let Some(chosen) = all_presets.iter().find(|pr| pr.id == pid) {
                apply_preset_with_link(config, monitors, &sel_mon.id, chosen);
                *action = DisplaysAction::ConfigEdited { smooth: true };
                return;
            }
        }

        ui.add_space(10.0);

        let mut edited = false;
        let def = MonitorFilterConfig::default();

        edited |= precision_slider_row(
            ui,
            "Filter Strength",
            &mut cfg.intensity,
            0.0..=1.0,
            def.intensity,
            |v| format!("{:.0}%", v * 100.0),
            Accent::Green,
        );
        ui.add_space(6.0);
        edited |= precision_slider_row(
            ui,
            "Software Brightness",
            &mut cfg.brightness,
            0.35..=1.0,
            1.0,
            |v| format!("{:.0}%", v * 100.0),
            Accent::Green,
        );
        ui.add_space(6.0);
        edited |= precision_slider_row(
            ui,
            "Gamma Exponent",
            &mut cfg.gamma,
            0.70..=1.50,
            1.0,
            |v| format!("{v:.2}"),
            Accent::Green,
        );
        ui.add_space(6.0);
        edited |= precision_slider_row(
            ui,
            "Red Channel Gain",
            &mut cfg.r_gain,
            0.35..=1.0,
            1.0,
            |v| format!("{:.0}%", v * 100.0),
            Accent::Red,
        );
        ui.add_space(6.0);
        edited |= precision_slider_row(
            ui,
            "Green Channel Gain",
            &mut cfg.g_gain,
            0.35..=1.0,
            1.0,
            |v| format!("{:.0}%", v * 100.0),
            Accent::Green,
        );
        ui.add_space(6.0);
        edited |= precision_slider_row(
            ui,
            "Blue Channel Gain",
            &mut cfg.b_gain,
            0.25..=1.0,
            1.0,
            |v| format!("{:.0}%", v * 100.0),
            Accent::Sky,
        );
        ui.add_space(6.0);
        edited |= precision_slider_row(
            ui,
            "Black Floor Lift",
            &mut cfg.black_lift,
            0.0..=0.12,
            0.0,
            |v| format!("{:.1}%", v * 100.0),
            Accent::Amber,
        );
        ui.add_space(6.0);
        edited |= precision_slider_row(
            ui,
            "Tint Hue",
            &mut cfg.tint_hue,
            0.0..=360.0,
            145.0,
            |v| format!("{v:.0}°"),
            Accent::Amber,
        );
        ui.add_space(6.0);
        edited |= precision_slider_row(
            ui,
            "Tint Strength",
            &mut cfg.tint_strength,
            0.0..=0.45,
            0.0,
            |v| format!("{:.0}%", v * 100.0),
            Accent::Amber,
        );

        if edited {
            if let Some(matched) = all_presets.iter().find(|pr| cfg.matches_preset_params(pr)) {
                cfg.preset_id = matched.id.clone();
            }
            write_monitor_config_with_link(config, monitors, &sel_mon.id, cfg.clone());
            *action = DisplaysAction::ConfigEdited { smooth: false };
        }
    });
}

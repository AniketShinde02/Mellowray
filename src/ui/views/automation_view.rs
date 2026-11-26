use egui::{vec2, RichText, Ui};
use egui_phosphor::variants::regular as ph;
use elegance::{
    Accent, Button, ButtonSize, Callout, CalloutTone, Card, SegmentedControl, SegmentedSize,
    Select, Switch, TagInput, Theme,
};

use crate::model::{AppConfig, AutoPauseScope};
use crate::ui::theme::phosphor_glyph;
use crate::win32::get_windows_local_hm;

pub enum AutomationAction {
    None,
    AutomationChanged,
    ClearAutoPauseOverride,
    OverrideAutoPauseNow,
}

pub fn render_automation_view(
    ui: &mut Ui,
    config: &mut AppConfig,
    auto_paused_for: Option<&str>,
    auto_pause_override: bool,
    foreground_app: Option<&str>,
) -> AutomationAction {
    let mut action = AutomationAction::None;
    let theme = Theme::current(ui.ctx());
    let p = theme.palette.clone();
    let avail_w = ui.available_width();

    ui.label(
        RichText::new("Automation & Smart Rules")
            .size(16.0)
            .strong()
            .color(p.text),
    );
    ui.label(
        RichText::new("Schedule day/night profile transitions, auto-pause in color-critical apps, and preserve active LUTs.")
            .size(12.0)
            .color(p.text_muted),
    );
    ui.add_space(12.0);

    // Live Auto-Pause Banner if triggered
    if let Some(app_name) = auto_paused_for {
        Callout::new(CalloutTone::Warning)
            .multiline()
            .tinted()
            .title(format!("Filtering paused while {app_name} is focused"))
            .body(format!(
                "Scope: {}. Filters automatically resume when you switch away.",
                config.auto_pause_scope.label()
            ))
            .show(ui, |ui| {
                if ui
                    .add(Button::new("Override Pause Now").size(ButtonSize::Small))
                    .clicked()
                {
                    action = AutomationAction::OverrideAutoPauseNow;
                }
            });
        ui.add_space(10.0);
    } else if auto_pause_override {
        Callout::new(CalloutTone::Info)
            .title("Auto-pause override active for this session window")
            .show(ui, |ui| {
                if ui
                    .add(
                        Button::new("Re-enable Auto-Pause")
                            .outline()
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    action = AutomationAction::ClearAutoPauseOverride;
                }
            });
        ui.add_space(10.0);
    }

    let profile_options: Vec<(String, String)> = config
        .profiles
        .iter()
        .map(|pr| (pr.id.clone(), pr.name.clone()))
        .collect();

    let (now_h, now_m) = get_windows_local_hm();

    let gap = 12.0;
    if avail_w >= 650.0 {
        let left_w = ((avail_w - gap) * 0.5).max(300.0);
        let right_w = (avail_w - gap - left_w).max(290.0);
        ui.horizontal_top(|ui| {
            ui.set_min_width(avail_w);
            ui.allocate_ui_with_layout(
                vec2(left_w, 10.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    render_schedule_card(
                        ui,
                        &p,
                        config,
                        &profile_options,
                        now_h,
                        now_m,
                        &mut action,
                    );
                    ui.add_space(12.0);
                    render_keepalive_card(ui, &p, config, &mut action);
                },
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                vec2(right_w, 10.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    render_autopause_card(ui, &p, config, foreground_app, &mut action);
                },
            );
        });
    } else {
        render_schedule_card(ui, &p, config, &profile_options, now_h, now_m, &mut action);
        ui.add_space(12.0);
        render_autopause_card(ui, &p, config, foreground_app, &mut action);
        ui.add_space(12.0);
        render_keepalive_card(ui, &p, config, &mut action);
    }

    action
}

#[allow(clippy::too_many_arguments)]
fn render_schedule_card(
    ui: &mut Ui,
    p: &elegance::Palette,
    config: &mut AppConfig,
    profile_options: &[(String, String)],
    now_h: u8,
    now_m: u8,
    action: &mut AutomationAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(ph::CLOCK, 15.0, p.green)));
            ui.label(
                RichText::new("Day / Night Schedule")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        Switch::new(&mut config.schedule.enabled, "Enable schedule")
                            .hide_label()
                            .accent(Accent::Green),
                    )
                    .changed()
                {
                    *action = AutomationAction::AutomationChanged;
                }
            });
        });
        ui.add_space(8.0);

        let enabled = config.schedule.enabled;
        ui.add_enabled_ui(enabled, |ui| {
            // Day Trigger
            ui.label(
                RichText::new("Daytime Switch")
                    .size(12.0)
                    .strong()
                    .color(p.text),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if time_stepper(
                    ui,
                    "day_time",
                    &mut config.schedule.day_hour,
                    &mut config.schedule.day_minute,
                ) {
                    *action = AutomationAction::AutomationChanged;
                }
                if ui
                    .add(
                        Select::new("sched_day_prof", &mut config.schedule.day_profile_id)
                            .options(profile_options.iter().cloned())
                            .width(165.0)
                            .size(ButtonSize::Small),
                    )
                    .changed()
                {
                    *action = AutomationAction::AutomationChanged;
                }
            });

            ui.add_space(10.0);

            // Night Trigger
            ui.label(
                RichText::new("Nighttime Switch")
                    .size(12.0)
                    .strong()
                    .color(p.text),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if time_stepper(
                    ui,
                    "night_time",
                    &mut config.schedule.night_hour,
                    &mut config.schedule.night_minute,
                ) {
                    *action = AutomationAction::AutomationChanged;
                }
                if ui
                    .add(
                        Select::new("sched_night_prof", &mut config.schedule.night_profile_id)
                            .options(profile_options.iter().cloned())
                            .width(165.0)
                            .size(ButtonSize::Small),
                    )
                    .changed()
                {
                    *action = AutomationAction::AutomationChanged;
                }
            });
        });

        ui.add_space(8.0);
        if config.schedule.has_conflict() {
            Callout::new(CalloutTone::Danger)
                .tinted()
                .title("Day and Night times cannot match")
                .body("Choose different start times so transitions do not collide.")
                .show(ui, |_| {});
        } else if config.schedule.enabled {
            let active_name = config
                .schedule
                .desired_profile_at(now_h, now_m)
                .and_then(|pid| config.profiles.iter().find(|pr| pr.id == pid))
                .map(|pr| pr.name.as_str())
                .unwrap_or("—");
            ui.label(
                RichText::new(format!(
                    "Local time {:02}:{:02} -> Schedule currently selects: {active_name}",
                    now_h, now_m
                ))
                .size(11.5)
                .color(p.green),
            );
        } else {
            ui.label(
                RichText::new(format!(
                    "Local time: {:02}:{:02} (Schedule disabled)",
                    now_h, now_m
                ))
                .size(11.5)
                .color(p.text_muted),
            );
        }
    });
}

fn time_stepper(ui: &mut Ui, id: &str, hour: &mut u8, minute: &mut u8) -> bool {
    let mut changed = false;
    ui.push_id(id, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let mut h_i = *hour as i32;
            if ui
                .add(
                    egui::DragValue::new(&mut h_i)
                        .range(0..=23)
                        .speed(0.2)
                        .fixed_decimals(0)
                        .custom_formatter(|n, _| format!("{:02}", n as i32)),
                )
                .changed()
            {
                *hour = h_i.clamp(0, 23) as u8;
                changed = true;
            }
            ui.label(":");
            let mut m_i = *minute as i32;
            if ui
                .add(
                    egui::DragValue::new(&mut m_i)
                        .range(0..=59)
                        .speed(0.5)
                        .fixed_decimals(0)
                        .custom_formatter(|n, _| format!("{:02}", n as i32)),
                )
                .changed()
            {
                *minute = m_i.clamp(0, 59) as u8;
                changed = true;
            }
        });
    });
    changed
}

fn render_autopause_card(
    ui: &mut Ui,
    p: &elegance::Palette,
    config: &mut AppConfig,
    foreground_app: Option<&str>,
    action: &mut AutomationAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(ph::APP_WINDOW, 15.0, p.green)));
            ui.label(
                RichText::new("Creative App Auto-Pause")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        Switch::new(&mut config.app_auto_pause, "Enable auto-pause")
                            .hide_label()
                            .accent(Accent::Green),
                    )
                    .changed()
                {
                    *action = AutomationAction::AutomationChanged;
                }
            });
        });

        ui.add_space(6.0);
        ui.label(
            RichText::new("Temporarily restores true display colors whenever any listed executable is in focus.")
                .size(11.5)
                .color(p.text_muted),
        );
        ui.add_space(8.0);

        let mut scope_idx = match config.auto_pause_scope {
            AutoPauseScope::AllDisplays => 0,
            AutoPauseScope::FocusedMonitorOnly => 1,
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Pause Scope").size(12.0).color(p.text_muted));
            if ui
                .add(
                    SegmentedControl::new(&mut scope_idx, ["All Displays", "Focused Display Only"])
                        .size(SegmentedSize::Small)
                        .accent(Accent::Green),
                )
                .changed()
            {
                config.auto_pause_scope = if scope_idx == 1 {
                    AutoPauseScope::FocusedMonitorOnly
                } else {
                    AutoPauseScope::AllDisplays
                };
                *action = AutomationAction::AutomationChanged;
            }
        });

        ui.add_space(10.0);

        let prev_len = config.excluded_apps.len();
        let prev_clone = config.excluded_apps.clone();
        TagInput::new("autopause_apps", &mut config.excluded_apps)
            .label("Excluded Applications (.exe)")
            .placeholder("Add exe name (e.g. blender.exe)…")
            .accent(Accent::Green)
            .enabled(config.app_auto_pause)
            .validator(|s| {
                let t = s.trim();
                if t.len() < 2 {
                    Err("Enter at least 2 characters.".to_string())
                } else {
                    Ok(())
                }
            })
            .show(ui);
        if config.excluded_apps.len() != prev_len || config.excluded_apps != prev_clone {
            *action = AutomationAction::AutomationChanged;
        }

        ui.add_space(8.0);
        if let Some(fg) = foreground_app {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("Foreground detected: {fg}"))
                        .size(11.5)
                        .color(p.text_faint),
                );
                let already_excluded = config
                    .excluded_apps
                    .iter()
                    .any(|e| e.eq_ignore_ascii_case(fg));
                if !already_excluded
                    && !fg.eq_ignore_ascii_case("prism_shield.exe")
                    && !fg.eq_ignore_ascii_case("Mellowray.exe")
                    && ui
                        .add(Button::new("Exclude This App").outline().size(ButtonSize::Small))
                        .clicked()
                {
                    config.excluded_apps.push(fg.to_string());
                    *action = AutomationAction::AutomationChanged;
                }
            });
        }
    });
}

fn render_keepalive_card(
    ui: &mut Ui,
    p: &elegance::Palette,
    config: &mut AppConfig,
    action: &mut AutomationAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(ph::SHIELD_CHECK, 15.0, p.green)));
            ui.label(
                RichText::new("LUT Keep-Alive Re-Apply")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        Switch::new(&mut config.keep_alive_reapply, "Keep-alive")
                            .hide_label()
                            .accent(Accent::Green),
                    )
                    .changed()
                {
                    *action = AutomationAction::AutomationChanged;
                }
            });
        });

        ui.add_space(6.0);
        ui.label(
            RichText::new("Periodically re-checks driver gamma LUTs when Windows display calibration or fullscreen transitions silently clear them.")
                .size(11.5)
                .color(p.text_muted),
        );
        ui.add_space(8.0);

        let intervals = [10u64, 30, 60, 120];
        let mut idx = intervals
            .iter()
            .position(|&s| s == config.keep_alive_interval_secs)
            .unwrap_or(1);
        ui.add_enabled_ui(config.keep_alive_reapply, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Check Interval").size(12.0).color(p.text_muted));
                if ui
                    .add(
                        SegmentedControl::new(&mut idx, ["10s", "30s", "60s", "120s"])
                            .size(SegmentedSize::Small)
                            .accent(Accent::Green),
                    )
                    .changed()
                {
                    config.keep_alive_interval_secs = intervals[idx];
                    *action = AutomationAction::AutomationChanged;
                }
            });
        });
    });
}

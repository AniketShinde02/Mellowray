use egui::{Align, CornerRadius, Margin, RichText, Stroke, Ui};
use egui_phosphor::variants::regular as ph;
use elegance::{Accent, Button, ButtonSize, Switch};

use crate::model::ThemeMode;
use crate::ui::nav::NavRoute;
use crate::ui::theme::{greeting_for_hour, ph_char, phosphor_glyph};
use crate::win32::get_windows_local_hm;

pub enum HeaderAction {
    None,
    ToggleMaster,
    ToggleTheme,
    NavigateTo(NavRoute),
}

pub struct HeaderState<'a> {
    pub master_enabled: bool,
    pub auto_paused_for: Option<&'a str>,
    pub app_auto_pause: bool,
    pub active_profile_name: &'a str,
    pub monitor_count: usize,
    pub theme_mode: ThemeMode,
}

pub fn render_workspace_header(
    ui: &mut Ui,
    p: &elegance::Palette,
    state: HeaderState<'_>,
) -> HeaderAction {
    let (hour, _) = get_windows_local_hm();
    let greeting = greeting_for_hour(hour);

    let subtitle = if !state.master_enabled {
        "Filtering is paused — displays reflect hardware baseline.".to_string()
    } else if let Some(app_name) = state.auto_paused_for {
        format!("Temporarily auto-paused while {app_name} is focused.")
    } else {
        format!(
            "Active profile: {} • {} display(s) connected",
            state.active_profile_name, state.monitor_count
        )
    };

    let mut action = HeaderAction::None;

    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(greeting).size(19.5).strong().color(p.text));
            ui.label(RichText::new(subtitle).size(12.0).color(p.text_muted));
        });

        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            // Master Protection Switch
            let prev_master = state.master_enabled;
            let mut master = state.master_enabled;
            let switch_label = if prev_master {
                "Protection On"
            } else {
                "Protection Off"
            };
            if ui
                .add(Switch::new(&mut master, switch_label).accent(Accent::Green))
                .changed()
                && master != prev_master
            {
                action = HeaderAction::ToggleMaster;
            }

            // Quick Theme Switch Button
            let theme_icon = if state.theme_mode == ThemeMode::ObsidianForest {
                ph::SUN
            } else {
                ph::MOON
            };
            if ui
                .add(
                    Button::icon(ph_char(theme_icon), "Toggle dark or light theme")
                        .outline()
                        .size(ButtonSize::Small),
                )
                .on_hover_text("Switch between Obsidian Forest (Dark) and Botanical Paper (Light)")
                .clicked()
            {
                action = HeaderAction::ToggleTheme;
            }

            // Working Properly Live Status Indicator
            if state.master_enabled && state.auto_paused_for.is_none() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(RichText::new("●").size(11.0).color(p.green));
                    ui.label(
                        RichText::new("Working Properly")
                            .size(11.5)
                            .strong()
                            .color(p.green),
                    );
                })
                .response
                .on_hover_text(
                    "Hardware Gamma LUT active • 60 FPS • Real-time display protection active",
                );
            }

            // Auto-pause status indicator pill
            if let Some(app) = state.auto_paused_for {
                if ui
                    .add(
                        Button::icon_text(ph_char(ph::PAUSE_CIRCLE), format!("Auto-Paused: {app}"))
                            .accent(Accent::Amber)
                            .outline()
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    action = HeaderAction::NavigateTo(NavRoute::Automation);
                }
            } else if state.app_auto_pause {
                let resp = egui::Frame::new()
                    .fill(p.input_bg)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(9, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(phosphor_glyph(
                                ph::SHIELD_CHECK,
                                13.0,
                                p.green,
                            )));
                            ui.label(
                                RichText::new("Auto-Pause Ready")
                                    .size(11.5)
                                    .color(p.text_muted),
                            );
                        });
                    })
                    .response;
                if resp.interact(egui::Sense::click()).clicked() {
                    action = HeaderAction::NavigateTo(NavRoute::Automation);
                }
            }
        });
    });

    action
}

pub fn current_date_key() -> String {
    unsafe {
        let st = windows::Win32::System::SystemInformation::GetLocalTime();
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }
}

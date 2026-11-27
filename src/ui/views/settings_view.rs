use egui::{vec2, RichText, Ui};
use egui_phosphor::variants::regular as ph;
use elegance::{
    Accent, Button, ButtonSize, Callout, CalloutTone, Card, SegmentedControl, SegmentedSize,
    Switch, TextInput, Theme,
};

use crate::model::{AppConfig, HotkeyConfig, ThemeMode};
use crate::persistence::{get_config_path, UpdateState, Updater};
use crate::tray::{validate_hotkey_pair, HotkeyRegistrationStatus};
use crate::ui::theme::{ph_char, phosphor_glyph};
use crate::win32::{query_startup_status, StartupStatus};

#[derive(Default)]
pub struct SettingsViewState {
    pub active_tab: usize, // 0=General, 1=Hotkeys, 2=About
    pub draft_toggle_hotkey: String,
    pub draft_reset_hotkey: String,
    pub hotkey_synced: bool,
    pub startup_error: Option<String>,
    pub cached_startup_status: Option<StartupStatus>,
    pub uninstall_confirm_open: bool,
    pub updater: Updater,
    pub update_notified: bool,
}

pub enum SettingsAction {
    None,
    ConfigEdited,
    ThemeChanged(ThemeMode),
    ReduceMotionChanged,
    OverlayFallbackChanged,
    ToggleStartup(bool),
    ApplyHotkeys,
    ResetDisplaysNow,
    OpenNightLight,
    LaunchUninstaller,
    GoToDiagnostics,
    CheckForUpdates,
    DownloadUpdate(String),
    InstallUpdate(String),
}

pub fn render_settings_view(
    ui: &mut Ui,
    state: &mut SettingsViewState,
    config: &mut AppConfig,
    hotkey_status: &HotkeyRegistrationStatus,
) -> SettingsAction {
    let mut action = SettingsAction::None;
    let theme = Theme::current(ui.ctx());
    let p = theme.palette.clone();

    if !state.hotkey_synced {
        state.draft_toggle_hotkey = config.hotkeys.toggle_pause.clone();
        state.draft_reset_hotkey = config.hotkeys.emergency_reset.clone();
        state.hotkey_synced = true;
    }

    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("Settings").size(16.0).strong().color(p.text));
            ui.label(
                RichText::new("Customize appearance, Windows startup behavior, hotkeys, and restoration safety.")
                    .size(12.0)
                    .color(p.text_muted),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                SegmentedControl::new(&mut state.active_tab, ["General", "Hotkeys", "About"])
                    .size(SegmentedSize::Small)
                    .accent(Accent::Green),
            );
        });
    });

    ui.add_space(12.0);

    match state.active_tab {
        0 => render_general_tab(ui, &p, state, config, &mut action),
        1 => render_hotkeys_tab(ui, &p, state, config, hotkey_status, &mut action),
        _ => render_about_tab(ui, &p, state, &mut action),
    }

    action
}

fn render_general_tab(
    ui: &mut Ui,
    p: &elegance::Palette,
    state: &mut SettingsViewState,
    config: &mut AppConfig,
    action: &mut SettingsAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(ph::PALETTE, 15.0, p.green)));
            ui.label(
                RichText::new("Appearance & Motion")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
        });
        ui.add_space(8.0);

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Color Theme").size(12.5).color(p.text));
            let mut theme_idx = match config.theme_mode {
                ThemeMode::ObsidianForest => 0,
                ThemeMode::BotanicalPaper => 1,
            };
            if ui
                .add(
                    SegmentedControl::new(
                        &mut theme_idx,
                        ["Obsidian Forest (Dark)", "Moss & Porcelain (Light)"],
                    )
                    .size(SegmentedSize::Small)
                    .accent(Accent::Green),
                )
                .changed()
            {
                let next = if theme_idx == 1 {
                    ThemeMode::BotanicalPaper
                } else {
                    ThemeMode::ObsidianForest
                };
                config.theme_mode = next;
                *action = SettingsAction::ThemeChanged(next);
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui
                .add(
                    Switch::new(
                        &mut config.reduce_motion,
                        "Reduce motion & disable transition fades",
                    )
                    .accent(Accent::Green),
                )
                .changed()
            {
                *action = SettingsAction::ReduceMotionChanged;
            }
        });
    });

    ui.add_space(12.0);

    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(
                ph::WINDOWS_LOGO,
                15.0,
                p.green,
            )));
            ui.label(
                RichText::new("Windows Integration & Tray")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
        });
        ui.add_space(8.0);

        let startup_status = state
            .cached_startup_status
            .get_or_insert_with(query_startup_status)
            .clone();
        let mut launch_on_login = config.start_at_login;
        if ui
            .add(
                Switch::new(
                    &mut launch_on_login,
                    "Launch automatically on Windows sign-in",
                )
                .accent(Accent::Green),
            )
            .changed()
        {
            config.start_at_login = launch_on_login;
            state.cached_startup_status = None;
            *action = SettingsAction::ToggleStartup(launch_on_login);
        }

        ui.add_space(4.0);
        match &startup_status {
            StartupStatus::Disabled => {
                ui.label(
                    RichText::new("Registry status: Disabled")
                        .size(11.0)
                        .color(p.text_muted),
                );
            }
            StartupStatus::EnabledCurrentPath { .. } => {
                ui.label(
                    RichText::new("Registry status: Active and pointing to current executable")
                        .size(11.0)
                        .color(p.green),
                );
            }
            StartupStatus::EnabledStalePath { registered, .. } => {
                ui.add_space(4.0);
                Callout::new(CalloutTone::Warning)
                    .multiline()
                    .tinted()
                    .title("Startup entry points to a moved or older executable")
                    .body(format!("Registered path: {registered}"))
                    .show(ui, |ui| {
                        if ui
                            .add(Button::new("Repair Path").size(ButtonSize::Small))
                            .clicked()
                        {
                            config.start_at_login = true;
                            state.cached_startup_status = None;
                            *action = SettingsAction::ToggleStartup(true);
                        }
                    });
            }
        }

        if let Some(err) = &state.startup_error {
            ui.add_space(4.0);
            ui.label(RichText::new(err).size(11.5).color(p.danger));
        }

        ui.add_space(8.0);
        if ui
            .add(
                Switch::new(
                    &mut config.start_minimized,
                    "Start minimized to system tray (--minimized)",
                )
                .accent(Accent::Green),
            )
            .changed()
        {
            *action = SettingsAction::ConfigEdited;
        }
        ui.add_space(6.0);
        if ui
            .add(
                Switch::new(
                    &mut config.close_to_tray,
                    "Close button (X) keeps Mellowray running in tray",
                )
                .accent(Accent::Green),
            )
            .changed()
        {
            *action = SettingsAction::ConfigEdited;
        }
        ui.add_space(6.0);
        if ui
            .add(
                Switch::new(
                    &mut config.restore_on_quit,
                    "Restore displays to captured baseline on Quit",
                )
                .accent(Accent::Green),
            )
            .changed()
        {
            *action = SettingsAction::ConfigEdited;
        }

        ui.add_space(6.0);
        if ui
            .add(
                Switch::new(
                    &mut config.enable_overlay_fallback,
                    "Use click-through Software Overlay when HDR/ACM blocks hardware Gamma LUT",
                )
                .accent(Accent::Green),
            )
            .changed()
        {
            *action = SettingsAction::OverlayFallbackChanged;
        }
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(
                    Button::icon_text(
                        ph_char(ph::ARROW_COUNTER_CLOCKWISE),
                        "Restore All Displays to Baseline Now",
                    )
                    .outline()
                    .size(ButtonSize::Small),
                )
                .clicked()
            {
                *action = SettingsAction::ResetDisplaysNow;
            }
            if ui
                .add(
                    Button::icon_text(ph_char(ph::SUN_HORIZON), "Open Windows Night Light")
                        .outline()
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                *action = SettingsAction::OpenNightLight;
            }
        });
    });
}

fn render_hotkeys_tab(
    ui: &mut Ui,
    p: &elegance::Palette,
    state: &mut SettingsViewState,
    config: &mut AppConfig,
    hotkey_status: &HotkeyRegistrationStatus,
    action: &mut SettingsAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(phosphor_glyph(
                ph::KEYBOARD,
                15.0,
                p.green,
            )));
            ui.label(
                RichText::new("Global Keyboard Shortcuts")
                    .size(14.0)
                    .strong()
                    .color(p.text),
            );
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new("Use modifier combinations like Ctrl+Alt+P or Ctrl+Alt+Shift+R.")
                .size(11.5)
                .color(p.text_muted),
        );
        ui.add_space(10.0);

        ui.add(
            TextInput::new(&mut state.draft_toggle_hotkey)
                .label("Pause / Resume Filtering")
                .desired_width(260.0),
        );
        render_hotkey_status_line(ui, p, &hotkey_status.toggle_pause_ok);

        ui.add_space(10.0);
        ui.add(
            TextInput::new(&mut state.draft_reset_hotkey)
                .label("Emergency Baseline Restore")
                .desired_width(260.0),
        );
        render_hotkey_status_line(ui, p, &hotkey_status.emergency_reset_ok);

        ui.add_space(10.0);
        let validation =
            validate_hotkey_pair(&state.draft_toggle_hotkey, &state.draft_reset_hotkey);
        if let Err(err) = &validation {
            Callout::new(CalloutTone::Danger)
                .tinted()
                .title(err.as_str())
                .show(ui, |_| {});
            ui.add_space(8.0);
        }

        ui.horizontal(|ui| {
            if ui
                .add(
                    Button::new("Apply Hotkeys")
                        .accent(Accent::Green)
                        .size(ButtonSize::Small)
                        .enabled(validation.is_ok()),
                )
                .clicked()
            {
                config.hotkeys.toggle_pause = state.draft_toggle_hotkey.trim().to_string();
                config.hotkeys.emergency_reset = state.draft_reset_hotkey.trim().to_string();
                *action = SettingsAction::ApplyHotkeys;
            }
            if ui
                .add(
                    Button::new("Reset Defaults")
                        .outline()
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                let def = HotkeyConfig::default();
                state.draft_toggle_hotkey = def.toggle_pause.clone();
                state.draft_reset_hotkey = def.emergency_reset.clone();
                config.hotkeys = def;
                *action = SettingsAction::ApplyHotkeys;
            }
        });
    });
}

fn render_hotkey_status_line(ui: &mut Ui, p: &elegance::Palette, status: &Result<String, String>) {
    match status {
        Ok(registered) => {
            ui.label(
                RichText::new(format!("Registered with Windows: {registered}"))
                    .size(11.0)
                    .color(p.green),
            );
        }
        Err(err) => {
            ui.label(
                RichText::new(format!("Registration error: {err}"))
                    .size(11.0)
                    .color(p.warning),
            );
        }
    }
}

fn render_about_tab(
    ui: &mut Ui,
    p: &elegance::Palette,
    state: &mut SettingsViewState,
    action: &mut SettingsAction,
) {
    Card::new().padding(egui::Margin::same(14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (icon_rect, _) = ui.allocate_exact_size(vec2(36.0, 36.0), egui::Sense::hover());
            crate::ui::theme::paint_prism_emblem(ui.painter(), icon_rect, p.green, true);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("Mellowray v0.3.0").size(15.5).strong().color(p.text));
                ui.label(
                    RichText::new("Display Comfort for Windows — Per-display hardware gamma LUT & comfort utility")
                        .size(12.0)
                        .color(p.text_muted),
                );
            });
        });

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);

        ui.label(
            RichText::new("Software Updates")
                .size(13.0)
                .strong()
                .color(p.text),
        );
        ui.add_space(4.0);
        state.updater.poll();
        match state.updater.state().clone() {
            UpdateState::Idle => {
                if ui
                    .add(
                        Button::icon_text(ph_char(ph::ARROWS_CLOCKWISE), "Check for Updates")
                            .accent(Accent::Green)
                            .size(ButtonSize::Small),
                    )
                    .clicked()
                {
                    *action = SettingsAction::CheckForUpdates;
                }
            }
            UpdateState::Checking => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Checking GitHub for latest release...").size(12.0).color(p.text_muted));
                });
            }
            UpdateState::UpToDate(msg) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&msg).size(12.0).color(p.green));
                    if ui
                        .add(
                            Button::icon_text(ph_char(ph::ARROWS_CLOCKWISE), "Check Again")
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        *action = SettingsAction::CheckForUpdates;
                    }
                });
            }
            UpdateState::UpdateAvailable { version, download_url } => {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("New version v{version} is available!"))
                            .size(12.5)
                            .strong()
                            .color(p.green),
                    );
                    if ui
                        .add(
                            Button::icon_text(ph_char(ph::DOWNLOAD_SIMPLE), "Download & Install")
                                .accent(Accent::Green)
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        *action = SettingsAction::DownloadUpdate(download_url);
                    }
                });
            }
            UpdateState::Downloading { .. } => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Downloading update in background...").size(12.0).color(p.text));
                });
            }
            UpdateState::ReadyToInstall { installer_path } => {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Update downloaded and verified!")
                            .size(12.5)
                            .strong()
                            .color(p.green),
                    );
                    if ui
                        .add(
                            Button::icon_text(ph_char(ph::ARROWS_CLOCKWISE), "Restart & Install Now")
                                .accent(Accent::Green)
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        *action = SettingsAction::InstallUpdate(installer_path);
                    }
                });
            }
            UpdateState::Error(err) => {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Update check failed: {err}")).size(12.0).color(p.red));
                    if ui
                        .add(
                            Button::icon_text(ph_char(ph::ARROWS_CLOCKWISE), "Retry")
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        *action = SettingsAction::CheckForUpdates;
                    }
                });
            }
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);

        ui.label(
            RichText::new("How it works (Engineering Honesty)")
                .size(13.0)
                .strong()
                .color(p.text),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "• Adjusts each SDR display's 256-entry RGB gamma LUT via Win32 SetDeviceGammaRamp relative to its captured hardware baseline.\n\
                 • When Windows HDR or Auto Color Management (ACM) disables legacy gamma ramps, uses an optional click-through DWM Software Overlay fallback (approximate tint, not exclusive-fullscreen).\n\
                 • Zero background network traffic, zero telemetry, and single-instance local tray integration.\n\
                 • Designed for visual comfort; not a medical device or clinical claim.",
            )
            .size(12.0)
            .color(p.text_muted),
        );

        ui.add_space(10.0);
        let cfg_path = get_config_path();
        ui.label(
            RichText::new(format!("Config file: {}", cfg_path.display()))
                .size(11.0)
                .monospace()
                .color(p.text_faint),
        );

        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(
                    Button::icon_text(ph_char(ph::PULSE), "Open Diagnostics")
                        .outline()
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                *action = SettingsAction::GoToDiagnostics;
            }
            if ui
                .add(
                    Button::icon_text(ph_char(ph::TRASH), "Uninstall Mellowray")
                        .accent(Accent::Red)
                        .outline()
                        .size(ButtonSize::Small),
                )
                .clicked()
            {
                state.uninstall_confirm_open = true;
            }
        });
    });

    if state.uninstall_confirm_open {
        let mut open = state.uninstall_confirm_open;
        let mut do_uninstall = false;
        elegance::Modal::new("confirm_uninstall_modal", &mut open)
            .heading("Uninstall Mellowray?")
            .subtitle("Launches the Windows uninstaller for Mellowray v0.3.0 (UAC approval required for Program Files removal).")
            .max_width(420.0)
            .footer(|ui| {
                if ui
                    .add(Button::new("Continue to Uninstaller").accent(Accent::Red).size(ButtonSize::Small))
                    .clicked()
                {
                    do_uninstall = true;
                }
                if ui
                    .add(Button::new("Cancel").outline().size(ButtonSize::Small))
                    .clicked()
                {
                    state.uninstall_confirm_open = false;
                }
            })
            .show(ui.ctx(), |ui| {
                ui.label(
                    RichText::new("Your saved profiles in AppData will be preserved unless you choose to delete them inside the uninstaller.")
                        .size(12.0)
                        .color(p.text_muted),
                );
            });
        if !open {
            state.uninstall_confirm_open = false;
        }
        if do_uninstall {
            state.uninstall_confirm_open = false;
            *action = SettingsAction::LaunchUninstaller;
        }
    }
}

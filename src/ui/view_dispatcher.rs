use std::path::PathBuf;
use std::time::Duration;

use egui::{Context, ScrollArea, Ui};
use elegance::{BadgeTone, Toast};

use crate::engine::worker::DisplayCommand;
use crate::ui::app::MellowrayApp;
use crate::ui::nav::NavRoute;
use crate::ui::theme::install_prism_fonts_and_theme;
use crate::ui::views::automation_view::{render_automation_view, AutomationAction};
use crate::ui::views::diagnostics_view::{render_diagnostics_view, DiagnosticsAction};
use crate::ui::views::displays_view::{render_displays_view, DisplaysAction};
use crate::ui::views::home_view::{render_home_view, HomeAction, HomeNavTarget};
use crate::ui::views::presets_view::{render_presets_view, PresetsAction};
use crate::ui::views::profiles_view::{render_profiles_view, ProfilesAction};
use crate::ui::views::settings_view::{render_settings_view, SettingsAction};
use crate::win32::{open_windows_night_light_settings, set_launch_at_startup};

impl MellowrayApp {
    pub(crate) fn render_route_view(&mut self, ui: &mut Ui, ctx: &Context) {
        ScrollArea::vertical()
            .id_salt(("main_scroll", self.route))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let all_presets = self.all_presets();
                match self.route {
                    NavRoute::Home => {
                        match render_home_view(
                            ui,
                            &mut self.config,
                            &self.monitors,
                            &self.baselines,
                            &mut self.selected_monitor_id,
                            &all_presets,
                            &mut self.lut_mode,
                            self.foreground_app.as_deref(),
                        ) {
                            HomeAction::None => {}
                            HomeAction::EditMonitor(id) => {
                                self.selected_monitor_id = id;
                                self.route = NavRoute::Displays;
                            }
                            HomeAction::ConfigEdited { smooth } => {
                                self.push_active_profile_to_worker(smooth);
                                self.mark_dirty();
                            }
                            HomeAction::EmergencyReset => self.emergency_reset(ctx),
                            HomeAction::IdentifyScreens => {
                                self.identify_overlay
                                    .trigger(&self.monitors, Duration::from_secs(4));
                            }
                            HomeAction::Navigate(target) => {
                                self.route = match target {
                                    HomeNavTarget::Displays => NavRoute::Displays,
                                    HomeNavTarget::Presets => NavRoute::Presets,
                                };
                            }
                        }
                    }
                    NavRoute::Displays => {
                        match render_displays_view(
                            ui,
                            &mut self.displays_state,
                            &mut self.config,
                            &self.monitors,
                            &self.baselines,
                            &mut self.selected_monitor_id,
                            &all_presets,
                            &mut self.lut_mode,
                        ) {
                            DisplaysAction::None => {}
                            DisplaysAction::RefreshMonitors => {
                                self.worker.try_send(DisplayCommand::RefreshMonitors);
                            }
                            DisplaysAction::IdentifyScreens => {
                                self.identify_overlay
                                    .trigger(&self.monitors, Duration::from_secs(4));
                            }
                            DisplaysAction::OpenNightLight => {
                                open_windows_night_light_settings();
                            }
                            DisplaysAction::ToggleFilterTestBaseline(show_baseline) => {
                                self.command_generation += 1;
                                if show_baseline {
                                    self.worker.send_control(DisplayCommand::RestoreAll {
                                        generation: self.command_generation,
                                    });
                                } else {
                                    self.push_active_profile_to_worker(false);
                                }
                            }
                            DisplaysAction::RestoreMonitor(id) => {
                                self.command_generation += 1;
                                self.worker.try_send(DisplayCommand::RestoreMonitor {
                                    generation: self.command_generation,
                                    monitor_id: id,
                                });
                            }
                            DisplaysAction::ConfigEdited { smooth } => {
                                self.push_active_profile_to_worker(smooth);
                                self.mark_dirty();
                            }
                            DisplaysAction::ProbeDdc(id) => {
                                self.worker
                                    .try_send(DisplayCommand::ProbeDdc { monitor_id: id });
                            }
                            DisplaysAction::SetDdcBrightness { monitor_id, value } => {
                                self.worker.try_send(DisplayCommand::SetDdcBrightness {
                                    monitor_id,
                                    value,
                                });
                            }
                            DisplaysAction::SetDdcContrast { monitor_id, value } => {
                                self.worker
                                    .try_send(DisplayCommand::SetDdcContrast { monitor_id, value });
                            }
                        }
                    }
                    NavRoute::Presets => {
                        match render_presets_view(
                            ui,
                            &mut self.presets_state,
                            &mut self.config,
                            &self.monitors,
                            &self.selected_monitor_id,
                            &all_presets,
                        ) {
                            PresetsAction::None => {}
                            PresetsAction::ConfigEdited { smooth } => {
                                self.push_active_profile_to_worker(smooth);
                                self.mark_dirty();
                            }
                        }
                    }
                    NavRoute::Profiles => {
                        match render_profiles_view(
                            ui,
                            &mut self.profiles_state,
                            &mut self.config,
                            &self.monitors,
                        ) {
                            ProfilesAction::None => {}
                            ProfilesAction::ProfileActivated { smooth } => {
                                self.push_active_profile_to_worker(smooth);
                                self.send_automation_update();
                                self.mark_dirty();
                            }
                            ProfilesAction::ConfigEdited => {
                                self.tray.update_status(
                                    self.config.master_enabled,
                                    &self.config.active_profile_id,
                                    if self.config.master_enabled {
                                        "Active"
                                    } else {
                                        "Paused"
                                    },
                                );
                                self.send_automation_update();
                                self.mark_dirty();
                            }
                        }
                    }
                    NavRoute::Automation => {
                        match render_automation_view(
                            ui,
                            &mut self.config,
                            self.auto_paused_for.as_deref(),
                            self.auto_pause_override,
                            self.foreground_app.as_deref(),
                        ) {
                            AutomationAction::None => {}
                            AutomationAction::AutomationChanged => {
                                self.send_automation_update();
                                self.mark_dirty();
                            }
                            AutomationAction::OverrideAutoPauseNow => {
                                self.auto_pause_override = true;
                                self.auto_paused_for = None;
                                self.send_automation_update();
                                self.push_active_profile_to_worker(true);
                            }
                            AutomationAction::ClearAutoPauseOverride => {
                                self.auto_pause_override = false;
                                self.send_automation_update();
                            }
                        }
                    }
                    NavRoute::Settings => {
                        match render_settings_view(
                            ui,
                            &mut self.settings_state,
                            &mut self.config,
                            &self.hotkeys.status,
                        ) {
                            SettingsAction::None => {}
                            SettingsAction::ConfigEdited => {
                                self.mark_dirty();
                            }
                            SettingsAction::ThemeChanged(mode) => {
                                install_prism_fonts_and_theme(ctx, mode, self.config.reduce_motion);
                                self.mark_dirty();
                            }
                            SettingsAction::ReduceMotionChanged => {
                                install_prism_fonts_and_theme(
                                    ctx,
                                    self.config.theme_mode,
                                    self.config.reduce_motion,
                                );
                                self.mark_dirty();
                            }
                            SettingsAction::OverlayFallbackChanged => {
                                self.send_automation_update();
                                self.push_active_profile_to_worker(false);
                                self.mark_dirty();
                            }
                            SettingsAction::ToggleStartup(enable) => {
                                match set_launch_at_startup(enable, self.config.start_minimized) {
                                    Ok(()) => {
                                        self.settings_state.startup_error = None;
                                    }
                                    Err(err) => {
                                        self.settings_state.startup_error = Some(err.to_string());
                                    }
                                }
                                self.mark_dirty();
                            }
                            SettingsAction::ApplyHotkeys => {
                                self.hotkeys.apply_config(&self.config.hotkeys);
                                self.mark_dirty();
                            }
                            SettingsAction::ResetDisplaysNow => {
                                self.emergency_reset(ctx);
                            }
                            SettingsAction::OpenNightLight => {
                                open_windows_night_light_settings();
                            }
                            SettingsAction::LaunchUninstaller => {
                                launch_registered_uninstaller(ctx);
                            }
                            SettingsAction::GoToDiagnostics => {
                                self.route = NavRoute::Diagnostics;
                            }
                            SettingsAction::CheckForUpdates => {
                                self.settings_state.updater.check_for_updates();
                            }
                            SettingsAction::DownloadUpdate(url) => {
                                self.settings_state.updater.download_and_install(url);
                            }
                            SettingsAction::InstallUpdate(path) => {
                                crate::persistence::Updater::launch_installer_and_exit(&path);
                            }
                        }
                    }
                    NavRoute::Diagnostics => {
                        match render_diagnostics_view(
                            ui,
                            &mut self.diagnostics_state,
                            &self.monitors,
                            &self.baselines,
                            &self.logs,
                            self.worker_last_heartbeat.as_ref(),
                        ) {
                            DiagnosticsAction::None => {}
                            DiagnosticsAction::RefreshMonitors => {
                                self.worker.try_send(DisplayCommand::RefreshMonitors);
                            }
                            DiagnosticsAction::RestoreAllNow => {
                                self.emergency_reset(ctx);
                            }
                        }
                    }
                }
            });
    }
}

pub fn launch_registered_uninstaller(ctx: &Context) {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("unins000.exe")));
    let fallback = PathBuf::from(r"C:\Program Files\Mellowray\unins000.exe");
    let uninst = exe_dir.filter(|p| p.exists()).unwrap_or(fallback);
    if !uninst.exists() {
        Toast::new("Uninstaller not found")
            .tone(BadgeTone::Warning)
            .description("Use Windows Settings -> Apps -> Installed apps to uninstall.")
            .show(ctx);
        return;
    }

    let wide_exe: Vec<u16> = uninst
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let _ = windows::Win32::UI::Shell::ShellExecuteW(
            None,
            windows::core::w!("runas"),
            windows::core::PCWSTR(wide_exe.as_ptr()),
            windows::core::w!(""),
            None,
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
    }
}

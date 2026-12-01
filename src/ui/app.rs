use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use egui::{vec2, Context, Margin, RichText, Stroke, Ui, ViewportCommand};
use elegance::{Accent, BadgeTone, Button, ButtonSize, Modal, Theme, Toast, Toasts};

use crate::color::GammaRamp;
use crate::engine::worker::{
    spawn_display_worker_with_wakeup, DiagnosticLogEntry, DisplayCommand, DisplayWorkerHandle,
};
use crate::model::{
    builtin_presets, AppConfig, MonitorFilterConfig, MonitorId, MonitorInfo, PresetDef, ThemeMode,
};
use crate::persistence::{load_config, save_config, LoadNotice};
use crate::tray::{HotkeyService, TrayManager};
use crate::ui::header::{current_date_key, render_workspace_header, HeaderAction, HeaderState};
use crate::ui::identify_overlay::IdentifyOverlayState;
use crate::ui::lut_graph::LutPlotMode;
use crate::ui::nav::{render_nav_rail, NavRoute};
use crate::ui::qa_runner::QaScreenshotRunner;
use crate::ui::theme::{
    install_prism_fonts_and_theme, sidebar_border, sidebar_fill, sidebar_muted, sidebar_text,
};
use crate::ui::views::diagnostics_view::DiagnosticsViewState;
use crate::ui::views::displays_view::DisplaysViewState;
use crate::ui::views::presets_view::PresetsViewState;
use crate::ui::views::profiles_view::ProfilesViewState;
use crate::ui::views::settings_view::SettingsViewState;
use crate::win32::{
    restore_all_original_ramps, LifecycleWatcher, SystemEvent, Win32DisplayBackend,
};

pub struct MellowrayApp {
    pub(crate) config: AppConfig,
    pub(crate) worker: DisplayWorkerHandle,
    pub(crate) tray: TrayManager,
    pub(crate) hotkeys: HotkeyService,
    pub(crate) _lifecycle: LifecycleWatcher,
    pub(crate) sys_rx: Receiver<SystemEvent>,

    pub(crate) monitors: Vec<MonitorInfo>,
    pub(crate) baselines: HashMap<MonitorId, GammaRamp>,
    pub(crate) logs: VecDeque<DiagnosticLogEntry>,
    pub(crate) selected_monitor_id: MonitorId,

    pub(crate) route: NavRoute,
    pub(crate) sidebar_manual_collapsed: bool,
    pub(crate) window_visible: bool,
    pub(crate) explicit_quit: bool,
    pub(crate) tray_explain_modal_open: bool,

    pub(crate) command_generation: u64,
    pub(crate) dirty_since: Option<Instant>,
    pub(crate) last_active_tick: Instant,
    pub(crate) foreground_app: Option<String>,
    pub(crate) auto_paused_for: Option<String>,
    pub(crate) auto_pause_override: bool,

    pub(crate) lut_mode: LutPlotMode,
    pub(crate) identify_overlay: IdentifyOverlayState,
    pub(crate) displays_state: DisplaysViewState,
    pub(crate) presets_state: PresetsViewState,
    pub(crate) profiles_state: ProfilesViewState,
    pub(crate) settings_state: SettingsViewState,
    pub(crate) diagnostics_state: DiagnosticsViewState,
    pub(crate) worker_last_heartbeat: Option<(String, String)>,

    pub(crate) qa_runner: Option<QaScreenshotRunner>,
    pub(crate) qa_mode: bool,
}

impl MellowrayApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        start_minimized: bool,
        screenshot_dir: Option<PathBuf>,
    ) -> Self {
        let load_res = load_config();
        let mut config = load_res.config;

        let qa_mode = screenshot_dir.is_some();
        install_prism_fonts_and_theme(&cc.egui_ctx, config.theme_mode, config.reduce_motion);

        let ctx_worker = cc.egui_ctx.clone();
        let worker = spawn_display_worker_with_wakeup(Win32DisplayBackend, move || {
            ctx_worker.request_repaint();
        });

        let ctx_tray = cc.egui_ctx.clone();
        let tray = TrayManager::new(
            &config.profiles,
            &config.active_profile_id,
            config.master_enabled,
            move || {
                ctx_tray.request_repaint();
            },
        );

        let ctx_hk = cc.egui_ctx.clone();
        let hotkeys = HotkeyService::new(&config.hotkeys, move || {
            ctx_hk.request_repaint();
        });

        let (sys_tx, sys_rx) = mpsc::sync_channel(32);
        let ctx_sys = cc.egui_ctx.clone();
        let lifecycle = LifecycleWatcher::spawn(move |ev| {
            let _ = sys_tx.try_send(ev);
            ctx_sys.request_repaint();
        });

        let mut generation = 1u64;
        if let Some(prof) = config.active_profile().cloned() {
            worker.try_send(DisplayCommand::ApplyAll {
                generation,
                targets: prof.per_monitor,
                smooth: false,
            });
            generation += 1;
        }
        worker.try_send(DisplayCommand::UpdateAutomation {
            excluded_apps: config.excluded_apps.clone(),
            auto_pause_enabled: config.app_auto_pause,
            auto_pause_scope: config.auto_pause_scope,
            auto_pause_override: false,
            schedule: config.schedule.clone(),
            keep_alive_reapply: config.keep_alive_reapply,
            keep_alive_interval_secs: config.keep_alive_interval_secs,
            enable_overlay_fallback: config.enable_overlay_fallback,
            active_profile_id: config.active_profile_id.clone(),
        });

        if !qa_mode {
            match load_res.notice {
                LoadNotice::MigratedFromLegacy { from_version } => {
                    Toast::new(format!("Migrated settings from v{from_version} to v2"))
                        .tone(BadgeTone::Info)
                        .description("Saved .bak copy alongside config.json.")
                        .show(&cc.egui_ctx);
                }
                LoadNotice::RecoveredFromBackup { .. } => {
                    Toast::new("Recovered settings from backup")
                        .tone(BadgeTone::Warning)
                        .description("Primary config.json could not be parsed.")
                        .show(&cc.egui_ctx);
                }
                LoadNotice::ResetAfterCorruption { .. } => {
                    Toast::new("Restored default settings")
                        .tone(BadgeTone::Warning)
                        .description("Corrupted config could not be recovered.")
                        .show(&cc.egui_ctx);
                }
                _ => {}
            }

            if let Some(err) = &tray.init_error {
                Toast::new("System tray unavailable")
                    .tone(BadgeTone::Warning)
                    .description(err.clone())
                    .show(&cc.egui_ctx);
            }

            // Launch detection for installed app users: announce v0.3.2 active and working properly
            let current_ver = env!("CARGO_PKG_VERSION");
            if config.last_acknowledged_version.as_deref() != Some(current_ver) {
                config.last_acknowledged_version = Some(current_ver.to_string());
                let _ = save_config(&config);
                Toast::new(format!("Mellowray v{current_ver} • Working Properly"))
                    .tone(BadgeTone::Ok)
                    .description("Smart brightness preservation active: Your custom laptop brightness is preserved across modes with glare-free comfort scaling.")
                    .show(&cc.egui_ctx);
            }
        }

        if config.measured_date_key.is_empty() {
            config.measured_date_key = current_date_key();
        }

        let window_visible = !start_minimized || qa_mode;
        if start_minimized && !qa_mode {
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::Visible(false));
        }

        let mut settings_state = SettingsViewState::default();
        if !qa_mode {
            settings_state.updater.check_for_updates();
        }

        Self {
            config,
            worker,
            tray,
            hotkeys,
            _lifecycle: lifecycle,
            sys_rx,
            monitors: Vec::new(),
            baselines: HashMap::new(),
            logs: VecDeque::with_capacity(200),
            selected_monitor_id: String::new(),
            route: NavRoute::Home,
            sidebar_manual_collapsed: false,
            window_visible,
            explicit_quit: false,
            tray_explain_modal_open: false,
            command_generation: generation,
            dirty_since: None,
            last_active_tick: Instant::now(),
            foreground_app: None,
            auto_paused_for: None,
            auto_pause_override: false,
            lut_mode: LutPlotMode::RgbCurves,
            identify_overlay: IdentifyOverlayState::default(),
            displays_state: DisplaysViewState::default(),
            presets_state: PresetsViewState::default(),
            profiles_state: ProfilesViewState::default(),
            settings_state,
            diagnostics_state: DiagnosticsViewState::default(),
            worker_last_heartbeat: None,
            qa_runner: screenshot_dir.map(QaScreenshotRunner::new),
            qa_mode,
        }
    }

    pub(crate) fn all_presets(&self) -> Vec<PresetDef> {
        let mut all = builtin_presets();
        all.extend(self.config.custom_presets.iter().cloned());
        all
    }

    pub(crate) fn mark_dirty(&mut self) {
        if !self.qa_mode {
            self.dirty_since = Some(Instant::now());
        }
    }

    pub(crate) fn push_active_profile_to_worker(&mut self, smooth: bool) {
        self.command_generation += 1;
        let gen = self.command_generation;

        let active_id = self.config.active_profile_id.clone();
        if let Some(prof) = self.config.profiles.iter_mut().find(|p| p.id == active_id) {
            let default_preset_id = match active_id.as_str() {
                "coding_night" => "cool_slate",
                "reading_mode" => "classic_paper",
                _ => "daylight_shield",
            };
            for m in &self.monitors {
                prof.per_monitor
                    .entry(m.id.clone())
                    .or_insert_with(|| MonitorFilterConfig {
                        preset_id: default_preset_id.to_string(),
                        ..Default::default()
                    });
            }
            let targets = prof.per_monitor.clone();
            if self.config.master_enabled {
                self.worker.try_send(DisplayCommand::ApplyAll {
                    generation: gen,
                    targets,
                    smooth: smooth && !self.config.reduce_motion,
                });
            }
        }
        self.tray.update_status(
            self.config.master_enabled,
            &self.config.active_profile_id,
            if self.config.master_enabled {
                "Active"
            } else {
                "Paused"
            },
        );
    }

    pub(crate) fn send_automation_update(&self) {
        self.worker.send_control(DisplayCommand::UpdateAutomation {
            excluded_apps: self.config.excluded_apps.clone(),
            auto_pause_enabled: self.config.app_auto_pause,
            auto_pause_scope: self.config.auto_pause_scope,
            auto_pause_override: self.auto_pause_override,
            schedule: self.config.schedule.clone(),
            keep_alive_reapply: self.config.keep_alive_reapply,
            keep_alive_interval_secs: self.config.keep_alive_interval_secs,
            enable_overlay_fallback: self.config.enable_overlay_fallback,
            active_profile_id: self.config.active_profile_id.clone(),
        });
    }

    pub(crate) fn toggle_master(&mut self, ctx: &Context) {
        self.config.master_enabled = !self.config.master_enabled;
        self.command_generation += 1;
        self.worker.try_send(DisplayCommand::SetMasterEnabled {
            generation: self.command_generation,
            enabled: self.config.master_enabled,
            smooth: !self.config.reduce_motion,
        });
        if self.config.master_enabled {
            self.push_active_profile_to_worker(true);
        }
        self.tray.update_status(
            self.config.master_enabled,
            &self.config.active_profile_id,
            if self.config.master_enabled {
                "Active"
            } else {
                "Paused"
            },
        );
        self.mark_dirty();
        Toast::new(if self.config.master_enabled {
            "Filtering resumed"
        } else {
            "Filtering paused"
        })
        .tone(BadgeTone::Info)
        .show(ctx);
    }

    pub(crate) fn emergency_reset(&mut self, ctx: &Context) {
        self.config.master_enabled = false;
        self.command_generation += 1;
        self.worker.send_control(DisplayCommand::EmergencyReset {
            generation: self.command_generation,
        });
        self.tray
            .update_status(false, &self.config.active_profile_id, "Restored");
        self.mark_dirty();
        Toast::new("Displays restored to hardware baseline")
            .tone(BadgeTone::Ok)
            .show(ctx);
    }

    pub(crate) fn show_and_focus_window(&mut self, ctx: &Context) {
        self.window_visible = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);

        #[cfg(target_os = "windows")]
        unsafe {
            use windows::core::w;
            use windows::Win32::UI::WindowsAndMessaging::{
                FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
            };
            let title = w!("Mellowray — Display Comfort for Windows");
            if let Ok(hwnd) = FindWindowW(None, title) {
                if !hwnd.0.is_null() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
        }

        ctx.request_repaint();
    }

    pub(crate) fn hide_to_tray(&mut self, ctx: &Context) {
        self.window_visible = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    pub(crate) fn trigger_quit_and_restore(&mut self, ctx: &Context) {
        self.explicit_quit = true;
        if self.dirty_since.take().is_some() && !self.qa_mode {
            let _ = save_config(&self.config);
        }
        if !self.qa_mode {
            let _ = save_config(&self.config);
        }
        self.worker
            .shutdown(self.config.restore_on_quit, Duration::from_millis(600));
        if self.config.restore_on_quit {
            let _ = restore_all_original_ramps();
        }
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

impl eframe::App for MellowrayApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll_background_channels(ctx);
        self.step_active_session_clock();
        self.flush_debounced_save();

        if ctx.input(|i| i.viewport().close_requested())
            && !self.explicit_quit
            && !self.qa_mode
            && self.config.close_to_tray
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if !self.config.first_run_tray_notice_shown {
                self.config.first_run_tray_notice_shown = true;
                self.tray_explain_modal_open = true;
                self.mark_dirty();
            } else {
                self.hide_to_tray(ctx);
            }
        }

        if self.qa_runner.is_none() {
            let interval = if self.window_visible {
                Duration::from_secs(5)
            } else {
                Duration::from_millis(250)
            };
            ctx.request_repaint_after(interval);
        }

        if let Some(mut runner) = self.qa_runner.take() {
            let done = runner.step(ctx, &mut self.route, &mut self.config.theme_mode);
            if done {
                self.explicit_quit = true;
                self.worker.shutdown(true, Duration::from_millis(400));
                ctx.send_viewport_cmd(ViewportCommand::Close);
            } else {
                self.qa_runner = Some(runner);
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let theme = Theme::current(&ctx);
        let p = theme.palette.clone();
        let is_light = self.config.theme_mode == ThemeMode::BotanicalPaper;

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && self.identify_overlay.is_active() {
            self.identify_overlay.clear();
        }

        let sb_fill = sidebar_fill(&p);
        let sb_fg = sidebar_text(&p);
        let sb_muted = sidebar_muted(&p);
        let sb_border = sidebar_border(&p);

        let full_rect = ctx.content_rect();
        let auto_narrow = full_rect.width() < 820.0;
        let rail_collapsed = auto_narrow || self.sidebar_manual_collapsed;
        let rail_w = if rail_collapsed { 64.0 } else { 206.0 };

        egui::Panel::left("prism_nav_rail")
            .exact_size(rail_w)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(sb_fill)
                    .stroke(Stroke::new(1.0, sb_border))
                    .inner_margin(Margin::symmetric(10, 14)),
            )
            .show(ui, |ui| {
                let update_available = matches!(
                    self.settings_state.updater.state(),
                    crate::persistence::UpdateState::UpdateAvailable { .. }
                );
                render_nav_rail(
                    ui,
                    &p,
                    &mut self.route,
                    &mut self.sidebar_manual_collapsed,
                    rail_collapsed,
                    auto_narrow,
                    sb_fg,
                    sb_muted,
                    is_light,
                    self.config.master_enabled,
                    self.auto_paused_for.as_deref(),
                    &self.monitors,
                    update_available,
                );
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(18, 14)),
            )
            .show(ui, |ui| {
                let active_name = self
                    .config
                    .active_profile()
                    .map(|pr| pr.name.as_str())
                    .unwrap_or("Default");
                let header_action = render_workspace_header(
                    ui,
                    &p,
                    HeaderState {
                        master_enabled: self.config.master_enabled,
                        auto_paused_for: self.auto_paused_for.as_deref(),
                        app_auto_pause: self.config.app_auto_pause,
                        active_profile_name: active_name,
                        monitor_count: self.monitors.len(),
                        theme_mode: self.config.theme_mode,
                    },
                );
                match header_action {
                    HeaderAction::None => {}
                    HeaderAction::ToggleMaster => self.toggle_master(&ctx),
                    HeaderAction::ToggleTheme => {
                        self.config.theme_mode = match self.config.theme_mode {
                            ThemeMode::ObsidianForest => ThemeMode::BotanicalPaper,
                            ThemeMode::BotanicalPaper => ThemeMode::ObsidianForest,
                        };
                        install_prism_fonts_and_theme(
                            &ctx,
                            self.config.theme_mode,
                            self.config.reduce_motion,
                        );
                        self.mark_dirty();
                    }
                    HeaderAction::NavigateTo(route) => {
                        self.route = route;
                    }
                }

                ui.add_space(12.0);
                self.render_route_view(ui, &ctx);
            });

        self.identify_overlay.show(&ctx);

        if self.tray_explain_modal_open {
            let mut open = self.tray_explain_modal_open;
            Modal::new("first_run_tray_modal", &mut open)
                .heading("Mellowray runs quietly in the tray")
                .subtitle("Closing this window hides the UI while keeping display filtering, hotkeys, and scheduled switches active.")
                .max_width(430.0)
                .footer(|ui| {
                    if ui
                        .add(
                            Button::new("Hide to Tray")
                                .accent(Accent::Green)
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        self.tray_explain_modal_open = false;
                        self.hide_to_tray(&ctx);
                    }
                    if ui
                        .add(
                            Button::new("Quit & Restore Displays")
                                .accent(Accent::Red)
                                .outline()
                                .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        self.tray_explain_modal_open = false;
                        self.trigger_quit_and_restore(&ctx);
                    }
                })
                .show(&ctx, |ui| {
                    ui.label(
                        RichText::new(
                            "Right-click the Mellowray tray icon anytime to Pause, Switch Profile, Open, or Quit & Restore Displays. You can change the X button behavior in Settings.",
                        )
                        .size(12.5)
                        .color(p.text_muted),
                    );
                });
            if !open {
                self.tray_explain_modal_open = false;
            }
        }

        Toasts::new()
            .anchor(egui::Align2::RIGHT_BOTTOM)
            .offset(vec2(14.0, 14.0))
            .render(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if !self.qa_mode {
            let _ = save_config(&self.config);
        }
        self.worker
            .shutdown(self.config.restore_on_quit, Duration::from_millis(600));
        if self.config.restore_on_quit {
            let _ = restore_all_original_ramps();
        }
    }
}

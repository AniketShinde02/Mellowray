use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{
    pos2, vec2, Align, Color32, Context, CornerRadius, Margin, Pos2, RichText, ScrollArea, Stroke,
    Ui, ViewportCommand,
};
use egui_phosphor::variants::{fill as ph_fill, regular as ph};
use elegance::{Accent, BadgeTone, Button, ButtonSize, Modal, Switch, Theme, Toast, Toasts};

use crate::color::GammaRamp;
use crate::engine::worker::{
    spawn_display_worker_with_wakeup, DiagnosticLogEntry, DisplayCommand, DisplayEvent,
    DisplayWorkerHandle,
};
use crate::model::{
    builtin_presets, AppConfig, MonitorFilterConfig, MonitorId, MonitorInfo, PresetDef, ThemeMode,
};
use crate::persistence::{load_config, save_config, LoadNotice};
use crate::tray::{HotkeyAction, HotkeyService, TrayAction, TrayManager};
use crate::ui::components::nav_rail_button;
use crate::ui::identify_overlay::IdentifyOverlayState;
use crate::ui::lut_graph::LutPlotMode;
use crate::ui::theme::{
    greeting_for_hour, install_prism_fonts_and_theme, paint_prism_emblem, ph_char, phosphor_glyph,
    sidebar_border, sidebar_fill, sidebar_muted, sidebar_text,
};
use crate::ui::views::automation_view::{render_automation_view, AutomationAction};
use crate::ui::views::diagnostics_view::{
    render_diagnostics_view, DiagnosticsAction, DiagnosticsViewState,
};
use crate::ui::views::displays_view::{render_displays_view, DisplaysAction, DisplaysViewState};
use crate::ui::views::home_view::{render_home_view, HomeAction, HomeNavTarget};
use crate::ui::views::presets_view::{render_presets_view, PresetsAction, PresetsViewState};
use crate::ui::views::profiles_view::{render_profiles_view, ProfilesAction, ProfilesViewState};
use crate::ui::views::settings_view::{render_settings_view, SettingsAction, SettingsViewState};
use crate::win32::{
    get_recorded_baseline, get_windows_local_hm, open_windows_night_light_settings,
    restore_all_original_ramps, set_launch_at_startup, LifecycleWatcher, SystemEvent,
    Win32DisplayBackend,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavRoute {
    Home,
    Displays,
    Presets,
    Profiles,
    Automation,
    Settings,
    Diagnostics,
}

#[derive(Clone, Debug)]
struct QaShotSpec {
    filename: &'static str,
    route: NavRoute,
    theme: ThemeMode,
    size: [f32; 2],
}

type PendingScreenshot = Arc<Mutex<Option<(PathBuf, Arc<egui::ColorImage>)>>>;

struct QaScreenshotRunner {
    output_dir: PathBuf,
    steps: Vec<QaShotSpec>,
    step_idx: usize,
    phase: QaPhase,
    settle_frames: u8,
    pending_save: PendingScreenshot,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum QaPhase {
    ApplyState,
    Settle,
    AwaitImage,
    Done,
}

impl QaScreenshotRunner {
    fn new(output_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&output_dir);
        let steps = vec![
            QaShotSpec {
                filename: "01_home_dark_920x640.png",
                route: NavRoute::Home,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "02_displays_dark_920x640.png",
                route: NavRoute::Displays,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "03_presets_dark_920x640.png",
                route: NavRoute::Presets,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "04_profiles_dark_920x640.png",
                route: NavRoute::Profiles,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "05_automation_dark_920x640.png",
                route: NavRoute::Automation,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "06_settings_dark_920x640.png",
                route: NavRoute::Settings,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "07_diagnostics_dark_920x640.png",
                route: NavRoute::Diagnostics,
                theme: ThemeMode::ObsidianForest,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "08_home_light_920x640.png",
                route: NavRoute::Home,
                theme: ThemeMode::BotanicalPaper,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "09_presets_light_920x640.png",
                route: NavRoute::Presets,
                theme: ThemeMode::BotanicalPaper,
                size: [920.0, 640.0],
            },
            QaShotSpec {
                filename: "10_home_dark_800x600.png",
                route: NavRoute::Home,
                theme: ThemeMode::ObsidianForest,
                size: [800.0, 600.0],
            },
            QaShotSpec {
                filename: "11_home_dark_760x520.png",
                route: NavRoute::Home,
                theme: ThemeMode::ObsidianForest,
                size: [760.0, 520.0],
            },
        ];
        Self {
            output_dir,
            steps,
            step_idx: 0,
            phase: QaPhase::ApplyState,
            settle_frames: 0,
            pending_save: Arc::new(Mutex::new(None)),
        }
    }
}

pub struct MellowrayApp {
    config: AppConfig,
    worker: DisplayWorkerHandle,
    tray: TrayManager,
    hotkeys: HotkeyService,
    _lifecycle: LifecycleWatcher,
    sys_rx: Receiver<SystemEvent>,

    monitors: Vec<MonitorInfo>,
    baselines: HashMap<MonitorId, GammaRamp>,
    logs: VecDeque<DiagnosticLogEntry>,
    selected_monitor_id: MonitorId,

    route: NavRoute,
    sidebar_manual_collapsed: bool,
    window_visible: bool,
    explicit_quit: bool,
    tray_explain_modal_open: bool,

    command_generation: u64,
    dirty_since: Option<Instant>,
    last_active_tick: Instant,
    foreground_app: Option<String>,
    auto_paused_for: Option<String>,
    auto_pause_override: bool,

    lut_mode: LutPlotMode,
    identify_overlay: IdentifyOverlayState,
    displays_state: DisplaysViewState,
    presets_state: PresetsViewState,
    profiles_state: ProfilesViewState,
    settings_state: SettingsViewState,
    diagnostics_state: DiagnosticsViewState,
    worker_last_heartbeat: Option<(String, String)>,

    qa_runner: Option<QaScreenshotRunner>,
    qa_mode: bool,
}

impl MellowrayApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        start_minimized: bool,
        screenshot_dir: Option<PathBuf>,
    ) -> Self {
        let load_res = load_config();
        let mut config = load_res.config;

        // If user launched in QA screenshot mode, do not mutate startup or persistent user config unnecessarily.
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

        // Apply active profile and automation snapshot on initial startup (unless headless QA-only wants clean UI? Actually applying active profile makes LUT & capability badges honest).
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

        // Surface config load notices concisely via Toast (skipped in screenshot QA runs so cards remain unobstructed)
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
        }

        if config.measured_date_key.is_empty() {
            config.measured_date_key = current_date_key();
        }

        let window_visible = !start_minimized || qa_mode;
        if start_minimized && !qa_mode {
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::Visible(false));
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
            settings_state: SettingsViewState::default(),
            diagnostics_state: DiagnosticsViewState::default(),
            worker_last_heartbeat: None,
            qa_runner: screenshot_dir.map(QaScreenshotRunner::new),
            qa_mode,
        }
    }

    fn all_presets(&self) -> Vec<PresetDef> {
        let mut all = builtin_presets();
        all.extend(self.config.custom_presets.iter().cloned());
        all
    }

    fn mark_dirty(&mut self) {
        if !self.qa_mode {
            self.dirty_since = Some(Instant::now());
        }
    }

    fn push_active_profile_to_worker(&mut self, smooth: bool) {
        self.command_generation += 1;
        let gen = self.command_generation;

        // Ensure every known monitor has an entry in the active profile so LinkMode behaves seamlessly.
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

    fn send_automation_update(&self) {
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

    fn toggle_master(&mut self, ctx: &Context) {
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

    fn emergency_reset(&mut self, ctx: &Context) {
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

    fn show_and_focus_window(&mut self, ctx: &Context) {
        self.window_visible = true;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(ViewportCommand::Focus);

        // Win32 fallback: Directly tell Windows to restore and bring window to front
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

    fn hide_to_tray(&mut self, ctx: &Context) {
        self.window_visible = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }

    fn trigger_quit_and_restore(&mut self, ctx: &Context) {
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

    fn poll_background_channels(&mut self, ctx: &Context) {
        // 1. Drain worker events
        while let Ok(ev) = self.worker.event_receiver.try_recv() {
            match ev {
                DisplayEvent::MonitorsUpdated {
                    monitors,
                    baseline_digests: _,
                } => {
                    self.monitors = monitors;
                    if !self
                        .monitors
                        .iter()
                        .any(|m| m.id == self.selected_monitor_id)
                    {
                        self.selected_monitor_id = self
                            .monitors
                            .first()
                            .map(|m| m.id.clone())
                            .unwrap_or_default();
                    }
                    // Hydrate baseline snapshots from global Win32 registry (or identity fallback)
                    for m in &self.monitors {
                        if let Some(base) = get_recorded_baseline(&m.id) {
                            self.baselines.insert(m.id.clone(), base);
                        }
                    }
                    // Ensure active profile holds entries for newly attached displays
                    let active_id = self.config.active_profile_id.clone();
                    if let Some(prof) = self.config.profiles.iter_mut().find(|p| p.id == active_id)
                    {
                        for m in &self.monitors {
                            prof.per_monitor.entry(m.id.clone()).or_default();
                        }
                        if let Some(sel_cfg) = prof.per_monitor.get(&self.selected_monitor_id) {
                            self.presets_state.inspected_id = sel_cfg.preset_id.clone();
                        }
                    }
                }
                DisplayEvent::MonitorApplyResult {
                    generation: _,
                    monitor_id,
                    capability,
                } => {
                    if let Some(m) = self.monitors.iter_mut().find(|m| m.id == monitor_id) {
                        m.capability = capability;
                    }
                }
                DisplayEvent::AutoPaused { app_name, .. } => {
                    self.auto_paused_for = Some(app_name);
                }
                DisplayEvent::AutoResumed => {
                    self.auto_paused_for = None;
                }
                DisplayEvent::ForegroundAppChanged { app_name } => {
                    self.foreground_app = app_name;
                }
                DisplayEvent::ScheduleProfileRequested { profile_id } => {
                    if self.config.active_profile_id != profile_id
                        && self.config.profiles.iter().any(|p| p.id == profile_id)
                    {
                        self.config.active_profile_id = profile_id;
                        self.push_active_profile_to_worker(true);
                        self.send_automation_update();
                        self.mark_dirty();
                        Toast::new("Schedule switched workspace profile")
                            .tone(BadgeTone::Info)
                            .show(ctx);
                    }
                }
                DisplayEvent::DdcWriteResult { monitor_id, result } => {
                    if let Err(err) = result {
                        Toast::new(format!("DDC/CI write failed ({monitor_id})"))
                            .tone(BadgeTone::Warning)
                            .description(err)
                            .show(ctx);
                    }
                }
                DisplayEvent::WorkerHeartbeat { time_hm, last_op } => {
                    self.worker_last_heartbeat = Some((time_hm, last_op));
                }
                DisplayEvent::Log(entry) => {
                    if self.logs.len() >= 250 {
                        self.logs.pop_front();
                    }
                    self.logs.push_back(entry);
                }
            }
        }

        // 2. Drain system tray actions
        for action in self.tray.poll_actions() {
            match action {
                TrayAction::OpenWindow => self.show_and_focus_window(ctx),
                TrayAction::TogglePause => self.toggle_master(ctx),
                TrayAction::SwitchProfile(pid) => {
                    if self.config.profiles.iter().any(|p| p.id == pid) {
                        self.config.active_profile_id = pid;
                        self.config.master_enabled = true;
                        self.push_active_profile_to_worker(true);
                        self.send_automation_update();
                        self.mark_dirty();
                    }
                }
                TrayAction::ResetDisplays => self.emergency_reset(ctx),
                TrayAction::OpenSettings => {
                    self.route = NavRoute::Settings;
                    self.show_and_focus_window(ctx);
                }
                TrayAction::QuitAndRestore => self.trigger_quit_and_restore(ctx),
            }
        }

        // 3. Drain global hotkeys
        for hk in self.hotkeys.poll_actions() {
            match hk {
                HotkeyAction::TogglePause => self.toggle_master(ctx),
                HotkeyAction::EmergencyReset => self.emergency_reset(ctx),
            }
        }

        // 4. Drain Win32 lifecycle events
        while let Ok(ev) = self.sys_rx.try_recv() {
            match ev {
                SystemEvent::DisplayTopologyChanged | SystemEvent::PowerResumed => {
                    self.worker.try_send(DisplayCommand::RefreshMonitors);
                    if self.config.master_enabled {
                        self.push_active_profile_to_worker(false);
                    }
                }
                SystemEvent::PowerSuspending => {}
                SystemEvent::FocusWindowRequested => {
                    self.show_and_focus_window(ctx);
                }
                SystemEvent::QuitRequested => {
                    self.trigger_quit_and_restore(ctx);
                }
            }
        }
    }

    fn step_active_session_clock(&mut self) {
        let now = Instant::now();
        let elapsed = now
            .saturating_duration_since(self.last_active_tick)
            .as_secs();
        if elapsed == 0 {
            return;
        }
        self.last_active_tick = now;

        let today = current_date_key();
        if self.config.measured_date_key != today {
            self.config.measured_date_key = today;
            self.config.measured_active_seconds_today = 0;
        }

        if !self.config.master_enabled || self.auto_paused_for.is_some() {
            return;
        }

        let any_filtered = self.monitors.iter().any(|m| {
            if m.color_mgmt.blocks_legacy_gamma() && !m.capability.is_actively_filtering() {
                return false;
            }
            self.config
                .active_profile()
                .and_then(|prof| prof.per_monitor.get(&m.id))
                .is_some_and(|c| c.enabled && c.preset_id != "off" && c.intensity > 0.01)
        });
        if any_filtered {
            self.config.measured_active_seconds_today = self
                .config
                .measured_active_seconds_today
                .saturating_add(elapsed.min(5));
        }
    }

    fn flush_debounced_save(&mut self) {
        if self.qa_mode {
            return;
        }
        if let Some(since) = self.dirty_since {
            if since.elapsed() >= Duration::from_millis(500) {
                self.dirty_since = None;
                let snapshot = self.config.clone();
                std::thread::Builder::new()
                    .name("mellowray-config-save".to_string())
                    .spawn(move || {
                        let _ = save_config(&snapshot);
                    })
                    .ok();
            }
        }
    }

    fn step_qa_runner(&mut self, ctx: &Context) {
        let Some(runner) = self.qa_runner.as_mut() else {
            return;
        };

        // Check if screenshot callback finished
        let captured = runner.pending_save.lock().ok().and_then(|mut g| g.take());
        if let Some((path, img)) = captured {
            let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            let _ = image::save_buffer(
                &path,
                &rgba,
                img.size[0] as u32,
                img.size[1] as u32,
                image::ColorType::Rgba8,
            );
            runner.step_idx += 1;
            runner.phase = if runner.step_idx < runner.steps.len() {
                QaPhase::ApplyState
            } else {
                QaPhase::Done
            };
        }

        match runner.phase {
            QaPhase::ApplyState => {
                let spec = runner.steps[runner.step_idx].clone();
                self.route = spec.route;
                if self.config.theme_mode != spec.theme {
                    self.config.theme_mode = spec.theme;
                    install_prism_fonts_and_theme(ctx, spec.theme, true);
                }
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(spec.size[0], spec.size[1])));
                runner.settle_frames = 0;
                runner.phase = QaPhase::Settle;
                ctx.request_repaint();
            }
            QaPhase::Settle => {
                runner.settle_frames += 1;
                if runner.settle_frames >= 4 {
                    let spec = &runner.steps[runner.step_idx];
                    let path = runner.output_dir.join(spec.filename);
                    let slot = Arc::clone(&runner.pending_save);
                    let ctx_cb = ctx.clone();
                    ctx.request_screenshot(move |img| {
                        if let Ok(mut guard) = slot.lock() {
                            *guard = Some((path, img));
                        }
                        ctx_cb.request_repaint();
                    });
                    runner.phase = QaPhase::AwaitImage;
                }
                ctx.request_repaint();
            }
            QaPhase::AwaitImage => {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            QaPhase::Done => {
                self.explicit_quit = true;
                self.qa_runner = None;
                self.worker.shutdown(true, Duration::from_millis(400));
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for MellowrayApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll_background_channels(ctx);
        self.step_active_session_clock();
        self.flush_debounced_save();

        // Intercept close button (X) when close_to_tray is enabled and not explicit quit or QA run.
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

        // Low-frequency repaint so background events (tray clicks, named-pipe activations, clock) are processed smoothly.
        if self.qa_runner.is_none() {
            let interval = if self.window_visible {
                Duration::from_secs(5)
            } else {
                Duration::from_millis(250)
            };
            ctx.request_repaint_after(interval);
        }

        self.step_qa_runner(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let theme = Theme::current(&ctx);
        let p = theme.palette.clone();
        let is_light = self.config.theme_mode == ThemeMode::BotanicalPaper;

        // Global emergency reset / toggle shortcuts inside focused window too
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

        // Root shell split cleanly: Left fixed navigation rail + Right scrollable workspace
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
                self.render_sidebar(
                    ui,
                    &p,
                    rail_collapsed,
                    auto_narrow,
                    sb_fg,
                    sb_muted,
                    is_light,
                );
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(18, 14)),
            )
            .show(ui, |ui| {
                self.render_workspace_header(ui, &p);
                ui.add_space(12.0);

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
                                    HomeAction::EmergencyReset => self.emergency_reset(&ctx),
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
                                        self.worker.try_send(DisplayCommand::SetDdcContrast {
                                            monitor_id,
                                            value,
                                        });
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
                                        install_prism_fonts_and_theme(
                                            &ctx,
                                            mode,
                                            self.config.reduce_motion,
                                        );
                                        self.mark_dirty();
                                    }
                                    SettingsAction::ReduceMotionChanged => {
                                        install_prism_fonts_and_theme(
                                            &ctx,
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
                                        match set_launch_at_startup(
                                            enable,
                                            self.config.start_minimized,
                                        ) {
                                            Ok(()) => {
                                                self.settings_state.startup_error = None;
                                            }
                                            Err(err) => {
                                                self.settings_state.startup_error =
                                                    Some(err.to_string());
                                            }
                                        }
                                        self.mark_dirty();
                                    }
                                    SettingsAction::ApplyHotkeys => {
                                        self.hotkeys.apply_config(&self.config.hotkeys);
                                        self.mark_dirty();
                                    }
                                    SettingsAction::ResetDisplaysNow => {
                                        self.emergency_reset(&ctx);
                                    }
                                    SettingsAction::OpenNightLight => {
                                        open_windows_night_light_settings();
                                    }
                                    SettingsAction::LaunchUninstaller => {
                                        launch_registered_uninstaller(&ctx);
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
                                        crate::persistence::Updater::launch_installer_and_exit(
                                            &path,
                                        );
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
                                        self.emergency_reset(&ctx);
                                    }
                                }
                            }
                        }
                    });
            });

        // Multi-monitor Identify screen overlay viewports
        self.identify_overlay.show(&ctx);

        // First-run close-to-tray explanation modal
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

impl MellowrayApp {
    #[allow(clippy::too_many_arguments)]
    fn render_sidebar(
        &mut self,
        ui: &mut Ui,
        p: &elegance::Palette,
        collapsed: bool,
        auto_narrow: bool,
        sb_fg: Color32,
        sb_muted: Color32,
        is_light: bool,
    ) {
        // Brand Header
        ui.horizontal(|ui| {
            let (emblem_rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::hover());
            paint_prism_emblem(ui.painter(), emblem_rect, p.green, true);
            if !collapsed {
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Mellowray").size(15.0).strong().color(sb_fg));
                    ui.label(RichText::new("Display Comfort").size(10.5).color(sb_muted));
                });
            }
        });

        ui.add_space(16.0);

        let nav_items = [
            (NavRoute::Home, ph::HOUSE, ph_fill::HOUSE, "Home"),
            (
                NavRoute::Displays,
                ph::MONITOR,
                ph_fill::MONITOR,
                "Displays",
            ),
            (NavRoute::Presets, ph::STACK, ph_fill::STACK, "Presets"),
            (
                NavRoute::Profiles,
                ph::BOOKMARK_SIMPLE,
                ph_fill::BOOKMARK_SIMPLE,
                "Profiles",
            ),
            (
                NavRoute::Automation,
                ph::LIGHTNING,
                ph_fill::LIGHTNING,
                "Automation",
            ),
        ];

        for (route, icon_r, icon_f, label) in nav_items {
            if nav_rail_button(
                ui,
                collapsed,
                self.route == route,
                icon_r,
                icon_f,
                label,
                sb_fg,
                sb_muted,
                p.green,
            )
            .clicked()
            {
                self.route = route;
            }
            ui.add_space(3.0);
        }

        ui.add_space(10.0);
        let sep_y = ui.cursor().top();
        ui.painter().line_segment(
            [
                pos2(ui.max_rect().left() + 4.0, sep_y),
                pos2(ui.max_rect().right() - 4.0, sep_y),
            ],
            Stroke::new(1.0, sidebar_border(p)),
        );
        ui.add_space(10.0);

        for (route, icon_r, icon_f, label) in [
            (
                NavRoute::Settings,
                ph::GEAR_SIX,
                ph_fill::GEAR_SIX,
                "Settings",
            ),
            (
                NavRoute::Diagnostics,
                ph::PULSE,
                ph_fill::PULSE,
                "Diagnostics",
            ),
        ] {
            if nav_rail_button(
                ui,
                collapsed,
                self.route == route,
                icon_r,
                icon_f,
                label,
                sb_fg,
                sb_muted,
                p.green,
            )
            .clicked()
            {
                self.route = route;
            }
            ui.add_space(3.0);
        }

        // Bottom ambient botanical contour + Shield Active Pill + collapse toggle
        ui.with_layout(egui::Layout::bottom_up(Align::Min), |ui| {
            if !auto_narrow {
                if nav_rail_button(
                    ui,
                    collapsed,
                    false,
                    if collapsed {
                        ph::CARET_RIGHT
                    } else {
                        ph::CARET_LEFT
                    },
                    if collapsed {
                        ph::CARET_RIGHT
                    } else {
                        ph::CARET_LEFT
                    },
                    if collapsed { "Expand" } else { "Collapse Rail" },
                    sb_fg,
                    sb_muted,
                    p.green,
                )
                .clicked()
                {
                    self.sidebar_manual_collapsed = !self.sidebar_manual_collapsed;
                }
                ui.add_space(6.0);
            }

            if !collapsed {
                let any_lut = self.monitors.iter().any(|m| {
                    matches!(
                        m.capability,
                        crate::model::DisplayCapabilityState::AppliedBestEffort { .. }
                    )
                });
                let any_overlay = self.monitors.iter().any(|m| {
                    matches!(
                        m.capability,
                        crate::model::DisplayCapabilityState::SoftwareOverlayActive { .. }
                    )
                });
                let any_blocked = self.monitors.iter().any(|m| {
                    matches!(
                        m.capability,
                        crate::model::DisplayCapabilityState::HdrOrAcmBlocked { .. }
                    )
                });
                let any_err = self.monitors.iter().any(|m| {
                    matches!(
                        m.capability,
                        crate::model::DisplayCapabilityState::ApplyFailed { .. }
                            | crate::model::DisplayCapabilityState::Unsupported { .. }
                    )
                });

                let (status_title, dot_color, detail_sub) = if !self.config.master_enabled {
                    (
                        "Shield Paused",
                        sb_muted,
                        format!("{} display(s) • Baseline", self.monitors.len()),
                    )
                } else if self.auto_paused_for.is_some() {
                    (
                        "Auto-Paused",
                        p.warning,
                        self.auto_paused_for.clone().unwrap_or_default(),
                    )
                } else if any_lut {
                    (
                        "Shield Active",
                        p.green,
                        format!("{} display(s) • Gamma LUT", self.monitors.len()),
                    )
                } else if any_overlay {
                    (
                        "Overlay Active",
                        p.green,
                        format!("{} display(s) • Software tint", self.monitors.len()),
                    )
                } else if any_err {
                    ("Filter Error", p.danger, "Check Diagnostics".to_string())
                } else if any_blocked {
                    (
                        "HDR / ACM Blocked",
                        p.warning,
                        "Legacy LUT disabled".to_string(),
                    )
                } else {
                    (
                        "Standby",
                        sb_muted,
                        format!("{} display(s) • Ready", self.monitors.len()),
                    )
                };

                let pill_frame = egui::Frame::new()
                    .fill(if is_light {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 18)
                    } else {
                        p.input_bg
                    })
                    .stroke(Stroke::new(1.0, dot_color.gamma_multiply(0.38)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 10));

                let resp = pill_frame
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(40.0);
                        ui.horizontal(|ui| {
                            let (dot_rect, _) =
                                ui.allocate_exact_size(vec2(10.0, 14.0), egui::Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 4.5, dot_color);
                            ui.add_space(2.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(
                                    RichText::new(status_title).size(12.5).strong().color(sb_fg),
                                );
                                ui.label(RichText::new(detail_sub).size(11.0).color(sb_muted));
                            });
                        });
                    })
                    .response;
                if resp.interact(egui::Sense::click()).clicked() {
                    self.route = NavRoute::Diagnostics;
                }

                // Subtle layered horizon wave painted neatly behind the lower sidebar space
                let panel_rect = ui.max_rect();
                if ui.available_height() > 54.0 {
                    let wave_h = 46.0;
                    let wave_top = ui.cursor().bottom() - wave_h;
                    let pts: Vec<Pos2> = (0..=16)
                        .map(|i| {
                            let t = i as f32 / 16.0;
                            let x = panel_rect.left() + t * panel_rect.width();
                            let y = wave_top + 18.0 + (t * std::f32::consts::PI * 1.4).sin() * 9.0;
                            pos2(x, y)
                        })
                        .collect();
                    ui.painter().add(egui::Shape::line(
                        pts,
                        Stroke::new(1.2, p.green.gamma_multiply(0.22)),
                    ));
                }
            } else {
                let dot_color = if self.config.master_enabled && self.auto_paused_for.is_none() {
                    p.green
                } else {
                    sb_muted
                };
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    let (dot_rect, r) =
                        ui.allocate_exact_size(vec2(16.0, 16.0), egui::Sense::click());
                    ui.painter()
                        .circle_filled(dot_rect.center(), 5.0, dot_color);
                    if r.clicked() {
                        self.route = NavRoute::Diagnostics;
                    }
                });
            }
        });
    }

    fn render_workspace_header(&mut self, ui: &mut Ui, p: &elegance::Palette) {
        let (hour, _) = get_windows_local_hm();
        let greeting = greeting_for_hour(hour);

        let subtitle = if !self.config.master_enabled {
            "Filtering is paused — displays reflect hardware baseline.".to_string()
        } else if let Some(app_name) = &self.auto_paused_for {
            format!("Temporarily auto-paused while {app_name} is focused.")
        } else {
            let active_prof = self
                .config
                .active_profile()
                .map(|pr| pr.name.as_str())
                .unwrap_or("Default");
            format!(
                "Active profile: {active_prof} • {} display(s) connected",
                self.monitors.len()
            )
        };

        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(greeting).size(19.5).strong().color(p.text));
                ui.label(RichText::new(subtitle).size(12.0).color(p.text_muted));
            });

            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                // Master Protection Switch
                let prev_master = self.config.master_enabled;
                let mut master = self.config.master_enabled;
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
                    self.toggle_master(&ctx);
                }

                // Quick Theme Switch Button
                let theme_icon = if self.config.theme_mode == ThemeMode::ObsidianForest {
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
                    .on_hover_text(
                        "Switch between Obsidian Forest (Dark) and Botanical Paper (Light)",
                    )
                    .clicked()
                {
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

                // Auto-pause status indicator pill
                if let Some(app) = self.auto_paused_for.clone() {
                    if ui
                        .add(
                            Button::icon_text(
                                ph_char(ph::PAUSE_CIRCLE),
                                format!("Auto-Paused: {app}"),
                            )
                            .accent(Accent::Amber)
                            .outline()
                            .size(ButtonSize::Small),
                        )
                        .clicked()
                    {
                        self.route = NavRoute::Automation;
                    }
                } else if self.config.app_auto_pause {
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
                        self.route = NavRoute::Automation;
                    }
                }
            });
        });
    }
}

fn launch_registered_uninstaller(ctx: &Context) {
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

fn current_date_key() -> String {
    unsafe {
        let st = windows::Win32::System::SystemInformation::GetLocalTime();
        format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay)
    }
}

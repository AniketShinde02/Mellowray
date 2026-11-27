use std::time::{Duration, Instant};

use egui::Context;
use elegance::{BadgeTone, Toast};

use crate::engine::worker::{DisplayCommand, DisplayEvent};
use crate::persistence::save_config;
use crate::tray::{HotkeyAction, TrayAction};
use crate::ui::app::MellowrayApp;
use crate::ui::header::current_date_key;
use crate::ui::nav::NavRoute;
use crate::win32::{get_recorded_baseline, SystemEvent};

impl MellowrayApp {
    pub(crate) fn poll_background_channels(&mut self, ctx: &Context) {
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

        // 5. Poll background in-app updater
        self.settings_state.updater.poll();
        if !self.settings_state.update_notified {
            if let crate::persistence::UpdateState::UpdateAvailable { version, .. } =
                self.settings_state.updater.state()
            {
                self.settings_state.update_notified = true;
                Toast::new(format!("Mellowray v{version} is available"))
                    .tone(BadgeTone::Info)
                    .description("Open Settings → About to download & install.")
                    .show(ctx);
            }
        }
    }

    pub(crate) fn step_active_session_clock(&mut self) {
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

    pub(crate) fn flush_debounced_save(&mut self) {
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
}

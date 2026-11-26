use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::OpenOptions;
use std::io::Write;
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::color::GammaRamp;
use crate::model::{
    AutoPauseScope, DisplayCapabilityState, MonitorFilterConfig, MonitorId, MonitorInfo,
    ScheduleRule,
};
use crate::persistence::get_logs_dir;

use super::backend::DisplayBackend;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

#[derive(Clone, Debug)]
pub struct DiagnosticLogEntry {
    pub time_hm: String,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Clone, Debug)]
pub enum DisplayCommand {
    ApplyConfig {
        generation: u64,
        monitor_id: MonitorId,
        config: MonitorFilterConfig,
        smooth: bool,
    },
    ApplyAll {
        generation: u64,
        targets: HashMap<MonitorId, MonitorFilterConfig>,
        smooth: bool,
    },
    SetMasterEnabled {
        generation: u64,
        enabled: bool,
        smooth: bool,
    },
    RestoreMonitor {
        generation: u64,
        monitor_id: MonitorId,
    },
    RestoreAll {
        generation: u64,
    },
    EmergencyReset {
        generation: u64,
    },
    RefreshMonitors,
    ProbeDdc {
        monitor_id: MonitorId,
    },
    SetDdcBrightness {
        monitor_id: MonitorId,
        value: u32,
    },
    SetDdcContrast {
        monitor_id: MonitorId,
        value: u32,
    },
    UpdateAutomation {
        excluded_apps: Vec<String>,
        auto_pause_enabled: bool,
        auto_pause_scope: AutoPauseScope,
        auto_pause_override: bool,
        schedule: ScheduleRule,
        keep_alive_reapply: bool,
        keep_alive_interval_secs: u64,
        enable_overlay_fallback: bool,
        active_profile_id: String,
    },
    Shutdown {
        restore_displays: bool,
        ack: SyncSender<()>,
    },
}

#[derive(Clone, Debug)]
pub enum DisplayEvent {
    MonitorsUpdated {
        monitors: Vec<MonitorInfo>,
        baseline_digests: HashMap<MonitorId, u32>,
    },
    MonitorApplyResult {
        generation: u64,
        monitor_id: MonitorId,
        capability: DisplayCapabilityState,
    },
    AutoPaused {
        app_name: String,
        scope: AutoPauseScope,
        affected_monitors: Vec<MonitorId>,
    },
    AutoResumed,
    ForegroundAppChanged {
        app_name: Option<String>,
    },
    ScheduleProfileRequested {
        profile_id: String,
    },
    DdcWriteResult {
        monitor_id: MonitorId,
        result: Result<(), String>,
    },
    WorkerHeartbeat {
        time_hm: String,
        last_op: String,
    },
    Log(DiagnosticLogEntry),
}

#[derive(Default)]
struct MailboxInner {
    pending_applies: HashMap<MonitorId, (u64, MonitorFilterConfig, bool)>,
    controls: VecDeque<DisplayCommand>,
    latest_generation: u64,
}

pub struct DisplayWorkerHandle {
    mailbox: Arc<(Mutex<MailboxInner>, Condvar)>,
    pub event_receiver: Receiver<DisplayEvent>,
    join_handle: Option<thread::JoinHandle<()>>,
}

impl DisplayWorkerHandle {
    /// Non-blocking command dispatch: slider updates coalesce in O(1) inside the mailbox,
    /// and control commands enqueue without ever blocking the UI thread.
    pub fn try_send(&self, cmd: DisplayCommand) {
        let (lock, cvar) = &*self.mailbox;
        if let Ok(mut inner) = lock.lock() {
            match cmd {
                DisplayCommand::ApplyConfig {
                    generation,
                    monitor_id,
                    config,
                    smooth,
                } => {
                    inner.latest_generation = inner.latest_generation.max(generation);
                    inner
                        .pending_applies
                        .insert(monitor_id, (generation, config, smooth));
                }
                DisplayCommand::ApplyAll {
                    generation,
                    targets,
                    smooth,
                } => {
                    inner.latest_generation = inner.latest_generation.max(generation);
                    for (id, cfg) in targets {
                        inner.pending_applies.insert(id, (generation, cfg, smooth));
                    }
                }
                other => {
                    inner.controls.push_back(other);
                }
            }
            cvar.notify_one();
        }
    }

    /// Reliably enqueues control commands without blocking the UI thread.
    pub fn send_control(&self, cmd: DisplayCommand) {
        self.try_send(cmd);
    }

    /// Orderly bounded shutdown with optional display restoration.
    /// Never blocks indefinitely on `join()` if a Win32 driver call is hung.
    pub fn shutdown(&mut self, restore_displays: bool, timeout: Duration) -> bool {
        let (ack_tx, ack_rx) = mpsc::sync_channel(1);
        self.try_send(DisplayCommand::Shutdown {
            restore_displays,
            ack: ack_tx,
        });
        let acked = ack_rx.recv_timeout(timeout).is_ok();
        if let Some(handle) = self.join_handle.take() {
            if acked {
                let _ = handle.join();
            }
        }
        acked
    }
}

pub fn spawn_display_worker<B: DisplayBackend>(backend: B) -> DisplayWorkerHandle {
    spawn_display_worker_with_wakeup(backend, || {})
}

pub fn spawn_display_worker_with_wakeup<B, W>(backend: B, wake_ui: W) -> DisplayWorkerHandle
where
    B: DisplayBackend,
    W: Fn() + Send + 'static,
{
    let mailbox = Arc::new((Mutex::new(MailboxInner::default()), Condvar::new()));
    let mailbox_worker = Arc::clone(&mailbox);
    let (event_tx, event_rx) = mpsc::channel::<DisplayEvent>();

    let join_handle = thread::Builder::new()
        .name("mellowray-display-worker".to_string())
        .spawn(move || {
            worker_loop(backend, mailbox_worker, event_tx, Box::new(wake_ui));
        })
        .expect("Failed to spawn Mellowray display worker thread");

    DisplayWorkerHandle {
        mailbox,
        event_receiver: event_rx,
        join_handle: Some(join_handle),
    }
}

struct ActiveTransition {
    generation: u64,
    start_ramp: GammaRamp,
    target_ramp: GammaRamp,
    start_time: Instant,
    duration: Duration,
}

struct WorkerState {
    monitors: Vec<MonitorInfo>,
    baselines: HashMap<MonitorId, GammaRamp>,
    desired_configs: HashMap<MonitorId, MonitorFilterConfig>,
    current_ramps: HashMap<MonitorId, GammaRamp>,
    active_transitions: HashMap<MonitorId, ActiveTransition>,
    master_enabled: bool,
    excluded_apps: Vec<String>,
    auto_pause_enabled: bool,
    auto_pause_scope: AutoPauseScope,
    auto_pause_override: bool,
    paused_monitors: HashSet<MonitorId>,
    last_paused_app: Option<String>,
    last_foreground_app: Option<String>,
    schedule: ScheduleRule,
    active_profile_id: String,
    last_schedule_profile_sent: Option<String>,
    keep_alive_reapply: bool,
    keep_alive_interval_secs: u64,
    enable_overlay_fallback: bool,
    latest_generation: u64,
    last_ddc_write: HashMap<MonitorId, Instant>,
    pending_ddc_brightness: HashMap<MonitorId, u32>,
    pending_ddc_contrast: HashMap<MonitorId, u32>,
    log_ring: VecDeque<DiagnosticLogEntry>,
}

impl WorkerState {
    fn new() -> Self {
        Self {
            monitors: Vec::new(),
            baselines: HashMap::new(),
            desired_configs: HashMap::new(),
            current_ramps: HashMap::new(),
            active_transitions: HashMap::new(),
            master_enabled: true,
            excluded_apps: Vec::new(),
            auto_pause_enabled: true,
            auto_pause_scope: AutoPauseScope::AllDisplays,
            auto_pause_override: false,
            paused_monitors: HashSet::new(),
            last_paused_app: None,
            last_foreground_app: None,
            schedule: ScheduleRule::default(),
            active_profile_id: "default".to_string(),
            last_schedule_profile_sent: None,
            keep_alive_reapply: true,
            keep_alive_interval_secs: 30,
            enable_overlay_fallback: true,
            latest_generation: 0,
            last_ddc_write: HashMap::new(),
            pending_ddc_brightness: HashMap::new(),
            pending_ddc_contrast: HashMap::new(),
            log_ring: VecDeque::with_capacity(200),
        }
    }
}

fn emit_heartbeat<B: DisplayBackend>(
    backend: &mut B,
    event_tx: &mpsc::Sender<DisplayEvent>,
    last_op: impl Into<String>,
) {
    let (h, m) = backend.local_time_hm();
    let _ = event_tx.send(DisplayEvent::WorkerHeartbeat {
        time_hm: format!("{h:02}:{m:02}"),
        last_op: last_op.into(),
    });
}

fn emit_log<B: DisplayBackend>(
    backend: &mut B,
    state: &mut WorkerState,
    event_tx: &mpsc::Sender<DisplayEvent>,
    level: LogLevel,
    message: impl Into<String>,
) {
    let (h, m) = backend.local_time_hm();
    let entry = DiagnosticLogEntry {
        time_hm: format!("{h:02}:{m:02}"),
        level,
        message: message.into(),
    };
    if state.log_ring.len() >= 200 {
        state.log_ring.pop_front();
    }
    state.log_ring.push_back(entry.clone());
    append_log_to_disk(&entry);
    let _ = event_tx.send(DisplayEvent::Log(entry));
}

fn append_log_to_disk(entry: &DiagnosticLogEntry) {
    let log_file = get_logs_dir().join("mellowray.log");
    // Rotate cleanly if log exceeds 512 KB.
    if let Ok(meta) = std::fs::metadata(&log_file) {
        if meta.len() > 512 * 1024 {
            let old = get_logs_dir().join("mellowray.log.old");
            let _ = std::fs::rename(&log_file, old);
        }
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_file) {
        let lvl = match entry.level {
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        };
        let _ = writeln!(file, "[{}] [{}] {}", entry.time_hm, lvl, entry.message);
    }
}

fn worker_loop<B: DisplayBackend>(
    mut backend: B,
    mailbox: Arc<(Mutex<MailboxInner>, Condvar)>,
    event_tx: mpsc::Sender<DisplayEvent>,
    wake_ui: Box<dyn Fn() + Send>,
) {
    let mut state = WorkerState::new();
    refresh_monitors_and_baselines(&mut backend, &mut state, &event_tx, false);
    emit_heartbeat(&mut backend, &event_tx, "Initialized");
    wake_ui();

    let mut last_app_check = Instant::now();
    let mut last_topology_check = Instant::now();
    let mut last_keep_alive = Instant::now();
    let mut last_schedule_check = Instant::now() - Duration::from_secs(60);

    loop {
        let wait_dur = if !state.active_transitions.is_empty()
            || !state.pending_ddc_brightness.is_empty()
            || !state.pending_ddc_contrast.is_empty()
        {
            Duration::from_millis(20)
        } else {
            Duration::from_millis(120)
        };

        let (controls, mut pending_applies) = {
            let (lock, cvar) = &*mailbox;
            let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            if guard.controls.is_empty() && guard.pending_applies.is_empty() {
                let (g, _) = cvar
                    .wait_timeout(guard, wait_dur)
                    .unwrap_or_else(|e| e.into_inner());
                guard = g;
            }
            let c = std::mem::take(&mut guard.controls);
            let p = std::mem::take(&mut guard.pending_applies);
            (c, p)
        };

        let mut shutdown_ack: Option<(bool, SyncSender<()>)> = None;
        for cmd in controls {
            if let Some(ack) = handle_cmd(
                cmd,
                &mut backend,
                &mut state,
                &mut pending_applies,
                &event_tx,
            ) {
                shutdown_ack = Some(ack);
                break;
            }
        }

        if let Some((restore_displays, ack)) = shutdown_ack {
            backend.clear_all_software_overlays();
            if restore_displays {
                restore_all_monitors(&mut backend, &mut state, &event_tx, 0);
            }
            emit_log(
                &mut backend,
                &mut state,
                &event_tx,
                LogLevel::Info,
                format!("Worker shutdown complete (restore_displays={restore_displays})"),
            );
            let _ = ack.send(());
            break;
        }

        // Apply coalesced per-monitor filter updates.
        if !pending_applies.is_empty() {
            for (monitor_id, (gen_id, cfg, smooth)) in pending_applies {
                let cfg = cfg.sanitized();
                state
                    .desired_configs
                    .insert(monitor_id.clone(), cfg.clone());
                if state.master_enabled && !state.paused_monitors.contains(&monitor_id) {
                    schedule_or_apply_monitor(
                        &mut backend,
                        &mut state,
                        &monitor_id,
                        &cfg,
                        gen_id,
                        smooth,
                        &event_tx,
                    );
                }
            }
            emit_heartbeat(&mut backend, &event_tx, "Applied filter update");
            wake_ui();
        }

        // Advance any active 300ms transitions.
        if !state.active_transitions.is_empty() {
            advance_transitions(&mut backend, &mut state, &event_tx);
            wake_ui();
        }

        // Flush rate-limited DDC/CI brightness/contrast writes (~120ms per monitor).
        flush_pending_ddc(&mut backend, &mut state, &event_tx, &wake_ui);

        // Foreground app polling for Smart Auto-Pause (~1.5s).
        if state.auto_pause_enabled
            && state.master_enabled
            && !state.auto_pause_override
            && last_app_check.elapsed() >= Duration::from_millis(1500)
        {
            last_app_check = Instant::now();
            poll_foreground_auto_pause(&mut backend, &mut state, &event_tx, &wake_ui);
        } else if (!state.auto_pause_enabled || state.auto_pause_override)
            && !state.paused_monitors.is_empty()
        {
            resume_auto_paused_monitors(&mut backend, &mut state, &event_tx, &wake_ui);
        }

        // Schedule evaluation every 15s.
        if state.schedule.enabled && last_schedule_check.elapsed() >= Duration::from_secs(15) {
            last_schedule_check = Instant::now();
            let (h, m) = backend.local_time_hm();
            if let Some(target_prof) = state.schedule.desired_profile_at(h, m).map(str::to_string) {
                if target_prof != state.active_profile_id
                    && state.last_schedule_profile_sent.as_deref() != Some(target_prof.as_str())
                {
                    state.last_schedule_profile_sent = Some(target_prof.clone());
                    let _ = event_tx.send(DisplayEvent::ScheduleProfileRequested {
                        profile_id: target_prof.clone(),
                    });
                    emit_log(
                        &mut backend,
                        &mut state,
                        &event_tx,
                        LogLevel::Info,
                        format!(
                            "Schedule requested profile switch -> {target_prof} at {h:02}:{m:02}"
                        ),
                    );
                    wake_ui();
                }
            }
        }

        // Keep-alive reapply (guards against Windows/UAC/fullscreen LUT resets).
        if state.keep_alive_reapply
            && state.master_enabled
            && state.active_transitions.is_empty()
            && last_keep_alive.elapsed() >= Duration::from_secs(state.keep_alive_interval_secs)
        {
            last_keep_alive = Instant::now();
            reapply_active_filters(&mut backend, &mut state, &event_tx);
        }

        // Backup topology check every 4s (also catches events if WM_DISPLAYCHANGE wasn't delivered).
        if last_topology_check.elapsed() >= Duration::from_secs(4) {
            last_topology_check = Instant::now();
            check_topology_changes(&mut backend, &mut state, &event_tx, &wake_ui);
        }
    }
}

fn handle_cmd<B: DisplayBackend>(
    cmd: DisplayCommand,
    backend: &mut B,
    state: &mut WorkerState,
    pending_applies: &mut HashMap<MonitorId, (u64, MonitorFilterConfig, bool)>,
    event_tx: &mpsc::Sender<DisplayEvent>,
) -> Option<(bool, SyncSender<()>)> {
    match cmd {
        DisplayCommand::ApplyConfig {
            generation,
            monitor_id,
            config,
            smooth,
        } => {
            state.latest_generation = state.latest_generation.max(generation);
            pending_applies.insert(monitor_id, (generation, config, smooth));
        }
        DisplayCommand::ApplyAll {
            generation,
            targets,
            smooth,
        } => {
            state.latest_generation = state.latest_generation.max(generation);
            for (id, cfg) in targets {
                pending_applies.insert(id, (generation, cfg, smooth));
            }
        }
        DisplayCommand::SetMasterEnabled {
            generation,
            enabled,
            smooth,
        } => {
            state.latest_generation = state.latest_generation.max(generation);
            state.master_enabled = enabled;
            if !enabled {
                state.active_transitions.clear();
                restore_all_monitors(backend, state, event_tx, generation);
                emit_log(
                    backend,
                    state,
                    event_tx,
                    LogLevel::Info,
                    "Master filter paused; restored captured display baselines",
                );
            } else {
                let ids: Vec<MonitorId> = state.monitors.iter().map(|m| m.id.clone()).collect();
                for id in ids {
                    if let Some(cfg) = state.desired_configs.get(&id).cloned() {
                        pending_applies.insert(id, (generation, cfg, smooth));
                    }
                }
                emit_log(
                    backend,
                    state,
                    event_tx,
                    LogLevel::Info,
                    "Master filter resumed",
                );
            }
        }
        DisplayCommand::RestoreMonitor {
            generation,
            monitor_id,
        } => {
            state.active_transitions.remove(&monitor_id);
            if let Some(mon) = state.monitors.iter().find(|m| m.id == monitor_id).cloned() {
                if let Some(base) = state.baselines.get(&monitor_id).copied() {
                    let cap = match backend.restore_gamma_ramp(&mon, &base) {
                        Ok(()) => {
                            state.current_ramps.insert(monitor_id.clone(), base);
                            DisplayCapabilityState::Supported
                        }
                        Err(e) => DisplayCapabilityState::ApplyFailed {
                            reason: e.to_string(),
                        },
                    };
                    let _ = event_tx.send(DisplayEvent::MonitorApplyResult {
                        generation,
                        monitor_id,
                        capability: cap,
                    });
                }
            }
        }
        DisplayCommand::RestoreAll { generation } => {
            state.active_transitions.clear();
            restore_all_monitors(backend, state, event_tx, generation);
        }
        DisplayCommand::EmergencyReset { generation } => {
            state.active_transitions.clear();
            state.master_enabled = false;
            backend.clear_all_software_overlays();
            let monitors = state.monitors.clone();
            let identity = GammaRamp::identity();
            for mon in &monitors {
                let target = state.baselines.get(&mon.id).copied().unwrap_or(identity);
                let cap = match backend.restore_gamma_ramp(mon, &target) {
                    Ok(()) => {
                        state.current_ramps.insert(mon.id.clone(), target);
                        DisplayCapabilityState::Supported
                    }
                    Err(_) => match backend.restore_gamma_ramp(mon, &identity) {
                        Ok(()) => {
                            state.current_ramps.insert(mon.id.clone(), identity);
                            DisplayCapabilityState::Supported
                        }
                        Err(e) => DisplayCapabilityState::ApplyFailed {
                            reason: e.to_string(),
                        },
                    },
                };
                let _ = event_tx.send(DisplayEvent::MonitorApplyResult {
                    generation,
                    monitor_id: mon.id.clone(),
                    capability: cap,
                });
            }
            emit_log(
                backend,
                state,
                event_tx,
                LogLevel::Warn,
                "Emergency display reset executed",
            );
        }
        DisplayCommand::RefreshMonitors => {
            refresh_monitors_and_baselines(backend, state, event_tx, true);
        }
        DisplayCommand::ProbeDdc { monitor_id } => {
            if let Some(idx) = state.monitors.iter().position(|m| m.id == monitor_id) {
                let mon_clone = state.monitors[idx].clone();
                let (b, c) = backend.probe_ddc(&mon_clone);
                state.monitors[idx].ddc_brightness = b;
                state.monitors[idx].ddc_contrast = c;
                let digests = baseline_digests(&state.baselines);
                let _ = event_tx.send(DisplayEvent::MonitorsUpdated {
                    monitors: state.monitors.clone(),
                    baseline_digests: digests,
                });
            }
        }
        DisplayCommand::SetDdcBrightness { monitor_id, value } => {
            state.pending_ddc_brightness.insert(monitor_id, value);
        }
        DisplayCommand::SetDdcContrast { monitor_id, value } => {
            state.pending_ddc_contrast.insert(monitor_id, value);
        }
        DisplayCommand::UpdateAutomation {
            excluded_apps,
            auto_pause_enabled,
            auto_pause_scope,
            auto_pause_override,
            schedule,
            keep_alive_reapply,
            keep_alive_interval_secs,
            enable_overlay_fallback,
            active_profile_id,
        } => {
            state.excluded_apps = excluded_apps;
            state.auto_pause_enabled = auto_pause_enabled;
            state.auto_pause_scope = auto_pause_scope;
            state.auto_pause_override = auto_pause_override;
            state.schedule = schedule;
            state.keep_alive_reapply = keep_alive_reapply;
            state.keep_alive_interval_secs = keep_alive_interval_secs.clamp(5, 300);
            let prev_overlay = state.enable_overlay_fallback;
            state.enable_overlay_fallback = enable_overlay_fallback;
            if prev_overlay && !enable_overlay_fallback {
                backend.clear_all_software_overlays();
            }
            state.active_profile_id = active_profile_id;
            state.last_schedule_profile_sent = None;
        }
        DisplayCommand::Shutdown {
            restore_displays,
            ack,
        } => {
            return Some((restore_displays, ack));
        }
    }
    None
}

fn schedule_or_apply_monitor<B: DisplayBackend>(
    backend: &mut B,
    state: &mut WorkerState,
    monitor_id: &str,
    cfg: &MonitorFilterConfig,
    generation: u64,
    smooth: bool,
    event_tx: &mpsc::Sender<DisplayEvent>,
) {
    let Some(mon) = state.monitors.iter().find(|m| m.id == monitor_id).cloned() else {
        return;
    };

    if mon.color_mgmt.blocks_legacy_gamma() {
        let cap = if !cfg.enabled || cfg.preset_id == "off" || cfg.intensity <= 0.0001 {
            let _ = backend.clear_software_overlay(&mon);
            DisplayCapabilityState::HdrOrAcmBlocked {
                reason: mon.color_mgmt.summary(),
            }
        } else if state.enable_overlay_fallback {
            match backend.apply_software_overlay(&mon, cfg) {
                Ok(()) => DisplayCapabilityState::SoftwareOverlayActive {
                    reason: format!(
                        "{} — click-through DWM tint active (approximate software filter; hardware gamma LUT disabled by Windows).",
                        mon.color_mgmt.summary()
                    ),
                },
                Err(_) => DisplayCapabilityState::HdrOrAcmBlocked {
                    reason: mon.color_mgmt.summary(),
                },
            }
        } else {
            let _ = backend.clear_software_overlay(&mon);
            DisplayCapabilityState::HdrOrAcmBlocked {
                reason: mon.color_mgmt.summary(),
            }
        };
        update_monitor_cap(&mut state.monitors, monitor_id, cap.clone());
        let _ = event_tx.send(DisplayEvent::MonitorApplyResult {
            generation,
            monitor_id: monitor_id.to_string(),
            capability: cap,
        });
        return;
    }

    let Some(baseline) = state.baselines.get(monitor_id).copied() else {
        let cap = DisplayCapabilityState::Unsupported {
            reason: "Original gamma baseline could not be captured for this display".to_string(),
        };
        update_monitor_cap(&mut state.monitors, monitor_id, cap.clone());
        let _ = event_tx.send(DisplayEvent::MonitorApplyResult {
            generation,
            monitor_id: monitor_id.to_string(),
            capability: cap,
        });
        return;
    };

    let target_ramp = GammaRamp::from_config_with_baseline(cfg, &baseline);
    let start_ramp = state
        .current_ramps
        .get(monitor_id)
        .copied()
        .unwrap_or(baseline);

    if smooth && start_ramp != target_ramp {
        state.active_transitions.insert(
            monitor_id.to_string(),
            ActiveTransition {
                generation,
                start_ramp,
                target_ramp,
                start_time: Instant::now(),
                duration: Duration::from_millis(280),
            },
        );
    } else {
        state.active_transitions.remove(monitor_id);
        let cap = apply_ramp_now(backend, &mon, &target_ramp, cfg, &baseline);
        if !cap.is_blocked_or_error() {
            state
                .current_ramps
                .insert(monitor_id.to_string(), target_ramp);
        } else {
            emit_log(
                backend,
                state,
                event_tx,
                LogLevel::Warn,
                format!("Apply failed on {}: {}", mon.friendly_name, cap.label()),
            );
        }
        update_monitor_cap(&mut state.monitors, monitor_id, cap.clone());
        let _ = event_tx.send(DisplayEvent::MonitorApplyResult {
            generation,
            monitor_id: monitor_id.to_string(),
            capability: cap,
        });
    }
}

fn apply_ramp_now<B: DisplayBackend>(
    backend: &mut B,
    mon: &MonitorInfo,
    target_ramp: &GammaRamp,
    cfg: &MonitorFilterConfig,
    baseline: &GammaRamp,
) -> DisplayCapabilityState {
    if !cfg.enabled || cfg.preset_id == "off" || cfg.intensity <= 0.0001 {
        return match backend.restore_gamma_ramp(mon, baseline) {
            Ok(()) => DisplayCapabilityState::Supported,
            Err(e) => DisplayCapabilityState::ApplyFailed {
                reason: e.to_string(),
            },
        };
    }

    match backend.apply_gamma_ramp(mon, target_ramp) {
        Ok(readback_verified) => DisplayCapabilityState::AppliedBestEffort { readback_verified },
        Err(crate::model::PrismError::HdrOrAcmBlocked { reason, .. }) => {
            DisplayCapabilityState::HdrOrAcmBlocked { reason }
        }
        Err(e) => DisplayCapabilityState::ApplyFailed {
            reason: e.to_string(),
        },
    }
}

fn advance_transitions<B: DisplayBackend>(
    backend: &mut B,
    state: &mut WorkerState,
    event_tx: &mpsc::Sender<DisplayEvent>,
) {
    let now = Instant::now();
    let ids: Vec<MonitorId> = state.active_transitions.keys().cloned().collect();
    let mut finished = Vec::new();

    for id in ids {
        let Some(trans) = state.active_transitions.get(&id) else {
            continue;
        };
        let Some(mon) = state.monitors.iter().find(|m| m.id == id).cloned() else {
            finished.push(id);
            continue;
        };

        let elapsed = now.duration_since(trans.start_time).as_secs_f32();
        let dur = trans.duration.as_secs_f32().max(0.01);
        let raw_t = (elapsed / dur).clamp(0.0, 1.0);
        // Smoothstep easing — restrained, zero bounce.
        let eased = raw_t * raw_t * (3.0 - 2.0 * raw_t);
        let ramp = trans.start_ramp.lerp(&trans.target_ramp, eased);
        let gen_id = trans.generation;

        match backend.apply_gamma_ramp(&mon, &ramp) {
            Ok(readback_verified) => {
                state.current_ramps.insert(id.clone(), ramp);
                if raw_t >= 1.0 {
                    finished.push(id.clone());
                    let cap = if state.desired_configs.get(&id).is_some_and(|c| {
                        !c.enabled || c.preset_id == "off" || c.intensity <= 0.0001
                    }) {
                        DisplayCapabilityState::Supported
                    } else {
                        DisplayCapabilityState::AppliedBestEffort { readback_verified }
                    };
                    update_monitor_cap(&mut state.monitors, &id, cap.clone());
                    let _ = event_tx.send(DisplayEvent::MonitorApplyResult {
                        generation: gen_id,
                        monitor_id: id,
                        capability: cap,
                    });
                }
            }
            Err(e) => {
                finished.push(id.clone());
                let cap = DisplayCapabilityState::ApplyFailed {
                    reason: e.to_string(),
                };
                update_monitor_cap(&mut state.monitors, &id, cap.clone());
                let _ = event_tx.send(DisplayEvent::MonitorApplyResult {
                    generation: gen_id,
                    monitor_id: id,
                    capability: cap,
                });
            }
        }
    }

    for id in finished {
        state.active_transitions.remove(&id);
    }
}

fn flush_pending_ddc<B: DisplayBackend>(
    backend: &mut B,
    state: &mut WorkerState,
    event_tx: &mpsc::Sender<DisplayEvent>,
    wake_ui: &dyn Fn(),
) {
    let now = Instant::now();
    let b_keys: Vec<MonitorId> = state.pending_ddc_brightness.keys().cloned().collect();
    for id in b_keys {
        if state
            .last_ddc_write
            .get(&id)
            .is_some_and(|t| now.duration_since(*t) < Duration::from_millis(120))
        {
            continue;
        }
        if let Some(val) = state.pending_ddc_brightness.remove(&id) {
            if let Some(mon) = state.monitors.iter().find(|m| m.id == id).cloned() {
                state.last_ddc_write.insert(id.clone(), now);
                let res = backend
                    .set_ddc_brightness(&mon, val)
                    .map_err(|e| e.to_string());
                if res.is_ok() {
                    if let Some(m) = state.monitors.iter_mut().find(|m| m.id == id) {
                        if let crate::model::HardwareBrightnessSupport::DdcCi { current, .. } =
                            &mut m.ddc_brightness
                        {
                            *current = val;
                        }
                    }
                }
                let _ = event_tx.send(DisplayEvent::DdcWriteResult {
                    monitor_id: id,
                    result: res,
                });
                wake_ui();
            }
        }
    }

    let c_keys: Vec<MonitorId> = state.pending_ddc_contrast.keys().cloned().collect();
    for id in c_keys {
        if state
            .last_ddc_write
            .get(&id)
            .is_some_and(|t| now.duration_since(*t) < Duration::from_millis(120))
        {
            continue;
        }
        if let Some(val) = state.pending_ddc_contrast.remove(&id) {
            if let Some(mon) = state.monitors.iter().find(|m| m.id == id).cloned() {
                state.last_ddc_write.insert(id.clone(), now);
                let res = backend
                    .set_ddc_contrast(&mon, val)
                    .map_err(|e| e.to_string());
                if res.is_ok() {
                    if let Some(m) = state.monitors.iter_mut().find(|m| m.id == id) {
                        if let crate::model::HardwareBrightnessSupport::DdcCi { current, .. } =
                            &mut m.ddc_contrast
                        {
                            *current = val;
                        }
                    }
                }
                let _ = event_tx.send(DisplayEvent::DdcWriteResult {
                    monitor_id: id,
                    result: res,
                });
                wake_ui();
            }
        }
    }
}

fn poll_foreground_auto_pause<B: DisplayBackend>(
    backend: &mut B,
    state: &mut WorkerState,
    event_tx: &mpsc::Sender<DisplayEvent>,
    wake_ui: &dyn Fn(),
) {
    let fg = backend.foreground_app();
    let fg_name = fg.as_ref().map(|f| f.process_name.clone());
    if fg_name != state.last_foreground_app {
        state.last_foreground_app = fg_name.clone();
        let _ = event_tx.send(DisplayEvent::ForegroundAppChanged {
            app_name: fg_name.clone(),
        });
        wake_ui();
    }

    let Some(info) = fg else {
        return;
    };

    let is_excluded = state
        .excluded_apps
        .iter()
        .any(|ex| info.process_name.eq_ignore_ascii_case(ex));

    if is_excluded {
        let target_ids: HashSet<MonitorId> = match state.auto_pause_scope {
            AutoPauseScope::AllDisplays => state.monitors.iter().map(|m| m.id.clone()).collect(),
            AutoPauseScope::FocusedMonitorOnly => {
                if let Some(gdi) = &info.monitor_gdi_name {
                    state
                        .monitors
                        .iter()
                        .filter(|m| m.gdi_device_name.eq_ignore_ascii_case(gdi))
                        .map(|m| m.id.clone())
                        .collect()
                } else {
                    state.monitors.iter().map(|m| m.id.clone()).collect()
                }
            }
        };

        if target_ids != state.paused_monitors
            || state.last_paused_app.as_deref() != Some(&info.process_name)
        {
            // Restore monitors newly entering pause; resume any monitors no longer in scope.
            let to_resume: Vec<MonitorId> = state
                .paused_monitors
                .difference(&target_ids)
                .cloned()
                .collect();
            for id in to_resume {
                if let Some(cfg) = state.desired_configs.get(&id).cloned() {
                    schedule_or_apply_monitor(
                        backend,
                        state,
                        &id,
                        &cfg,
                        state.latest_generation,
                        false,
                        event_tx,
                    );
                }
            }

            let to_pause: Vec<MonitorId> = target_ids
                .difference(&state.paused_monitors)
                .cloned()
                .collect();
            for id in to_pause {
                if let Some(mon) = state.monitors.iter().find(|m| m.id == id).cloned() {
                    state.active_transitions.remove(&id);
                    let _ = backend.clear_software_overlay(&mon);
                    if let Some(base) = state.baselines.get(&id).copied() {
                        let _ = backend.restore_gamma_ramp(&mon, &base);
                        state.current_ramps.insert(id, base);
                    }
                }
            }

            state.paused_monitors = target_ids.clone();
            state.last_paused_app = Some(info.process_name.clone());
            let _ = event_tx.send(DisplayEvent::AutoPaused {
                app_name: info.process_name,
                scope: state.auto_pause_scope,
                affected_monitors: target_ids.into_iter().collect(),
            });
            wake_ui();
        }
    } else if !state.paused_monitors.is_empty() {
        resume_auto_paused_monitors(backend, state, event_tx, wake_ui);
    }
}

fn resume_auto_paused_monitors<B: DisplayBackend>(
    backend: &mut B,
    state: &mut WorkerState,
    event_tx: &mpsc::Sender<DisplayEvent>,
    wake_ui: &dyn Fn(),
) {
    let paused: Vec<MonitorId> = state.paused_monitors.drain().collect();
    state.last_paused_app = None;
    for id in paused {
        if let Some(cfg) = state.desired_configs.get(&id).cloned() {
            schedule_or_apply_monitor(
                backend,
                state,
                &id,
                &cfg,
                state.latest_generation,
                true,
                event_tx,
            );
        }
    }
    let _ = event_tx.send(DisplayEvent::AutoResumed);
    wake_ui();
}

fn reapply_active_filters<B: DisplayBackend>(
    backend: &mut B,
    state: &mut WorkerState,
    event_tx: &mpsc::Sender<DisplayEvent>,
) {
    let monitors = state.monitors.clone();
    for mon in monitors {
        if state.paused_monitors.contains(&mon.id) || mon.color_mgmt.blocks_legacy_gamma() {
            continue;
        }
        if let (Some(cfg), Some(base)) = (
            state.desired_configs.get(&mon.id).cloned(),
            state.baselines.get(&mon.id).copied(),
        ) {
            if cfg.enabled && cfg.preset_id != "off" && cfg.intensity > 0.0001 {
                let target = GammaRamp::from_config_with_baseline(&cfg, &base);
                let _ = apply_ramp_now(backend, &mon, &target, &cfg, &base);
            }
        }
    }
    let _ = event_tx;
}

fn restore_all_monitors<B: DisplayBackend>(
    backend: &mut B,
    state: &mut WorkerState,
    event_tx: &mpsc::Sender<DisplayEvent>,
    generation: u64,
) {
    backend.clear_all_software_overlays();
    let monitors = state.monitors.clone();
    for mon in monitors {
        if mon.color_mgmt.blocks_legacy_gamma() {
            let cap = DisplayCapabilityState::HdrOrAcmBlocked {
                reason: mon.color_mgmt.summary(),
            };
            update_monitor_cap(&mut state.monitors, &mon.id, cap.clone());
            let _ = event_tx.send(DisplayEvent::MonitorApplyResult {
                generation,
                monitor_id: mon.id,
                capability: cap,
            });
            continue;
        }
        if let Some(base) = state.baselines.get(&mon.id).copied() {
            let cap = match backend.restore_gamma_ramp(&mon, &base) {
                Ok(()) => {
                    state.current_ramps.insert(mon.id.clone(), base);
                    DisplayCapabilityState::Supported
                }
                Err(e) => DisplayCapabilityState::ApplyFailed {
                    reason: e.to_string(),
                },
            };
            update_monitor_cap(&mut state.monitors, &mon.id, cap.clone());
            let _ = event_tx.send(DisplayEvent::MonitorApplyResult {
                generation,
                monitor_id: mon.id,
                capability: cap,
            });
        }
    }
}

fn refresh_monitors_and_baselines<B: DisplayBackend>(
    backend: &mut B,
    state: &mut WorkerState,
    event_tx: &mpsc::Sender<DisplayEvent>,
    reapply_existing: bool,
) {
    match backend.enumerate_monitors() {
        Ok(mut fresh) => {
            for mon in &mut fresh {
                if mon.color_mgmt.blocks_legacy_gamma() {
                    mon.baseline_captured = false;
                    continue;
                }
                if !state.baselines.contains_key(&mon.id) {
                    match backend.capture_baseline(mon) {
                        Ok(base) => {
                            state.baselines.insert(mon.id.clone(), base);
                            mon.baseline_captured = true;
                            if matches!(mon.capability, DisplayCapabilityState::Unknown) {
                                mon.capability = DisplayCapabilityState::Supported;
                            }
                        }
                        Err(e) => {
                            mon.baseline_captured = false;
                            mon.capability = DisplayCapabilityState::Unsupported {
                                reason: e.to_string(),
                            };
                        }
                    }
                } else {
                    mon.baseline_captured = true;
                    if matches!(mon.capability, DisplayCapabilityState::Unknown) {
                        mon.capability = DisplayCapabilityState::Supported;
                    }
                }

                // Preserve cached DDC probe or probe newly discovered displays.
                if let Some(prev) = state.monitors.iter().find(|m| m.id == mon.id) {
                    mon.ddc_brightness = prev.ddc_brightness.clone();
                    mon.ddc_contrast = prev.ddc_contrast.clone();
                } else {
                    let (b, c) = backend.probe_ddc(mon);
                    mon.ddc_brightness = b;
                    mon.ddc_contrast = c;
                }
            }

            // Drop transitions/ramps for disconnected monitors, but keep baselines in memory
            // so replugging the same MonitorId never overwrites its original baseline!
            let active_ids: HashSet<&str> = fresh.iter().map(|m| m.id.as_str()).collect();
            state
                .active_transitions
                .retain(|id, _| active_ids.contains(id.as_str()));

            state.monitors = fresh;
            if reapply_existing && state.master_enabled {
                reapply_active_filters(backend, state, event_tx);
            }

            let digests = baseline_digests(&state.baselines);
            let _ = event_tx.send(DisplayEvent::MonitorsUpdated {
                monitors: state.monitors.clone(),
                baseline_digests: digests,
            });
            if !reapply_existing {
                let sdr_count = state
                    .monitors
                    .iter()
                    .filter(|m| !m.color_mgmt.blocks_legacy_gamma())
                    .count();
                emit_log(
                    backend,
                    state,
                    event_tx,
                    LogLevel::Info,
                    format!(
                        "Initialized display worker: {} display(s) detected ({} SDR writable)",
                        state.monitors.len(),
                        sdr_count
                    ),
                );
            }
        }
        Err(e) => {
            emit_log(
                backend,
                state,
                event_tx,
                LogLevel::Error,
                format!("Display enumeration failed: {e}"),
            );
        }
    }
}

fn check_topology_changes<B: DisplayBackend>(
    backend: &mut B,
    state: &mut WorkerState,
    event_tx: &mpsc::Sender<DisplayEvent>,
    wake_ui: &dyn Fn(),
) {
    if let Ok(fresh) = backend.enumerate_monitors() {
        let changed = fresh.len() != state.monitors.len()
            || fresh.iter().any(|m| {
                !state.monitors.iter().any(|old| {
                    old.id == m.id
                        && old.gdi_device_name == m.gdi_device_name
                        && old.geometry == m.geometry
                        && old.color_mgmt.blocks_legacy_gamma()
                            == m.color_mgmt.blocks_legacy_gamma()
                })
            });

        if changed {
            emit_log(
                backend,
                state,
                event_tx,
                LogLevel::Info,
                format!(
                    "Display topology change detected ({} displays)",
                    fresh.len()
                ),
            );
            refresh_monitors_and_baselines(backend, state, event_tx, true);
            wake_ui();
        }
    }
}

fn update_monitor_cap(monitors: &mut [MonitorInfo], id: &str, capability: DisplayCapabilityState) {
    if let Some(mon) = monitors.iter_mut().find(|m| m.id == id) {
        mon.capability = capability;
    }
}

fn baseline_digests(baselines: &HashMap<MonitorId, GammaRamp>) -> HashMap<MonitorId, u32> {
    baselines
        .iter()
        .map(|(k, v)| (k.clone(), v.digest()))
        .collect()
}

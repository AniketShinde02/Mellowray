use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use crate::model::{
    AutoPauseScope, DisplayCapabilityState, MonitorFilterConfig, MonitorId, MonitorInfo,
    ScheduleRule,
};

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
pub(crate) struct MailboxInner {
    pub(crate) pending_applies: HashMap<MonitorId, (u64, MonitorFilterConfig, bool)>,
    pub(crate) controls: VecDeque<DisplayCommand>,
    pub(crate) latest_generation: u64,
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
            super::worker::worker_loop(backend, mailbox_worker, event_tx, Box::new(wake_ui));
        })
        .expect("Failed to spawn Mellowray display worker thread");

    DisplayWorkerHandle {
        mailbox,
        event_receiver: event_rx,
        join_handle: Some(join_handle),
    }
}

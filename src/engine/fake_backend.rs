use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::color::GammaRamp;
use crate::model::{
    ColorManagementInfo, ConnectorType, DisplayCapabilityState, HardwareBrightnessSupport,
    MonitorGeometry, MonitorId, MonitorInfo, PrismError,
};

use super::backend::{DisplayBackend, ForegroundAppInfo};

#[derive(Clone, Debug)]
pub struct SimulatedMonitor {
    pub info: MonitorInfo,
    pub baseline: GammaRamp,
    pub current_ramp: GammaRamp,
    pub fail_gamma_writes: bool,
    pub mismatch_readback: bool,
    pub fail_ddc: bool,
    pub ddc_writes: u32,
    pub gamma_writes: u32,
}

#[derive(Default)]
pub struct FakeHardwareState {
    pub monitors: Vec<SimulatedMonitor>,
    pub foreground_app: Option<ForegroundAppInfo>,
    pub local_hm: (u8, u8),
    pub fail_enumeration: bool,
}

/// Thread-safe simulated display backend for deterministic multi-monitor, HDR, hotplug,
/// read-back mismatch, DDC/CI, and stress testing without touching real GPU hardware.
#[derive(Clone)]
pub struct FakeDisplayBackend {
    pub state: Arc<Mutex<FakeHardwareState>>,
}

impl FakeDisplayBackend {
    pub fn new_with_monitors(count: usize) -> Self {
        let mut monitors = Vec::new();
        for idx in 0..count {
            let id = format!("SIM_EDID_{}", idx + 1);
            let mut baseline = GammaRamp::identity();
            // Give each monitor a distinct non-linear baseline to verify baseline preservation!
            let scale = 0.98 - (idx as f32 * 0.02);
            for b in &mut baseline.blue {
                *b = ((*b as f32) * scale).round() as u16;
            }

            let connector = match idx {
                0 => ConnectorType::Internal,
                1 => ConnectorType::Hdmi,
                _ => ConnectorType::DisplayPort,
            };

            let info = MonitorInfo {
                id,
                friendly_name: match idx {
                    0 => "Built-in Panel".to_string(),
                    1 => "Dell U2723QE".to_string(),
                    _ => format!("External Display {}", idx + 1),
                },
                gdi_device_name: format!(r"\\.\DISPLAY{}", idx + 1),
                manufacturer_id: 0x10AC,
                product_code_id: 0x4100 + idx as u16,
                connector,
                geometry: MonitorGeometry {
                    x: (idx as i32) * 1920,
                    y: 0,
                    width: 1920,
                    height: 1080,
                    refresh_rate: if idx == 0 { 144 } else { 60 },
                    is_primary: idx == 0,
                },
                color_mgmt: ColorManagementInfo::default(),
                capability: DisplayCapabilityState::Unknown,
                ddc_brightness: if idx > 0 {
                    HardwareBrightnessSupport::DdcCi {
                        min: 0,
                        current: 70,
                        max: 100,
                    }
                } else {
                    HardwareBrightnessSupport::Unsupported {
                        reason: "Built-in panel DDC/CI disabled".to_string(),
                    }
                },
                ddc_contrast: HardwareBrightnessSupport::Unsupported {
                    reason: "Not tested".to_string(),
                },
                baseline_captured: false,
                is_cloned: false,
            };

            monitors.push(SimulatedMonitor {
                info,
                baseline,
                current_ramp: baseline,
                fail_gamma_writes: false,
                mismatch_readback: false,
                fail_ddc: false,
                ddc_writes: 0,
                gamma_writes: 0,
            });
        }

        Self {
            state: Arc::new(Mutex::new(FakeHardwareState {
                monitors,
                foreground_app: None,
                local_hm: (14, 30),
                fail_enumeration: false,
            })),
        }
    }

    pub fn current_ramps(&self) -> HashMap<MonitorId, GammaRamp> {
        let s = self.state.lock().unwrap();
        s.monitors
            .iter()
            .map(|m| (m.info.id.clone(), m.current_ramp))
            .collect()
    }
}

impl DisplayBackend for FakeDisplayBackend {
    fn enumerate_monitors(&mut self) -> Result<Vec<MonitorInfo>, PrismError> {
        let s = self.state.lock().unwrap();
        if s.fail_enumeration {
            return Err(PrismError::DisplayEnumFailed(
                "Simulated CCD enumeration error".to_string(),
            ));
        }
        Ok(s.monitors.iter().map(|m| m.info.clone()).collect())
    }

    fn capture_baseline(&mut self, monitor: &MonitorInfo) -> Result<GammaRamp, PrismError> {
        let s = self.state.lock().unwrap();
        let sim = s
            .monitors
            .iter()
            .find(|m| m.info.id == monitor.id)
            .ok_or_else(|| PrismError::BaselineMissing {
                device: monitor.id.clone(),
            })?;
        if sim.info.color_mgmt.blocks_legacy_gamma() {
            return Err(PrismError::HdrOrAcmBlocked {
                device: monitor.friendly_name.clone(),
                reason: "Simulated HDR active".to_string(),
            });
        }
        Ok(sim.current_ramp)
    }

    fn apply_gamma_ramp(
        &mut self,
        monitor: &MonitorInfo,
        ramp: &GammaRamp,
    ) -> Result<bool, PrismError> {
        let mut s = self.state.lock().unwrap();
        let sim = s
            .monitors
            .iter_mut()
            .find(|m| m.info.id == monitor.id)
            .ok_or_else(|| PrismError::GammaApplyFailed {
                device: monitor.id.clone(),
                reason: "Monitor unplugged".to_string(),
            })?;
        if sim.info.color_mgmt.blocks_legacy_gamma() {
            return Err(PrismError::HdrOrAcmBlocked {
                device: monitor.friendly_name.clone(),
                reason: "Simulated HDR active".to_string(),
            });
        }
        if sim.fail_gamma_writes {
            return Err(PrismError::GammaApplyFailed {
                device: monitor.friendly_name.clone(),
                reason: "Simulated SetDeviceGammaRamp FALSE".to_string(),
            });
        }
        sim.gamma_writes += 1;
        if sim.mismatch_readback {
            return Ok(false);
        }
        sim.current_ramp = *ramp;
        Ok(true)
    }

    fn restore_gamma_ramp(
        &mut self,
        monitor: &MonitorInfo,
        baseline: &GammaRamp,
    ) -> Result<(), PrismError> {
        let mut s = self.state.lock().unwrap();
        let sim = s
            .monitors
            .iter_mut()
            .find(|m| m.info.id == monitor.id)
            .ok_or_else(|| PrismError::GammaApplyFailed {
                device: monitor.id.clone(),
                reason: "Monitor unplugged".to_string(),
            })?;
        if sim.fail_gamma_writes {
            return Err(PrismError::GammaApplyFailed {
                device: monitor.friendly_name.clone(),
                reason: "Simulated restore failure".to_string(),
            });
        }
        sim.current_ramp = *baseline;
        sim.gamma_writes += 1;
        Ok(())
    }

    fn probe_ddc(
        &mut self,
        monitor: &MonitorInfo,
    ) -> (HardwareBrightnessSupport, HardwareBrightnessSupport) {
        let s = self.state.lock().unwrap();
        if let Some(sim) = s.monitors.iter().find(|m| m.info.id == monitor.id) {
            (
                sim.info.ddc_brightness.clone(),
                sim.info.ddc_contrast.clone(),
            )
        } else {
            let reason = "Unplugged".to_string();
            (
                HardwareBrightnessSupport::Unsupported {
                    reason: reason.clone(),
                },
                HardwareBrightnessSupport::Unsupported { reason },
            )
        }
    }

    fn set_ddc_brightness(&mut self, monitor: &MonitorInfo, value: u32) -> Result<(), PrismError> {
        let mut s = self.state.lock().unwrap();
        let sim = s
            .monitors
            .iter_mut()
            .find(|m| m.info.id == monitor.id)
            .ok_or_else(|| PrismError::DdcUnsupported("Missing monitor".into()))?;
        if sim.fail_ddc {
            return Err(PrismError::DdcUnsupported(
                "Simulated DDC/CI timeout".into(),
            ));
        }
        sim.ddc_writes += 1;
        if let HardwareBrightnessSupport::DdcCi { min, current, max } = &mut sim.info.ddc_brightness
        {
            *current = value.clamp(*min, *max);
            Ok(())
        } else {
            Err(PrismError::DdcUnsupported("DDC unsupported".into()))
        }
    }

    fn set_ddc_contrast(&mut self, monitor: &MonitorInfo, value: u32) -> Result<(), PrismError> {
        let mut s = self.state.lock().unwrap();
        let sim = s
            .monitors
            .iter_mut()
            .find(|m| m.info.id == monitor.id)
            .ok_or_else(|| PrismError::DdcUnsupported("Missing monitor".into()))?;
        if let HardwareBrightnessSupport::DdcCi { min, current, max } = &mut sim.info.ddc_contrast {
            *current = value.clamp(*min, *max);
            Ok(())
        } else {
            Err(PrismError::DdcUnsupported(
                "DDC contrast unsupported".into(),
            ))
        }
    }

    fn foreground_app(&mut self) -> Option<ForegroundAppInfo> {
        self.state.lock().unwrap().foreground_app.clone()
    }

    fn local_time_hm(&mut self) -> (u8, u8) {
        self.state.lock().unwrap().local_hm
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{spawn_display_worker, DisplayCommand, DisplayEvent};
    use crate::model::{AutoPauseScope, MonitorFilterConfig, ScheduleRule};
    use std::time::{Duration, Instant};

    fn drain_until(
        rx: &std::sync::mpsc::Receiver<DisplayEvent>,
        timeout: Duration,
        mut pred: impl FnMut(&DisplayEvent) -> bool,
    ) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if let Ok(ev) = rx.recv_timeout(Duration::from_millis(20)) {
                if pred(&ev) {
                    return true;
                }
            }
        }
        false
    }

    #[test]
    fn test_worker_multi_monitor_baseline_apply_and_restore() {
        let backend = FakeDisplayBackend::new_with_monitors(3);
        let original_baselines: HashMap<MonitorId, GammaRamp> = backend
            .state
            .lock()
            .unwrap()
            .monitors
            .iter()
            .map(|m| (m.info.id.clone(), m.baseline))
            .collect();

        let mut worker = spawn_display_worker(backend.clone());
        assert!(drain_until(
            &worker.event_receiver,
            Duration::from_secs(2),
            |e| matches!(e, DisplayEvent::MonitorsUpdated { monitors, .. } if monitors.len() == 3)
        ));

        // Apply filter to Monitor 2 only.
        let cfg = MonitorFilterConfig {
            enabled: true,
            preset_id: "mint_relief".into(),
            intensity: 1.0,
            r_gain: 0.88,
            g_gain: 0.98,
            b_gain: 0.81,
            gamma: 1.02,
            brightness: 0.94,
            black_lift: 0.01,
            tint_hue: 145.0,
            tint_strength: 0.22,
            hardware_brightness: None,
            ..Default::default()
        };
        worker.try_send(DisplayCommand::ApplyConfig {
            generation: 1,
            monitor_id: "SIM_EDID_2".into(),
            config: cfg,
            smooth: false,
        });

        assert!(drain_until(
            &worker.event_receiver,
            Duration::from_secs(2),
            |e| matches!(
                e,
                DisplayEvent::MonitorApplyResult {
                    monitor_id,
                    capability: DisplayCapabilityState::AppliedBestEffort { readback_verified: true },
                    ..
                } if monitor_id == "SIM_EDID_2"
            )
        ));

        let ramps = backend.current_ramps();
        assert_eq!(ramps["SIM_EDID_1"], original_baselines["SIM_EDID_1"]);
        assert_ne!(ramps["SIM_EDID_2"], original_baselines["SIM_EDID_2"]);
        assert_eq!(ramps["SIM_EDID_3"], original_baselines["SIM_EDID_3"]);

        // Shutdown with restore=true restores exact captured baseline.
        assert!(worker.shutdown(true, Duration::from_secs(2)));
        let after = backend.current_ramps();
        assert_eq!(after["SIM_EDID_2"], original_baselines["SIM_EDID_2"]);
    }

    #[test]
    fn test_hdr_blocked_and_readback_mismatch_reporting() {
        let backend = FakeDisplayBackend::new_with_monitors(2);
        {
            let mut s = backend.state.lock().unwrap();
            s.monitors[0].info.color_mgmt.advanced_color_enabled = true;
            s.monitors[1].mismatch_readback = true;
        }

        let mut worker = spawn_display_worker(backend.clone());
        assert!(drain_until(
            &worker.event_receiver,
            Duration::from_secs(2),
            |e| matches!(e, DisplayEvent::MonitorsUpdated { .. })
        ));

        let mut targets = HashMap::new();
        targets.insert("SIM_EDID_1".into(), MonitorFilterConfig::default());
        targets.insert("SIM_EDID_2".into(), MonitorFilterConfig::default());
        worker.try_send(DisplayCommand::ApplyAll {
            generation: 5,
            targets,
            smooth: false,
        });

        let mut saw_hdr = false;
        let mut saw_unverified = false;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(2) && !(saw_hdr && saw_unverified) {
            if let Ok(DisplayEvent::MonitorApplyResult {
                monitor_id,
                capability,
                ..
            }) = worker
                .event_receiver
                .recv_timeout(Duration::from_millis(30))
            {
                if monitor_id == "SIM_EDID_1"
                    && matches!(capability, DisplayCapabilityState::HdrOrAcmBlocked { .. })
                {
                    saw_hdr = true;
                }
                if monitor_id == "SIM_EDID_2"
                    && matches!(
                        capability,
                        DisplayCapabilityState::AppliedBestEffort {
                            readback_verified: false
                        }
                    )
                {
                    saw_unverified = true;
                }
            }
        }
        assert!(saw_hdr, "HDR block was not surfaced");
        assert!(saw_unverified, "Read-back mismatch was not surfaced");
        assert!(worker.shutdown(true, Duration::from_secs(2)));
    }

    #[test]
    fn test_hotplug_unplug_and_sleep_wake_baseline_preservation() {
        let backend = FakeDisplayBackend::new_with_monitors(2);
        let base2 = backend.state.lock().unwrap().monitors[1].baseline;
        let mut worker = spawn_display_worker(backend.clone());
        assert!(drain_until(
            &worker.event_receiver,
            Duration::from_secs(2),
            |e| matches!(e, DisplayEvent::MonitorsUpdated { monitors, .. } if monitors.len() == 2)
        ));

        // Apply filter to Monitor 2.
        worker.try_send(DisplayCommand::ApplyConfig {
            generation: 2,
            monitor_id: "SIM_EDID_2".into(),
            config: MonitorFilterConfig::default(),
            smooth: false,
        });
        assert!(drain_until(
            &worker.event_receiver,
            Duration::from_secs(2),
            |e| matches!(e, DisplayEvent::MonitorApplyResult { monitor_id, .. } if monitor_id == "SIM_EDID_2")
        ));

        // Simulate Monitor 2 unplugged mid-session.
        let removed = backend.state.lock().unwrap().monitors.remove(1);
        worker.try_send(DisplayCommand::RefreshMonitors);
        assert!(drain_until(
            &worker.event_receiver,
            Duration::from_secs(2),
            |e| matches!(e, DisplayEvent::MonitorsUpdated { monitors, .. } if monitors.len() == 1)
        ));

        // Simulate Monitor 2 replugged after OS sleep reset its ramp back to baseline.
        {
            let mut restored_mon = removed;
            restored_mon.current_ramp = base2;
            backend.state.lock().unwrap().monitors.push(restored_mon);
        }
        worker.try_send(DisplayCommand::RefreshMonitors);
        assert!(drain_until(
            &worker.event_receiver,
            Duration::from_secs(2),
            |e| matches!(e, DisplayEvent::MonitorsUpdated { monitors, .. } if monitors.len() == 2)
        ));

        // Active filter should be reapplied while Off restores exact original baseline!
        assert_ne!(backend.current_ramps()["SIM_EDID_2"], base2);
        worker.try_send(DisplayCommand::RestoreMonitor {
            generation: 3,
            monitor_id: "SIM_EDID_2".into(),
        });
        assert!(drain_until(
            &worker.event_receiver,
            Duration::from_secs(2),
            |e| matches!(e, DisplayEvent::MonitorApplyResult { generation: 3, .. })
        ));
        assert_eq!(backend.current_ramps()["SIM_EDID_2"], base2);
        assert!(worker.shutdown(true, Duration::from_secs(2)));
    }

    #[test]
    fn test_rapid_slider_drag_stress_and_auto_pause_scope() {
        let backend = FakeDisplayBackend::new_with_monitors(2);
        let mut worker = spawn_display_worker(backend.clone());
        assert!(drain_until(
            &worker.event_receiver,
            Duration::from_secs(2),
            |e| matches!(e, DisplayEvent::MonitorsUpdated { .. })
        ));

        // Burst 50 rapid slider updates across both monitors.
        for step in 1..=50 {
            let cfg = MonitorFilterConfig {
                intensity: (step as f32 / 50.0).clamp(0.1, 1.0),
                ..Default::default()
            };
            worker.try_send(DisplayCommand::ApplyConfig {
                generation: step as u64,
                monitor_id: "SIM_EDID_1".into(),
                config: cfg.clone(),
                smooth: false,
            });
            worker.try_send(DisplayCommand::ApplyConfig {
                generation: step as u64,
                monitor_id: "SIM_EDID_2".into(),
                config: cfg,
                smooth: false,
            });
        }

        // Verify schedule rule & auto-pause config update works without deadlocking.
        worker.send_control(DisplayCommand::UpdateAutomation {
            excluded_apps: vec!["Photoshop.exe".into()],
            auto_pause_enabled: true,
            auto_pause_scope: AutoPauseScope::FocusedMonitorOnly,
            auto_pause_override: false,
            schedule: ScheduleRule {
                enabled: true,
                day_profile_id: "default".into(),
                day_hour: 8,
                day_minute: 0,
                night_profile_id: "coding_night".into(),
                night_hour: 12,
                night_minute: 0,
            },
            keep_alive_reapply: false,
            keep_alive_interval_secs: 30,
            enable_overlay_fallback: true,
            active_profile_id: "default".into(),
        });

        // Simulate Photoshop focused on DISPLAY2 only.
        backend.state.lock().unwrap().foreground_app = Some(ForegroundAppInfo {
            process_name: "Photoshop.exe".into(),
            monitor_gdi_name: Some(r"\\.\DISPLAY2".into()),
        });

        // Wait briefly for 1.5s poll loop to detect Photoshop.
        assert!(drain_until(
            &worker.event_receiver,
            Duration::from_secs(3),
            |e| matches!(e, DisplayEvent::AutoPaused { app_name, affected_monitors, .. } if app_name == "Photoshop.exe" && affected_monitors.len() == 1 && affected_monitors[0] == "SIM_EDID_2")
        ));

        assert!(worker.shutdown(true, Duration::from_secs(2)));
    }
}

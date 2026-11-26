pub mod ddc_ci;
pub mod display_enum;
pub mod foreground_app;
pub mod gamma_api;
pub mod hotplug;
pub mod overlay;
pub mod startup;

pub use ddc_ci::*;
pub use display_enum::*;
pub use foreground_app::*;
pub use gamma_api::*;
pub use hotplug::*;
pub use overlay::*;
pub use startup::*;

use windows::core::w;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::color::GammaRamp;
use crate::engine::{DisplayBackend, ForegroundAppInfo};
use crate::model::{HardwareBrightnessSupport, MonitorInfo, PrismError};

/// Production Win32 backend implementing `DisplayBackend`.
pub struct Win32DisplayBackend;

impl DisplayBackend for Win32DisplayBackend {
    fn enumerate_monitors(&mut self) -> Result<Vec<MonitorInfo>, PrismError> {
        enumerate_all_monitors()
    }

    fn capture_baseline(&mut self, monitor: &MonitorInfo) -> Result<GammaRamp, PrismError> {
        if monitor.color_mgmt.blocks_legacy_gamma() {
            return Err(PrismError::HdrOrAcmBlocked {
                device: monitor.friendly_name.clone(),
                reason: monitor.color_mgmt.summary(),
            });
        }
        let ramp = get_monitor_gamma_ramp(&monitor.gdi_device_name)?;
        record_baseline_if_absent(&monitor.id, &monitor.gdi_device_name, ramp);
        Ok(ramp)
    }

    fn apply_gamma_ramp(
        &mut self,
        monitor: &MonitorInfo,
        ramp: &GammaRamp,
    ) -> Result<bool, PrismError> {
        if monitor.color_mgmt.blocks_legacy_gamma() {
            return Err(PrismError::HdrOrAcmBlocked {
                device: monitor.friendly_name.clone(),
                reason: monitor.color_mgmt.summary(),
            });
        }
        set_monitor_gamma_ramp_verified(&monitor.gdi_device_name, ramp)
    }

    fn restore_gamma_ramp(
        &mut self,
        monitor: &MonitorInfo,
        baseline: &GammaRamp,
    ) -> Result<(), PrismError> {
        if monitor.color_mgmt.blocks_legacy_gamma() {
            return Ok(());
        }
        set_monitor_gamma_ramp(&monitor.gdi_device_name, baseline)
    }

    fn probe_ddc(
        &mut self,
        monitor: &MonitorInfo,
    ) -> (HardwareBrightnessSupport, HardwareBrightnessSupport) {
        probe_ddc_capabilities(&monitor.gdi_device_name)
    }

    fn set_ddc_brightness(&mut self, monitor: &MonitorInfo, value: u32) -> Result<(), PrismError> {
        set_ddc_brightness(&monitor.gdi_device_name, value)
    }

    fn set_ddc_contrast(&mut self, monitor: &MonitorInfo, value: u32) -> Result<(), PrismError> {
        set_ddc_contrast(&monitor.gdi_device_name, value)
    }

    fn foreground_app(&mut self) -> Option<ForegroundAppInfo> {
        get_foreground_app_info()
    }

    fn local_time_hm(&mut self) -> (u8, u8) {
        get_windows_local_hm()
    }

    fn apply_software_overlay(
        &mut self,
        monitor: &MonitorInfo,
        config: &crate::model::MonitorFilterConfig,
    ) -> Result<(), PrismError> {
        apply_monitor_overlay(monitor, config)
    }

    fn clear_software_overlay(&mut self, monitor: &MonitorInfo) -> Result<(), PrismError> {
        clear_monitor_overlay(&monitor.id);
        Ok(())
    }

    fn clear_all_software_overlays(&mut self) {
        clear_all_overlays();
    }
}

/// Opens Windows 11/10 built-in Night Light settings page via ShellExecuteW.
pub fn open_windows_night_light_settings() {
    unsafe {
        let _ = ShellExecuteW(
            None,
            w!("open"),
            w!("ms-settings:nightlight"),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

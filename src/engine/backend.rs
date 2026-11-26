use crate::color::GammaRamp;
use crate::model::{HardwareBrightnessSupport, MonitorFilterConfig, MonitorInfo, PrismError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForegroundAppInfo {
    pub process_name: String,
    pub monitor_gdi_name: Option<String>,
}

/// Hardware / OS abstraction seam so the DisplayWorker can run identically against real
/// Win32 APIs in production and deterministic simulated displays in automated tests.
pub trait DisplayBackend: Send + 'static {
    fn enumerate_monitors(&mut self) -> Result<Vec<MonitorInfo>, PrismError>;

    fn capture_baseline(&mut self, monitor: &MonitorInfo) -> Result<GammaRamp, PrismError>;

    /// Applies `ramp` to `monitor`. Returns `Ok(true)` if read-back matched within driver
    /// quantization tolerance, `Ok(false)` if write succeeded but read-back differed/was unavailable.
    fn apply_gamma_ramp(
        &mut self,
        monitor: &MonitorInfo,
        ramp: &GammaRamp,
    ) -> Result<bool, PrismError>;

    fn restore_gamma_ramp(
        &mut self,
        monitor: &MonitorInfo,
        baseline: &GammaRamp,
    ) -> Result<(), PrismError>;

    fn probe_ddc(
        &mut self,
        monitor: &MonitorInfo,
    ) -> (HardwareBrightnessSupport, HardwareBrightnessSupport);

    fn set_ddc_brightness(&mut self, monitor: &MonitorInfo, value: u32) -> Result<(), PrismError>;

    fn set_ddc_contrast(&mut self, monitor: &MonitorInfo, value: u32) -> Result<(), PrismError>;

    fn foreground_app(&mut self) -> Option<ForegroundAppInfo>;

    fn local_time_hm(&mut self) -> (u8, u8);

    /// Optional per-monitor click-through software overlay fallback when hardware gamma LUT is blocked.
    fn apply_software_overlay(
        &mut self,
        _monitor: &MonitorInfo,
        _config: &MonitorFilterConfig,
    ) -> Result<(), PrismError> {
        Err(PrismError::GammaUnsupported {
            device: "Software Overlay".to_string(),
            reason: "Software overlay not implemented on this backend".to_string(),
        })
    }

    fn clear_software_overlay(&mut self, _monitor: &MonitorInfo) -> Result<(), PrismError> {
        Ok(())
    }

    fn clear_all_software_overlays(&mut self) {}
}

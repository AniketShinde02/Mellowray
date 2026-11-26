use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::BOOL;
use windows::Win32::Graphics::Gdi::{CreateDCW, DeleteDC, HDC};

use crate::color::GammaRamp;
use crate::model::{MonitorId, PrismError};

#[link(name = "gdi32")]
extern "system" {
    fn GetDeviceGammaRamp(hdc: HDC, lpramp: *mut c_void) -> BOOL;
    fn SetDeviceGammaRamp(hdc: HDC, lpramp: *const c_void) -> BOOL;
}

#[derive(Clone)]
pub struct BaselineEntry {
    pub gdi_device_name: String,
    pub ramp: GammaRamp,
}

/// Global registry of captured per-monitor baseline ramps keyed by stable `MonitorId`.
/// Used for clean best-effort restoration on normal quit, controlled shutdown, and panic unwinds.
static BASELINE_RAMPS: OnceLock<Mutex<HashMap<MonitorId, BaselineEntry>>> = OnceLock::new();

pub fn baseline_registry() -> &'static Mutex<HashMap<MonitorId, BaselineEntry>> {
    BASELINE_RAMPS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Records the original baseline for `monitor_id` if not already captured.
/// Never overwrites an already-captured baseline with a PrismShield-filtered ramp.
pub fn record_baseline_if_absent(monitor_id: &str, gdi_device_name: &str, ramp: GammaRamp) -> bool {
    if let Ok(mut map) = baseline_registry().lock() {
        let mut inserted = false;
        map.entry(monitor_id.to_string())
            .and_modify(|entry| {
                // Keep original ramp; update GDI name if topology renumbered \\.\DISPLAYx.
                entry.gdi_device_name = gdi_device_name.to_string();
            })
            .or_insert_with(|| {
                inserted = true;
                BaselineEntry {
                    gdi_device_name: gdi_device_name.to_string(),
                    ramp,
                }
            });
        inserted || map.contains_key(monitor_id)
    } else {
        false
    }
}

pub fn get_recorded_baseline(monitor_id: &str) -> Option<GammaRamp> {
    baseline_registry()
        .lock()
        .ok()
        .and_then(|map| map.get(monitor_id).map(|e| e.ramp))
}

/// Best-effort restore of all captured baseline ramps across every monitor.
/// Returns the number of failures encountered.
pub fn restore_all_original_ramps() -> usize {
    let entries: Vec<BaselineEntry> = baseline_registry()
        .lock()
        .map(|map| map.values().cloned().collect())
        .unwrap_or_default();

    let mut failures = 0usize;
    for entry in entries {
        if set_monitor_gamma_ramp(&entry.gdi_device_name, &entry.ramp).is_err() {
            failures += 1;
        }
    }
    failures
}

/// Forces a linear 1:1 identity ramp on the given GDI display devices (emergency reset only).
pub fn force_identity_all_ramps(gdi_devices: &[String]) -> usize {
    let identity = GammaRamp::identity();
    let mut failures = 0usize;
    for dev in gdi_devices {
        if set_monitor_gamma_ramp(dev, &identity).is_err() {
            failures += 1;
        }
    }
    failures
}

/// RAII wrapper for a Win32 GDI Device Context (`HDC`), automatically calling `DeleteDC` on drop.
pub struct ScopedDc {
    pub hdc: HDC,
}

impl ScopedDc {
    pub fn new_for_display(gdi_device_name: &str) -> Option<Self> {
        let wide_driver: Vec<u16> = "DISPLAY\0".encode_utf16().collect();
        let wide_device: Vec<u16> = gdi_device_name
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();

        unsafe {
            let hdc = CreateDCW(
                PCWSTR(wide_driver.as_ptr()),
                PCWSTR(wide_device.as_ptr()),
                PCWSTR::null(),
                None,
            );
            if hdc.is_invalid() || hdc.0.is_null() {
                None
            } else {
                Some(Self { hdc })
            }
        }
    }
}

impl Drop for ScopedDc {
    fn drop(&mut self) {
        if !self.hdc.is_invalid() && !self.hdc.0.is_null() {
            unsafe {
                let _ = DeleteDC(self.hdc);
            }
        }
    }
}

pub fn get_monitor_gamma_ramp(gdi_device_name: &str) -> Result<GammaRamp, PrismError> {
    let scoped_dc =
        ScopedDc::new_for_display(gdi_device_name).ok_or_else(|| PrismError::GammaUnsupported {
            device: gdi_device_name.to_string(),
            reason: "CreateDCW failed for display device".to_string(),
        })?;

    let mut ramp = GammaRamp::default();
    unsafe {
        let ok: BOOL = GetDeviceGammaRamp(scoped_dc.hdc, &mut ramp as *mut _ as *mut c_void);
        if ok.as_bool() {
            Ok(ramp)
        } else {
            Err(PrismError::GammaUnsupported {
                device: gdi_device_name.to_string(),
                reason: "GetDeviceGammaRamp returned FALSE".to_string(),
            })
        }
    }
}

pub fn set_monitor_gamma_ramp(gdi_device_name: &str, ramp: &GammaRamp) -> Result<(), PrismError> {
    let scoped_dc =
        ScopedDc::new_for_display(gdi_device_name).ok_or_else(|| PrismError::GammaApplyFailed {
            device: gdi_device_name.to_string(),
            reason: "CreateDCW failed for display device".to_string(),
        })?;

    unsafe {
        let ok: BOOL = SetDeviceGammaRamp(scoped_dc.hdc, ramp as *const _ as *const c_void);
        if ok.as_bool() {
            Ok(())
        } else {
            Err(PrismError::GammaApplyFailed {
                device: gdi_device_name.to_string(),
                reason: "SetDeviceGammaRamp returned FALSE (display driver, HDR, or Windows ACM may have rejected the LUT)"
                    .to_string(),
            })
        }
    }
}

/// Applies `ramp` via `SetDeviceGammaRamp` and performs a cautious read-back comparison.
/// Returns `Ok(true)` if read-back matches within GPU LUT quantization tolerance (`<= 512`).
pub fn set_monitor_gamma_ramp_verified(
    gdi_device_name: &str,
    ramp: &GammaRamp,
) -> Result<bool, PrismError> {
    set_monitor_gamma_ramp(gdi_device_name, ramp)?;
    match get_monitor_gamma_ramp(gdi_device_name) {
        Ok(readback) => Ok(ramp.matches_approx(&readback, 512)),
        Err(_) => Ok(false),
    }
}

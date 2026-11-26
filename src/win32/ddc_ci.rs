use std::mem::size_of;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetMonitorContrast,
    GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness,
    SetMonitorContrast, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
};

use crate::model::{HardwareBrightnessSupport, PrismError};

/// RAII guard guaranteeing `DestroyPhysicalMonitors` runs on every return path.
struct ScopedPhysicalMonitors {
    handles: Vec<PHYSICAL_MONITOR>,
}

impl Drop for ScopedPhysicalMonitors {
    fn drop(&mut self) {
        if !self.handles.is_empty() {
            unsafe {
                let _ = DestroyPhysicalMonitors(&self.handles);
            }
        }
    }
}

fn find_hmonitor_by_gdi_name(target_gdi: &str) -> Option<HMONITOR> {
    struct SearchCtx<'a> {
        target: &'a str,
        found: Option<HMONITOR>,
    }

    unsafe extern "system" fn enum_proc(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut SearchCtx<'_>) };
        let mut mi: MONITORINFOEXW = std::mem::zeroed();
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe {
            GetMonitorInfoW(
                hmonitor,
                &mut mi as *mut MONITORINFOEXW as *mut windows::Win32::Graphics::Gdi::MONITORINFO,
            )
        }
        .as_bool()
        {
            let name = String::from_utf16_lossy(&mi.szDevice)
                .trim_matches('\0')
                .to_string();
            if name.eq_ignore_ascii_case(ctx.target) {
                ctx.found = Some(hmonitor);
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    let mut ctx = SearchCtx {
        target: target_gdi,
        found: None,
    };

    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_proc),
            LPARAM(&mut ctx as *mut _ as isize),
        );
    }

    ctx.found
}

fn open_physical_monitors(gdi_name: &str) -> Result<ScopedPhysicalMonitors, String> {
    let hmon = find_hmonitor_by_gdi_name(gdi_name)
        .ok_or_else(|| format!("HMONITOR handle not found for {gdi_name}"))?;

    unsafe {
        let mut count: u32 = 0;
        GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count)
            .map_err(|e| format!("DDC count unavailable: {e}"))?;
        if count == 0 {
            return Err("Monitor reported 0 physical DDC/CI handles".to_string());
        }
        let mut handles = vec![PHYSICAL_MONITOR::default(); count as usize];
        GetPhysicalMonitorsFromHMONITOR(hmon, &mut handles)
            .map_err(|e| format!("GetPhysicalMonitorsFromHMONITOR failed: {e}"))?;
        Ok(ScopedPhysicalMonitors { handles })
    }
}

/// Probes hardware DDC/CI brightness and contrast support for `gdi_name`.
pub fn probe_ddc_capabilities(
    gdi_name: &str,
) -> (HardwareBrightnessSupport, HardwareBrightnessSupport) {
    let phys = match open_physical_monitors(gdi_name) {
        Ok(p) => p,
        Err(reason) => {
            return (
                HardwareBrightnessSupport::Unsupported {
                    reason: reason.clone(),
                },
                HardwareBrightnessSupport::Unsupported { reason },
            );
        }
    };

    let Some(first) = phys.handles.first() else {
        let msg = "No physical monitor handle".to_string();
        return (
            HardwareBrightnessSupport::Unsupported {
                reason: msg.clone(),
            },
            HardwareBrightnessSupport::Unsupported { reason: msg },
        );
    };

    let brightness = unsafe {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(first.hPhysicalMonitor, &mut min, &mut cur, &mut max) != 0
            && max > min
        {
            HardwareBrightnessSupport::DdcCi {
                min,
                current: cur.clamp(min, max),
                max,
            }
        } else {
            HardwareBrightnessSupport::Unsupported {
                reason: "DDC/CI brightness not reported by display or dock".to_string(),
            }
        }
    };

    let contrast = unsafe {
        let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
        if GetMonitorContrast(first.hPhysicalMonitor, &mut min, &mut cur, &mut max) != 0
            && max > min
        {
            HardwareBrightnessSupport::DdcCi {
                min,
                current: cur.clamp(min, max),
                max,
            }
        } else {
            HardwareBrightnessSupport::Unsupported {
                reason: "DDC/CI contrast not reported".to_string(),
            }
        }
    };

    (brightness, contrast)
}

pub fn set_ddc_brightness(gdi_name: &str, value: u32) -> Result<(), PrismError> {
    let phys = open_physical_monitors(gdi_name).map_err(PrismError::DdcUnsupported)?;
    let mut any_ok = false;
    for pm in &phys.handles {
        unsafe {
            if SetMonitorBrightness(pm.hPhysicalMonitor, value) != 0 {
                any_ok = true;
            }
        }
    }
    if any_ok {
        Ok(())
    } else {
        Err(PrismError::DdcUnsupported(format!(
            "SetMonitorBrightness failed on {gdi_name}"
        )))
    }
}

pub fn set_ddc_contrast(gdi_name: &str, value: u32) -> Result<(), PrismError> {
    let phys = open_physical_monitors(gdi_name).map_err(PrismError::DdcUnsupported)?;
    let mut any_ok = false;
    for pm in &phys.handles {
        unsafe {
            if SetMonitorContrast(pm.hPhysicalMonitor, value) != 0 {
                any_ok = true;
            }
        }
    }
    if any_ok {
        Ok(())
    } else {
        Err(PrismError::DdcUnsupported(format!(
            "SetMonitorContrast failed on {gdi_name}"
        )))
    }
}

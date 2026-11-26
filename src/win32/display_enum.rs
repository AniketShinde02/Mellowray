use std::collections::{HashMap, HashSet};
use std::mem::size_of;
use windows::core::PCWSTR;
use windows::Win32::Devices::Display::{
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
    DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HD15, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI,
    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SDR_WHITE_LEVEL, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
    DISPLAYCONFIG_TARGET_DEVICE_NAME, DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY, QDC_ONLY_ACTIVE_PATHS,
};
use windows::Win32::Foundation::{BOOL, ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    HDC, HMONITOR, MONITORINFOEXW,
};

use crate::model::{
    ColorManagementInfo, ConnectorType, DisplayCapabilityState, HardwareBrightnessSupport,
    MonitorGeometry, MonitorInfo, PrismError,
};

const MONITORINFOF_PRIMARY: u32 = 0x0000_0001;

struct RawGdiMonitor {
    gdi_name: String,
    rect: RECT,
    is_primary: bool,
    refresh_rate: u32,
}

#[derive(Clone, Debug)]
struct CcdTargetInfo {
    friendly_name: String,
    device_path: String,
    manufacturer_id: u16,
    product_code_id: u16,
    target_id: u32,
    adapter_low: u32,
    source_id: u32,
    connector: ConnectorType,
    color_mgmt: ColorManagementInfo,
}

/// Discovers connected, active Windows displays with EDID metadata, HDR/ACM detection,
/// clone detection, and virtual-desktop ordering.
pub fn enumerate_all_monitors() -> Result<Vec<MonitorInfo>, PrismError> {
    let gdi_monitors = enumerate_gdi_monitors();
    let ccd_list = query_ccd_info();

    // Detect cloned paths (multiple CCD targets sharing the same adapter+source).
    let mut source_counts: HashMap<(u32, u32), usize> = HashMap::new();
    for targets in ccd_list.values() {
        for t in targets {
            *source_counts
                .entry((t.adapter_low, t.source_id))
                .or_insert(0) += 1;
        }
    }

    let mut used_ids: HashSet<String> = HashSet::new();
    let mut result = Vec::new();

    for (index, gdi) in gdi_monitors.into_iter().enumerate() {
        let targets = ccd_list.get(&gdi.gdi_name);
        let primary_ccd = targets.and_then(|v| v.first());

        let (
            friendly_name,
            base_id,
            manufacturer_id,
            product_code_id,
            connector,
            color_mgmt,
            is_cloned,
        ) = if let Some(ccd) = primary_ccd {
            let cloned = targets.is_some_and(|v| v.len() > 1)
                || source_counts
                    .get(&(ccd.adapter_low, ccd.source_id))
                    .is_some_and(|&c| c > 1);
            let id = build_stable_monitor_id(ccd, &gdi.gdi_name);
            (
                ccd.friendly_name.clone(),
                id,
                ccd.manufacturer_id,
                ccd.product_code_id,
                ccd.connector,
                ccd.color_mgmt.clone(),
                cloned,
            )
        } else {
            let fallback_name = format!("Display {}", index + 1);
            let fallback_id = format!("GDI:{}:{}:{}", gdi.gdi_name, gdi.rect.left, gdi.rect.top);
            (
                fallback_name,
                fallback_id,
                0,
                0,
                ConnectorType::Unknown,
                ColorManagementInfo::default(),
                false,
            )
        };

        // Ensure duplicate identical monitors never share the same map key.
        let mut final_id = base_id.clone();
        if used_ids.contains(&final_id) {
            final_id = format!("{base_id}#{}", index + 1);
        }
        used_ids.insert(final_id.clone());

        let width = (gdi.rect.right - gdi.rect.left).max(1) as u32;
        let height = (gdi.rect.bottom - gdi.rect.top).max(1) as u32;

        let capability = if color_mgmt.blocks_legacy_gamma() {
            DisplayCapabilityState::HdrOrAcmBlocked {
                reason: format!(
                    "{}. Legacy GDI gamma LUT is disabled or undefined; disable HDR / Auto Color Management in Windows Display Settings to filter this screen.",
                    color_mgmt.summary()
                ),
            }
        } else {
            DisplayCapabilityState::Unknown
        };

        result.push(MonitorInfo {
            id: final_id,
            friendly_name,
            gdi_device_name: gdi.gdi_name,
            manufacturer_id,
            product_code_id,
            connector,
            geometry: MonitorGeometry {
                x: gdi.rect.left,
                y: gdi.rect.top,
                width,
                height,
                refresh_rate: gdi.refresh_rate,
                is_primary: gdi.is_primary,
            },
            color_mgmt,
            capability,
            ddc_brightness: HardwareBrightnessSupport::NotProbed,
            ddc_contrast: HardwareBrightnessSupport::NotProbed,
            baseline_captured: false,
            is_cloned,
        });
    }

    // Sort by virtual desktop spatial layout: left-to-right, then top-to-bottom.
    result.sort_by(|a, b| {
        a.geometry
            .x
            .cmp(&b.geometry.x)
            .then_with(|| a.geometry.y.cmp(&b.geometry.y))
            .then_with(|| b.geometry.is_primary.cmp(&a.geometry.is_primary))
    });

    Ok(result)
}

fn build_stable_monitor_id(ccd: &CcdTargetInfo, gdi_name: &str) -> String {
    if !ccd.device_path.trim().is_empty() {
        ccd.device_path.clone()
    } else if ccd.manufacturer_id != 0 || ccd.product_code_id != 0 {
        format!(
            "EDID:{:04X}:{:04X}:T{}:{}",
            ccd.manufacturer_id,
            ccd.product_code_id,
            ccd.target_id,
            ccd.connector.label()
        )
    } else {
        format!("CCD:{gdi_name}:A{}:T{}", ccd.adapter_low, ccd.target_id)
    }
}

fn enumerate_gdi_monitors() -> Vec<RawGdiMonitor> {
    let mut monitors: Vec<RawGdiMonitor> = Vec::new();

    unsafe extern "system" fn monitor_enum_proc(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let list = unsafe { &mut *(lparam.0 as *mut Vec<RawGdiMonitor>) };

        let mut mi: MONITORINFOEXW = unsafe { std::mem::zeroed() };
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;

        let ok = unsafe {
            GetMonitorInfoW(
                hmonitor,
                &mut mi as *mut MONITORINFOEXW as *mut windows::Win32::Graphics::Gdi::MONITORINFO,
            )
        };

        if ok.as_bool() {
            let gdi_name = String::from_utf16_lossy(&mi.szDevice)
                .trim_matches('\0')
                .to_string();
            let is_primary = (mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;

            let mut devmode: DEVMODEW = unsafe { std::mem::zeroed() };
            devmode.dmSize = size_of::<DEVMODEW>() as u16;

            let wide_name: Vec<u16> = gdi_name.encode_utf16().chain(std::iter::once(0)).collect();
            let mut refresh_rate = 0u32;
            if unsafe {
                EnumDisplaySettingsW(
                    PCWSTR(wide_name.as_ptr()),
                    ENUM_CURRENT_SETTINGS,
                    &mut devmode,
                )
            }
            .as_bool()
                && devmode.dmDisplayFrequency > 0
            {
                refresh_rate = devmode.dmDisplayFrequency;
            }

            list.push(RawGdiMonitor {
                gdi_name,
                rect: mi.monitorInfo.rcMonitor,
                is_primary,
                refresh_rate,
            });
        }

        BOOL(1)
    }

    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(monitor_enum_proc),
            LPARAM(&mut monitors as *mut _ as isize),
        );
    }

    monitors
}

fn query_ccd_info() -> HashMap<String, Vec<CcdTargetInfo>> {
    let mut map: HashMap<String, Vec<CcdTargetInfo>> = HashMap::new();

    unsafe {
        // Retry loop on ERROR_INSUFFICIENT_BUFFER (displays can change mid-call).
        let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = Vec::new();
        let mut path_count = 0u32;
        let mut mode_count = 0u32;

        let mut queried = false;
        for _attempt in 0..4 {
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
                != ERROR_SUCCESS
                || path_count == 0
            {
                return map;
            }

            paths = vec![std::mem::zeroed(); path_count as usize];
            let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> =
                vec![std::mem::zeroed(); mode_count as usize];

            let status = QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                None,
            );

            if status == ERROR_SUCCESS {
                queried = true;
                break;
            } else if status == ERROR_INSUFFICIENT_BUFFER {
                continue;
            } else {
                return map;
            }
        }

        if !queried {
            return map;
        }

        for path in paths.iter().take(path_count as usize) {
            let mut source_name: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
            source_name.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            source_name.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            source_name.header.adapterId = path.sourceInfo.adapterId;
            source_name.header.id = path.sourceInfo.id;

            if DisplayConfigGetDeviceInfo(&mut source_name.header) != 0 {
                continue;
            }

            let gdi_device_name = String::from_utf16_lossy(&source_name.viewGdiDeviceName)
                .trim_matches('\0')
                .to_string();

            let mut target_name: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
            target_name.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            target_name.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            target_name.header.adapterId = path.targetInfo.adapterId;
            target_name.header.id = path.targetInfo.id;

            if DisplayConfigGetDeviceInfo(&mut target_name.header) != 0 {
                continue;
            }

            let friendly_raw = String::from_utf16_lossy(&target_name.monitorFriendlyDeviceName)
                .trim_matches('\0')
                .to_string();
            let device_path_raw = String::from_utf16_lossy(&target_name.monitorDevicePath)
                .trim_matches('\0')
                .to_string();

            let connector = map_output_technology(target_name.outputTechnology);
            let friendly_name = if !friendly_raw.trim().is_empty() {
                friendly_raw
            } else if connector == ConnectorType::Internal {
                "Built-in Display".to_string()
            } else {
                format!("{} Display", connector.label())
            };

            let color_mgmt = query_advanced_color(path.targetInfo.adapterId, path.targetInfo.id);

            map.entry(gdi_device_name).or_default().push(CcdTargetInfo {
                friendly_name,
                device_path: device_path_raw,
                manufacturer_id: target_name.edidManufactureId,
                product_code_id: target_name.edidProductCodeId,
                target_id: path.targetInfo.id,
                adapter_low: path.targetInfo.adapterId.LowPart,
                source_id: path.sourceInfo.id,
                connector,
                color_mgmt,
            });
        }
    }

    map
}

unsafe fn query_advanced_color(
    adapter_id: windows::Win32::Foundation::LUID,
    target_id: u32,
) -> ColorManagementInfo {
    let mut info: DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO = std::mem::zeroed();
    info.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
    info.header.size = size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32;
    info.header.adapterId = adapter_id;
    info.header.id = target_id;

    let mut result = ColorManagementInfo::default();
    if DisplayConfigGetDeviceInfo(&mut info.header) == 0 {
        let bits = info.Anonymous.value;
        result.advanced_color_supported = (bits & 0x1) != 0;
        result.advanced_color_enabled = (bits & 0x2) != 0;
        result.wide_color_enforced = (bits & 0x4) != 0;
    }

    let mut white: DISPLAYCONFIG_SDR_WHITE_LEVEL = std::mem::zeroed();
    white.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL;
    white.header.size = size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32;
    white.header.adapterId = adapter_id;
    white.header.id = target_id;
    if DisplayConfigGetDeviceInfo(&mut white.header) == 0 && white.SDRWhiteLevel > 0 {
        // Win32 reports SDRWhiteLevel in 1/1000ths of 80 nits (1000 = 80 nits).
        result.sdr_white_level_nits = Some((white.SDRWhiteLevel as f32 / 1000.0) * 80.0);
    }

    result
}

fn map_output_technology(tech: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> ConnectorType {
    match tech {
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED => ConnectorType::Internal,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI => ConnectorType::Hdmi,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL => ConnectorType::DisplayPort,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI => ConnectorType::Dvi,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HD15 => ConnectorType::Vga,
        _ => ConnectorType::Unknown,
    }
}

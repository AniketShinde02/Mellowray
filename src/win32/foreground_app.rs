use std::mem::size_of;
use std::path::Path;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::engine::ForegroundAppInfo;

/// Queries the executable name and hosting monitor of the foreground window.
/// Collects only the executable filename (no window titles, keystrokes, or URLs).
pub fn get_foreground_app_info() -> Option<ForegroundAppInfo> {
    unsafe {
        let hwnd: HWND = GetForegroundWindow();
        if hwnd.is_invalid() || hwnd.0.is_null() {
            return None;
        }

        let mut process_id: u32 = 0;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut process_id));
        if process_id == 0 {
            return None;
        }

        let handle: HANDLE = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id)
        {
            Ok(h) if !h.is_invalid() && !h.0.is_null() => h,
            _ => return None,
        };

        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let query_res = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buffer.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);

        if query_res.is_err() || size == 0 {
            return None;
        }

        let full_path = String::from_utf16_lossy(&buffer[..size as usize]);
        let process_name = Path::new(&full_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or(full_path);

        let monitor_gdi_name = get_window_monitor_gdi(hwnd);

        Some(ForegroundAppInfo {
            process_name,
            monitor_gdi_name,
        })
    }
}

unsafe fn get_window_monitor_gdi(hwnd: HWND) -> Option<String> {
    let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    if hmon.is_invalid() || hmon.0.is_null() {
        return None;
    }

    let mut mi: MONITORINFOEXW = std::mem::zeroed();
    mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(
        hmon,
        &mut mi as *mut MONITORINFOEXW as *mut windows::Win32::Graphics::Gdi::MONITORINFO,
    )
    .as_bool()
    {
        let name = String::from_utf16_lossy(&mi.szDevice)
            .trim_matches('\0')
            .to_string();
        if !name.is_empty() {
            return Some(name);
        }
    }
    None
}

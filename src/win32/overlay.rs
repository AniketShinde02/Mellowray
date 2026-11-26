use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, PAINTSTRUCT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostMessageW,
    RegisterClassW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow, TranslateMessage,
    HTTRANSPARENT, HWND_MESSAGE, HWND_TOPMOST, LWA_ALPHA, MA_NOACTIVATE, MSG, SWP_NOACTIVATE,
    SWP_NOOWNERZORDER, SWP_SHOWWINDOW, SW_HIDE, WM_APP, WM_ERASEBKGND, WM_MOUSEACTIVATE,
    WM_NCHITTEST, WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::model::{MonitorFilterConfig, MonitorId, MonitorInfo, PrismError};

const WM_OVERLAY_SYNC: u32 = WM_APP + 1;

#[derive(Clone, Debug)]
enum OverlayCmd {
    Set {
        monitor_id: MonitorId,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        rgb: [u8; 3],
        alpha: u8,
    },
    Hide(MonitorId),
    HideAll,
    Shutdown,
}

struct OverlayWindowEntry {
    hwnd: HWND,
    color: COLORREF,
    alpha: u8,
    visible: bool,
}

static OVERLAY_COLORS: OnceLock<Mutex<HashMap<isize, COLORREF>>> = OnceLock::new();

fn color_map() -> &'static Mutex<HashMap<isize, COLORREF>> {
    OVERLAY_COLORS.get_or_init(|| Mutex::new(HashMap::new()))
}

struct OverlayManager {
    queue: Arc<Mutex<Vec<OverlayCmd>>>,
    ctrl_hwnd: isize,
}

static OVERLAY_MGR: OnceLock<OverlayManager> = OnceLock::new();

fn ensure_overlay_manager() -> &'static OverlayManager {
    OVERLAY_MGR.get_or_init(|| {
        let queue = Arc::new(Mutex::new(Vec::new()));
        let q_clone = Arc::clone(&queue);
        let (tx, rx) = std::sync::mpsc::sync_channel::<isize>(1);

        std::thread::Builder::new()
            .name("mellowray-overlay".to_string())
            .spawn(move || {
                run_overlay_thread(q_clone, tx);
            })
            .ok();

        let ctrl_hwnd = rx
            .recv_timeout(std::time::Duration::from_millis(400))
            .unwrap_or(0);
        OverlayManager { queue, ctrl_hwnd }
    })
}

fn send_overlay_cmd(cmd: OverlayCmd) {
    let mgr = ensure_overlay_manager();
    if let Ok(mut q) = mgr.queue.lock() {
        q.push(cmd);
    }
    if mgr.ctrl_hwnd != 0 {
        unsafe {
            let _ = PostMessageW(
                HWND(mgr.ctrl_hwnd as *mut _),
                WM_OVERLAY_SYNC,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }
}

/// Computes an approximate click-through DWM tint `(rgb, alpha)` from `MonitorFilterConfig`.
/// Returns `None` when the filter is disabled, `off`, or `intensity == 0`.
pub fn compute_overlay_tint(cfg: &MonitorFilterConfig) -> Option<([u8; 3], u8)> {
    let cfg = cfg.clone().sanitized();
    if !cfg.enabled || cfg.preset_id == "off" || cfg.intensity <= 0.001 {
        return None;
    }

    let blue_cut = (1.0 - cfg.b_gain).clamp(0.0, 0.75);
    let dim_amount = (1.0 - cfg.brightness).clamp(0.0, 0.65);

    // Base warm amber tint proportional to blue reduction
    let mut r = 255.0_f32;
    let mut g = (232.0 - blue_cut * 95.0).clamp(130.0, 245.0);
    let mut b = (210.0 - blue_cut * 210.0).clamp(45.0, 220.0);

    // Blend in explicit hue tint (e.g. Mint Relief sage green) if present
    if cfg.tint_strength > 0.01 {
        let (tr, tg, tb) = hsv_to_rgb_255(cfg.tint_hue, 0.45, 0.92);
        let w = (cfg.tint_strength * 1.6).clamp(0.0, 0.85);
        r = r * (1.0 - w) + tr * w;
        g = g * (1.0 - w) + tg * w;
        b = b * (1.0 - w) + tb * w;
    }

    // Darken tint slightly when software brightness dimming is requested
    let lum_scale = (1.0 - dim_amount * 0.75).clamp(0.35, 1.0);
    let rgb = [
        (r * lum_scale).round().clamp(0.0, 255.0) as u8,
        (g * lum_scale).round().clamp(0.0, 255.0) as u8,
        (b * lum_scale).round().clamp(0.0, 255.0) as u8,
    ];

    // Alpha strictly bounded <= 110/255 (~43%) so desktop text remains crisp and readable.
    let tint_alpha = (blue_cut * 92.0 + cfg.tint_strength * 75.0) * cfg.intensity;
    let dim_alpha = dim_amount * 110.0;
    let alpha = (tint_alpha + dim_alpha).round().clamp(8.0, 110.0) as u8;

    Some((rgb, alpha))
}

fn hsv_to_rgb_255(h_deg: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = h_deg.rem_euclid(360.0) / 60.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    let (r, g, b) = match i.rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    (r * 255.0, g * 255.0, b * 255.0)
}

pub fn apply_monitor_overlay(
    monitor: &MonitorInfo,
    cfg: &MonitorFilterConfig,
) -> Result<(), PrismError> {
    if let Some((rgb, alpha)) = compute_overlay_tint(cfg) {
        send_overlay_cmd(OverlayCmd::Set {
            monitor_id: monitor.id.clone(),
            x: monitor.geometry.x,
            y: monitor.geometry.y,
            width: monitor.geometry.width.max(1) as i32,
            height: monitor.geometry.height.max(1) as i32,
            rgb,
            alpha,
        });
    } else {
        send_overlay_cmd(OverlayCmd::Hide(monitor.id.clone()));
    }
    Ok(())
}

pub fn clear_monitor_overlay(monitor_id: &str) {
    send_overlay_cmd(OverlayCmd::Hide(monitor_id.to_string()));
}

pub fn clear_all_overlays() {
    if OVERLAY_MGR.get().is_some() {
        send_overlay_cmd(OverlayCmd::HideAll);
    }
}

pub fn shutdown_overlays() {
    if OVERLAY_MGR.get().is_some() {
        send_overlay_cmd(OverlayCmd::Shutdown);
    }
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => return LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let color = color_map()
                .lock()
                .ok()
                .and_then(|m| m.get(&(hwnd.0 as isize)).copied())
                .unwrap_or(COLORREF(0x00C0E0FF));
            let brush = CreateSolidBrush(color);
            let mut rc = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
            let _ = FillRect(hdc, &rc, brush);
            let _ = DeleteObject(brush);
            let _ = EndPaint(hwnd, &ps);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn run_overlay_thread(queue: Arc<Mutex<Vec<OverlayCmd>>>, tx: std::sync::mpsc::SyncSender<isize>) {
    unsafe {
        let class_name = w!("Mellowray_Overlay_Class");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(overlay_wnd_proc),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let ctrl_hwnd = match CreateWindowExW(
            Default::default(),
            class_name,
            w!("MellowrayOverlayCtrl"),
            Default::default(),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            None,
            None,
        ) {
            Ok(h) => h,
            Err(_) => {
                let _ = tx.try_send(0);
                return;
            }
        };
        let _ = tx.try_send(ctrl_hwnd.0 as isize);

        let mut windows_by_mon: HashMap<MonitorId, OverlayWindowEntry> = HashMap::new();
        let mut msg = MSG::default();

        loop {
            let ret = GetMessageW(&mut msg, HWND::default(), 0, 0);
            if ret.0 <= 0 {
                break;
            }
            if msg.message == WM_OVERLAY_SYNC {
                let cmds: Vec<OverlayCmd> = queue
                    .lock()
                    .map(|mut q| std::mem::take(&mut *q))
                    .unwrap_or_default();

                let mut should_quit = false;
                for cmd in cmds {
                    match cmd {
                        OverlayCmd::Set {
                            monitor_id,
                            x,
                            y,
                            width,
                            height,
                            rgb,
                            alpha,
                        } => {
                            let colorref = COLORREF(
                                u32::from(rgb[0])
                                    | (u32::from(rgb[1]) << 8)
                                    | (u32::from(rgb[2]) << 16),
                            );
                            let entry = windows_by_mon.entry(monitor_id).or_insert_with(|| {
                                let ex_style = WS_EX_LAYERED
                                    | WS_EX_TRANSPARENT
                                    | WS_EX_TOPMOST
                                    | WS_EX_TOOLWINDOW
                                    | WS_EX_NOACTIVATE;
                                let hwnd = CreateWindowExW(
                                    ex_style,
                                    class_name,
                                    w!("Mellowray Overlay"),
                                    WS_POPUP,
                                    x,
                                    y,
                                    width,
                                    height,
                                    None,
                                    None,
                                    None,
                                    None,
                                )
                                .unwrap_or_default();
                                OverlayWindowEntry {
                                    hwnd,
                                    color: colorref,
                                    alpha: 0,
                                    visible: false,
                                }
                            });

                            if !entry.hwnd.is_invalid() && !entry.hwnd.0.is_null() {
                                let color_changed = entry.color != colorref;
                                entry.color = colorref;
                                if let Ok(mut map) = color_map().lock() {
                                    map.insert(entry.hwnd.0 as isize, colorref);
                                }
                                if entry.alpha != alpha {
                                    entry.alpha = alpha;
                                    let _ = SetLayeredWindowAttributes(
                                        entry.hwnd,
                                        COLORREF(0),
                                        alpha,
                                        LWA_ALPHA,
                                    );
                                }
                                let _ = SetWindowPos(
                                    entry.hwnd,
                                    HWND_TOPMOST,
                                    x,
                                    y,
                                    width,
                                    height,
                                    SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
                                );
                                entry.visible = true;
                                if color_changed {
                                    let _ = InvalidateRect(entry.hwnd, None, false);
                                }
                            }
                        }
                        OverlayCmd::Hide(monitor_id) => {
                            if let Some(entry) = windows_by_mon.get_mut(&monitor_id) {
                                if entry.visible && !entry.hwnd.0.is_null() {
                                    let _ = ShowWindow(entry.hwnd, SW_HIDE);
                                    entry.visible = false;
                                }
                            }
                        }
                        OverlayCmd::HideAll => {
                            for entry in windows_by_mon.values_mut() {
                                if entry.visible && !entry.hwnd.0.is_null() {
                                    let _ = ShowWindow(entry.hwnd, SW_HIDE);
                                    entry.visible = false;
                                }
                            }
                        }
                        OverlayCmd::Shutdown => {
                            should_quit = true;
                        }
                    }
                }

                if should_quit {
                    for (_, entry) in windows_by_mon.drain() {
                        if !entry.hwnd.0.is_null() {
                            if let Ok(mut map) = color_map().lock() {
                                map.remove(&(entry.hwnd.0 as isize));
                            }
                            let _ = DestroyWindow(entry.hwnd);
                        }
                    }
                    let _ = DestroyWindow(ctrl_hwnd);
                    break;
                }
            } else {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

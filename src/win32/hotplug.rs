use std::sync::mpsc::SyncSender;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_GENERIC_WRITE, FILE_SHARE_NONE, OPEN_EXISTING,
    PIPE_ACCESS_INBOUND,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE,
    PIPE_WAIT,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, PostMessageW, RegisterClassW,
    TranslateMessage, HWND_MESSAGE, MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, WM_DISPLAYCHANGE,
    WM_POWERBROADCAST, WM_QUIT, WNDCLASSW,
};

pub const SINGLE_INSTANCE_PIPE: PCWSTR = w!(r"\\.\pipe\Mellowray_SingleInstance_Wakeup");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    DisplayTopologyChanged,
    PowerSuspending,
    PowerResumed,
    FocusWindowRequested,
    QuitRequested,
}

/// Returns current Windows local `(hour, minute)` accounting automatically for DST/timezone.
pub fn get_windows_local_hm() -> (u8, u8) {
    unsafe {
        let st = GetLocalTime();
        ((st.wHour as u8).min(23), (st.wMinute as u8).min(59))
    }
}

/// Notifies an already-running PrismShield instance via local Windows named pipe (no network).
pub fn signal_existing_instance_focus() -> bool {
    send_instance_pipe_command(b"SHOW")
}

/// Requests an already-running PrismShield instance to restore displays and quit cleanly.
pub fn signal_existing_instance_quit() -> bool {
    send_instance_pipe_command(b"QUIT")
}

fn send_instance_pipe_command(payload: &[u8]) -> bool {
    unsafe {
        let handle = CreateFileW(
            SINGLE_INSTANCE_PIPE,
            FILE_GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            None,
            OPEN_EXISTING,
            Default::default(),
            None,
        );
        let Ok(h) = handle else {
            return false;
        };
        if h.is_invalid() || h.0.is_null() {
            return false;
        }
        let mut written = 0u32;
        let ok = WriteFile(h, Some(payload), Some(&mut written), None).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

pub struct LifecycleWatcher {
    stop_flag: Arc<AtomicBool>,
    msg_hwnd: isize,
}

impl LifecycleWatcher {
    pub fn spawn<F>(on_event: F) -> Self
    where
        F: Fn(SystemEvent) + Send + Sync + 'static,
    {
        let on_event = Arc::new(on_event);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let (hwnd_tx, hwnd_rx) = std::sync::mpsc::sync_channel::<isize>(1);

        // 1. Message-only Win32 window for WM_DISPLAYCHANGE & WM_POWERBROADCAST.
        let cb1 = Arc::clone(&on_event);
        let stop1 = Arc::clone(&stop_flag);
        thread::Builder::new()
            .name("mellowray-win32-events".to_string())
            .spawn(move || {
                run_message_window(cb1, stop1, hwnd_tx);
            })
            .ok();

        let msg_hwnd = hwnd_rx
            .recv_timeout(std::time::Duration::from_millis(500))
            .unwrap_or(0);

        // 2. Local named-pipe listener for second-instance focus activation.
        let cb2 = Arc::clone(&on_event);
        let stop2 = Arc::clone(&stop_flag);
        thread::Builder::new()
            .name("mellowray-instance-pipe".to_string())
            .spawn(move || {
                run_named_pipe_listener(cb2, stop2);
            })
            .ok();

        Self {
            stop_flag,
            msg_hwnd,
        }
    }

    pub fn shutdown(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if self.msg_hwnd != 0 {
            unsafe {
                let _ = PostMessageW(HWND(self.msg_hwnd as *mut _), WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

impl Drop for LifecycleWatcher {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn run_named_pipe_listener(
    on_event: Arc<dyn Fn(SystemEvent) + Send + Sync>,
    stop: Arc<AtomicBool>,
) {
    while !stop.load(Ordering::SeqCst) {
        unsafe {
            let pipe: HANDLE = CreateNamedPipeW(
                SINGLE_INSTANCE_PIPE,
                PIPE_ACCESS_INBOUND,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                1,
                64,
                64,
                0,
                None,
            );
            if pipe.is_invalid() || pipe.0.is_null() {
                thread::sleep(std::time::Duration::from_millis(500));
                continue;
            }

            // ConnectNamedPipe blocks until a second instance writes SHOW or the app exits.
            let connected = ConnectNamedPipe(pipe, None).is_ok();
            if connected && !stop.load(Ordering::SeqCst) {
                let mut buf = [0u8; 16];
                let mut read = 0u32;
                let _ = ReadFile(pipe, Some(&mut buf), Some(&mut read), None);
                if read > 0 {
                    let msg = &buf[..read as usize];
                    if msg.starts_with(b"QUIT") {
                        on_event(SystemEvent::QuitRequested);
                    } else {
                        on_event(SystemEvent::FocusWindowRequested);
                    }
                }
                let _ = DisconnectNamedPipe(pipe);
            }
            let _ = CloseHandle(pipe);
        }
    }
}

static EVENT_CB: std::sync::OnceLock<Arc<dyn Fn(SystemEvent) + Send + Sync>> =
    std::sync::OnceLock::new();

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_DISPLAYCHANGE => {
            if let Some(cb) = EVENT_CB.get() {
                cb(SystemEvent::DisplayTopologyChanged);
            }
        }
        WM_POWERBROADCAST => {
            let code = wparam.0 as u32;
            if code == PBT_APMSUSPEND {
                if let Some(cb) = EVENT_CB.get() {
                    cb(SystemEvent::PowerSuspending);
                }
            } else if code == PBT_APMRESUMEAUTOMATIC || code == 7
            /* PBT_APMRESUMESUSPEND */
            {
                if let Some(cb) = EVENT_CB.get() {
                    cb(SystemEvent::PowerResumed);
                }
            }
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn run_message_window(
    on_event: Arc<dyn Fn(SystemEvent) + Send + Sync>,
    stop: Arc<AtomicBool>,
    hwnd_tx: SyncSender<isize>,
) {
    let _ = EVENT_CB.set(on_event);
    unsafe {
        let class_name = w!("Mellowray_MsgWindow_Class");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            Default::default(),
            class_name,
            w!("MellowrayMsg"),
            Default::default(),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            None,
            None,
        );

        let Ok(hwnd) = hwnd else {
            let _ = hwnd_tx.try_send(0);
            return;
        };
        let _ = hwnd_tx.try_send(hwnd.0 as isize);

        let mut msg = MSG::default();
        while !stop.load(Ordering::SeqCst) {
            let ret = GetMessageW(&mut msg, HWND::default(), 0, 0);
            if ret.0 <= 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

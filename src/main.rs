#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, BOOL, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Console::{
    SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT, CTRL_LOGOFF_EVENT,
    CTRL_SHUTDOWN_EVENT,
};
use windows::Win32::System::Threading::CreateMutexW;

use mellowray::tray::generate_prism_icon_rgba;
use mellowray::ui::MellowrayApp;
use mellowray::win32::{restore_all_original_ramps, signal_existing_instance_focus};

unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> BOOL {
    if matches!(
        ctrl_type,
        CTRL_C_EVENT
            | CTRL_BREAK_EVENT
            | CTRL_CLOSE_EVENT
            | CTRL_LOGOFF_EVENT
            | CTRL_SHUTDOWN_EVENT
    ) {
        let _ = restore_all_original_ramps();
    }
    BOOL(0)
}

fn parse_cli_args() -> (bool, Option<PathBuf>) {
    let mut start_minimized = false;
    let mut screenshot_dir: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--minimized" => start_minimized = true,
            "--screenshot-dir" => {
                if let Some(dir) = args.next() {
                    screenshot_dir = Some(PathBuf::from(dir));
                }
            }
            _ => {}
        }
    }
    (start_minimized, screenshot_dir)
}

fn main() -> eframe::Result<()> {
    let (start_minimized, screenshot_dir) = parse_cli_args();

    // Skip single-instance mutex when running automated isolated screenshot verification if needed,
    // otherwise enforce single instance and wake existing window via local named pipe.
    let _instance_mutex = if screenshot_dir.is_none() {
        unsafe {
            let mutex = CreateMutexW(None, true, w!("Local\\\\Mellowray_SingleInstance_Mutex"));
            if mutex.is_ok() && GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = signal_existing_instance_focus();
                return Ok(());
            }
            mutex.ok()
        }
    } else {
        None
    };

    // Hardware fail-safe panic hook: restore original hardware baselines if an unexpected panic occurs.
    let default_panic_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = restore_all_original_ramps();
        default_panic_hook(panic_info);
    }));

    unsafe {
        let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), true);
    }

    let icon_rgba = generate_prism_icon_rgba(64);
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Mellowray — Display Comfort for Windows")
            .with_inner_size([920.0, 640.0])
            .with_min_inner_size([760.0, 520.0])
            .with_resizable(true)
            .with_active(!start_minimized)
            .with_icon(egui::IconData {
                rgba: icon_rgba,
                width: 64,
                height: 64,
            }),
        ..Default::default()
    };

    let result = eframe::run_native(
        "Mellowray",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(MellowrayApp::new(
                cc,
                start_minimized,
                screenshot_dir,
            )))
        }),
    );

    let _ = restore_all_original_ramps();
    result
}

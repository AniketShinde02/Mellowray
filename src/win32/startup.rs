use std::path::Path;
use winreg::enums::*;
use winreg::RegKey;

use crate::model::PrismError;

const APP_NAME: &str = "Mellowray";
const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartupStatus {
    Disabled,
    EnabledCurrentPath { command: String },
    EnabledStalePath { registered: String, current: String },
}

pub fn format_startup_command(exe_path: &Path, start_minimized: bool) -> String {
    let quoted = format!("\"{}\"", exe_path.to_string_lossy());
    if start_minimized {
        format!("{quoted} --minimized")
    } else {
        quoted
    }
}

/// Sets or removes the per-user HKCU Run registry entry without requiring elevation.
pub fn set_launch_at_startup(enabled: bool, start_minimized: bool) -> Result<(), PrismError> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(RUN_KEY_PATH)
        .map_err(|e| PrismError::StartupError(format!("Failed to open HKCU Run key: {e}")))?;

    if enabled {
        let exe_path = std::env::current_exe()
            .map_err(|e| PrismError::StartupError(format!("Failed to resolve current_exe: {e}")))?;
        let cmd = format_startup_command(&exe_path, start_minimized);
        key.set_value(APP_NAME, &cmd)
            .map_err(|e| PrismError::StartupError(format!("Failed to write Run entry: {e}")))?;
    } else {
        match key.delete_value(APP_NAME) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(PrismError::StartupError(format!(
                    "Failed to delete Run entry: {e}"
                )));
            }
        }
    }

    Ok(())
}

pub fn query_startup_status() -> StartupStatus {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey(RUN_KEY_PATH) else {
        return StartupStatus::Disabled;
    };
    let Ok(registered) = key.get_value::<String, _>(APP_NAME) else {
        return StartupStatus::Disabled;
    };

    let current = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let registered_exe = extract_exe_from_command(&registered);
    if !current.is_empty() && !registered_exe.eq_ignore_ascii_case(&current) {
        StartupStatus::EnabledStalePath {
            registered,
            current,
        }
    } else {
        StartupStatus::EnabledCurrentPath {
            command: registered,
        }
    }
}

pub fn extract_exe_from_command(cmd: &str) -> String {
    let trimmed = cmd.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return rest[..end].to_string();
        }
    }
    trimmed.split_whitespace().next().unwrap_or("").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_startup_command_quoting_with_spaces() {
        let path = PathBuf::from(
            r"C:\Users\Aniket Shinde\AppData\Local\Programs\PrismShield\PrismShield.exe",
        );
        let cmd_min = format_startup_command(&path, true);
        assert_eq!(
            cmd_min,
            r#""C:\Users\Aniket Shinde\AppData\Local\Programs\PrismShield\PrismShield.exe" --minimized"#
        );
        assert_eq!(
            extract_exe_from_command(&cmd_min),
            r"C:\Users\Aniket Shinde\AppData\Local\Programs\PrismShield\PrismShield.exe"
        );

        let cmd_vis = format_startup_command(&path, false);
        assert_eq!(
            cmd_vis,
            r#""C:\Users\Aniket Shinde\AppData\Local\Programs\PrismShield\PrismShield.exe""#
        );
    }
}

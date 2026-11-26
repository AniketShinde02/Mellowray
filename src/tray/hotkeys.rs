use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

use crate::model::HotkeyConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyAction {
    TogglePause,
    EmergencyReset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotkeyRegistrationStatus {
    pub toggle_pause_ok: Result<String, String>,
    pub emergency_reset_ok: Result<String, String>,
}

pub struct HotkeyService {
    manager: Option<GlobalHotKeyManager>,
    toggle_hk: Option<HotKey>,
    reset_hk: Option<HotKey>,
    pub status: HotkeyRegistrationStatus,
}

impl HotkeyService {
    pub fn new(cfg: &HotkeyConfig, wake_ui: impl Fn() + Send + Sync + 'static) -> Self {
        GlobalHotKeyEvent::set_event_handler(Some(move |ev: GlobalHotKeyEvent| {
            if ev.state == HotKeyState::Pressed {
                wake_ui();
            }
        }));

        let manager = GlobalHotKeyManager::new().ok();
        let mut service = Self {
            manager,
            toggle_hk: None,
            reset_hk: None,
            status: HotkeyRegistrationStatus {
                toggle_pause_ok: Err("Not registered".to_string()),
                emergency_reset_ok: Err("Not registered".to_string()),
            },
        };
        service.apply_config(cfg);
        service
    }

    pub fn apply_config(&mut self, cfg: &HotkeyConfig) {
        if let Some(mgr) = &self.manager {
            if let Some(hk) = self.toggle_hk.take() {
                let _ = mgr.unregister(hk);
            }
            if let Some(hk) = self.reset_hk.take() {
                let _ = mgr.unregister(hk);
            }
        }

        let Some(mgr) = &self.manager else {
            self.status.toggle_pause_ok =
                Err("GlobalHotKeyManager unavailable on this thread".to_string());
            self.status.emergency_reset_ok =
                Err("GlobalHotKeyManager unavailable on this thread".to_string());
            return;
        };

        self.status.toggle_pause_ok = match parse_hotkey(&cfg.toggle_pause) {
            Ok(hk) => match mgr.register(hk) {
                Ok(()) => {
                    self.toggle_hk = Some(hk);
                    Ok(cfg.toggle_pause.clone())
                }
                Err(e) => Err(format!(
                    "Conflict or OS rejection ({}): {e}",
                    cfg.toggle_pause
                )),
            },
            Err(e) => Err(e),
        };

        if cfg
            .emergency_reset
            .eq_ignore_ascii_case(cfg.toggle_pause.trim())
        {
            self.status.emergency_reset_ok = Err(
                "Shortcut conflicts with Pause/Resume hotkey; choose a distinct combination"
                    .to_string(),
            );
            return;
        }

        self.status.emergency_reset_ok = match parse_hotkey(&cfg.emergency_reset) {
            Ok(hk) => match mgr.register(hk) {
                Ok(()) => {
                    self.reset_hk = Some(hk);
                    Ok(cfg.emergency_reset.clone())
                }
                Err(e) => Err(format!(
                    "Conflict or OS rejection ({}): {e}",
                    cfg.emergency_reset
                )),
            },
            Err(e) => Err(e),
        };
    }

    pub fn poll_actions(&self) -> Vec<HotkeyAction> {
        let mut out = Vec::new();
        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state != HotKeyState::Pressed {
                continue;
            }
            if self.toggle_hk.is_some_and(|hk| hk.id() == ev.id) {
                out.push(HotkeyAction::TogglePause);
            } else if self.reset_hk.is_some_and(|hk| hk.id() == ev.id) {
                out.push(HotkeyAction::EmergencyReset);
            }
        }
        out
    }
}

pub fn validate_hotkey_pair(toggle: &str, reset: &str) -> Result<(), String> {
    parse_hotkey(toggle)?;
    parse_hotkey(reset)?;
    if toggle.trim().eq_ignore_ascii_case(reset.trim()) {
        return Err("Pause/Resume and Emergency Reset shortcuts must be different.".to_string());
    }
    Ok(())
}

pub fn parse_hotkey(spec: &str) -> Result<HotKey, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err("Empty shortcut".to_string());
    }

    let mut mods = Modifiers::empty();
    let mut key_code: Option<Code> = None;

    for raw_part in trimmed.split('+') {
        let part = raw_part.trim().to_ascii_uppercase();
        match part.as_str() {
            "CTRL" | "CONTROL" => mods |= Modifiers::CONTROL,
            "ALT" => mods |= Modifiers::ALT,
            "SHIFT" => mods |= Modifiers::SHIFT,
            "WIN" | "SUPER" | "META" => mods |= Modifiers::META,
            other => {
                if key_code.is_some() {
                    return Err(format!("Multiple keys in shortcut '{spec}'"));
                }
                key_code = Some(parse_key_code(other)?);
            }
        }
    }

    let code = key_code.ok_or_else(|| format!("Missing key in shortcut '{spec}'"))?;
    let opt_mods = if mods.is_empty() { None } else { Some(mods) };
    Ok(HotKey::new(opt_mods, code))
}

fn parse_key_code(token: &str) -> Result<Code, String> {
    match token {
        "A" => Ok(Code::KeyA),
        "B" => Ok(Code::KeyB),
        "C" => Ok(Code::KeyC),
        "D" => Ok(Code::KeyD),
        "E" => Ok(Code::KeyE),
        "F" => Ok(Code::KeyF),
        "G" => Ok(Code::KeyG),
        "H" => Ok(Code::KeyH),
        "I" => Ok(Code::KeyI),
        "J" => Ok(Code::KeyJ),
        "K" => Ok(Code::KeyK),
        "L" => Ok(Code::KeyL),
        "M" => Ok(Code::KeyM),
        "N" => Ok(Code::KeyN),
        "O" => Ok(Code::KeyO),
        "P" => Ok(Code::KeyP),
        "Q" => Ok(Code::KeyQ),
        "R" => Ok(Code::KeyR),
        "S" => Ok(Code::KeyS),
        "T" => Ok(Code::KeyT),
        "U" => Ok(Code::KeyU),
        "V" => Ok(Code::KeyV),
        "W" => Ok(Code::KeyW),
        "X" => Ok(Code::KeyX),
        "Y" => Ok(Code::KeyY),
        "Z" => Ok(Code::KeyZ),
        "0" => Ok(Code::Digit0),
        "1" => Ok(Code::Digit1),
        "2" => Ok(Code::Digit2),
        "3" => Ok(Code::Digit3),
        "4" => Ok(Code::Digit4),
        "5" => Ok(Code::Digit5),
        "6" => Ok(Code::Digit6),
        "7" => Ok(Code::Digit7),
        "8" => Ok(Code::Digit8),
        "9" => Ok(Code::Digit9),
        "F1" => Ok(Code::F1),
        "F2" => Ok(Code::F2),
        "F3" => Ok(Code::F3),
        "F4" => Ok(Code::F4),
        "F5" => Ok(Code::F5),
        "F6" => Ok(Code::F6),
        "F7" => Ok(Code::F7),
        "F8" => Ok(Code::F8),
        "F9" => Ok(Code::F9),
        "F10" => Ok(Code::F10),
        "F11" => Ok(Code::F11),
        "F12" => Ok(Code::F12),
        _ => Err(format!("Unsupported key '{token}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hotkey_defaults() {
        assert!(parse_hotkey("Ctrl+Alt+P").is_ok());
        assert!(parse_hotkey("Ctrl+Alt+Shift+R").is_ok());
        assert!(parse_hotkey("Ctrl+Alt+1").is_ok());
        assert!(parse_hotkey("").is_err());
        assert!(parse_hotkey("Ctrl+Alt").is_err());
    }
}

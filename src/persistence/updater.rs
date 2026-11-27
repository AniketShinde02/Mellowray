use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_OWNER: &str = "AniketShinde02";
pub const REPO_NAME: &str = "Mellowray";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate(String),
    UpdateAvailable {
        version: String,
        download_url: String,
    },
    Downloading {
        progress: u8,
    },
    ReadyToInstall {
        installer_path: String,
    },
    Error(String),
}

pub struct Updater {
    state: UpdateState,
    rx: Receiver<UpdateState>,
    tx: Sender<UpdateState>,
}

impl Default for Updater {
    fn default() -> Self {
        Self::new()
    }
}

impl Updater {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            state: UpdateState::Idle,
            rx,
            tx,
        }
    }

    pub fn state(&self) -> &UpdateState {
        &self.state
    }

    pub fn poll(&mut self) {
        while let Ok(new_state) = self.rx.try_recv() {
            self.state = new_state;
        }
    }

    pub fn check_for_updates(&mut self) {
        if matches!(
            self.state,
            UpdateState::Checking | UpdateState::Downloading { .. }
        ) {
            return;
        }
        self.state = UpdateState::Checking;
        let tx = self.tx.clone();

        thread::Builder::new()
            .name("mellowray-updater-check".into())
            .spawn(move || {
                let script = format!(
                    r#"[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12;
                    try {{
                        $releases = Invoke-RestMethod -Uri "https://api.github.com/repos/{}/{}/releases" -Headers @{{ "User-Agent" = "Mellowray-Updater" }} -TimeoutSec 10;
                        $resp = $releases | Where-Object {{ -not $_.draft }} | Select-Object -First 1;
                        if (-not $resp) {{
                            Write-Output "ERROR|No published releases found";
                            return;
                        }}
                        $tag = $resp.tag_name.TrimStart('v');
                        $arch = if ([System.Environment]::Is64BitOperatingSystem -and [System.Runtime.InteropServices.RuntimeInformation]::ProcessArchitecture -eq [System.Runtime.InteropServices.Architecture]::Arm64) {{ "arm64" }} else {{ "x64" }};
                        $asset = $resp.assets | Where-Object {{ $_.name -like "*Setup-$arch.exe" -or $_.name -like "*Setup.exe" }} | Select-Object -First 1;
                        $url = if ($asset) {{ $asset.browser_download_url }} else {{ $resp.html_url }};
                        Write-Output "$tag|$url";
                    }} catch {{
                        Write-Output "ERROR|$($_.Exception.Message)";
                    }}"#,
                    REPO_OWNER, REPO_NAME
                );

                let output = Command::new("powershell")
                    .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                    .output();

                match output {
                    Ok(out) if out.status.success() => {
                        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        if let Some(rest) = text.strip_prefix("ERROR|") {
                            let _ = tx.send(UpdateState::Error(rest.to_string()));
                        } else if let Some((ver, url)) = text.split_once('|') {
                            if is_newer_version(ver, CURRENT_VERSION) {
                                let _ = tx.send(UpdateState::UpdateAvailable {
                                    version: ver.to_string(),
                                    download_url: url.to_string(),
                                });
                            } else {
                                let _ = tx.send(UpdateState::UpToDate(format!(
                                    "Mellowray v{CURRENT_VERSION} is the latest version."
                                )));
                            }
                        } else {
                            let _ = tx.send(UpdateState::Error("Failed to parse release response".into()));
                        }
                    }
                    Ok(out) => {
                        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        let _ = tx.send(UpdateState::Error(if err.is_empty() { "Network request failed".into() } else { err }));
                    }
                    Err(e) => {
                        let _ = tx.send(UpdateState::Error(e.to_string()));
                    }
                }
            })
            .ok();
    }

    pub fn download_and_install(&mut self, download_url: String) {
        if matches!(self.state, UpdateState::Downloading { .. }) {
            return;
        }
        self.state = UpdateState::Downloading { progress: 0 };
        let tx = self.tx.clone();

        thread::Builder::new()
            .name("mellowray-updater-download".into())
            .spawn(move || {
                let temp_dir = std::env::temp_dir();
                let installer_path = temp_dir.join("Mellowray-Setup-Update.exe");
                let installer_str = installer_path.to_string_lossy().to_string();

                let script = format!(
                    r#"[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12;
                    try {{
                        $wc = New-Object System.Net.WebClient;
                        $wc.Headers.Add("User-Agent", "Mellowray-Updater");
                        $wc.DownloadFile("{}", "{}");
                        Write-Output "OK";
                    }} catch {{
                        Write-Output "ERROR|$($_.Exception.Message)";
                    }}"#,
                    download_url, installer_str
                );

                let output = Command::new("powershell")
                    .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                    .output();

                match output {
                    Ok(out) if out.status.success() => {
                        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        if text == "OK" {
                            let _ = tx.send(UpdateState::ReadyToInstall {
                                installer_path: installer_str,
                            });
                        } else {
                            let err = text.strip_prefix("ERROR|").unwrap_or(&text).to_string();
                            let _ = tx.send(UpdateState::Error(err));
                        }
                    }
                    Ok(out) => {
                        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                        let _ = tx.send(UpdateState::Error(err));
                    }
                    Err(e) => {
                        let _ = tx.send(UpdateState::Error(e.to_string()));
                    }
                }
            })
            .ok();
    }

    pub fn launch_installer_and_exit(installer_path: &str) {
        // Launches the downloaded Inno Setup installer with UAC prompt and exits the current app cleanly.
        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("Start-Process -FilePath '{}'", installer_path),
            ])
            .spawn();
        std::process::exit(0);
    }
}

fn is_newer_version(remote: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u32> {
        v.split('.')
            .map(|s| {
                s.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
            })
            .filter_map(|s| s.parse().ok())
            .collect()
    };
    let r_parts = parse(remote);
    let c_parts = parse(current);
    if r_parts.is_empty() || c_parts.is_empty() {
        return false;
    }
    r_parts > c_parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_comparison() {
        assert!(is_newer_version("0.3.1", "0.3.0"));
        assert!(is_newer_version("0.4.0", "0.3.0"));
        assert!(is_newer_version("1.0.0", "0.3.0"));
        assert!(!is_newer_version("0.3.0", "0.3.0"));
        assert!(!is_newer_version("0.2.9", "0.3.0"));
        assert!(!is_newer_version("test", "0.3.0"));
        assert!(!is_newer_version("", "0.3.0"));
    }
}

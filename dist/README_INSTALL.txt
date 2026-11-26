Mellowray v0.3.0 — Display Comfort for Windows
===============================================

Artifact in dist/:
- Mellowray-Setup.exe - Single self-contained Windows installer & uninstaller.
  Installs to Program Files (or custom folder), creates Start Menu and
  optional Desktop shortcuts, registers in Windows Apps & Features,
  and includes an embedded uninstaller.

Multi-Step Installer Wizard:
1. License Agreement (scrollable MIT terms + accept/reject radio options)
2. Destination Location (default: C:\Program Files\Mellowray)
3. Additional Tasks (Start with Windows, Desktop Shortcut, Start Menu)
4. Progress & Complete

Display Comfort & Hardware Notes:
- SDR Displays: Native Win32 SetDeviceGammaRamp 256-entry LUT attenuation
  relative to each monitor's captured hardware baseline.
- HDR / ACM: Windows disables legacy SetDeviceGammaRamp on active HDR/ACM displays.
  Mellowray detects this and offers an optional non-intrusive DWM overlay fallback.
- Presets:
  * Daylight Shield (5800K, Duv -0.0005)
  * Deep Focus (5300K, Duv -0.0010)
  * Paper Comfort (4800K, Duv -0.0003, Soften 0.18)
  * Classic Paper / Kindle Mode (4600K, Duv +0.0030, floor lift 0.005)
  * Evening Wind-Down (4100K)
  * Late-Night Circadian (3300K)
  * Mint Relief (5600K soft sage)
- Restoring Baseline:
  * Emergency hotkey: Ctrl + Alt + Shift + R
  * Toggle Pause: Ctrl + Alt + P
  * Exit & Restore: Right-click tray -> "Quit Mellowray & Restore Displays"

Config Migration:
- Automatically and idempotently migrates legacy %APPDATA%\PrismShield settings
  to %APPDATA%\Mellowray on first launch with backup preservation.

Command-Line Flags:
- Mellowray.exe --minimized          Start minimized in system tray
- Mellowray-Setup.exe --uninstall    Launch uninstaller wizard
- Mellowray-Setup.exe --silent       Unattended install/uninstall

# Changelog

All notable changes to the **Mellowray** (formerly PrismShield) project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [0.3.2] - 2026-11-30

### 💡 User Brightness Preservation & Adaptive Comfort Luminance Scaling

### ✨ Added & Improved
- **Low Emitting Brightness Preservation**:
  - When switching presets (Daylight Shield, Deep Focus, Paper Comfort, etc.), user-configured low brightness settings (e.g., 60%–70% brightness) are now preserved rather than being forcibly overwritten by high preset defaults.
  - Mode-specific adjustments are applied proportionally relative to the user's custom brightness baseline.
- **Adaptive Comfort Luminance & Glare Damping**:
  - When increasing Filter Strength (`intensity`) above 35% into the 60%–70% range, Mellowray now dynamically engages Comfort Luminance Damping and increases highlight roll-off.
  - Prevents screens from flaring up into piercing glare when using high filter strength on laptops with lowered brightness.
- **Calibrated Preset Default Luminance**:
  - Balanced default brightness levels across all built-in presets (Daylight Shield: 0.94, Deep Focus: 0.90, Paper Comfort: 0.88, Classic Paper: 0.86, Evening Wind-Down: 0.84, Late-Night: 0.76).
- **Installed User Update Detection & Reassurance**:
  - Added launch detection for installed app users via `last_acknowledged_version` in `AppConfig`.
  - On launch after update, users are greeted with a clear announcement confirming v0.3.2 is active and working properly.
  - Added live `● Working Properly` status indicator in the top header displaying real-time hardware gamma LUT health.

---

## [0.3.0] - 2026-11-26

### 🌿 Brand Identity & Core UX Evolution: Mellowray
Version `0.3.0` executes the complete brand migration from PrismShield to **Mellowray** ("Display Comfort for Windows") preserving all user data, backward compatibility, performance, and hardware safety.

### ✨ Added
- **Mellowray Brand Identity**:
  - Full brand migration across window title, tray menus, single-instance mutex (`Local\Mellowray_SingleInstance_Mutex`), local IPC pipe (`\\.\pipe\Mellowray_SingleInstance_Wakeup`), Windows Run registry entries, and metadata.
  - Official Mellowray icon and emblem integrated into EXE icon resources, main window, and system tray.
- **Classic Paper / Kindle Mode Preset**:
  - Emulates the low-glare reading texture of Kindle e-ink displays (4600K, Planckian Duv +0.0030 for gentle warm yellowish balance).
  - Subtle paper floor lift (`0.005`) and maximum comfortable highlight roll-off (`0.20`) for long PDF and reading sessions.
- **Paper Comfort Calibrated Upgrade**:
  - Tightened highlight roll-off to 18% with warmer Planckian Duv (-0.0003) for glare-free white pages.
- **Standard Windows Installer Wizard (Inno Setup 6)**:
  - Replaced custom dark dialog with conventional white `WizardStyle=modern light` Inno Setup 6.7.3 installer (`installer/mellowray.iss`):
    1. **Welcome**: Mellowray branding, version `0.3.0`, and clean navigation prompt.
    2. **License Agreement**: Scrollable MIT License text with "I accept" / "I do not accept" radio options (`Next` disabled until accepted).
    3. **Destination Location**: Machine-wide default `C:\Program Files\Mellowray` with Browse button and disk space validation.
    4. **Additional Tasks**: Optional Desktop shortcut, Windows Sign-In startup (unchecked by default), and Launch Mellowray after setup (`runasoriginaluser`).
    5. **Installing & Cancel Handling**: Native progress indicator, cancellation confirmation prompt, and automatic rollback (`StatusRollback`).
- **Registered Windows Uninstaller**:
  - Automatically registers in Windows Apps & Features (`Mellowray`) with native Inno Setup `unins000.exe` clean removal.
- **Multi-Architecture Windows Support (`x64` + `ARM64`)**:
  - Added native ARM64 (`aarch64-pc-windows-gnullvm`) cross-compilation and resource linking support in `build.rs` and `.cargo/config.toml`.
  - Release pipeline now produces both `Mellowray-Setup-x64.exe` and `Mellowray-Setup-arm64.exe`, both Authenticode-signed and wired into the `winget` installer manifest.
- **Windows Package Manager (`winget-pkgs`) Manifests**:
  - Generated and validated v1.6.0 manifests under `dist/winget/` (`AniketShinde.Mellowray`) for submission to `microsoft/winget-pkgs`.
- **In-App Update Checker**:
  - Integrated update verification under Settings → About tab with clean version status reporting.
- **Backward-Compatible Migration & Branding Cleanup**:
  - Automatic idempotent migration from `%APPDATA%\PrismShield\config.json` to `%APPDATA%\Mellowray\config.json` on first run without data loss.
  - Updated window title, system tray tooltip, worker thread name, and log filename (`mellowray.log`) to Mellowray.

---

## [0.2.1] - 2026-11-26

### 🚀 Stabilization & Release Milestone
Version `0.2.1` delivers final visual stabilization, Planckian color science calibration, official brand asset integration, and single-artifact Windows release packaging.

### ✨ Added
- **Official Emerald Crystal Leaf Brand Asset**:
  - Embedded multi-resolution icon `assets/prismshield.ico` containing all 10 standard Windows icon sizes (16, 20, 24, 32, 40, 48, 64, 96, 128, 256 px).
  - Integrated the official emerald leaf emblem into window icon, taskbar, sidebar brand header, setup wizard header, and system tray.
- **Planckian Blackbody Radiation & Linear-Light Math**:
  - Implemented IEC 61966-2-1 sRGB ↔ linear transfer functions.
  - Added highlight roll-off cubic Hermite knee compression (8–18% peak white softening with 0.0% black lift to keep dark-mode `#0F1117` IDE blacks crisp).
  - Derived CIE daylight and Planckian locus calculations with calibrated Duv isotherm shifts.
- **6 Calibrated Scientific Presets**:
  - `Daylight Shield` (5800K, Duv -0.0005, Soften 0.04) — New default matching the 55% sweet spot.
  - `Deep Focus` (5300K, Duv -0.0010, Soften 0.08) — Extended coding mode.
  - `Paper Comfort` (4800K, Duv -0.0005, Soften 0.16) — Zero black lift, paper-matte reading comfort.
  - `Evening Wind-Down` (4100K, Duv -0.0010, Soften 0.12) — Circadian transition.
  - `Late-Night Circadian` (3300K, Duv 0.0000, Soften 0.14) — Deep late-night protection.
  - `Mint Relief` — Calibrated soft sage with balanced Planckian Duv +0.002 (eliminates fluorescent green spike).
- **Automated Visual QA Suite**:
  - Built-in `--screenshot-dir` capture pipeline generating 11 pixel-perfect screens across themes and resolutions in `target/qa_screens_final/`.

### 🔄 Changed
- **Unified Card Spacing & Rhythm**:
  - Standardized on `14.0 px` card inner padding across all 7 views.
  - Standardized on `12.0 px` inter-card section gaps and column gutters.
  - Aligned Row 1 (Active Preset & Today Summary) to `126.0 px` min-height.
  - Aligned Row 3 (Connected Displays & Gamma LUT) to `200.0 px` min-height.
  - Updated `monitor_card` inner padding to `12.0 px`.
- **Strength Persistence**:
  - Fixed 55% strength reset bug: toggling protection Off -> On, switching presets, and app restart preserves the exact stored intensity.

### 🛡️ Security & Verification
- Scanned release installer with Microsoft Defender (`MpCmdRun.exe`): 0 threats detected.
- Verified single-EXE release invariant: `dist/PrismShield-Setup.exe` (SHA-256 `AC624402FBBE10FDCE29634C4EAE2A62D017F1FCCF107429E7461D88C63D8655`).
- 19/19 unit and integration tests passing.

---

## [0.2.0] - 2026-11-25

### 🚀 Milestone Overview
Version `0.2.0` represents a complete ground-up architectural overhaul, UI redesign, and stabilization of PrismShield. The application has been converted from an unstable prototype into a robust, high-performance, native Windows utility built with pure Rust (`eframe 0.37` + `egui 0.37` + `windows 0.58`).

---

### ✨ Added
- **True Win32 Multi-Monitor Gamma Engine**:
  - Implemented `Win32DisplayBackend` utilizing Win32 Connecting and Configuring Displays (CCD) APIs (`QueryDisplayConfig`).
  - Added extraction of real physical EDID friendly device names (e.g. `LG UltraGear 27"`, `DELL U2723QE`) rather than generic Windows PnP identifiers.
  - Implemented active Windows HDR and Auto Color Management (ACM) detection via `DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO`. Displays with active ACM/HDR are marked with an amber `HdrOrAcmBlocked` status badge to prevent LUT corruption.
- **Color Science & Safety Floor**:
  - Developed monotonic cubic gamma LUT math with a mandatory `>= 0.35` readability floor, guaranteeing that screens cannot be blinded or crushed to black.
  - Added strict non-decreasing curve validation ($LUT[i] \ge LUT[i-1]$) preventing posterization or tone inversion.
  - Added baseline capture and 1:1 hardware restoration on exit, crash, panic (`panic = "unwind"` + panic hook), and console control event (`SetConsoleCtrlHandler`).
- **Paired Minimalist Design System**:
  - Created two hand-crafted editorial visual themes: `ObsidianForest` (dark default) and `BotanicalPaper` (warm light).
  - Integrated custom vector procedural shield emblem with dynamic facet lighting and gold accent star drawn via `egui::Painter`.
  - Registered dual typography stack: **Geist Sans** (UI proportional) and **Geist Mono** (tabular numeric data).
  - Integrated complete **Phosphor Icons** vector icon set (zero emoji dependencies).
- **Interactive UI Views**:
  - **Home**: Master protection toggle, active preset card, connected displays with live preview bars, interactive 256-point LUT graph with crosshairs, and quick adjustment sliders.
  - **Displays**: Multi-monitor layout overview, independent vs linked mode switches, refresh rates, resolutions, and "Identify Displays" borderless on-screen viewport overlays.
  - **Presets**: 7 scientifically calibrated presets (`Off (Native)`, `BluelightShield`, `BluelightShield Max`, `Mint Relief`, `Paper / E-Ink Matte`, `Cool Slate`, `Warm Sunset`) with custom preset creator.
  - **Profiles**: Workspace profile manager with safe JSON import/export capped at 512 KB.
  - **Automation**: DST-aware time-of-day scheduler and process-aware auto-pause for color-critical applications (`Photoshop.exe`, `Figma.exe`, `Blender.exe`).
  - **Settings**: Theme switcher, Windows Startup (HKCU Run), close-to-tray dialog, and hotkey configuration.
  - **Diagnostics**: Win32 hardware inspection tree, raw gamma ramp hex table, and session event logs.
- **Asynchronous Concurrency & Worker Architecture**:
  - Implemented 128-bounded MPSC worker thread with `try_send` drag-coalescing for high-frequency slider adjustments and `send_control` for guaranteed delivery.
  - Added 300ms smooth cubic interpolation for seamless color transitions.
  - Added periodic keep-alive re-apply to protect against third-party game or driver gamma resets.
- **Single-Instance IPC & Lifecycle**:
  - Added Win32 global named mutex (`Global\PrismShield_SingleInstance_Mutex`).
  - Added local named pipe server (`\\.\pipe\PrismShield_SingleInstance_Wakeup`) allowing secondary process launches to wake and bring the existing primary window to the foreground.
- **Packaging, Distribution & Release Pipeline**:
  - Built self-contained per-user installer & uninstaller binary (`PrismShield-Setup.exe`) supporting GUI and CLI (`--silent`, `--uninstall`, `--dir`).
  - Added automatic Start Menu and Desktop `.lnk` shortcut creation and `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\PrismShield` registry integration.
  - Added clean uninstallation via detached self-deleting `.cmd` script in `%TEMP%`.
  - Created automated build pipeline script (`scripts/build.ps1`) executing formatting, tests, clippy, release builds, and packaging.

---

### 🔄 Changed
- Upgraded framework from `eframe 0.29` to `eframe 0.37` and `egui 0.37`.
- Migrated event polling logic to `App::logic`, enabling seamless background processing while the window is hidden or minimized to the tray.
- Replaced naive linear RGB multipliers with mathematically sound cubic gamma curves.
- Replaced arbitrary "86% eye health protection" fake metrics with honest, verifiable technical telemetry (active preset, filter strength, monitor count, session duration).
- Replaced single monolithic configuration with versioned schema v2 supporting backward-compatible migration from legacy v0/v1 formats.
- Replaced standard file writing with atomic file persistence (`.tmp` write + `sync_all` + atomic rename + `.bak` recovery).

---

### 🐛 Fixed
1. **PowerShell Syntax Compatibility**: Resolved chained statement failures in PowerShell 5.1 by replacing unsupported `&&` operators with robust `$LASTEXITCODE` checks.
2. **Phosphor Crate Import Conflict**: Fixed crate reference mismatch between `phosphor_data` and `egui-pop-phosphor` by standardizing on `egui_phosphor::variants::{regular as ph, fill as ph_fill}`.
3. **Badge Constructor Signatures**: Resolved compile failures where `BadgeTone` variants and constructor arguments were misaligned with `egui-elegance 0.21`.
4. **Button Icon Type Coercion**: Fixed character type mismatches by implementing `ph_char(glyph: &str) -> char` for `egui-elegance` button icons.
5. **Egui 0.37 API Deprecations**: Updated deprecated options calls (`reduce_motion` -> `animation_time`, `FontPriority::Low` -> `FontPriority::Lowest`, `Panel::show_inside` -> `show`).
6. **Floating-Point Type Ambiguity**: Resolved float literal inference errors during vector shield facet geometry calculation.
7. **Muda Event Handler Types**: Wrapped menu callback closures in `Arc::new` to satisfy `Send + Sync` trait bounds.
8. **TrayManager Signature Mismatch**: Corrected status update calls across `app.rs` to match exact tray manager parameters.
9. **Borrow Checker Collisions in Views**:
   - Resolved conflicting mutable and immutable borrows of `AppConfig` in `home_view.rs` and `app.rs`.
   - Resolved closure borrow collisions in `profiles_view.rs` Modal confirmation handlers.
10. **Over-Greedy Migration Parser**: Fixed configuration deserializer falsely detecting arbitrary profile JSON imports as legacy `AppConfig` objects.
11. **Worker Channel Queue Saturation**: Fixed slider stress test dropping commands by expanding channel capacity from 64 to 128 and introducing dedicated control channels.
12. **Clippy Lint Cleanliness**: Resolved all clippy warnings across tests and libraries, enforcing `-D warnings` compliance.
13. **Card Container Layout Clipping**: Replaced overflowing parameter cards in Presets and Displays views with responsive multi-column framed containers.
14. **Uninstaller Directory Locking**: Fixed uninstaller failing to delete its own directory by moving cleanup execution to an external detached batch process.

---

### 🛡️ Security & Privacy
- **Zero Telemetry**: No network sockets, HTTP clients, or analytics tracking.
- **Safe Import Limits**: Profile and preset JSON imports are capped at a strict 512 KB to prevent resource exhaustion and parser exploitation.
- **Per-User Isolation**: All configuration and program files reside exclusively within `%APPDATA%` and `%LOCALAPPDATA%`, requiring zero administrator (UAC) elevation.
- **Atomic File Integrity**: Configuration files are written to `.tmp` files and flushed to physical disk via `sync_all` before renaming, eliminating configuration corruption during unexpected power outages.

---

## [0.1.0] - 2026-11-20
- Initial proof-of-concept prototype.
- Basic Win32 gamma ramp setter with linear RGB multipliers.
- Single-window legacy UI with unstyled controls and hardcoded monitor names.

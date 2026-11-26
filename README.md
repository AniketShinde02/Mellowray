# Mellowray 🌿

> **Display Comfort for Windows — Comfortable colour. Clear control.**  
> *Crafted in 100% Pure Rust (`eframe 0.37` + `egui 0.37` + `windows-rs 0.58`). Zero Electron, zero Node.js, zero WebView2, zero background telemetry.*

[![Rust Edition 2021](https://img.shields.io/badge/Rust-2021_Edition-orange.svg)](https://www.rust-lang.org/)
[![Platform Windows](https://img.shields.io/badge/Platform-Windows_10%2F11_x64-blue.svg)](https://microsoft.com/windows)
[![License MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Tests Passing](https://img.shields.io/badge/Tests-19%2F19_Passing-brightgreen.svg)]()
[![Clippy Strict](https://img.shields.io/badge/Clippy-0_Warnings-brightgreen.svg)]()
[![Defender Scanned](https://img.shields.io/badge/Windows_Defender-Clean_0_Threats-brightgreen.svg)]()
[![Version](https://img.shields.io/badge/Version-v0.3.0-blue.svg)]()

---

## 📖 Table of Contents
- [Executive Overview](#-executive-overview)
- [Key Features](#-key-features)
- [Design System & Aesthetics](#-design-system--aesthetics)
- [Color Science & Safety Architecture](#-color-science--safety-architecture)
- [Multi-Monitor Hardware Detection](#-multi-monitor-hardware-detection)
- [Application Views & Capabilities](#-application-views--capabilities)
- [Quickstart & Installation](#-quickstart--installation)
- [Testing & Verification Guide](#-testing--verification-guide)
- [Keyboard Shortcuts & Hotkeys](#-keyboard-shortcuts--hotkeys)
- [CLI Reference](#-cli-reference)
- [Architecture & Concurrency](#-architecture--concurrency)
- [Building from Source](#-building-from-source)
- [Documentation Index](#-documentation-index)

---

## 🌟 Executive Overview

Mellowray (formerly PrismShield) is a lightweight Windows desktop application designed to eliminate digital eye fatigue without corrupting screen color balance. Unlike generic bluelight filters that inject an aggressive, muddy orange or yellow overlay across your screen, Mellowray operates directly on the Win32 display hardware gamma ramp (LUT). It uses non-linear Planckian blackbody color science to lower blue photon output while preserving clean whites, natural grays, and readable contrast.

Mellowray is built with **radical honesty**:
- ❌ **No fake telemetry**: No arbitrary "86% protection score" or fictitious medical claims.
- ❌ **No runtime bloat**: Zero web frameworks, zero embedded Chromium instances, zero Node/JavaScript dependencies.
- ❌ **No telemetry or network access**: Mellowray does not bind to sockets, collect personal data, or phone home.
- 🌿 **Kindle & Matte Paper Emulation**: Includes `Classic Paper` (Kindle e-ink mode, 4600K, positive Duv warm paper floor) and `Paper Comfort` (4800K, 18% highlight compression).
- 🛡️ **Zero-brick hardware guarantee**: Hardware baselines are captured prior to any modification and are restored automatically on exit, crash, panic, power transition, or via emergency global hotkey.

---

## ⚡ Key Features

| Capability | Technical Implementation | User Benefit |
| :--- | :--- | :--- |
| **Hardware Gamma LUT Math** | 256-point monotonic cubic curve calculation with `>= 0.35` readability floor. | Whites stay white; text remains crisp; no washed-out muddy yellow tint. |
| **Multi-Monitor Win32 CCD** | `QueryDisplayConfig` + `DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME`. | Discovers actual monitor names (e.g., `LG UltraGear 27"`, `DELL U2723QE`) and exact refresh rates. |
| **HDR / ACM Detection** | Queries `DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO`. | Detects Windows Auto Color Management & HDR; prevents writing corrupted ramps and displays an informative status banner. |
| **Smooth Ramp Transitions** | 300 ms asynchronous cubic interpolation on a dedicated background worker thread. | Seamless color temperature transitions without jarring visual stepping. |
| **Link & Independent Modes** | Per-monitor profile bindings or synchronized multi-monitor control. | Customize laptop display for reading while keeping external display color-accurate. |
| **Process-Aware Auto-Pause** | Win32 `GetForegroundWindow` polling with configurable app scope. | Automatically suspends color filters when opening Photoshop, Figma, Blender, or games. |
| **Atomic Store & Migration** | `.tmp` write + `sync_all` + atomic rename with automatic `.bak` recovery. | Power losses or disk interrupts will never corrupt your configuration or profiles. |
| **Standard Windows Installer** | Native Inno Setup 6 wizard (`Mellowray-Setup.exe`) with Start Menu, Desktop shortcuts, and Windows Apps & Features uninstaller. | Clean, familiar installation into `C:\Program Files\Mellowray` with zero flashing console windows. |

---

## 🎨 Design System & Aesthetics

Mellowray features two hand-crafted editorial visual themes inspired by modern minimalist industrial design, completely removing all generic "AI slop" patterns:

```
ObsidianForest (Dark Default)          BotanicalPaper (Warm Light)
┌─────────────────────────────────┐   ┌─────────────────────────────────┐
│ #0A0D0C Deep Obsidian Charcoal  │   │ #F5F2EB Warm Cream Editorial    │
│ #101614 Elevated Surface Card   │   │ #FFFFFF Crisp Paper Card        │
│ #1E2B25 Muted Forest Green      │   │ #E2DDD3 Soft Oat Border         │
│ #2DD48F Electric Sage Accent    │   │ #2D6A4F Rich Forest Green Accent│
│ #F2F5F3 High-Contrast White     │   │ #1C2420 Deep Forest Text        │
└─────────────────────────────────┘   └─────────────────────────────────┘
```

- **Emblem**: Procedural vector shield emblem drawn via `egui::Painter` with dynamic facet shading and gold star accents.
- **Typography**: Dual-registered typography stack featuring **Geist Sans** (clean, proportional geometric grotesk) and **Geist Mono** (tabular numeric data).
- **Iconography**: Complete native vector iconography powered by **Phosphor Icons** (regular & fill variants). Zero emoji dependencies.
- **Micro-Interactions**: Real-time 256-point interactive LUT plot with live crosshair cursor, channel toggles (RGB / Delta / Raw Table), and active tint preview bars.

---

## 🔬 Color Science & Safety Architecture

Mellowray computes 256-entry gamma Lookup Tables (LUTs) with strict mathematical bounds:

$$LUT[i] = \text{clamp}\left( \text{floor} + (\text{gain} - \text{floor}) \cdot \left(\frac{i}{255}\right)^\gamma \cdot 65535, \, 0, \, 65535 \right)$$

1. **Safety Floor**: R, G, and B channel gains are strictly clamped to a minimum factor of `0.35`. It is mathematically impossible for a preset or slider adjustment to turn the screen pitch black.
2. **Monotonicity**: The curve is strictly non-decreasing ($LUT[i] \ge LUT[i-1]$), preventing tone inversion, posterization, or contrast crush.
3. **1:1 Baseline Preservation**: When disabled (`Off` preset or master switch toggled off), the engine loads and restores the exact original hardware gamma ramp captured from the display driver on startup.

---

## 🖥️ Multi-Monitor Hardware Detection

Mellowray interfaces directly with the Windows Display Driver Model (WDDM):

1. **Win32 Connecting and Configuring Displays (CCD)**:
   - Queries `QueryDisplayConfig` using `QDC_ONLY_ACTIVE_PATHS`.
   - Resolves EDID friendly monitor names (`target_info.monitorFriendlyDeviceName`).
   - Resolves primary adapter flags, desktop coordinates, and physical pixel dimensions.
2. **Advanced Color & HDR / ACM Detection**:
   - Queries `DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO`.
   - Identifies active **High Dynamic Range (HDR)** or **Auto Color Management (ACM)** states.
   - *Technical Guardrail*: Windows disables legacy `SetDeviceGammaRamp` while ACM or HDR is engaged. Mellowray marks these displays with an amber `HdrOrAcmBlocked` badge and guides the user rather than silently writing broken tables.

---

## 📱 Application Views & Capabilities

Mellowray provides seven specialized views accessible via the collapsible navigation rail:

1. **Home / Dashboard**:
   - Master eye-care switch with live status badge.
   - Active preset banner with quick intensity slider.
   - Connected display list with per-monitor tint preview bars.
   - Interactive 256-point Gamma Curve plot (RGB curves, delta differences, raw values).
   - Quick adjustment drawer (Tint Hue, Filter Intensity, Gamma, Brightness, Contrast).
2. **Displays**:
   - Physical layout overview with desktop coordinate offsets.
   - Independent vs Linked monitor control toggles.
   - Per-monitor capability indicators (SDR, HDR, ACM, Refresh Rate, Resolution).
   - "Identify Displays" floating viewport overlay showing on-screen numbers.
3. **Presets**:
   - 7 scientifically calibrated presets:
     - **Off (Native)**: 1:1 hardware pass-through.
     - **BluelightShield (Neutral)**: Natural blue cut; whites remain crisp.
     - **BluelightShield Max**: Deep nocturnal session filter.
     - **Mint Relief**: Sage/mint green tint targeting ciliary muscle relaxation.
     - **Paper / E-Ink Matte**: Lifted black floor simulating paper texture.
     - **Cool Slate**: Calibrated neutral-cool tone for terminal & dark IDE focus.
     - **Warm Sunset**: Gentle amber spectrum for late-night melatonin preservation.
   - Custom preset builder with real-time curve auditioning.
4. **Profiles**:
   - Workspace-level profile switching (Default, Coding, Reading, Creative).
   - Safe JSON Import & Export with a strict 512 KB security cap and structure validation.
5. **Automation**:
   - Time-of-day scheduler with DST-aware local time evaluation.
   - Process-based auto-pause monitor (`Photoshop.exe`, `Figma.exe`, `Blender.exe`, etc.).
6. **Settings**:
   - Appearance mode selector: `ObsidianForest` (Dark) vs `BotanicalPaper` (Light).
   - Windows Startup integration (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`).
   - Window behavior: Minimize to System Tray vs Exit on close.
   - Global emergency hotkey re-binding.
7. **Diagnostics**:
   - Hardware adapter and display device tree inspector.
   - Live Win32 gamma ramp verification and raw hex values.
   - Session event log viewer with export capability.

---

## 🚀 Quickstart & Installation

### Option A: Windows Package Manager (`winget`)
Once published to `winget-pkgs`:
```powershell
winget install AniketShinde.Mellowray
```

### Option B: Windows Installer (x64 & ARM64)
Download the installer for your PC from [GitHub Releases](https://github.com/AniketShinde02/Mellowray/releases):
- **`Mellowray-Setup-x64.exe`** — Standard 64-bit Windows 10 / 11 (Intel & AMD PCs).
- **`Mellowray-Setup-arm64.exe`** — Native Windows 11 on ARM64 (Snapdragon X / Surface Pro X).
- Installs cleanly to `C:\Program Files\Mellowray\`.
- Includes License Agreement, Destination, Additional Tasks, Progress, and Finish pages.
- Creates Start Menu and optional Desktop shortcuts.
- Registers in Windows *Installed Apps* (Settings > Apps > Installed apps) with clean uninstallation.

### Option C: Portable Standalone Binary
Run `mellowray.exe` directly from a release build without installation.
*Stores configuration safely in `%APPDATA%\Mellowray\Mellowray\config\config.json` (and automatically migrates legacy PrismShield configs on first run).*

---

## 🧪 Testing & Verification Guide

### 1. Automated Test Suite (19/19 Passing)
Execute the complete unit and integration test suite:
```powershell
cargo test --all-targets
```
Tests cover:
- Monotonic gamma curve generation and clamp safety floors.
- Config serialization, v0/v1 migration, and corrupted backup recovery.
- Multi-monitor worker thread queue stress and drag-coalescing.
- Schedule DST-aware time evaluation and auto-pause scope triggers.

### 2. Color Science Verification Audit
Run the standalone color math verification tool:
```powershell
cargo run --example verify_color
```

### 3. Automated Screenshot QA Verification
Capture full high-resolution UI screenshots across both dark and light themes at various window sizes:
```powershell
cargo run --release -- --screenshot-dir target\qa_screens
```

---

## ⌨️ Keyboard Shortcuts & Hotkeys

| Hotkey | Action | Description |
| :--- | :--- | :--- |
| `Ctrl + Alt + Shift + R` | **Emergency Hardware Reset** | Immediately restores 1:1 hardware gamma ramps across all connected monitors. |
| `Ctrl + Alt + P` | **Master Toggle** | Toggles eye protection filter On / Off globally. |
| `Ctrl + Alt + PageUp` | **Increase Intensity** | Increments active filter strength by 5%. |
| `Ctrl + Alt + PageDown` | **Decrease Intensity** | Decrements active filter strength by 5%. |

---

## 💻 CLI Reference

```
Mellowray 0.3.0
Display Comfort for Windows — Multi-Monitor Color Control & Eye-Relief Utility

USAGE:
    mellowray.exe [OPTIONS]

OPTIONS:
    --minimized               Launch minimized directly to the system tray.
    --screenshot-dir <PATH>   Capture automated QA screenshots across themes/sizes and exit.
    -h, --help                Print help information.
    -V, --version             Print version information.
```

### Installer CLI (Inno Setup):
```powershell
# Silent installation
.\Mellowray-Setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART

# Custom installation directory
.\Mellowray-Setup.exe /DIR="D:\Tools\Mellowray"
```

---

## 🏗️ Architecture & Concurrency

```
┌─────────────────────────────────────────────────────────────┐
│                        Mellowray App                        │
│                     (Main GUI Thread)                       │
│                                                             │
│   eframe 0.37 Event Loop   ◄────   Single-Instance Mutex    │
│   Obsidian / Botanical UI           Named Pipe Wakeup       │
└──────────────┬──────────────────────────────▲───────────────┘
               │ (try_send / send_control)    │ (mpsc channel)
               ▼                              │
┌──────────────────────────────┐  ┌───────────┴───────────────┐
│     Worker Thread Queue      │  │     Lifecycle Watcher     │
│  (128-Bounded MPSC Channel)  │  │  - WM_DISPLAYCHANGE       │
│                              │  │  - WM_POWERBROADCAST      │
│  - 300ms Smooth Interpolation│  │  - Named Pipe Server      │
│  - Drag-Coalescing Logic     │  └───────────────────────────┘
│  - Keep-Alive Periodic Sync  │
└──────────────┬───────────────┘
               ▼
┌─────────────────────────────────────────────────────────────┐
│                 Win32 Display Hardware Subsystem             │
│                                                             │
│  - Win32 CCD (QueryDisplayConfig / EDID Friendly Names)     │
│  - Advanced Color (HDR & ACM Detection)                     │
│  - SetDeviceGammaRamp / GetDeviceGammaRamp (GDI)            │
│  - Panic Hook & SetConsoleCtrlHandler Baseline Restore      │
└─────────────────────────────────────────────────────────────┘
```

---

## 🔨 Building from Source

### Prerequisites
1. **Rust Toolchain**: `stable-x86_64-pc-windows-gnullvm` or `stable-x86_64-pc-windows-msvc`.
2. **C Linker / Clang**: If using the `gnullvm` toolchain, ensure LLVM-MinGW clang is in your `$env:PATH`.

### Automated Build Pipeline
Run the unified build and packaging script:
```powershell
.\scripts\build.ps1
```
This script automatically executes:
1. `cargo fmt --all -- --check`
2. `cargo test --all-targets`
3. `cargo clippy --all-targets -- -D warnings`
4. Release compilation of standalone `target\release\mellowray.exe`
5. Inno Setup 6 compilation of `dist\Mellowray-Setup.exe`

---

## 📚 Documentation Index

- [DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md): Complete UI design token specification, typography rules, and component states.
- [CHANGELOG.md](CHANGELOG.md): Full version history and release notes.
- [dist/README_INSTALL.txt](dist/README_INSTALL.txt): End-user installation guide.
- [dist/THIRD_PARTY_NOTICES.md](dist/THIRD_PARTY_NOTICES.md): Third-party font, icon, and open-source license attributions.
- [docs/WINGET_SUBMISSION.md](docs/WINGET_SUBMISSION.md): Windows Package Manager (`winget-pkgs`) submission manifests and guide.

---

*Mellowray is engineered with precision in pure Rust. No web frameworks. No compromises.*

# Mellowray winget-pkgs Submission Guide

Microsoft's Community Repository: https://github.com/microsoft/winget-pkgs

The official manifest files have been generated, pre-filled, and verified with `winget validate --manifest dist\winget`:
- `dist/winget/AniketShinde.Mellowray.yaml` (Version Manifest)
- `dist/winget/AniketShinde.Mellowray.installer.yaml` (Installer Manifest, SHA-256 + Inno Setup GUID)
- `dist/winget/AniketShinde.Mellowray.locale.en-US.yaml` (Metadata & Localization)

## Step 1: Upload Installers to GitHub Releases
Microsoft's automated validation bot downloads the binaries from public HTTPS URLs.
1. Create a release tag `v0.3.0` on `AniketShinde02/Mellowray`.
2. Upload both installers from `dist\`:
   - `Mellowray-Setup-x64.exe` (64-bit Intel/AMD Windows 10/11)
   - `Mellowray-Setup-arm64.exe` (native Windows 11 ARM64)
3. Ensure the direct download URLs match:
   - `https://github.com/AniketShinde02/Mellowray/releases/download/v0.3.0/Mellowray-Setup-x64.exe`
   - `https://github.com/AniketShinde02/Mellowray/releases/download/v0.3.0/Mellowray-Setup-arm64.exe`

## Step 2: Submit PR to microsoft/winget-pkgs
1. Fork https://github.com/microsoft/winget-pkgs on GitHub.
2. Create a new branch: `mellowray-0.3.0`.
3. Create the directory path:
   `manifests/a/AniketShinde/Mellowray/0.3.0/`
4. Copy the 3 YAML files into that folder:
   - `AniketShinde.Mellowray.yaml`
   - `AniketShinde.Mellowray.installer.yaml`
   - `AniketShinde.Mellowray.locale.en-US.yaml`
5. Open a Pull Request titled:
   `New package: AniketShinde.Mellowray version 0.3.0`

## Automated Approval Process
1. Microsoft's CI pipeline runs automated static analysis, virus scan, and sandbox installation tests.
2. Once the PR is merged (usually within 12-48 hours), anyone on Windows can install Mellowray via:
   ```cmd
   winget install AniketShinde.Mellowray
   ```
3. Microsoft's indexing immediately grants SmartScreen reputation across all Windows machines.

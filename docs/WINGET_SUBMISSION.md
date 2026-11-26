# Mellowray winget-pkgs Submission Guide

Microsoft's Community Repository: https://github.com/microsoft/winget-pkgs

The official manifest files have been generated, pre-filled, and verified with `winget validate --manifest dist\winget`:
- `dist/winget/AniketShinde.Mellowray.yaml` (Version Manifest)
- `dist/winget/AniketShinde.Mellowray.installer.yaml` (Installer Manifest, SHA-256 + Inno Setup GUID)
- `dist/winget/AniketShinde.Mellowray.locale.en-US.yaml` (Metadata & Localization)

## Step 1: Upload Mellowray-Setup.exe to GitHub Releases
Microsoft's automated validation bot downloads the binary from a public HTTPS URL.
1. Create a release tag `v0.3.0` on your repository.
2. Upload `dist\Mellowray-Setup.exe`.
3. Ensure the direct download URL matches:
   `https://github.com/<your-username>/mellowray/releases/download/v0.3.0/Mellowray-Setup.exe`
   *(If your GitHub username/org is different, update `InstallerUrl` in `AniketShinde.Mellowray.installer.yaml`)*.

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

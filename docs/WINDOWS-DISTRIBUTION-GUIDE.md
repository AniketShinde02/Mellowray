# Mellowray — Windows Distribution & Verified Publisher Guide

> This guide covers every option to distribute Mellowray on Windows — from getting rid of the SmartScreen "Windows protected your PC" warning to publishing on the Microsoft Store. No fluff, just the actual options with real costs (₹) and steps.

---

## 🔴 Why Mellowray Shows "Windows Protected Your PC" Right Now

This warning is **Windows Defender SmartScreen** in action. It is not a virus warning — it means the `.exe` installer is **unsigned** or **hasn't yet built enough reputation**.

SmartScreen checks two things:
1. **Code Signing Certificate** — Is this `.exe` signed by a known publisher?
2. **Download Reputation** — Has this file been downloaded enough times without being reported as malware?

Currently Mellowray's installer is **self-signed** (via your local dev cert), which means:
- Users see the red "Windows protected your PC" screen
- They have to click "More info → Run Anyway" to install
- This kills trust and conversion rate

---

## 📊 Option Comparison Table

| Option | Cost (₹/year) | SmartScreen Warning | Store Listed | Setup Time |
|---|---|---|---|---|
| **Microsoft Store (MSIX)** | ₹0 | ✅ Zero warnings from Day 1 | ✅ Yes | 1–2 weeks |
| **OV Code Signing Cert** | ₹6,600–₹26,000 | ⚠️ Warning until ~200+ downloads | ❌ No | 3–7 days |
| **EV Code Signing Cert** | ₹35,000+ | ⚠️ Same as OV now (EV is dead) | ❌ No | 1–2 weeks |
| **Azure Trusted Signing** | ₹1,000/month | ⚠️ Same reputation buildup | ❌ No | ❌ Not available in India yet |
| **SignPath Foundation (OSS)** | ₹0 (Free) | ⚠️ Warning until reputation builds | ❌ No | 2–4 weeks (approval) |
| **Winget only (current)** | ₹0 | 🔴 Still shows warning | ⚠️ CLI only | PR Pending |

---

## ✅ Option 1: Microsoft Store (MSIX) — **Best Option, ₹0**

### Why This is the Best Path
- Microsoft **re-signs your app** with their own trusted certificate upon approval
- **Zero SmartScreen warnings** from the very first install
- Users see a professional Store listing with ratings, reviews, screenshots
- Auto-updates via Store
- Developer account is now **completely free** (Microsoft removed the ₹1,600 / $19 fee)

### Step 1: Create a Partner Center Account (Free)

1. Go to: **https://partner.microsoft.com/en-us/dashboard**
2. Sign in with any Microsoft account (Outlook/Hotmail/etc.)
3. Click **"Add a new program" → "Windows & Xbox"**
4. Developer Account Cost: **$0** (Free — Microsoft waived the fee)
5. Individual account: Needs Aadhaar/Passport + selfie verification (via Microsoft's partner Jumio)
6. No company registration required for individual accounts

### Step 2: Convert Mellowray to MSIX Package

The Microsoft Store requires apps to be packaged as **MSIX**, not a plain `.exe` installer.

**Method A — MSIX Packaging Tool (GUI, Easiest)**:
```powershell
# Install the MSIX Packaging Tool
winget install Microsoft.MSIXPackagingTool
```
1. Open "MSIX Packaging Tool" from Start Menu
2. Choose **"Create package from existing installer"**
3. Point it to `dist\Mellowray-Setup-x64.exe`
4. Walk through the wizard — it installs your app and captures all file/registry changes into an MSIX
5. Output: `Mellowray_0.3.1_x64.msix`

> **Note**: For Store submission, Microsoft signs the MSIX themselves — you do NOT need to buy any code signing certificate for the Store path.

### Step 3: Submit the App to Partner Center

1. In Partner Center → **"Apps and games" → "New product" → "MSIX or PWA app"**
2. Fill in:
   - **App name**: Mellowray
   - **Category**: Utilities & Tools → System Utilities
   - **Age rating**: Everyone (IARC)
   - **Pricing**: Free
3. Upload:
   - Screenshots (min 1280×720 PNG) — at least 3
   - App icon (300×300 PNG)
   - Short description (max 200 chars)
   - Full description
4. Upload `Mellowray_0.3.1_x64.msix`
5. Submit for certification

**Review time**: Usually 3–7 business days. First-time apps can take up to 2 weeks.

Once approved:
- Users find Mellowray in Windows Store search
- **Zero SmartScreen, zero warnings, zero cost**
- `winget install AniketShinde.Mellowray` also works (Store + Winget share the same listing once linked)

---

## 💳 Option 2: OV Code Signing Certificate (Standalone `.exe`)

If you want to distribute Mellowray as a **direct download from your website** with your name showing as "Aniket Shinde" instead of "Unknown Publisher":

### What is OV Code Signing?
An Organization Validation (OV) certificate verifies you as a real entity. Certificate Authorities (CAs) issue them after checking your PAN/Aadhaar or business registration.

### Cost (Yearly Subscription) — India Options

| Provider | Price/year (USD) | ₹ approx | India Individual? | Notes |
|---|---|---|---|---|
| **SSL.com** | ~$79/year | ~₹6,600 | ✅ Yes | Cheapest for Indian individuals |
| **Certum** (via ssl.com) | ~$79/year | ~₹6,600 | ✅ Yes | Also accepts Indian individuals |
| **Sectigo** | ~$179/year | ~₹15,000 | ✅ Yes | Most widely used |
| **DigiCert** | ~$499/year | ~₹42,000 | ✅ Yes | Enterprise grade, overkill |

> **EV (Extended Validation) certificates are dead for SmartScreen purposes.**
> Since 2023, Microsoft removed the EV SmartScreen bypass. EV certs build reputation at the **same rate** as OV certs. Don't waste ₹35,000+ on EV.

### How to Buy (SSL.com Individual India)

1. Go to **https://www.ssl.com/certificates/code-signing/**
2. Select "OV Code Signing Certificate"
3. During validation, they'll ask for one of:
   - PAN Card + Aadhaar (for individuals)
   - GST Certificate / MSME Udyam (for businesses)
4. Verification takes 1–5 business days
5. Certificate is delivered as a `.pfx` file on a USB token or as a file

### How to Sign the Mellowray Installer

After buying, add signing to `scripts\build.ps1`:
```powershell
# Using signtool.exe (comes with Windows SDK)
signtool sign /f "certs\mellowray-signing.pfx" /p "password" /tr "http://timestamp.digicert.com" /td SHA256 /fd SHA256 "dist\Mellowray-Setup-x64.exe"
```

Or via PowerShell (already in build.ps1 — just needs a commercial cert):
```powershell
$cert = Get-PfxCertificate -FilePath ".\certs\mellowray-signing.pfx"
Set-AuthenticodeSignature -FilePath "dist\Mellowray-Setup-x64.exe" -Certificate $cert -TimestampServer "http://timestamp.digicert.com"
```

### SmartScreen Reputation Timeline After Buying OV Cert

| Downloads | SmartScreen Behavior |
|---|---|
| 0–50 installs | ⚠️ "Windows protected your PC" — but shows **Aniket Shinde** as publisher |
| 50–200 installs | ⚠️ Warning may appear for some users |
| 200+ clean installs | ✅ Warning disappears automatically |
| Future versions (same cert) | ✅ Inherit reputation immediately |

**SmartScreen reputation is tied to the cert, not the specific file hash.** Once your cert has reputation, every new Mellowray version signed with that cert will be warning-free.

---

## 🆓 Option 3: SignPath Foundation (Free OV for Open-Source)

If Mellowray's source code is public on GitHub, you may qualify for **free OV code signing**.

- **Cost**: ₹0
- **Who qualifies**: Open-source projects with a public GitHub repo under a recognized OSS license
- **Apply at**: https://signpath.org/foundation/

### What They Provide
- Free OV-level code signing for your `.exe` / `.msi` installers
- Signing done in their secure HSM infrastructure
- GitHub Actions integration — every release gets signed automatically

### Approval Process
1. Apply via their website with your GitHub repo link
2. They review if the project qualifies as genuine open-source
3. Approval typically takes 2–4 weeks
4. Once approved, add their signing step to your GitHub Actions CI pipeline

**SmartScreen reputation still needs to build** through downloads (same ~200 download threshold), but at ₹0 this is the best path if you're patient and don't want to publish on the Store.

---

## 🔑 Option 4: Azure Trusted Signing (Not Available in India Yet)

Microsoft's own cloud code-signing service:
- **Cost**: $9.99/month (~₹840/month)
- **Status**: ❌ **Not yet available for Indian individuals or companies**
- Currently restricted to US, Canada, EU, UK, Australia, Japan, South Korea, Singapore

Watch https://aka.ms/trustedsigning for India expansion. When available, this will be the cheapest paid option for Indian developers.

---

## 🔄 Winget PR Status — What's Blocking It

Your Microsoft Winget PR [#491056](https://github.com/microsoft/winget-pkgs/pull/491056) is **still open**:

| Check | Status | Reason |
|---|---|---|
| CLA Sign | ✅ Done | `@microsoft-github-policy-service agree` done |
| Azure Pipeline | ✅ Passed | Build validation passed |
| URL Validation | ❌ Failed | `v0.3.1` GitHub Release not yet published |
| Executable Validation | ❌ Blocked | Waiting on URLs to be live |

**Single blocker**: Publish the `v0.3.1` release on GitHub with both `.exe` files attached as assets.

→ Go to: **https://github.com/AniketShinde02/Mellowray/releases/new**
- Tag: `v0.3.1`
- Attach: `dist\Mellowray-Setup-x64.exe` and `dist\Mellowray-Setup-arm64.exe`

Once done, `@wingetbot run` will re-trigger, URLs will return 200 OK, and the PR will auto-merge.

---

## 🗺️ Recommended Roadmap

```
RIGHT NOW (₹0, Today)
├── Publish v0.3.1 GitHub Release with both .exe files
│    → Winget PR auto-merges → `winget install AniketShinde.Mellowray` works worldwide
│
THIS WEEK (₹0, 1–2 weeks)
├── Create Microsoft Partner Center account (free, needs ID verification)
├── Package Mellowray as MSIX using MSIX Packaging Tool
└── Submit to Microsoft Store for certification
     → Zero SmartScreen from Day 1 for ALL users
     → Professional Store listing with screenshots, ratings, reviews
│
PARALLEL (₹0, 2–4 weeks)
└── Apply to SignPath Foundation for free open-source code signing
     → Signed .exe for direct website downloads
     → Builds SmartScreen reputation over time
│
OPTIONAL LATER (₹6,600+/year)
└── Buy OV Code Signing Certificate (SSL.com ~$79/year)
     → For direct website distribution with "Aniket Shinde" verified publisher name
     → If SignPath gets delayed or denied
```

---

## 📌 Quick Reference Links

| Resource | Link |
|---|---|
| Microsoft Partner Center | https://partner.microsoft.com/dashboard |
| MSIX Packaging Tool | `winget install Microsoft.MSIXPackagingTool` |
| MSIX Packaging Documentation | https://docs.microsoft.com/en-us/windows/msix/ |
| SSL.com OV Cert (India) | https://www.ssl.com/certificates/code-signing/ |
| SignPath Foundation (Free OSS) | https://signpath.org/foundation/ |
| Azure Trusted Signing | https://aka.ms/trustedsigning |
| Mellowray Winget PR | https://github.com/microsoft/winget-pkgs/pull/491056 |
| Publish v0.3.1 Release | https://github.com/AniketShinde02/Mellowray/releases/new |

---

*Last updated: 2026-11-28 | Mellowray v0.3.1*

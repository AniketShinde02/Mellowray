$ErrorActionPreference = "Stop"

$clangDir = "C:\Users\JinWoo\AppData\Local\Microsoft\WinGet\Packages\MartinStorsjo.LLVM-MinGW.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\llvm-mingw-20261117-ucrt-x86_64\bin"
if (Test-Path $clangDir) {
    $env:PATH = "$clangDir;$env:PATH"
}

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Host "==> [1/6] Running formatting, tests, and clippy checks..." -ForegroundColor Cyan
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { throw "cargo fmt failed" }

cargo test --all-targets
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

cargo clippy --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) { throw "cargo clippy failed" }

Write-Host "==> [2/6] Building x64 release binary (target\release\mellowray.exe)..." -ForegroundColor Cyan
cargo build --release --bin mellowray
if ($LASTEXITCODE -ne 0) { throw "x64 release build failed" }

Write-Host "==> [3/6] Building ARM64 release binary (target\aarch64-pc-windows-gnullvm\release\mellowray.exe)..." -ForegroundColor Cyan
cargo build --release --bin mellowray --target aarch64-pc-windows-gnullvm
if ($LASTEXITCODE -ne 0) { throw "arm64 release build failed" }

$distDir = Join-Path $root "dist"
New-Item -ItemType Directory -Path $distDir -Force | Out-Null

Write-Host "==> [4/6] Locating Inno Setup compiler (ISCC.exe)..." -ForegroundColor Cyan
$isccCandidates = @(
    "C:\Users\JinWoo\AppData\Local\Programs\Inno Setup 6\ISCC.exe",
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe"
)
$iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
    $cmd = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
    if ($cmd) { $iscc = $cmd.Source }
}
if (-not $iscc) {
    throw "Inno Setup compiler (ISCC.exe) not found!"
}
Write-Host "Using ISCC: $iscc" -ForegroundColor Gray

Write-Host "==> [5/6] Compiling Inno Setup wizards (x64 & arm64)..." -ForegroundColor Cyan
& $iscc /DTargetArch=x64 "$root\installer\mellowray.iss"
if ($LASTEXITCODE -ne 0) { throw "Inno Setup x64 compilation failed" }

& $iscc /DTargetArch=arm64 "$root\installer\mellowray.iss"
if ($LASTEXITCODE -ne 0) { throw "Inno Setup arm64 compilation failed" }

# Sign if local developer cert exists
$cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert -ErrorAction SilentlyContinue | Where-Object { $_.Subject -like "*Aniket Shinde*" } | Select-Object -First 1
if ($cert) {
    Write-Host "Signing installers with certificate: $($cert.Thumbprint)" -ForegroundColor Gray
    Set-AuthenticodeSignature -FilePath (Join-Path $distDir "Mellowray-Setup-x64.exe") -Certificate $cert -HashAlgorithm SHA256 | Out-Null
    Set-AuthenticodeSignature -FilePath (Join-Path $distDir "Mellowray-Setup-arm64.exe") -Certificate $cert -HashAlgorithm SHA256 | Out-Null
}

Write-Host "==> [6/6] Verifying dist/ outputs & SHA-256..." -ForegroundColor Cyan
Get-ChildItem $distDir -Filter "Mellowray-Setup-*.exe" | ForEach-Object {
    $h = (Get-FileHash $_.FullName -Algorithm SHA256).Hash
    Write-Host "$($_.Name) | $($_.Length) bytes | SHA-256: $h" -ForegroundColor Yellow
}
Write-Host "==> Multi-architecture release build complete." -ForegroundColor Green

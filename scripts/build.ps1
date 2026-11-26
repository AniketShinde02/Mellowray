$ErrorActionPreference = "Stop"

$clangDir = "C:\Users\JinWoo\AppData\Local\Microsoft\WinGet\Packages\MartinStorsjo.LLVM-MinGW.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\llvm-mingw-20261117-ucrt-x86_64\bin"
if (Test-Path $clangDir) {
    $env:PATH = "$clangDir;$env:PATH"
}

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Host "==> [1/5] Running formatting, tests, and clippy checks..." -ForegroundColor Cyan
cargo fmt --all -- --check
if ($LASTEXITCODE -ne 0) { throw "cargo fmt failed" }

cargo test --all-targets
if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

cargo clippy --all-targets -- -D warnings
if ($LASTEXITCODE -ne 0) { throw "cargo clippy failed" }

Write-Host "==> [2/5] Building standalone release binary (target\release\mellowray.exe)..." -ForegroundColor Cyan
cargo build --release --bin mellowray
if ($LASTEXITCODE -ne 0) { throw "release build failed" }

$distDir = Join-Path $root "dist"
New-Item -ItemType Directory -Path $distDir -Force | Out-Null
Get-ChildItem -Path $distDir -Filter "*old*.exe" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
Get-ChildItem -Path $distDir -Filter "*New*.exe" -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue

Write-Host "==> [3/5] Locating Inno Setup compiler (ISCC.exe)..." -ForegroundColor Cyan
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

Write-Host "==> [4/5] Compiling Inno Setup wizard (dist\Mellowray-Setup.exe)..." -ForegroundColor Cyan
& $iscc "$root\installer\mellowray.iss"
if ($LASTEXITCODE -ne 0) { throw "Inno Setup compilation failed" }

Write-Host "==> [5/5] Verifying single-EXE dist/ invariant & SHA-256..." -ForegroundColor Cyan
$setupExe = Join-Path $distDir "Mellowray-Setup.exe"
if (-not (Test-Path $setupExe)) {
    throw "dist/Mellowray-Setup.exe not found!"
}

$hash = (Get-FileHash $setupExe -Algorithm SHA256).Hash
Get-ChildItem $distDir | Select-Object Name, Length, LastWriteTime | Format-Table -AutoSize
Write-Host "SHA-256: $hash" -ForegroundColor Yellow
Write-Host "==> Release build complete." -ForegroundColor Green

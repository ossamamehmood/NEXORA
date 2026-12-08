# Builds and tests NEXORA locally on Windows.
# Requires: Node 22+, Rust stable (MSVC toolchain), WebView2.
param([switch]$SkipTests)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Host '[1/3] Installing and building the interface' -ForegroundColor Cyan
npm ci
npm run build
if (-not $SkipTests) { npm test }

if (-not $SkipTests) {
  Write-Host '[2/3] Lint and tests (Rust)' -ForegroundColor Cyan
  Push-Location src-tauri
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo test --workspace --locked
  Pop-Location
}

Write-Host '[3/3] Building installers' -ForegroundColor Cyan
npm run tauri build
Write-Host 'Done. Installers are in src-tauri\target\release\bundle' -ForegroundColor Green

# ==============================================================================
# ABYSSAL-MC // One-Click Build & Launch Script (Windows PowerShell)
# ==============================================================================
$ErrorActionPreference = "Stop"

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  ABYSSAL-MC // Hyper-Optimized Rust WGPU Voxel Client    " -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

# Ensure .cargo\bin and portable .mingw64\mingw64\bin are on PATH
$cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
$mingwBin = Join-Path $PSScriptRoot ".mingw64\mingw64\bin"

if (Test-Path $mingwBin) {
    $env:PATH = "$mingwBin;$env:PATH"
}
if (Test-Path $cargoBin) {
    $env:PATH = "$cargoBin;$env:PATH"
}

Write-Host "[*] Compilando y ejecutando ABYSSAL-MC (--release, fat-LTO)..." -ForegroundColor Green
cargo run --release

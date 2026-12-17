# SPDX-License-Identifier: GPL-3.0-or-later
# Build the Bolt-On BBC-mods plugin DLL with PowerShell.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-mod.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-mod.ps1 -OutDir C:\temp\out
#
# It runs cargo on native\bolt-on-mod and copies BoltOn.dll, the default
# bolt-on-keys.ini and config-attachment-models.toml into the output folder
# (default: dist). BBC-mods loads
# BoltOn.dll from <Larp>\bin\mods (or <Larp>\mods). Needs the Rust toolchain
# (cargo); no bash, Node or Python is needed.

param(
    [Parameter(Position = 0)]
    [string]$OutDir,
    [switch]$DebugBuild
)

$ErrorActionPreference = "Stop"

try {
    $root = Split-Path -Parent $PSScriptRoot
    $manifest = Join-Path $root "native\bolt-on-mod\Cargo.toml"
    if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
        throw "missing $manifest"
    }
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    if (-not $cargo) {
        throw "cargo was not found. Install Rust (https://rustup.rs) or add cargo to PATH."
    }

    if (-not $OutDir) {
        $OutDir = Join-Path $root "dist"
    } elseif (-not [System.IO.Path]::IsPathRooted($OutDir)) {
        $OutDir = Join-Path (Get-Location).ProviderPath $OutDir
    }
    $OutDir = [System.IO.Path]::GetFullPath($OutDir)

    $profile = "release"
    $cargoArgs = @("build", "--manifest-path", $manifest, "--release")
    if ($DebugBuild) {
        $profile = "debug"
        $cargoArgs = @("build", "--manifest-path", $manifest)
    }

    $oldPreference = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    Push-Location -LiteralPath $root
    try {
        $cargoOutput = & cargo @cargoArgs 2>&1 | ForEach-Object { "$_" }
        $cargoCode = $LASTEXITCODE
    } finally {
        Pop-Location
    }
    $ErrorActionPreference = $oldPreference
    foreach ($line in $cargoOutput) {
        Write-Output $line
    }
    if ($cargoCode -ne 0) {
        $tail = ($cargoOutput | Select-Object -Last 12) -join " | "
        throw "cargo build failed with exit code $cargoCode : $tail"
    }

    $targetDir = $env:CARGO_TARGET_DIR
    if ($targetDir) {
        if (-not [System.IO.Path]::IsPathRooted($targetDir)) {
            $targetDir = [System.IO.Path]::GetFullPath((Join-Path $root $targetDir))
        }
    } else {
        $targetDir = Join-Path $root "native\bolt-on-mod\target"
    }
    $built = Join-Path $targetDir "$profile\bolt_on_mod.dll"
    if (-not (Test-Path -LiteralPath $built -PathType Leaf)) {
        throw "cargo finished but $built was not found"
    }

    if (-not (Test-Path -LiteralPath $OutDir)) {
        New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
    }
    $dllOut = Join-Path $OutDir "BoltOn.dll"
    Copy-Item -LiteralPath $built -Destination $dllOut -Force

    $keysSource = Join-Path $root "bolt-on-keys.ini"
    $keysOut = Join-Path $OutDir "bolt-on-keys.ini"
    if (-not (Test-Path -LiteralPath $keysSource -PathType Leaf)) {
        throw "keybind file not found: $keysSource"
    }
    if ($keysOut -ne $keysSource) {
        Copy-Item -LiteralPath $keysSource -Destination $keysOut -Force
    }
    if (-not (Test-Path -LiteralPath $keysOut -PathType Leaf)) {
        throw "keybind file was not written: $keysOut"
    }

    $modelsSource = Join-Path $root "config-attachment-models.toml"
    $modelsOut = Join-Path $OutDir "config-attachment-models.toml"
    if (-not (Test-Path -LiteralPath $modelsSource -PathType Leaf)) {
        throw "attachment model table not found: $modelsSource"
    }
    if ($modelsOut -ne $modelsSource) {
        Copy-Item -LiteralPath $modelsSource -Destination $modelsOut -Force
    }
    if (-not (Test-Path -LiteralPath $modelsOut -PathType Leaf)) {
        throw "attachment model table was not written: $modelsOut"
    }

    Write-Output "built $dllOut"
    Write-Output "built $keysOut"
    Write-Output "built $modelsOut"
} catch {
    $message = "build-mod.ps1: " + $_.Exception.Message
    [Console]::Error.WriteLine($message)
    $flat = $message -replace "\r?\n", " | "
    Write-Output ("::error::" + $flat)
    exit 1
}

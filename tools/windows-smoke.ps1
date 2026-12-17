# SPDX-License-Identifier: GPL-3.0-or-later
# Build and run the Windows end-to-end smoke test for the real BoltOn.dll.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\windows-smoke.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\windows-smoke.ps1 -OutDir dist-mod
#
# This builds BoltOn.dll and the stub host, loads the DLL with LoadLibraryW in
# a temp folder, drives the runtime through reload, editor, all 58 parts, F5
# self-check and F7 box dump against the fake engine, then calls shutdown and
# FreeLibrary. It does not start LarpCity and does not touch a game file.
# Logs are copied to <OutDir>\smoke-logs so CI can upload them on failure.

param(
    [string]$OutDir,
    [switch]$KeepTemp
)

$ErrorActionPreference = "Stop"

function Resolve-FullPath([string]$Path) {
    if (-not [System.IO.Path]::IsPathRooted($Path)) {
        $Path = Join-Path (Get-Location).ProviderPath $Path
    }
    return [System.IO.Path]::GetFullPath($Path)
}

$tempRoot = $null
try {
    $root = Split-Path -Parent $PSScriptRoot
    if (-not $OutDir) {
        $OutDir = Join-Path $root "dist-mod"
    }
    $OutDir = Resolve-FullPath $OutDir

    $buildScript = Join-Path $PSScriptRoot "build-mod.ps1"
    & powershell -NoProfile -ExecutionPolicy Bypass -File $buildScript -OutDir $OutDir
    if ($LASTEXITCODE -ne 0) {
        throw "build-mod.ps1 failed with exit code $LASTEXITCODE"
    }
    $dll = Join-Path $OutDir "BoltOn.dll"
    if (-not (Test-Path -LiteralPath $dll -PathType Leaf)) {
        throw "DLL was not written: $dll"
    }

    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    if (-not $cargo) {
        throw "cargo was not found. Install Rust first."
    }
    $stubManifest = Join-Path $root "native\windows-smoke\Cargo.toml"
    $oldPreference = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $cargoOutput = & cargo build --manifest-path $stubManifest --release 2>&1 | ForEach-Object { "$_" }
    $cargoCode = $LASTEXITCODE
    $ErrorActionPreference = $oldPreference
    foreach ($line in $cargoOutput) {
        Write-Output $line
    }
    if ($cargoCode -ne 0) {
        throw "cargo build for windows-smoke failed with exit code $cargoCode"
    }

    $stubTarget = $env:CARGO_TARGET_DIR
    if ($stubTarget) {
        if (-not [System.IO.Path]::IsPathRooted($stubTarget)) {
            $stubTarget = Join-Path $root $stubTarget
        }
    } else {
        $stubTarget = Join-Path $root "native\windows-smoke\target"
    }
    $stubExe = Join-Path $stubTarget "release\windows-smoke.exe"
    if (-not (Test-Path -LiteralPath $stubExe -PathType Leaf)) {
        throw "stub host was not built: $stubExe"
    }

    $stamp = [Guid]::NewGuid().ToString("N")
    $tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-windows-smoke-" + $stamp)
    $assetRoot = Join-Path $tempRoot "mods\BoltOn"
    $logsDir = Join-Path $tempRoot "logs"
    New-Item -ItemType Directory -Path (Join-Path $assetRoot "assets\sounds\base") -Force | Out-Null
    New-Item -ItemType Directory -Path $logsDir -Force | Out-Null

    foreach ($name in @("config.toml", "config-attachment-models.toml", "bolt-on-keys.ini", "settings.ini")) {
        Copy-Item -LiteralPath (Join-Path $root $name) -Destination (Join-Path $assetRoot $name) -Force
    }
    foreach ($name in @("shot.wav", "reload.wav")) {
        Copy-Item -LiteralPath (Join-Path $root ("assets\sounds\base\" + $name)) -Destination (Join-Path $assetRoot ("assets\sounds\base\" + $name)) -Force
    }
    New-Item -ItemType Directory -Path (Join-Path $assetRoot "assets\attachment_sounds") -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $root "sound-clips\attachment_sounds\Duke 556_suppressor.wav") -Destination (Join-Path $assetRoot "assets\attachment_sounds\Duke 556_suppressor.wav") -Force

    $logPath = Join-Path $logsDir "bolt-on.log"
    $artifactDir = Join-Path $OutDir "smoke-logs"
    if (Test-Path -LiteralPath $artifactDir) {
        Remove-Item -LiteralPath $artifactDir -Recurse -Force
    }
    New-Item -ItemType Directory -Path $artifactDir -Force | Out-Null

    $oldPreference = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $smokeOutput = & $stubExe --dll $dll --root $assetRoot --log $logPath 2>&1 | ForEach-Object { "$_" }
    $smokeCode = $LASTEXITCODE
    $ErrorActionPreference = $oldPreference
    foreach ($line in $smokeOutput) {
        Write-Output $line
    }

    foreach ($file in @("bolt-on.log", "bolt-on-selfcheck.log", "bolt-on-model-boxes.json", "bolt-on-model-boxes.txt")) {
        $source = Join-Path $logsDir $file
        if (Test-Path -LiteralPath $source -PathType Leaf) {
            Copy-Item -LiteralPath $source -Destination (Join-Path $artifactDir $file) -Force
        }
    }

    if ($smokeCode -ne 0) {
        $tail = ($smokeOutput | Select-Object -Last 8) -join " | "
        throw "stub host failed with exit code $smokeCode : $tail"
    }
    Write-Output ("windows smoke ok; logs copied to " + $artifactDir)

    $installTest = Join-Path $PSScriptRoot "test-install.ps1"
    & powershell -NoProfile -ExecutionPolicy Bypass -File $installTest -Dll $dll
    if ($LASTEXITCODE -ne 0) {
        throw "test-install.ps1 failed with exit code $LASTEXITCODE"
    }
} catch {
    $message = "windows-smoke.ps1: " + $_.Exception.Message
    [Console]::Error.WriteLine($message)
    $flat = $message -replace "\r?\n", " | "
    Write-Output ("::error::" + $flat)
    exit 1
} finally {
    if ($tempRoot -and -not $KeepTemp -and (Test-Path -LiteralPath $tempRoot)) {
        Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}

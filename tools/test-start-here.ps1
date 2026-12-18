# SPDX-License-Identifier: GPL-3.0-or-later
# Tests for tools\START-HERE.ps1 and tools\doctor.ps1.
# Run on Windows:
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-start-here.ps1
#
# Checks:
#   - START-HERE stops with a plain error and FIX when the install root is missing;
#   - START-HERE stops with a plain error and FIX when Rust or Node is missing;
#   - doctor stops with FAIL and FIX when the install root is missing;
#   - a full first run builds, installs, verifies, keeps game files untouched,
#     and doctor reports a clean install (skipped with -SkipGoodRun);
#   - doctor shows attach: error lines and a FIX from bolt-on.log.

param(
    [switch]$SkipGoodRun
)

$ErrorActionPreference = "Stop"
$script:Failures = 0
$script:Passed = 0

function Check([string]$Name, [bool]$Ok, [string]$Detail) {
    if ($Ok) {
        $script:Passed += 1
        Write-Output ("ok   " + $Name + $(if ($Detail) { " (" + $Detail + ")" } else { "" }))
    } else {
        $script:Failures += 1
        Write-Output ("FAIL " + $Name + $(if ($Detail) { " (" + $Detail + ")" } else { "" }))
    }
}

function Invoke-TestScript([string]$ScriptPath, [string[]]$Arguments, [string]$PathOverride) {
    $oldPath = $env:PATH
    $oldPreference = $ErrorActionPreference
    try {
        if ($PathOverride) {
            $env:PATH = $PathOverride
        }
        $ErrorActionPreference = "Continue"
        $lines = @()
        & $script:PowerShellExe -NoProfile -ExecutionPolicy Bypass -File $ScriptPath @Arguments 2>&1 | ForEach-Object {
            $lines += "$_"
        }
        $code = $LASTEXITCODE
        return @{ Code = $code; Text = ($lines -join "`n") }
    } finally {
        $ErrorActionPreference = $oldPreference
        $env:PATH = $oldPath
    }
}

function Get-Sha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}

$script:PowerShellExe = (Get-Process -Id $PID).Path
if (-not $script:PowerShellExe) {
    $script:PowerShellExe = "powershell.exe"
}

$tools = $PSScriptRoot
$startHere = Join-Path $tools "START-HERE.ps1"
$doctor = Join-Path $tools "doctor.ps1"
$tempItems = New-Object System.Collections.ArrayList

try {
    $stamp = [guid]::NewGuid().ToString("N")
    $missingRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-missing-root-" + $stamp)
    $fakeRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-fake-root-" + $stamp)
    $fakeBin = Join-Path $fakeRoot "bin"
    New-Item -ItemType Directory -Path $fakeBin -Force | Out-Null
    [void]$tempItems.Add($fakeRoot)

    $systemPath = "/nonexistent"
    if ($env:SystemRoot) {
        $systemPath = Join-Path $env:SystemRoot "System32"
    }

    $releaseMissingDll = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-release-missing-dll-" + $stamp)
    New-Item -ItemType Directory -Path (Join-Path $releaseMissingDll "tools") -Force | Out-Null
    Copy-Item -LiteralPath $startHere -Destination (Join-Path $releaseMissingDll "tools\START-HERE.ps1") -Force
    [void]$tempItems.Add($releaseMissingDll)
    $result = Invoke-TestScript (Join-Path $releaseMissingDll "tools\START-HERE.ps1") @("-Root", $fakeRoot) $systemPath
    Check "START-HERE reports an incomplete release package before the Rust check" (
        $result.Code -ne 0 -and
        $result.Text -match "START-HERE: error: release package is incomplete: missing bin\\mods\\BoltOn\.dll" -and
        $result.Text -notmatch "Rust \(cargo\)"
    ) ("exit " + $result.Code)

    $releaseMissingSettings = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-release-missing-settings-" + $stamp)
    New-Item -ItemType Directory -Path (Join-Path $releaseMissingSettings "tools") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $releaseMissingSettings "bin\mods") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $releaseMissingSettings "mods\BoltOn") -Force | Out-Null
    Copy-Item -LiteralPath $startHere -Destination (Join-Path $releaseMissingSettings "tools\START-HERE.ps1") -Force
    Set-Content -LiteralPath (Join-Path $releaseMissingSettings "bin\mods\BoltOn.dll") -Value "MZ" -NoNewline -Encoding ASCII
    [void]$tempItems.Add($releaseMissingSettings)
    $result = Invoke-TestScript (Join-Path $releaseMissingSettings "tools\START-HERE.ps1") @("-Root", $fakeRoot) $systemPath
    Check "START-HERE names a missing settings.ini in the release package" (
        $result.Code -ne 0 -and
        $result.Text -match "START-HERE: error: release package is incomplete: missing mods\\BoltOn\\settings\.ini"
    ) ("exit " + $result.Code)

    $releaseInstall = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-release-install-" + $stamp)
    New-Item -ItemType Directory -Path (Join-Path $releaseInstall "tools") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $releaseInstall "bin\mods") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $releaseInstall "mods\BoltOn") -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $tools "install-mod.ps1") -Destination (Join-Path $releaseInstall "tools\install-mod.ps1") -Force
    Set-Content -LiteralPath (Join-Path $releaseInstall "bin\mods\BoltOn.dll") -Value "MZ" -NoNewline -Encoding ASCII
    [void]$tempItems.Add($releaseInstall)
    $result = Invoke-TestScript (Join-Path $releaseInstall "tools\install-mod.ps1") @("-Root", $fakeRoot) $null
    Check "install-mod.ps1 names a missing file in the release package" (
        $result.Code -ne 0 -and
        $result.Text -match "release package is incomplete: missing mods\\BoltOn\\settings\.ini"
    ) ("exit " + $result.Code)

    $buildRepo = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-build-missing-keys-" + $stamp)
    New-Item -ItemType Directory -Path (Join-Path $buildRepo "tools") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $buildRepo "native\bolt-on-mod") -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $tools "build-mod.ps1") -Destination (Join-Path $buildRepo "tools\build-mod.ps1") -Force
    Set-Content -LiteralPath (Join-Path $buildRepo "native\bolt-on-mod\Cargo.toml") -Value @('[package]', 'name = "bolt-on-mod"', 'version = "1.4.2"') -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $buildRepo "config-attachment-models.toml") -Value "[models]" -Encoding ASCII
    [void]$tempItems.Add($buildRepo)
    $fakeCargoDir = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-fake-cargo-" + $stamp)
    New-Item -ItemType Directory -Path $fakeCargoDir -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $fakeCargoDir "cargo.cmd") -Value @(
        '@echo off',
        'if not exist "native\bolt-on-mod\target\release" mkdir "native\bolt-on-mod\target\release"',
        'echo fake > "native\bolt-on-mod\target\release\bolt_on_mod.dll"',
        'exit /b 0'
    ) -Encoding ASCII
    [void]$tempItems.Add($fakeCargoDir)
    $oldTarget = $env:CARGO_TARGET_DIR
    try {
        Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
        $result = Invoke-TestScript (Join-Path $buildRepo "tools\build-mod.ps1") @("-OutDir", (Join-Path $buildRepo "out")) ($fakeCargoDir + ";" + $systemPath)
        Check "build-mod.ps1 fails clearly when bolt-on-keys.ini is missing" (
            $result.Code -ne 0 -and
            $result.Text -match "keybind file not found" -and
            $result.Text -notmatch "built .*bolt-on-keys\.ini"
        ) ("exit " + $result.Code)
        Set-Content -LiteralPath (Join-Path $buildRepo "bolt-on-keys.ini") -Value "open_editor = F1" -Encoding ASCII
        Remove-Item -LiteralPath (Join-Path $buildRepo "config-attachment-models.toml") -Force
        $result = Invoke-TestScript (Join-Path $buildRepo "tools\build-mod.ps1") @("-OutDir", (Join-Path $buildRepo "out")) ($fakeCargoDir + ";" + $systemPath)
        Check "build-mod.ps1 fails clearly when config-attachment-models.toml is missing" (
            $result.Code -ne 0 -and
            $result.Text -match "attachment model table not found"
        ) ("exit " + $result.Code)
    } finally {
        if ($oldTarget) {
            $env:CARGO_TARGET_DIR = $oldTarget
        }
    }

    $result = Invoke-TestScript $startHere @("-Root", $missingRoot) $null
    Check "START-HERE rejects a missing install root" (
        $result.Code -ne 0 -and
        $result.Text -match "START-HERE: error: install root not found:" -and
        $result.Text -match "FIX:"
    ) ("exit " + $result.Code)

    $result = Invoke-TestScript $startHere @("-Root", $fakeRoot) $systemPath
    Check "START-HERE rejects missing Rust with a fix hint" (
        $result.Code -ne 0 -and
        $result.Text -match "START-HERE: error: Rust \(cargo\) was not found on PATH\." -and
        $result.Text -match "FIX:"
    ) ("exit " + $result.Code)

    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    if ($cargo) {
        $cargoDir = Split-Path -Parent $cargo.Source
        $noNodePath = $cargoDir
        if ($env:SystemRoot) {
            $noNodePath = $cargoDir + ";" + $systemPath
        }
        $result = Invoke-TestScript $startHere @("-Root", $fakeRoot) $noNodePath
        Check "START-HERE rejects missing Node with a fix hint" (
            $result.Code -ne 0 -and
            $result.Text -match "START-HERE: error: Node was not found on PATH\." -and
            $result.Text -match "FIX:"
        ) ("exit " + $result.Code)
    }

    $result = Invoke-TestScript $doctor @("-Root", $missingRoot) $null
    Check "doctor reports a missing install root with FAIL and FIX" (
        $result.Code -ne 0 -and
        $result.Text -match "FAIL game root:" -and
        $result.Text -notmatch "OK game root:" -and
        $result.Text -match "FIX:"
    ) ("exit " + $result.Code)

    if (-not $SkipGoodRun) {
        $gameFiles = @("larp.exe", "bbc_mods.dll", "xinput1_4.dll")
        foreach ($name in $gameFiles) {
            Set-Content -LiteralPath (Join-Path $fakeBin $name) -Value ("sentinel-" + $name) -NoNewline
        }
        $before = @{}
        foreach ($name in $gameFiles) {
            $before[$name] = Get-Sha256 (Join-Path $fakeBin $name)
        }

        $result = Invoke-TestScript $startHere @("-Root", $fakeRoot) $null
        Check "START-HERE good run exits 0 and prints the steps" (
            $result.Code -eq 0 -and
            $result.Text -match "OK PowerShell " -and
            $result.Text -match "OK Rust: " -and
            $result.Text -match "OK Node: " -and
            $result.Text -match "OK built mod: " -and
            $result.Text -match "OK install root: " -and
            $result.Text -match "OK checked installed files:" -and
            $result.Text -match "Next steps for Nate:" -and
            $result.Text -match "Press F1 for the editor" -and
            $result.Text -match "Log files:" -and
            $result.Text -match "bolt-on\.log" -and
            $result.Text -match "acceptance\.ps1" -and
            $result.Text -match "bolt-on-acceptance\.txt" -and
            $result.Text -match "START-HERE: ok - Bolt-On is installed"
        ) ("exit " + $result.Code)
        if ($result.Code -ne 0) {
            Write-Output $result.Text
        }

        $changed = @()
        foreach ($name in $gameFiles) {
            if ((Get-Sha256 (Join-Path $fakeBin $name)) -ne $before[$name]) {
                $changed += $name
            }
        }
        Check "START-HERE leaves the game files unchanged" ($changed.Count -eq 0) ($changed -join ", ")

        $stray = @(Get-ChildItem -LiteralPath $fakeRoot -Recurse -File | Where-Object {
            $_.FullName -notlike (Join-Path $fakeRoot "mods\BoltOn\*") -and
            $_.FullName -notlike (Join-Path $fakeBin "mods\*")
        } | Where-Object { $gameFiles -notcontains $_.Name })
        Check "START-HERE writes only the mod folders in the install root" ($stray.Count -eq 0) (($stray | ForEach-Object { $_.FullName }) -join ", ")

        $result = Invoke-TestScript $doctor @("-Root", $fakeRoot) $null
        Check "doctor reports a clean install with OK lines and no FAIL" (
            $result.Code -eq 0 -and
            $result.Text -match "OK game root:" -and
            $result.Text -match "OK BBC-mods:" -and
            $result.Text -match "OK mod DLL:" -and
            $result.Text -match "OK mod folders:" -and
            $result.Text -match "OK config: valid" -and
            $result.Text -match "OK keys: valid" -and
            $result.Text -match "OK models: 70 model files" -and
            $result.Text -match "OK parts: 70 catalogue items" -and
            $result.Text -match "OK log:" -and
            $result.Text -match "OK attach errors: none" -and
            $result.Text -notmatch "FAIL " -and
            $result.Text -notmatch "WARN "
        ) ("exit " + $result.Code)
        if ($result.Code -ne 0 -or $result.Text -match "FAIL |WARN ") {
            Write-Output $result.Text
        }

        $logDir = Join-Path $fakeRoot "logs"
        New-Item -ItemType Directory -Path $logDir -Force | Out-Null
        $logPath = Join-Path $logDir "bolt-on.log"
        Set-Content -LiteralPath $logPath -Value @(
            "Bolt-On: attach: missing AttachThing",
            "Bolt-On: attach: muzzle failed (code 3); game keeps running"
        )
        $result = Invoke-TestScript $doctor @("-Root", $fakeRoot) $null
        Check "doctor shows the last attach error lines and a fix hint" (
            $result.Code -eq 0 -and
            $result.Text -match "OK log:" -and
            $result.Text -match "WARN attach errors: 2 line\(s\)" -and
            $result.Text -match "attach: missing AttachThing" -and
            $result.Text -match "attach: muzzle failed \(code 3\)" -and
            $result.Text -match "FIX:"
        ) ("exit " + $result.Code)
        if ($result.Text -notmatch "WARN attach errors: 2 line\(s\)") {
            Write-Output $result.Text
        }
    }
} finally {
    foreach ($item in $tempItems) {
        if (Test-Path -LiteralPath $item) {
            Remove-Item -LiteralPath $item -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

if ($script:Failures -gt 0) {
    [Console]::Error.WriteLine("start-here tests: " + $script:Failures + " failed, " + $script:Passed + " passed")
    exit 1
}
Write-Output ("start-here tests: " + $script:Passed + " passed")

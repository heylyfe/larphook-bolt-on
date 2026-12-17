# SPDX-License-Identifier: GPL-3.0-or-later
# One-command first run for Windows:
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\START-HERE.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\START-HERE.ps1 -Root "C:\Larp"
#
# Checks PowerShell 5.1+, Rust and Node; builds BoltOn.dll; asks for the
# LarpCity folder (default C:\Larp); installs with tools\install-mod.ps1;
# verifies the installed files; then prints the test steps and log paths.
#
# The installer writes only under the chosen root (bin\mods\BoltOn.dll and
# mods\BoltOn\). When the BBC-mods loader is missing, it also unpacks the
# bundled bbc-mods v0.7.46 zip without overwriting existing files. It never
# changes a game file. Add -ReplaceBbcMods only when you want to replace an
# existing loader with the bundled one. The build writes only the repo's
# normal dist\ and native\bolt-on-mod\target\ outputs.

param(
    [string]$Root,
    [switch]$Force,
    [switch]$ReplaceBbcMods
)

$ErrorActionPreference = "Stop"

function Stop-FirstRun([string]$Message, [string]$Fix) {
    [Console]::Error.WriteLine("START-HERE: error: " + $Message)
    [Console]::Error.WriteLine("FIX: " + $Fix)
    exit 1
}

function Invoke-ChildScript([string]$ScriptPath, [string[]]$Arguments) {
    $oldPreference = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $lines = @()
    & $script:PowerShellExe -NoProfile -ExecutionPolicy Bypass -File $ScriptPath @Arguments 2>&1 | ForEach-Object {
        $lines += "$_"
    }
    $code = $LASTEXITCODE
    $ErrorActionPreference = $oldPreference
    return @{ Code = $code; Lines = $lines }
}

function Get-OutputTail([string[]]$Lines, [int]$Count) {
    $tail = @($Lines | Select-Object -Last $Count) -join " | "
    if ($tail.Length -gt 500) {
        $tail = $tail.Substring($tail.Length - 500)
    }
    if (-not $tail) {
        $tail = "no output"
    }
    return $tail
}

try {
    $script:PowerShellExe = (Get-Process -Id $PID).Path
    if (-not $script:PowerShellExe) {
        $script:PowerShellExe = "powershell.exe"
    }

    $version = $PSVersionTable.PSVersion
    if ($version.Major -lt 5 -or ($version.Major -eq 5 -and $version.Minor -lt 1)) {
        Stop-FirstRun ("PowerShell 5.1 or newer is required (found " + $version.ToString() + ")") "Install Windows PowerShell 5.1 or PowerShell 7, then run START-HERE again."
    }
    Write-Output ("OK PowerShell " + $version.ToString())

    $repo = Split-Path -Parent $PSScriptRoot
    $releaseDll = Join-Path $repo "bin\mods\BoltOn.dll"
    $releaseData = Join-Path $repo "mods\BoltOn"
    $hasSourceTree = Test-Path -LiteralPath (Join-Path $repo "native\bolt-on-mod\Cargo.toml") -PathType Leaf
    $releaseLayout = -not $hasSourceTree
    if ($releaseLayout) {
        $releaseRequired = @(
            "bin\mods\BoltOn.dll",
            "mods\BoltOn\settings.ini",
            "mods\BoltOn\config.toml",
            "mods\BoltOn\config-attachment-models.toml",
            "mods\BoltOn\bolt-on-keys.ini",
            "mods\BoltOn\assets\models\index.json",
            "mods\BoltOn\assets\sounds\base\shot.wav",
            "mods\BoltOn\assets\sounds\base\reload.wav",
            "mods\BoltOn\assets\Duke 556.wav",
            "mods\BoltOn\assets\reloads\Duke 556.wav",
            "mods\BoltOn\assets\attachment_sounds\Duke 556_suppressor.wav",
            "bbc-mods\bbc-mods-universal-0.7.46.zip"
        )
        foreach ($relative in $releaseRequired) {
            if (-not (Test-Path -LiteralPath (Join-Path $repo $relative) -PathType Leaf)) {
                Stop-FirstRun ("release package is incomplete: missing " + $relative) "Extract the full Bolt-On release zip again, then run START-HERE."
            }
        }
    }

    if (-not $releaseLayout) {
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    if (-not $cargo) {
        Stop-FirstRun "Rust (cargo) was not found on PATH." "Install Rust from https://rustup.rs, open a new PowerShell window, then run START-HERE again."
    }
    $rustc = Get-Command rustc -ErrorAction SilentlyContinue
    if (-not $rustc) {
        Stop-FirstRun "Rust (rustc) was not found on PATH." "Install Rust from https://rustup.rs, open a new PowerShell window, then run START-HERE again."
    }
    $cargoVersionLines = @(& $cargo.Source --version 2>&1)
    $cargoCode = $LASTEXITCODE
    $cargoVersion = ($cargoVersionLines | Select-Object -First 1)
    if ($cargoCode -ne 0) {
        Stop-FirstRun ("cargo --version failed: " + $cargoVersion) "Repair the Rust toolchain with rustup, then run START-HERE again."
    }
    $rustcVersionLines = @(& $rustc.Source --version 2>&1)
    $rustcCode = $LASTEXITCODE
    $rustcVersion = ($rustcVersionLines | Select-Object -First 1)
    if ($rustcCode -ne 0) {
        Stop-FirstRun ("rustc --version failed: " + $rustcVersion) "Repair the Rust toolchain with rustup, then run START-HERE again."
    }
    Write-Output ("OK Rust: " + $cargoVersion + " / " + $rustcVersion)

    $node = Get-Command node -ErrorAction SilentlyContinue
    if (-not $node) {
        Stop-FirstRun "Node was not found on PATH." "Install Node.js 20 or newer from https://nodejs.org, open a new PowerShell window, then run START-HERE again."
    }
    $nodeVersionLines = @(& $node.Source --version 2>&1)
    $nodeCode = $LASTEXITCODE
    $nodeVersion = ($nodeVersionLines | Select-Object -First 1)
    if ($nodeCode -ne 0) {
        Stop-FirstRun ("node --version failed: " + $nodeVersion) "Repair Node.js from https://nodejs.org, then run START-HERE again."
    }
    Write-Output ("OK Node: " + $nodeVersion)
    }

    if (-not $PSBoundParameters.ContainsKey("Root")) {
        $answer = Read-Host "LarpCity folder [C:\Larp]"
        if ([string]::IsNullOrWhiteSpace($answer)) {
            $Root = "C:\Larp"
        } else {
            $Root = $answer.Trim()
        }
    }
    if ([string]::IsNullOrWhiteSpace($Root)) {
        $Root = "C:\Larp"
    }
    $Root = $Root.Trim().Trim('"')
    if (-not [System.IO.Path]::IsPathRooted($Root)) {
        $Root = Join-Path (Get-Location).ProviderPath $Root
    }
    try {
        $Root = [System.IO.Path]::GetFullPath($Root)
    } catch {
        Stop-FirstRun ("install root path is not valid: " + $Root) "Use the LarpCity folder that holds bin\larp.exe, for example C:\Larp."
    }
    $RootTrim = $Root.TrimEnd('\', '/')
    $driveRoot = [System.IO.Path]::GetPathRoot($Root).TrimEnd('\', '/')
    if ($RootTrim -eq $driveRoot) {
        Stop-FirstRun ("install root cannot be a drive root: " + $Root) "Choose the LarpCity folder, for example C:\Larp."
    }
    $Root = $RootTrim
    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        Stop-FirstRun ("install root not found: " + $Root) "Use the LarpCity folder that holds bin\larp.exe (default C:\Larp)."
    }
    $bin = Join-Path $Root "bin"
    if (-not (Test-Path -LiteralPath $bin -PathType Container)) {
        Stop-FirstRun ("install root has no bin folder: " + $bin) "Use the LarpCity folder that holds bin\larp.exe (default C:\Larp)."
    }

    if (-not $releaseLayout) {
        $buildScript = Join-Path $PSScriptRoot "build-mod.ps1"
        $build = Invoke-ChildScript $buildScript @()
        if ($build.Code -ne 0) {
            Stop-FirstRun ("mod build failed: " + (Get-OutputTail $build.Lines 8)) "Fix the Rust build error above, then run START-HERE again."
        }
        $distDll = Join-Path $repo "dist\BoltOn.dll"
        if (-not (Test-Path -LiteralPath $distDll -PathType Leaf)) {
            Stop-FirstRun ("mod build finished but " + $distDll + " was not written") "Run tools\build-mod.ps1, fix any error, then run START-HERE again."
        }
        Write-Output ("OK built mod: " + $distDll)
    } else {
        Write-Output ("OK prebuilt mod: " + $releaseDll)
    }

    $installScript = Join-Path $PSScriptRoot "install-mod.ps1"
    $installArgs = @("-Root", $Root)
    if ($Force) {
        $installArgs += "-Force"
    }
    if ($ReplaceBbcMods) {
        $installArgs += "-ReplaceBbcMods"
    }
    $install = Invoke-ChildScript $installScript $installArgs
    if ($install.Code -ne 0) {
        Stop-FirstRun ("mod install failed: " + (Get-OutputTail $install.Lines 8)) "Close LarpCity, check write access to the install root, then run START-HERE again. Add -Force to replace an existing install."
    }
    Write-Output ("OK install root: " + $Root)

    $required = @(
        "bin\mods\BoltOn.dll",
        "bin\xinput1_4.dll",
        "bin\bbc_mods.dll",
        "mods\BoltOn\config.toml",
        "mods\BoltOn\config-attachment-models.toml",
        "mods\BoltOn\bolt-on-keys.ini",
        "mods\BoltOn\settings.ini",
        "mods\BoltOn\assets\sounds\base\shot.wav",
        "mods\BoltOn\assets\sounds\base\reload.wav",
        "mods\BoltOn\assets\models\index.json",
        "mods\BoltOn\assets\models\muzzle.suppressor.glb",
        "mods\BoltOn\assets\Duke 556.wav",
        "mods\BoltOn\assets\reloads\Duke 556.wav",
        "mods\BoltOn\assets\attachment_sounds\Duke 556_suppressor.wav"
    )
    foreach ($relative in $required) {
        $installed = Join-Path $Root $relative
        if (-not (Test-Path -LiteralPath $installed -PathType Leaf)) {
            Stop-FirstRun ("installed file missing: " + $relative) ("Run tools\install-mod.ps1 -Root `"" + $Root + "`" -Force, or run START-HERE again.")
        }
    }

    $data = Join-Path $Root "mods\BoltOn"
    if ($releaseLayout) {
        $sourceModelsRoot = Join-Path $releaseData "assets\models"
        $sourceShotsRoot = Join-Path $releaseData "assets"
        $sourceReloadsRoot = Join-Path $releaseData "assets\reloads"
        $sourceAttachRoot = Join-Path $releaseData "assets\attachment_sounds"
        $sourceBaseRoot = Join-Path $releaseData "assets\sounds\base"
    } else {
        $sourceModelsRoot = Join-Path $repo "assets\models"
        $sourceShotsRoot = Join-Path $repo "sound-clips"
        $sourceReloadsRoot = Join-Path $repo "sound-clips\reloads"
        $sourceAttachRoot = Join-Path $repo "sound-clips\attachment_sounds"
        $sourceBaseRoot = Join-Path $repo "assets\sounds\base"
    }
    $sourceModels = @(Get-ChildItem -LiteralPath $sourceModelsRoot -Filter "*.glb" -File -ErrorAction SilentlyContinue).Count
    $sourceShots = @(Get-ChildItem -LiteralPath $sourceShotsRoot -Filter "*.wav" -File -ErrorAction SilentlyContinue).Count
    $sourceReloads = @(Get-ChildItem -LiteralPath $sourceReloadsRoot -Filter "*.wav" -File -ErrorAction SilentlyContinue).Count
    $sourceAttach = @(Get-ChildItem -LiteralPath $sourceAttachRoot -Filter "*.wav" -File -ErrorAction SilentlyContinue).Count
    $sourceBase = @(Get-ChildItem -LiteralPath $sourceBaseRoot -Filter "*.wav" -File -ErrorAction SilentlyContinue).Count
    $installedModels = @(Get-ChildItem -LiteralPath (Join-Path $data "assets\models") -Filter "*.glb" -File -ErrorAction SilentlyContinue).Count
    $installedShots = @(Get-ChildItem -LiteralPath (Join-Path $data "assets") -Filter "*.wav" -File -ErrorAction SilentlyContinue).Count
    $installedReloads = @(Get-ChildItem -LiteralPath (Join-Path $data "assets\reloads") -Filter "*.wav" -File -ErrorAction SilentlyContinue).Count
    $installedAttach = @(Get-ChildItem -LiteralPath (Join-Path $data "assets\attachment_sounds") -Filter "*.wav" -File -ErrorAction SilentlyContinue).Count
    $installedBase = @(Get-ChildItem -LiteralPath (Join-Path $data "assets\sounds\base") -Filter "*.wav" -File -ErrorAction SilentlyContinue).Count
    $countChecks = @(
        @{ Name = "model files"; Got = $installedModels; Want = $sourceModels },
        @{ Name = "shot clips"; Got = $installedShots; Want = $sourceShots },
        @{ Name = "reload clips"; Got = $installedReloads; Want = $sourceReloads },
        @{ Name = "attachment clips"; Got = $installedAttach; Want = $sourceAttach },
        @{ Name = "base clips"; Got = $installedBase; Want = $sourceBase }
    )
    foreach ($item in $countChecks) {
        if ($item.Got -ne $item.Want) {
            Stop-FirstRun ("installed " + $item.Name + " count is " + $item.Got + ", expected " + $item.Want) ("Run tools\install-mod.ps1 -Root `"" + $Root + "`" -Force, or run START-HERE again.")
        }
    }
    Write-Output ("OK checked installed files: " + $required.Count + " core files; " + $installedModels + " model files, " + $installedShots + " shot clips, " + $installedReloads + " reload clips, " + $installedAttach + " attachment clips, " + $installedBase + " base clips")

    Write-Output ""
    Write-Output "Next steps for Nate:"
    Write-Output "1. Start LarpCity through BBC-mods (bin\xinput1_4.dll + bin\bbc_mods.dll), not larp.exe directly. Use windowed or borderless mode."
    Write-Output "2. Hold a rifle. Open Pause menu > Mod Settings > Bolt-On."
    Write-Output "3. Turn on Stock, fire one shot and reload. You should hear the normal game sound with no extra part."
    Write-Output "4. Press F1 for the editor. Up/Down: slot; Left/Right: part; Enter: stage; Backspace: remove; Esc: close. Editor header shows Mod ON/OFF and whether the held gun is allowed."
    Write-Output "   Press F9 to quick-test parts on the held gun without the editor: each press fits the next part in the next slot and shows a short on-screen line."
    Write-Output "   Press F10 to write one stats block for the held gun to logs\bolt-on.log and show Stats: <gun> -> log."
    Write-Output "   Settings file: mods\BoltOn\settings.ini. Edit mod_enabled, only_listed, [extras], [guns], [part_effects] or [keys], then press F3 in game or restart. F8 flips mod_enabled and saves it. Extra features: badge defaults to 1 (on) and shows a small click-through BOLT-ON ON corner indicator while the mod is active, set badge = 0 and press F3 to hide it; photo_mode and loadout_card default to 0 (off), set one to 1 to turn it on. [guns] is exceptions only: all guns are on by default, add a gun name = 0 to turn it off. [part_effects] is overrides only: built-in defaults cover all non-stock parts, stock parts have no effects. [keys] lists the core keys; optional keys keep their built-in defaults and can be added to [keys] by name. bolt-on-keys.ini is only a fallback for actions missing from [keys]."
    Write-Output "5. Choose Muzzle, choose Suppressor, press Enter, press Esc. Hold the rifle: the suppressor sits on the muzzle and the shot sound changes."
    Write-Output "6. Press F5 for the self-check, then open logs\bolt-on-selfcheck.log. The last line should say self-check: ok."
    Write-Output "7. Read docs\GUIDE.md for the full plan. For later checks run tools\doctor.ps1 -Root `"$Root`"."
    Write-Output "8. To test the built BoltOn.dll without starting LarpCity, run tools\windows-smoke.ps1 (or tools\windows-smoke.ps1 -OutDir dist-mod)."
    Write-Output ("9. After the play session, run tools\acceptance.ps1 -Root `"" + $Root + "`"; it reads the logs and writes logs\bolt-on-acceptance.txt. Follow docs\GUIDE.md and send that file back.")
    Write-Output ""
    Write-Output "Log files:"
    Write-Output ("  " + (Join-Path $Root "logs\bbc-mods.log"))
    Write-Output ("  " + (Join-Path $Root "logs\bolt-on.log"))
    Write-Output ("  " + (Join-Path $Root "logs\bolt-on-selfcheck.log"))
    Write-Output ""
    Write-Output ("START-HERE: ok - Bolt-On is installed in " + $Root)
} catch {
    Stop-FirstRun ("unexpected error: " + $_.Exception.Message) "Read the error above, check docs\GUIDE.md, and run tools\START-HERE.ps1 again."
}

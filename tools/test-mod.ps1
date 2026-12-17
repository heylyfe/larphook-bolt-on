# SPDX-License-Identifier: GPL-3.0-or-later
# Build and test the Bolt-On BBC-mods plugin with PowerShell only.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-mod.ps1
#
# Runs the catalogue sync check, the Rust tests for the plugin crate, the
# PowerShell build, the real DLL export check, and the PowerShell install check
# against a temporary fake LarpCity folder. No game is started and no game file
# is touched.

$ErrorActionPreference = "Stop"

$tempItems = New-Object System.Collections.Generic.List[string]
function New-TempDir([string]$Label) {
    $path = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-" + $Label + "-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $path -Force | Out-Null
    $script:tempItems.Add($path)
    return $path
}

try {
    $root = Split-Path -Parent $PSScriptRoot

    # 1. catalogue.rs must match catalogue.json.
    $catTemp = Join-Path (New-TempDir "cat") "catalogue.rs"
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "embed-native-catalogue.ps1") -OutFile $catTemp
    if ($LASTEXITCODE -ne 0) { throw "catalogue generator failed with exit code $LASTEXITCODE" }
    $expected = ([System.IO.File]::ReadAllText($catTemp)) -replace "`r`n", "`n"
    $actual = ([System.IO.File]::ReadAllText((Join-Path $root "native\bolt-on-mod\src\catalogue.rs"))) -replace "`r`n", "`n"
    if ($expected -ne $actual) {
        throw "native/bolt-on-mod/src/catalogue.rs is out of date. Run tools\embed-native-catalogue.ps1 and commit it."
    }
    Write-Output "catalogue check ok"

    # 2. Rust tests for the plugin crate (entry, settings, patterns, keybinds,
    #    sounds, game-model attachments and fake host).
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    if (-not $cargo) { throw "cargo was not found. Install Rust first." }
    & cargo test --manifest-path (Join-Path $root "native\bolt-on-mod\Cargo.toml")
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed with exit code $LASTEXITCODE" }
    Write-Output "native cargo tests ok"

    # 3. Build the plugin DLL with the PowerShell build script.
    $out = New-TempDir "build"
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "build-mod.ps1") -OutDir $out
    if ($LASTEXITCODE -ne 0) { throw "build-mod.ps1 failed with exit code $LASTEXITCODE" }
    $dll = Join-Path $out "BoltOn.dll"
    if (-not (Test-Path -LiteralPath $dll -PathType Leaf)) { throw "build-mod.ps1 did not write $dll" }
    $keys = Join-Path $out "bolt-on-keys.ini"
    if (-not (Test-Path -LiteralPath $keys -PathType Leaf)) { throw "build-mod.ps1 did not write $keys" }
    $models = Join-Path $out "config-attachment-models.toml"
    if (-not (Test-Path -LiteralPath $models -PathType Leaf)) { throw "build-mod.ps1 did not write $models" }
    Write-Output "PowerShell build ok: $dll"

    # 4. Check the real DLL export bbc_mod_init with a small C# loader.
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "test-plugin.ps1") -Dll $dll
    if ($LASTEXITCODE -ne 0) { throw "test-plugin.ps1 failed with exit code $LASTEXITCODE" }
    Write-Output "plugin export check ok"

    # 5. Install into a temporary fake LarpCity folder with PowerShell only.
    $larp = New-TempDir "larp"
    New-Item -ItemType Directory -Path (Join-Path $larp "bin") -Force | Out-Null
    New-Item -ItemType File -Path (Join-Path $larp "bin\xinput1_4.dll") -Force | Out-Null
    New-Item -ItemType File -Path (Join-Path $larp "bin\bbc_mods.dll") -Force | Out-Null
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "install-mod.ps1") -Root $larp -Dll $dll -Keys $keys -Config (Join-Path $root "config.toml") -AttachmentModels $models
    if ($LASTEXITCODE -ne 0) { throw "install-mod.ps1 failed with exit code $LASTEXITCODE" }
    $checks = @(
        "bin\mods\BoltOn.dll",
        "mods\BoltOn\config.toml",
        "mods\BoltOn\config-attachment-models.toml",
        "mods\BoltOn\bolt-on-keys.ini",
        "mods\BoltOn\settings.ini",
        "mods\BoltOn\assets\sounds\base\shot.wav",
        "mods\BoltOn\assets\sounds\base\reload.wav",
        "mods\BoltOn\assets\models\muzzle.suppressor.glb",
        "mods\BoltOn\assets\models\index.json",
        "mods\BoltOn\assets\Duke 556.wav",
        "mods\BoltOn\assets\reloads\Duke 556.wav",
        "mods\BoltOn\assets\attachment_sounds\Duke 556_suppressor.wav"
    )
    foreach ($name in $checks) {
        if (-not (Test-Path -LiteralPath (Join-Path $larp $name) -PathType Leaf)) {
            throw "install-mod.ps1 did not install $name"
        }
    }
    $notShipped = @(
        "mods\BoltOn\assets\models\guns\rifle.glb",
        "mods\BoltOn\assets\sounds\shot.plain.1.wav",
        "mods\BoltOn\main.lua",
        "mods\BoltOn\mod.toml"
    )
    foreach ($name in $notShipped) {
        if (Test-Path -LiteralPath (Join-Path $larp $name) -PathType Leaf) {
            throw "install-mod.ps1 shipped a default bank file: $name"
        }
    }
    Write-Output "PowerShell install check ok"

    Write-Output "BBC-mods plugin checks passed"
} catch {
    [Console]::Error.WriteLine("test-mod.ps1: " + $_.Exception.Message)
    exit 1
} finally {
    foreach ($item in $tempItems) {
        if (Test-Path -LiteralPath $item) {
            Remove-Item -LiteralPath $item -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

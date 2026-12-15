# Build and test the native Bolt-On mod with PowerShell only.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-mod.ps1
#
# Runs the catalogue sync check, the Rust tests for the native crate, the
# PowerShell build, the real DLL ABI calls against a fake host, and the
# PowerShell install check. No game is started and no game file is touched.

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

    # 2. Rust tests for the native crate (ABI layout, keybinds, sounds, fake host).
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    if (-not $cargo) { throw "cargo was not found. Install Rust first." }
    & cargo test --manifest-path (Join-Path $root "native\bolt-on-mod\Cargo.toml")
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed with exit code $LASTEXITCODE" }
    Write-Output "native cargo tests ok"

    # 3. Build the DLL with the PowerShell build script.
    $out = New-TempDir "build"
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "build-mod.ps1") -OutDir $out
    if ($LASTEXITCODE -ne 0) { throw "build-mod.ps1 failed with exit code $LASTEXITCODE" }
    $dll = Join-Path $out "BoltOn.dll"
    if (-not (Test-Path -LiteralPath $dll -PathType Leaf)) { throw "build-mod.ps1 did not write $dll" }
    $keys = Join-Path $out "bolt-on-keys.ini"
    if (-not (Test-Path -LiteralPath $keys -PathType Leaf)) { throw "build-mod.ps1 did not write $keys" }
    Write-Output "PowerShell build ok: $dll"

    # 4. Call the real DLL export with the fake host in separate processes.
    foreach ($mode in @("valid", "mismatch", "badhost")) {
        & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "test-abi.ps1") -Dll $dll -Mode $mode -Root $root
        if ($LASTEXITCODE -ne 0) { throw "test-abi.ps1 -Mode $mode failed with exit code $LASTEXITCODE" }
    }
    Write-Output "ABI call tests ok"

    # 5. Install into a temporary fake game folder with PowerShell only.
    $larp = New-TempDir "larp"
    $package = Join-Path $larp "mods\LarpHook\packages\larp.bolt-on"
    New-Item -ItemType Directory -Path $package -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $root "config.toml") -Destination (Join-Path $package "config.toml")
    & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "install-mod.ps1") -Root $larp -Dll $dll -Keys $keys
    if ($LASTEXITCODE -ne 0) { throw "install-mod.ps1 failed with exit code $LASTEXITCODE" }
    foreach ($name in @("BoltOn.dll", "bolt-on-keys.ini")) {
        if (-not (Test-Path -LiteralPath (Join-Path $larp "mods\$name") -PathType Leaf)) {
            throw "install-mod.ps1 did not install mods\$name"
        }
    }
    Write-Output "PowerShell install check ok"

    Write-Output "native mod checks passed"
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

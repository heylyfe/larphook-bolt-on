# Install the native Bolt-On mod DLL into a game folder with PowerShell only.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\install-mod.ps1 -Root "C:\Larp"
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\install-mod.ps1 -Root "C:\Larp" -Dll dist\BoltOn.dll -Force
#
# It copies BoltOn.dll into <Larp>\mods\ (the folder the launcher scans for
# top-level .dll files) and bolt-on-keys.ini beside it. It does not change the
# Bolt-On package or any game file. The mod-friendly launcher must call
# larphook_mod_entry; stock v1.3.1 does not. Install the package first with
# tools\install.ps1 so config.toml and assets\ are in
# <Larp>\mods\LarpHook\packages\larp.bolt-on.

param(
    [string]$Root = "C:\Larp",
    [string]$Dll,
    [string]$Keys,
    [switch]$Force
)

$ErrorActionPreference = "Stop"

try {
    $repo = Split-Path -Parent $PSScriptRoot
    if (-not $Dll) {
        $Dll = Join-Path $repo "dist\BoltOn.dll"
    }
    if (-not [System.IO.Path]::IsPathRooted($Dll)) {
        $Dll = Join-Path (Get-Location).ProviderPath $Dll
    }
    $Dll = [System.IO.Path]::GetFullPath($Dll)
    if (-not (Test-Path -LiteralPath $Dll -PathType Leaf)) {
        throw "DLL not found: $Dll (build it with tools\build-mod.ps1)"
    }

    if (-not $Keys) {
        $Keys = Join-Path $repo "bolt-on-keys.ini"
    }
    if (-not [System.IO.Path]::IsPathRooted($Keys)) {
        $Keys = Join-Path (Get-Location).ProviderPath $Keys
    }
    $Keys = [System.IO.Path]::GetFullPath($Keys)
    if (-not (Test-Path -LiteralPath $Keys -PathType Leaf)) {
        throw "keybind file not found: $Keys"
    }

    if (-not [System.IO.Path]::IsPathRooted($Root)) {
        $Root = Join-Path (Get-Location).ProviderPath $Root
    }
    $Root = [System.IO.Path]::GetFullPath($Root)
    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        throw "game folder not found: $Root"
    }

    $mods = Join-Path $Root "mods"
    if (-not (Test-Path -LiteralPath $mods)) {
        New-Item -ItemType Directory -Path $mods -Force | Out-Null
    }
    $targetDll = Join-Path $mods "BoltOn.dll"
    if ((Test-Path -LiteralPath $targetDll) -and -not $Force) {
        throw "$targetDll is already installed. Add -Force to replace it."
    }
    Copy-Item -LiteralPath $Dll -Destination $targetDll -Force

    $targetKeys = Join-Path $mods "bolt-on-keys.ini"
    if (-not (Test-Path -LiteralPath $targetKeys)) {
        Copy-Item -LiteralPath $Keys -Destination $targetKeys -Force
        Write-Output "installed $targetKeys"
    } elseif ($Force) {
        Copy-Item -LiteralPath $Keys -Destination $targetKeys -Force
        Write-Output "replaced $targetKeys"
    } else {
        Write-Output "kept existing $targetKeys (add -Force to replace it)"
    }

    $package = Join-Path $mods "LarpHook\packages\larp.bolt-on\config.toml"
    if (-not (Test-Path -LiteralPath $package -PathType Leaf)) {
        Write-Warning "Bolt-On package not found at $package. Install larp.bolt-on-<version>.larpmod with tools\install.ps1 first."
    }

    Write-Output "installed $targetDll"
    Write-Output "Start the game with the mod-friendly launcher. Stock v1.3.1 does not call larphook_mod_entry."
} catch {
    [Console]::Error.WriteLine("install-mod.ps1: " + $_.Exception.Message)
    exit 1
}

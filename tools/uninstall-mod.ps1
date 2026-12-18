# SPDX-License-Identifier: GPL-3.0-or-later
# Remove the Bolt-On BBC-mods plugin from a LarpCity folder with PowerShell only.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\uninstall-mod.ps1 -Root "C:\Larp" -Force
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\uninstall-mod.ps1 -GamePath "C:\Larp" -Force
#
# This script removes only paths inside the game folder passed in -Root/-GamePath:
#   <Root>\bin\mods\BoltOn.dll
#   <Root>\mods\BoltOn\ (the whole mod data folder, including stream\)
#   bolt_on.* keys from <Root>\mods.ini
#   <Root>\mods.ini.bolt-on.bak (made by install-mod.ps1) is restored to mods.ini
# Other *.bolt-on.bak files outside the mod data folder are left untouched.
# Logs under <Root>\logs are kept so the player can still read them.
# It refuses to run without -Force.

param(
    [Alias("GamePath")]
    [string]$Root = "C:\Larp",
    [switch]$Force
)

$ErrorActionPreference = "Stop"

function Get-FullPath([string]$Path) {
    if (-not [System.IO.Path]::IsPathRooted($Path)) {
        $Path = Join-Path (Get-Location).ProviderPath $Path
    }
    return [System.IO.Path]::GetFullPath($Path)
}

function Clear-ReadOnly([string]$Path) {
    if (Test-Path -LiteralPath $Path -PathType Leaf) {
        $item = Get-Item -LiteralPath $Path -Force
        if ($item.IsReadOnly) {
            $item.IsReadOnly = $false
        }
    }
}

function Assert-InsideRoot([string]$Path, [string]$RootFull) {
    $full = [System.IO.Path]::GetFullPath($Path)
    $prefix = $RootFull.TrimEnd("\") + "\"
    if (-not $full.StartsWith($prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "refusing to touch a path outside the game folder: $full"
    }
    return $full
}

try {
    if (-not $Force) {
        [Console]::Error.WriteLine("uninstall-mod.ps1: refused: add -Force to remove Bolt-On from $Root")
        exit 1
    }
    $RootFull = Get-FullPath $Root
    if (-not (Test-Path -LiteralPath $RootFull -PathType Container)) {
        throw "game folder not found: $RootFull"
    }
    $RootFull = (Get-Item -LiteralPath $RootFull).FullName
    $dataDir = Assert-InsideRoot (Join-Path $RootFull "mods\BoltOn") $RootFull
    $targetDll = Assert-InsideRoot (Join-Path $RootFull "bin\mods\BoltOn.dll") $RootFull
    $legacyDll = Assert-InsideRoot (Join-Path $RootFull "mods\BoltOn.dll") $RootFull
    $modsIni = Assert-InsideRoot (Join-Path $RootFull "mods.ini") $RootFull

    # Restore only the mods.ini backup made by install-mod.ps1. Other
    # *.bolt-on.bak files in the game folder may belong to the player or to
    # another mod and are never restored or deleted here.
    $modsIniBackup = Assert-InsideRoot ($modsIni + ".bolt-on.bak") $RootFull
    if (Test-Path -LiteralPath $modsIniBackup -PathType Leaf) {
        Clear-ReadOnly $modsIni
        Copy-Item -LiteralPath $modsIniBackup -Destination $modsIni -Force
        Remove-Item -LiteralPath $modsIniBackup -Force
        Write-Output "restored $modsIni"
    }

    if (Test-Path -LiteralPath $targetDll -PathType Leaf) {
        Clear-ReadOnly $targetDll
        Remove-Item -LiteralPath $targetDll -Force
        Write-Output "removed $targetDll"
    }
    if (Test-Path -LiteralPath $legacyDll -PathType Leaf) {
        Clear-ReadOnly $legacyDll
        Remove-Item -LiteralPath $legacyDll -Force
        Write-Output "removed $legacyDll"
    }
    $binMods = Assert-InsideRoot (Join-Path $RootFull "bin\mods") $RootFull
    if ((Test-Path -LiteralPath $binMods -PathType Container) -and
        (@(Get-ChildItem -LiteralPath $binMods -Force -ErrorAction SilentlyContinue).Count -eq 0)) {
        Remove-Item -LiteralPath $binMods -Force
        Write-Output "removed $binMods"
    }

    if (Test-Path -LiteralPath $dataDir -PathType Container) {
        Get-ChildItem -LiteralPath $dataDir -Recurse -Force -File -ErrorAction SilentlyContinue | ForEach-Object {
            if ($_.IsReadOnly) {
                $_.IsReadOnly = $false
            }
        }
    }
    if (Test-Path -LiteralPath $dataDir) {
        Remove-Item -LiteralPath $dataDir -Recurse -Force
        Write-Output "removed $dataDir"
    }
    $modsDir = Assert-InsideRoot (Join-Path $RootFull "mods") $RootFull
    if ((Test-Path -LiteralPath $modsDir -PathType Container) -and
        (@(Get-ChildItem -LiteralPath $modsDir -Force -ErrorAction SilentlyContinue).Count -eq 0)) {
        Remove-Item -LiteralPath $modsDir -Force
        Write-Output "removed $modsDir"
    }

    if (Test-Path -LiteralPath $modsIni -PathType Leaf) {
        $lines = @(Get-Content -LiteralPath $modsIni -ErrorAction Stop)
        $kept = @()
        $removedKeys = 0
        foreach ($line in $lines) {
            if ($line -match '^\s*bolt_on\.') {
                $removedKeys += 1
            } else {
                $kept += $line
            }
        }
        if ($removedKeys -gt 0) {
            Clear-ReadOnly $modsIni
            $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
            [System.IO.File]::WriteAllLines($modsIni, [string[]]$kept, $utf8NoBom)
            Write-Output ("removed " + $removedKeys + " Bolt-On key(s) from " + $modsIni)
        }
    }

    Write-Output "uninstall complete: $RootFull"
} catch {
    [Console]::Error.WriteLine("uninstall-mod.ps1: " + $_.Exception.Message)
    exit 1
}

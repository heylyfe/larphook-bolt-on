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
#   <file>.bolt-on.bak backups made by install-mod.ps1 are restored to <file>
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

    # Restore backups that live outside the mod data folder before removing it.
    $backupFiles = @()
    if (Test-Path -LiteralPath $RootFull -PathType Container) {
        $backupFiles = @(Get-ChildItem -LiteralPath $RootFull -Recurse -File -Filter "*.bolt-on.bak" -ErrorAction SilentlyContinue)
    }
    foreach ($backup in $backupFiles) {
        $backupFull = [System.IO.Path]::GetFullPath($backup.FullName)
        if ($backupFull.StartsWith($dataDir + "\", [System.StringComparison]::OrdinalIgnoreCase)) {
            continue
        }
        $original = Assert-InsideRoot ($backupFull.Substring(0, $backupFull.Length - ".bolt-on.bak".Length)) $RootFull
        $parent = Split-Path -Parent $original
        if ($parent -and -not (Test-Path -LiteralPath $parent -PathType Container)) {
            New-Item -ItemType Directory -Path $parent -Force | Out-Null
        }
        Copy-Item -LiteralPath $backupFull -Destination $original -Force
        Remove-Item -LiteralPath $backupFull -Force
        Write-Output "restored $original"
    }

    if (Test-Path -LiteralPath $targetDll -PathType Leaf) {
        Remove-Item -LiteralPath $targetDll -Force
        Write-Output "removed $targetDll"
    }
    if (Test-Path -LiteralPath $legacyDll -PathType Leaf) {
        Remove-Item -LiteralPath $legacyDll -Force
        Write-Output "removed $legacyDll"
    }
    $binMods = Assert-InsideRoot (Join-Path $RootFull "bin\mods") $RootFull
    if ((Test-Path -LiteralPath $binMods -PathType Container) -and
        (@(Get-ChildItem -LiteralPath $binMods -Force -ErrorAction SilentlyContinue).Count -eq 0)) {
        Remove-Item -LiteralPath $binMods -Force
        Write-Output "removed $binMods"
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

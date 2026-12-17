# SPDX-License-Identifier: GPL-3.0-or-later
# Install the Bolt-On BBC-mods plugin into a LarpCity folder with PowerShell only.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\install-mod.ps1 -Root "C:\Larp"
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\install-mod.ps1 -Root "C:\Larp" -Force
#
# Layout installed (BBC-mods must already be in <Larp>\bin):
#   <Larp>\bin\mods\BoltOn.dll          plugin DLL (bbc_mod_init export)
#   <Larp>\mods\BoltOn\config.toml      active loadout (set 0 "Config file")
#   <Larp>\mods\BoltOn\config-attachment-models.toml  part -> game model table
#   <Larp>\mods\BoltOn\bolt-on-keys.ini fallback keybinds (used only for actions missing from settings.ini [keys])
#   <Larp>\mods\BoltOn\settings.ini  mod switch, only_listed, [extras], [guns] exceptions, [part_effects] overrides and [keys] (F8 toggles mod_enabled)
#   <Larp>\mods\BoltOn\assets\sounds\base\  one base shot + one base reload WAV
#   <Larp>\mods\BoltOn\assets\*.wav      54 recorded shot clips by gun name
#   <Larp>\mods\BoltOn\assets\reloads\*.wav  53 recorded reload clips
#   <Larp>\mods\BoltOn\assets\attachment_sounds\*.wav  863 recorded variants (content-optimized 22.05/32/44.1 kHz mono 16-bit)
#   <Larp>\mods\BoltOn\assets\models\<id>.glb  60 offline viewer part GLBs plus index.json
#   <Larp>\mods\BoltOn\stream\           empty stream folder checked by the runtime
#
# The plugin resolves every part to one of the 76 existing game model keys
# (direct model or closest geometry fallback) and fits that stock model box in
# game and in the editor. It builds filtered sound variants at runtime. The
# GLBs in assets\models are used by the offline browser viewer/icons and the
# model audit, not for in-game mesh injection. It does not install a
# gun-model bank or the old twelve-shot bank. A user may still drop an old GLB
# into assets\models\guns as an optional override.
#
# It does not change any game file. The launcher root is the folder that holds
# bin\larp.exe; BBC-mods puts xinput1_4.dll and bbc_mods.dll in <Larp>\bin.

param(
    [Alias("GamePath")]
    [string]$Root = "C:\Larp",
    [string]$Dll,
    [string]$Keys,
    [string]$Settings,
    [string]$Config,
    [string]$AttachmentModels,
    [switch]$Force
)

$ErrorActionPreference = "Stop"

function Backup-Existing([string]$Path) {
    if (Test-Path -LiteralPath $Path -PathType Leaf) {
        $backup = $Path + ".bolt-on.bak"
        if (-not (Test-Path -LiteralPath $backup)) {
            Copy-Item -LiteralPath $Path -Destination $backup -Force
        }
    }
}

function Copy-Wavs([string]$Source, [string]$Destination, [bool]$Overwrite) {
    if (-not (Test-Path -LiteralPath $Source -PathType Container)) {
        throw "sound clip folder not found: $Source"
    }
    if (-not (Test-Path -LiteralPath $Destination)) {
        New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    }
    Get-ChildItem -LiteralPath $Source -File | Where-Object { $_.Extension -ieq ".wav" } | ForEach-Object {
        $target = Join-Path $Destination $_.Name
        if ($Overwrite -or -not (Test-Path -LiteralPath $target)) {
            Copy-Item -LiteralPath $_.FullName -Destination $target -Force
        }
    }
}

function Copy-Tree([string]$Source, [string]$Destination, [bool]$Overwrite) {
    if (-not (Test-Path -LiteralPath $Source -PathType Container)) {
        return
    }
    if (-not (Test-Path -LiteralPath $Destination)) {
        New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    }
    $sourceFull = [System.IO.Path]::GetFullPath($Source)
    Get-ChildItem -LiteralPath $sourceFull -Recurse -File | ForEach-Object {
        $relative = $_.FullName.Substring($sourceFull.Length).TrimStart('\')
        $target = Join-Path $Destination $relative
        $parent = Split-Path -Parent $target
        if (-not (Test-Path -LiteralPath $parent)) {
            New-Item -ItemType Directory -Path $parent -Force | Out-Null
        }
        if ($Overwrite -or -not (Test-Path -LiteralPath $target)) {
            Copy-Item -LiteralPath $_.FullName -Destination $target -Force
        }
    }
}

try {
    $repo = Split-Path -Parent $PSScriptRoot
    $releaseDll = Join-Path $repo "bin\mods\BoltOn.dll"
    $releaseData = Join-Path $repo "mods\BoltOn"
    $hasSourceTree = Test-Path -LiteralPath (Join-Path $repo "native\bolt-on-mod\Cargo.toml") -PathType Leaf
    $releaseLayout = -not $hasSourceTree
    $dataSource = if ($releaseLayout) { $releaseData } else { $repo }
    if ($releaseLayout) {
        if (-not $Dll) {
            if (-not (Test-Path -LiteralPath $releaseDll -PathType Leaf)) {
                throw "release package is incomplete: missing bin\mods\BoltOn.dll"
            }
            $Dll = $releaseDll
        }
        $releaseFiles = @(
            @{ Path = (Join-Path $releaseData "settings.ini"); Label = "mods\BoltOn\settings.ini"; Given = $Settings },
            @{ Path = (Join-Path $releaseData "bolt-on-keys.ini"); Label = "mods\BoltOn\bolt-on-keys.ini"; Given = $Keys },
            @{ Path = (Join-Path $releaseData "config.toml"); Label = "mods\BoltOn\config.toml"; Given = $Config },
            @{ Path = (Join-Path $releaseData "config-attachment-models.toml"); Label = "mods\BoltOn\config-attachment-models.toml"; Given = $AttachmentModels }
        )
        foreach ($item in $releaseFiles) {
            if (-not $item.Given -and -not (Test-Path -LiteralPath $item.Path -PathType Leaf)) {
                throw ("release package is incomplete: missing " + $item.Label)
            }
        }
        if (-not (Test-Path -LiteralPath (Join-Path $releaseData "assets") -PathType Container)) {
            throw "release package is incomplete: missing mods\BoltOn\assets"
        }
    } elseif (-not $Dll) {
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
        $Keys = Join-Path $dataSource "bolt-on-keys.ini"
    }
    if (-not [System.IO.Path]::IsPathRooted($Keys)) {
        $Keys = Join-Path (Get-Location).ProviderPath $Keys
    }
    $Keys = [System.IO.Path]::GetFullPath($Keys)
    if (-not (Test-Path -LiteralPath $Keys -PathType Leaf)) {
        throw "keybind file not found: $Keys"
    }

    if (-not $Settings) {
        $Settings = Join-Path $dataSource "settings.ini"
    }
    if (-not [System.IO.Path]::IsPathRooted($Settings)) {
        $Settings = Join-Path (Get-Location).ProviderPath $Settings
    }
    $Settings = [System.IO.Path]::GetFullPath($Settings)
    if (-not (Test-Path -LiteralPath $Settings -PathType Leaf)) {
        throw "settings.ini not found: $Settings"
    }

    if (-not $Config) {
        $Config = Join-Path $dataSource "config.toml"
    }
    if (-not [System.IO.Path]::IsPathRooted($Config)) {
        $Config = Join-Path (Get-Location).ProviderPath $Config
    }
    $Config = [System.IO.Path]::GetFullPath($Config)
    if (-not (Test-Path -LiteralPath $Config -PathType Leaf)) {
        throw "config.toml not found: $Config"
    }

    if (-not $AttachmentModels) {
        $AttachmentModels = Join-Path $dataSource "config-attachment-models.toml"
    }
    if (-not [System.IO.Path]::IsPathRooted($AttachmentModels)) {
        $AttachmentModels = Join-Path (Get-Location).ProviderPath $AttachmentModels
    }
    $AttachmentModels = [System.IO.Path]::GetFullPath($AttachmentModels)
    if (-not (Test-Path -LiteralPath $AttachmentModels -PathType Leaf)) {
        throw "config-attachment-models.toml not found: $AttachmentModels"
    }

    if (-not [System.IO.Path]::IsPathRooted($Root)) {
        $Root = Join-Path (Get-Location).ProviderPath $Root
    }
    $Root = [System.IO.Path]::GetFullPath($Root)
    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        throw "LarpCity folder not found: $Root"
    }

    $bin = Join-Path $Root "bin"
    if (-not (Test-Path -LiteralPath $bin -PathType Container)) {
        throw "LarpCity bin folder not found: $bin"
    }
    $bbcMods = Join-Path $bin "bbc_mods.dll"
    if (-not (Test-Path -LiteralPath $bbcMods -PathType Leaf)) {
        Write-Warning "BBC-mods not found at $bbcMods. Install BBC-mods first (bin\xinput1_4.dll and bin\bbc_mods.dll)."
    }

    $mods = Join-Path $bin "mods"
    if (-not (Test-Path -LiteralPath $mods)) {
        New-Item -ItemType Directory -Path $mods -Force | Out-Null
    }
    $targetDll = Join-Path $mods "BoltOn.dll"
    $legacyDll = Join-Path $Root "mods\BoltOn.dll"
    if (($legacyDll -ne $targetDll) -and (Test-Path -LiteralPath $legacyDll -PathType Leaf)) {
        if (-not $Force) {
            throw "$legacyDll is an older Bolt-On copy. Add -Force to replace it."
        }
        Remove-Item -LiteralPath $legacyDll -Force
        Write-Output "removed old $legacyDll"
    }
    if ((Test-Path -LiteralPath $targetDll) -and -not $Force) {
        throw "$targetDll is already installed. Add -Force to replace it."
    }
    Backup-Existing (Join-Path $Root "mods.ini")
    Copy-Item -LiteralPath $Dll -Destination $targetDll -Force
    Write-Output "installed $targetDll"

    $data = Join-Path $Root "mods\BoltOn"
    if (-not (Test-Path -LiteralPath $data)) {
        New-Item -ItemType Directory -Path $data -Force | Out-Null
    }
    $stream = Join-Path $data "stream"
    if (-not (Test-Path -LiteralPath $stream)) {
        New-Item -ItemType Directory -Path $stream -Force | Out-Null
    }

    $targetKeys = Join-Path $data "bolt-on-keys.ini"
    if (-not (Test-Path -LiteralPath $targetKeys) -or $Force) {
        Backup-Existing $targetKeys
        Copy-Item -LiteralPath $Keys -Destination $targetKeys -Force
        Write-Output "installed $targetKeys"
    } else {
        Write-Output "kept existing $targetKeys (add -Force to replace it)"
    }

    $targetSettings = Join-Path $data "settings.ini"
    if (-not (Test-Path -LiteralPath $targetSettings) -or $Force) {
        Backup-Existing $targetSettings
        Copy-Item -LiteralPath $Settings -Destination $targetSettings -Force
        Write-Output "installed $targetSettings"
    } else {
        Write-Output "kept existing $targetSettings (add -Force to replace it)"
    }

    $targetConfig = Join-Path $data "config.toml"
    if (-not (Test-Path -LiteralPath $targetConfig) -or $Force) {
        Backup-Existing $targetConfig
        Copy-Item -LiteralPath $Config -Destination $targetConfig -Force
        Write-Output "installed $targetConfig"
    } else {
        Write-Output "kept existing $targetConfig (add -Force to replace it)"
    }

    $targetModels = Join-Path $data "config-attachment-models.toml"
    if (-not (Test-Path -LiteralPath $targetModels) -or $Force) {
        Backup-Existing $targetModels
        Copy-Item -LiteralPath $AttachmentModels -Destination $targetModels -Force
        Write-Output "installed $targetModels"
    } else {
        Write-Output "kept existing $targetModels (add -Force to replace it)"
    }

    if ($releaseLayout) {
        Copy-Tree (Join-Path $releaseData "assets") (Join-Path $data "assets") $Force.IsPresent
        Write-Output "installed packaged data in $data"
    } else {
        $modelsSource = Join-Path $repo "assets\models"
        if (Test-Path -LiteralPath $modelsSource -PathType Container) {
            $modelsTarget = Join-Path $data "assets\models"
            if (-not (Test-Path -LiteralPath $modelsTarget)) {
                New-Item -ItemType Directory -Path $modelsTarget -Force | Out-Null
            }
            Get-ChildItem -LiteralPath $modelsSource -File | ForEach-Object {
                $target = Join-Path $modelsTarget $_.Name
                if ($Force -or -not (Test-Path -LiteralPath $target)) {
                    Backup-Existing $target
                    Copy-Item -LiteralPath $_.FullName -Destination $target -Force
                }
            }
            Write-Output "installed part models in $modelsTarget"
        }
        Copy-Tree (Join-Path $repo "assets\sounds\base") (Join-Path $data "assets\sounds\base") $Force.IsPresent
        Copy-Wavs (Join-Path $repo "sound-clips") (Join-Path $data "assets") $Force.IsPresent
        Copy-Wavs (Join-Path $repo "sound-clips\reloads") (Join-Path $data "assets\reloads") $Force.IsPresent
        Copy-Wavs (Join-Path $repo "sound-clips\attachment_sounds") (Join-Path $data "assets\attachment_sounds") $Force.IsPresent
        Copy-Tree (Join-Path $repo "SideArmSounds") (Join-Path $data "SideArmSounds") $Force.IsPresent
        Copy-Tree (Join-Path $repo "PistolReloads") (Join-Path $data "PistolReloads") $Force.IsPresent
        Write-Output "installed data in $data"
    }

    Write-Output "Start LarpCity through BBC-mods (bin\xinput1_4.dll + bin\bbc_mods.dll)."
    Write-Output "In the pause menu open Mod Settings > Bolt-On. Log: $Root\logs\bbc-mods.log and $Root\logs\bolt-on.log"
} catch {
    [Console]::Error.WriteLine("install-mod.ps1: " + $_.Exception.Message)
    exit 1
}

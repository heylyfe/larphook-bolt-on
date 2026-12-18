# SPDX-License-Identifier: GPL-3.0-or-later
# Check a Bolt-On install at any time:
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\doctor.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\doctor.ps1 -Root "C:\Larp"
#
# Prints plain lines marked OK, WARN or FAIL. Every WARN or FAIL line ends with
# a FIX hint. Exits 1 when any line is FAIL, else 0. It only reads files.

param(
    [string]$Root = "C:\Larp"
)

$ErrorActionPreference = "Stop"
$script:Lines = New-Object System.Collections.ArrayList
$script:HasFail = $false

function Add-Status([string]$Level, [string]$Message, [string]$Fix) {
    if ($Level -eq "FAIL") {
        $script:HasFail = $true
    }
    if ($Fix) {
        [void]$script:Lines.Add("$Level ${Message} - FIX: $Fix")
    } else {
        [void]$script:Lines.Add("$Level $Message")
    }
}

function Show-DoctorResult {
    foreach ($line in $script:Lines) {
        Write-Output $line
    }
    if ($script:HasFail) {
        exit 1
    }
    exit 0
}

function Strip-Comment([string]$Line) {
    $inQuote = $false
    $out = New-Object System.Text.StringBuilder
    for ($i = 0; $i -lt $Line.Length; $i += 1) {
        $ch = $Line[$i]
        if ($ch -eq '"') {
            $inQuote = -not $inQuote
        }
        if (-not $inQuote -and ($ch -eq '#' -or $ch -eq ';')) {
            break
        }
        [void]$out.Append($ch)
    }
    return $out.ToString()
}

function Unquote-ConfigValue([string]$Value) {
    $trimmed = $Value.Trim()
    if ($trimmed.Length -ge 2 -and $trimmed.StartsWith('"') -and $trimmed.EndsWith('"')) {
        return $trimmed.Substring(1, $trimmed.Length - 2)
    }
    throw "expected a quoted string, got '$trimmed'"
}

function Read-LoadoutConfig([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "file not found"
    }
    $lines = @(Get-Content -LiteralPath $Path -ErrorAction Stop)
    $section = ""
    $family = $null
    $version = $null
    $items = @()
    $seenSlots = @{}
    $seenTables = @{}
    $validSlots = @("muzzle", "barrel", "optic", "underbarrel", "laser", "magazine", "stock", "ammo", "charm", "paint", "bipod", "bayonet", "flashlight", "grenade_launcher")
    $knownFamilies = @("pistol", "smg", "rifle", "sniper", "lmg", "shotgun")
    $lineNo = 0
    foreach ($raw in $lines) {
        $lineNo += 1
        $clean = (Strip-Comment $raw).Trim()
        if (-not $clean) {
            continue
        }
        if ($clean.StartsWith("[")) {
            if (-not $clean.EndsWith("]") -or $clean.Length -lt 2) {
                throw "line ${lineNo}: bad section header '$clean'"
            }
            $section = $clean.Substring(1, $clean.Length - 2).Trim()
            if (@("items", "gun_slots", "guns", "gun_ids", "optic_zoom") -contains $section) {
                if ($seenTables.ContainsKey($section)) {
                    throw "config: duplicate $section table"
                }
                $seenTables[$section] = $true
            }
            continue
        }
        $eq = $clean.IndexOf("=")
        if ($eq -lt 1) {
            throw "line ${lineNo}: expected key = value"
        }
        $key = $clean.Substring(0, $eq).Trim().Trim('"')
        $value = $clean.Substring($eq + 1).Trim()
        if ($section -eq "") {
            if ($key -eq "family") {
                $family = Unquote-ConfigValue $value
            } elseif ($key -eq "version") {
                $parsed = 0
                if (-not [int]::TryParse($value, [ref]$parsed)) {
                    throw "line ${lineNo}: version is not a number"
                }
                $version = $parsed
            }
        } elseif ($section -eq "items") {
            $slot = $key
            if ($validSlots -notcontains $slot) {
                throw "line ${lineNo}: unknown slot '$slot'"
            }
            if ($seenSlots.ContainsKey($slot)) {
                throw "line ${lineNo}: duplicate item slot '$slot'"
            }
            $seenSlots[$slot] = $true
            $id = Unquote-ConfigValue $value
            $items += [pscustomobject]@{ Slot = $slot; Id = $id; Line = $lineNo }
        }
    }
    if ($null -ne $version -and $version -ne 1) {
        throw "config version $version is not 1"
    }
    if (-not $family) {
        throw "missing family"
    }
    if ($knownFamilies -notcontains $family) {
        throw "unknown family '$family'"
    }
    foreach ($entry in $items) {
        $slot = $entry.Slot
        $id = $entry.Id
        if ($script:PartSlots.Count -gt 0) {
            if (-not $script:PartSlots.ContainsKey($id)) {
                throw "line $($entry.Line): no item '$id'"
            }
            if ($script:PartSlots[$id] -ne $slot) {
                throw "line $($entry.Line): '$id' is not a $slot"
            }
        } elseif (-not $id.StartsWith($slot + ".")) {
            throw "line $($entry.Line): '$id' is not a $slot"
        }
        if ($script:SlotFamilies.ContainsKey($slot) -and ($script:SlotFamilies[$slot] -notcontains $family)) {
            throw "line $($entry.Line): '$id' does not fit a $family"
        }
    }
    return "valid (family $family, $($items.Count) items)"
}

function Test-KeyName([string]$Name) {
    $upper = $Name.Trim().ToUpperInvariant()
    if (-not $upper) {
        return $false
    }
    if ($upper.Length -eq 1 -and $upper -match '^[A-Z0-9]$') {
        return $true
    }
    $fixed = @(
        "SPACE", "ENTER", "RETURN", "TAB", "ESC", "ESCAPE", "BACKSPACE",
        "SHIFT", "CTRL", "CONTROL", "ALT", "UP", "DOWN", "LEFT", "RIGHT",
        "PAGEUP", "PAGEDOWN", "HOME", "END", "INSERT", "DELETE", "+", "-", "PLUS", "MINUS"
    )
    if ($fixed -contains $upper) {
        return $true
    }
    if ($upper -match '^F([0-9]{1,2})$') {
        $n = [int]$Matches[1]
        return ($n -ge 1 -and $n -le 24)
    }
    if ($upper -match '^0X([0-9A-F]{1,2})$') {
        $v = [Convert]::ToInt32($Matches[1], 16)
        return ($v -ge 1 -and $v -le 254)
    }
    return $false
}

function Test-ModelKeyText([string]$Text) {
    $trimmed = $Text.Trim()
    if (-not $trimmed -or $trimmed -ieq "auto" -or $trimmed -ieq "gun") {
        return $true
    }
    $clean = $trimmed.Replace("_", "")
    $number = [uint64]0
    if ($clean.StartsWith("0x") -or $clean.StartsWith("0X")) {
        $hex = $clean.Substring(2)
        if ($hex -notmatch '^[0-9A-Fa-f]+$') {
            return $false
        }
        try {
            $number = [Convert]::ToUInt64($hex, 16)
        } catch {
            return $false
        }
        return ($number -ne 0)
    }
    if ([uint64]::TryParse($clean, [ref]$number)) {
        return ($number -ne 0)
    }
    return $false
}

function Read-KeyBinds([string]$SettingsPath, [string]$FallbackPath) {
    # Built-in defaults. Optional keys removed from the shipped settings.ini
    # still work at these defaults and can be added back to [keys] by name.
    $keys = [ordered]@{
        open_editor = "F1"
        toggle = "F2"
        reload = "F3"
        selfcheck = "F5"
        dump_boxes = "F7"
        quick_cycle = "F9"
        stats_readout = "F10"
        editor_up = "Up"
        editor_down = "Down"
        editor_left = "Left"
        editor_right = "Right"
        editor_stage = "Enter"
        editor_remove = "Backspace"
        editor_compare = "C"
        editor_photo = "P"
        editor_card = "L"
        editor_background = "B"
        editor_save = "S"
        editor_escape = "Esc"
        editor_zoom_in = "+"
        editor_zoom_out = "-"
    }
    $mainActions = @("open_editor", "toggle", "reload", "selfcheck", "dump_boxes", "quick_cycle", "stats_readout")
    $provided = @{}
    $warnings = @()
    $settingsFound = Test-Path -LiteralPath $SettingsPath -PathType Leaf
    $fallbackFound = Test-Path -LiteralPath $FallbackPath -PathType Leaf
    if (-not $settingsFound -and -not $fallbackFound) {
        return [pscustomobject]@{
            Valid = $false
            Summary = "settings.ini [keys] and bolt-on-keys.ini not found; mod uses defaults (open_editor=F1, toggle=F2, reload=F3, selfcheck=F5, dump_boxes=F7, quick_cycle=F9, stats_readout=F10; editor keys use defaults)"
        }
    }
    $usedSettings = $false
    $usedFallback = $false
    if ($settingsFound) {
        try {
            $lines = @(Get-Content -LiteralPath $SettingsPath -ErrorAction Stop)
        } catch {
            return [pscustomobject]@{
                Valid = $false
                Summary = "cannot read settings.ini ($($_.Exception.Message)); mod uses defaults"
            }
        }
        $section = ""
        $lineNo = 0
        $seenSettings = @{}
        foreach ($raw in $lines) {
            $lineNo += 1
            $clean = (Strip-Comment $raw).Trim()
            if (-not $clean) {
                continue
            }
            if ($clean.StartsWith("[")) {
                if ($clean.EndsWith("]") -and $clean.Length -ge 2) {
                    $section = $clean.Substring(1, $clean.Length - 2).Trim().ToLowerInvariant()
                } else {
                    $section = ""
                    $warnings += "settings.ini [keys] line ${lineNo}: bad section header '$clean'; ignored"
                }
                continue
            }
            if ($section -ne "keys") {
                continue
            }
            $eq = $clean.IndexOf("=")
            if ($eq -lt 1) {
                $warnings += "settings.ini [keys] line ${lineNo}: expected action = key"
                continue
            }
            $action = $clean.Substring(0, $eq).Trim().ToLowerInvariant()
            $value = $clean.Substring($eq + 1).Trim()
            if ($seenSettings.ContainsKey($action)) {
                $warnings += "settings.ini [keys] line ${lineNo}: duplicate action '$action'; later value wins when valid"
            }
            $seenSettings[$action] = $true
            $usedSettings = $true
            if ($action -eq "stand_in_model") {
                $provided[$action] = $true
                if (-not (Test-ModelKeyText $value)) {
                    $warnings += "bad model key '$value' for stand_in_model; keeping the gun model key"
                }
                continue
            }
            if ($action -eq "mod_toggle") {
                $provided[$action] = $true
                $upperFixed = $value.Trim().ToUpperInvariant()
                if (-not ($upperFixed -match '^F0*8$' -or $upperFixed -match '^0X0*77$')) {
                    $warnings += "mod_toggle is fixed to F8; keeping F8"
                }
                continue
            }
            if (-not $keys.Contains($action)) {
                $warnings += "unknown action '$action' in settings.ini [keys]"
                continue
            }
            $provided[$action] = $true
            $upperValue = $value.Trim().ToUpperInvariant()
            if ($upperValue -match '^F0*8$' -or $upperValue -match '^0X0*77$') {
                $warnings += "$action cannot use F8; keeping default $($keys[$action])"
                continue
            }
            if (-not (Test-KeyName $value)) {
                $warnings += "unknown key '$value' for $action; keeping default $($keys[$action])"
                continue
            }
            $keys[$action] = $upperValue
        }
    }
    if ($fallbackFound) {
        try {
            $lines = @(Get-Content -LiteralPath $FallbackPath -ErrorAction Stop)
        } catch {
            $warnings += "cannot read bolt-on-keys.ini ($($_.Exception.Message)); mod uses defaults for missing actions"
            $lines = @()
        }
        $lineNo = 0
        $seenFallback = @{}
        foreach ($raw in $lines) {
            $lineNo += 1
            $clean = (Strip-Comment $raw).Trim()
            if (-not $clean) {
                continue
            }
            if ($clean.StartsWith("[")) {
                if (-not ($clean.EndsWith("]") -and $clean.Length -ge 2)) {
                    if (-not $settingsFound) {
                        $warnings += "line ${lineNo}: bad section header '$clean'; ignored"
                    }
                }
                continue
            }
            $eq = $clean.IndexOf("=")
            if ($eq -lt 1) {
                if (-not $settingsFound) {
                    $warnings += "line ${lineNo}: expected action = key"
                }
                continue
            }
            $action = $clean.Substring(0, $eq).Trim().ToLowerInvariant()
            if ($provided.ContainsKey($action)) {
                continue
            }
            if ($seenFallback.ContainsKey($action)) {
                $warnings += "line ${lineNo}: duplicate action '$action'; later value wins when valid"
            }
            $seenFallback[$action] = $true
            $value = $clean.Substring($eq + 1).Trim()
            $usedFallback = $true
            if ($action -eq "stand_in_model") {
                $provided[$action] = $true
                if (-not (Test-ModelKeyText $value)) {
                    $warnings += "bad model key '$value' for stand_in_model; keeping the gun model key"
                }
                continue
            }
            if ($action -eq "mod_toggle") {
                $provided[$action] = $true
                $upperFixed = $value.Trim().ToUpperInvariant()
                if (-not ($upperFixed -match '^F0*8$' -or $upperFixed -match '^0X0*77$')) {
                    $warnings += "mod_toggle is fixed to F8; keeping F8"
                }
                continue
            }
            if (-not $keys.Contains($action)) {
                $warnings += "unknown action '$action'"
                continue
            }
            $provided[$action] = $true
            $upperValue = $value.Trim().ToUpperInvariant()
            if ($upperValue -match '^F0*8$' -or $upperValue -match '^0X0*77$') {
                $warnings += "$action cannot use F8; keeping default $($keys[$action])"
                continue
            }
            if (-not (Test-KeyName $value)) {
                $warnings += "unknown key '$value' for $action; keeping default $($keys[$action])"
                continue
            }
            $keys[$action] = $upperValue
        }
    }
    $sources = @()
    if ($usedSettings) {
        $sources += "settings.ini [keys]"
    }
    if ($usedFallback) {
        $sources += "bolt-on-keys.ini"
    }
    if ($sources.Count -eq 0) {
        $sources += "defaults"
    }
    $sourceLabel = $sources -join " + "
    for ($i = 0; $i -lt $mainActions.Count; $i += 1) {
        for ($j = $i + 1; $j -lt $mainActions.Count; $j += 1) {
            if ($keys[$mainActions[$i]] -eq $keys[$mainActions[$j]]) {
                $warnings += "$($mainActions[$i]) and $($mainActions[$j]) both use key $($keys[$mainActions[$i]])"
            }
        }
    }
    $summary = "open_editor=$($keys["open_editor"]), toggle=$($keys["toggle"]), reload=$($keys["reload"]), selfcheck=$($keys["selfcheck"]), dump_boxes=$($keys["dump_boxes"]), quick_cycle=$($keys["quick_cycle"]), stats_readout=$($keys["stats_readout"]) ($sourceLabel)"
    if ($warnings.Count -gt 0) {
        return [pscustomobject]@{
            Valid = $false
            Summary = "fallback: $($warnings[0]); keys used: $summary"
        }
    }
    return [pscustomobject]@{ Valid = $true; Summary = "valid ($summary)" }
}

try {
    $Root = $Root.Trim().Trim('"')
    if (-not [System.IO.Path]::IsPathRooted($Root)) {
        $Root = Join-Path (Get-Location).ProviderPath $Root
    }
    $Root = [System.IO.Path]::GetFullPath($Root)
    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        Add-Status "FAIL" "game root: $Root not found" "Pass the LarpCity folder that holds bin\larp.exe, for example tools\doctor.ps1 -Root `"C:\Larp`"."
        Show-DoctorResult
    }
    $bin = Join-Path $Root "bin"
    if (-not (Test-Path -LiteralPath $bin -PathType Container)) {
        Add-Status "FAIL" "game root: $Root has no bin folder" "Pass the LarpCity folder that holds bin\larp.exe, for example tools\doctor.ps1 -Root `"C:\Larp`"."
        Show-DoctorResult
    }

    $larpExe = Join-Path $bin "larp.exe"
    if (Test-Path -LiteralPath $larpExe -PathType Leaf) {
        Add-Status "OK" "game root: $Root (bin\larp.exe found)" ""
    } else {
        Add-Status "WARN" "game root: $Root exists but bin\larp.exe was not found" "Pass the LarpCity folder that holds bin\larp.exe with -Root."
    }

    $bbcDll = Join-Path $bin "bbc_mods.dll"
    $bbcXinput = Join-Path $bin "xinput1_4.dll"
    if ((Test-Path -LiteralPath $bbcDll -PathType Leaf) -and (Test-Path -LiteralPath $bbcXinput -PathType Leaf)) {
        Add-Status "OK" "BBC-mods: bin\xinput1_4.dll and bin\bbc_mods.dll present" ""
    } else {
        Add-Status "WARN" "BBC-mods: bin\xinput1_4.dll or bin\bbc_mods.dll is missing in $bin" "Install BBC-mods into $bin before starting LarpCity through BBC-mods."
    }

    $dllPath = Join-Path $bin "mods\BoltOn.dll"
    $altDllPath = Join-Path $Root "mods\BoltOn.dll"
    $hasPrimaryDll = (Test-Path -LiteralPath $dllPath -PathType Leaf) -and ((Get-Item -LiteralPath $dllPath).Length -gt 0)
    $hasAltDll = (Test-Path -LiteralPath $altDllPath -PathType Leaf) -and ((Get-Item -LiteralPath $altDllPath).Length -gt 0)
    if ($hasPrimaryDll) {
        Add-Status "OK" "mod DLL: $dllPath" ""
    } elseif ($hasAltDll) {
        Add-Status "OK" "mod DLL: $altDllPath (alternate drop folder)" ""
    } else {
        Add-Status "FAIL" "mod DLL: missing or empty $dllPath" "Run tools\install-mod.ps1 -Root `"$Root`" -Force (or tools\START-HERE.ps1)."
    }
    if ($hasPrimaryDll -and $hasAltDll) {
        Add-Status "WARN" "mod DLL: two BoltOn.dll copies found in bin\mods and mods" "Remove one copy. BBC-mods loads both folders, so keep only $dllPath and delete $altDllPath."
    }

    $data = Join-Path $Root "mods\BoltOn"
    $folderChecks = @(
        @{ Label = "mods\BoltOn"; Path = $data },
        @{ Label = "stream"; Path = (Join-Path $data "stream") },
        @{ Label = "assets\models"; Path = (Join-Path $data "assets\models") },
        @{ Label = "assets\sounds\base"; Path = (Join-Path $data "assets\sounds\base") },
        @{ Label = "assets\reloads"; Path = (Join-Path $data "assets\reloads") },
        @{ Label = "assets\attachment_sounds"; Path = (Join-Path $data "assets\attachment_sounds") }
    )
    $missingFolders = @()
    foreach ($folder in $folderChecks) {
        if (-not (Test-Path -LiteralPath $folder.Path -PathType Container)) {
            $missingFolders += $folder.Label
        }
    }
    if ($missingFolders.Count -eq 0) {
        Add-Status "OK" "mod folders: mods\BoltOn, stream, assets\models, assets\sounds\base, assets\reloads, assets\attachment_sounds" ""
    } else {
        Add-Status "FAIL" ("mod folders: missing " + ($missingFolders -join ", ")) "Run tools\install-mod.ps1 -Root `"$Root`" -Force to restore the data files."
    }

    $repo = Split-Path -Parent $PSScriptRoot
    $cataloguePath = Join-Path $repo "tools\bolt-on-gui\catalogue.json"
    $script:PartSlots = @{}
    $script:SlotFamilies = @{}
    $catalogue = $null
    if (Test-Path -LiteralPath $cataloguePath -PathType Leaf) {
        try {
            $catalogue = Get-Content -LiteralPath $cataloguePath -Raw | ConvertFrom-Json
            foreach ($entry in $catalogue.items) {
                $script:PartSlots[[string]$entry.id] = [string]$entry.slot
            }
            if ($catalogue.families) {
                foreach ($prop in $catalogue.families.PSObject.Properties) {
                    $script:SlotFamilies[$prop.Name] = @($prop.Value)
                }
            }
        } catch {
            $catalogue = $null
        }
    }

    $configPath = Join-Path $data "config.toml"
    $configOk = $false
    if (-not (Test-Path -LiteralPath $configPath -PathType Leaf)) {
        Add-Status "WARN" "config: config.toml missing; mod falls back to the Stock set" "Restore it with tools\install-mod.ps1 -Root `"$Root`" -Force, or edit it in the editor."
    } else {
        try {
            $configSummary = Read-LoadoutConfig $configPath
            $configOk = $true
            Add-Status "OK" "config: $configSummary" ""
        } catch {
            $reason = $_.Exception.Message
            Add-Status "WARN" "config: invalid ($reason); mod falls back to the Stock set" "Fix $configPath or restore it with tools\install-mod.ps1 -Root `"$Root`" -Force; the game keeps running with the Stock set."
        }
    }

    $settingsPath = Join-Path $data "settings.ini"
    $keysPath = Join-Path $data "bolt-on-keys.ini"
    $partEffectLines = 0
    $extrasBadge = "on"
    $extrasPhoto = "off"
    $extrasCard = "off"
    $extrasBad = @()
    if (Test-Path -LiteralPath $settingsPath -PathType Leaf) {
        $inPartEffects = $false
        $inExtras = $false
        $lineNo = 0
        foreach ($raw in (Get-Content -LiteralPath $settingsPath -ErrorAction SilentlyContinue)) {
            $lineNo += 1
            $clean = (Strip-Comment $raw).Trim()
            if (-not $clean) {
                continue
            }
            if ($clean.StartsWith("[")) {
                if ($clean.EndsWith("]") -and $clean.Length -ge 2) {
                    $sectionName = $clean.Substring(1, $clean.Length - 2).Trim().ToLowerInvariant()
                    $inPartEffects = ($sectionName -eq "part_effects")
                    $inExtras = ($sectionName -eq "extras")
                } else {
                    $inPartEffects = $false
                    $inExtras = $false
                }
                continue
            }
            if ($inPartEffects -and $clean.Contains("=")) {
                $partEffectLines += 1
            }
            if ($inExtras -and $clean.Contains("=")) {
                $eq = $clean.IndexOf("=")
                $extraKey = $clean.Substring(0, $eq).Trim().ToLowerInvariant()
                $extraValue = $clean.Substring($eq + 1).Trim()
                if (@("badge", "photo_mode", "loadout_card") -contains $extraKey) {
                    if ($extraValue -eq "1" -or $extraValue -eq "0") {
                        $state = if ($extraValue -eq "1") { "on" } else { "off" }
                        if ($extraKey -eq "badge") { $extrasBadge = $state }
                        elseif ($extraKey -eq "photo_mode") { $extrasPhoto = $state }
                        else { $extrasCard = $state }
                    } else {
                        $extrasBad += "line ${lineNo} bad value for $extraKey"
                    }
                }
            }
        }
    }
    if ($partEffectLines -eq 0) {
        Add-Status "OK" "part effects: built-in defaults (no overrides in settings.ini)" ""
    } else {
        Add-Status "OK" "part effects: $partEffectLines override line(s) in settings.ini" ""
    }
    if ($extrasBad.Count -gt 0) {
        Add-Status "WARN" "extras: badge=$extrasBadge, photo_mode=$extrasPhoto, loadout_card=$extrasCard ($($extrasBad -join '; '))" "Fix [extras] in $settingsPath (1 = on, 0 = off) or restore with tools\install-mod.ps1 -Root `"$Root`" -Force; missing badge defaults on, photo_mode and loadout_card default off."
    } else {
        Add-Status "OK" "extras: badge=$extrasBadge, photo_mode=$extrasPhoto, loadout_card=$extrasCard" ""
    }
    $keyResult = Read-KeyBinds $settingsPath $keysPath
    $keysOk = $keyResult.Valid
    if ($keysOk) {
        Add-Status "OK" "keys: $($keyResult.Summary)" ""
    } else {
        Add-Status "WARN" "keys: $($keyResult.Summary)" "Fix [keys] in $settingsPath (or the fallback $keysPath) with tools\install-mod.ps1 -Root `"$Root`" -Force; the mod keeps the built-in defaults F1/F2/F3/F5/F7/F9/F10."
    }

    $modelsDir = Join-Path $data "assets\models"
    $modelCount = 0
    if (Test-Path -LiteralPath $modelsDir -PathType Container) {
        $modelCount = @(Get-ChildItem -LiteralPath $modelsDir -Filter "*.glb" -File -ErrorAction SilentlyContinue).Count
    }
    $expectedModels = 70
    $sourceModelsDir = Join-Path $repo "assets\models"
    if (Test-Path -LiteralPath $sourceModelsDir -PathType Container) {
        $expectedModels = @(Get-ChildItem -LiteralPath $sourceModelsDir -Filter "*.glb" -File -ErrorAction SilentlyContinue).Count
    }
    $indexCount = 0
    $indexPath = Join-Path $modelsDir "index.json"
    if (Test-Path -LiteralPath $indexPath -PathType Leaf) {
        try {
            $indexData = Get-Content -LiteralPath $indexPath -Raw | ConvertFrom-Json
            $indexCount = @($indexData.models).Count
        } catch {
            $indexCount = 0
        }
    }
    $modelRows = 0
    $modelsConfigPath = Join-Path $data "config-attachment-models.toml"
    if (Test-Path -LiteralPath $modelsConfigPath -PathType Leaf) {
        $inModels = $false
        foreach ($raw in (Get-Content -LiteralPath $modelsConfigPath -ErrorAction SilentlyContinue)) {
            $clean = (Strip-Comment $raw).Trim()
            if (-not $clean) {
                continue
            }
            if ($clean.StartsWith("[")) {
                $inModels = ($clean -eq "[models]")
                continue
            }
            if ($inModels -and $clean.Contains("=")) {
                $modelRows += 1
            }
        }
    }
    $expectedRows = 58
    $sourceModelsConfig = Join-Path $repo "config-attachment-models.toml"
    if (Test-Path -LiteralPath $sourceModelsConfig -PathType Leaf) {
        $expectedRows = 0
        $inModels = $false
        foreach ($raw in (Get-Content -LiteralPath $sourceModelsConfig -ErrorAction SilentlyContinue)) {
            $clean = (Strip-Comment $raw).Trim()
            if (-not $clean) {
                continue
            }
            if ($clean.StartsWith("[")) {
                $inModels = ($clean -eq "[models]")
                continue
            }
            if ($inModels -and $clean.Contains("=")) {
                $expectedRows += 1
            }
        }
    }
    if ($modelCount -gt 0 -and $modelCount -eq $expectedModels -and $modelRows -eq $expectedRows) {
        Add-Status "OK" "models: $modelCount model files, $indexCount index entries, $modelRows attachment model rows" ""
    } elseif ($modelCount -eq 0 -or $modelRows -eq 0) {
        Add-Status "FAIL" "models: $modelCount model files and $modelRows attachment model rows in $data" "Run tools\install-mod.ps1 -Root `"$Root`" -Force to restore assets\models and config-attachment-models.toml."
    } else {
        Add-Status "WARN" "models: $modelCount model files (expected $expectedModels), $indexCount index entries, $modelRows attachment model rows (expected $expectedRows)" "Run tools\install-mod.ps1 -Root `"$Root`" -Force to restore the full model set."
    }

    if ($catalogue) {
        $partsCount = @($catalogue.items).Count
        $defaultCount = @($catalogue.items | Where-Object { $_.default }).Count
        $addOnCount = $partsCount - $defaultCount
        Add-Status "OK" "parts: $partsCount catalogue items ($defaultCount stock defaults + $addOnCount add-on)" ""
    } else {
        Add-Status "WARN" "parts: catalogue.json not found beside tools\doctor.ps1" "Run the script from the repo: tools\doctor.ps1 -Root `"$Root`"."
    }

    $logPath = Join-Path $Root "logs\bolt-on.log"
    $logLines = @()
    if (Test-Path -LiteralPath $logPath -PathType Leaf) {
        $logSize = (Get-Item -LiteralPath $logPath).Length
        Add-Status "OK" "log: $logPath $logSize bytes" ""
        try {
            $logLines = @(Get-Content -LiteralPath $logPath -ErrorAction Stop)
        } catch {
            Add-Status "WARN" "log: cannot read $logPath ($($_.Exception.Message))" "Close LarpCity or check file permissions, then run doctor again."
        }
    } else {
        Add-Status "OK" "log: $logPath not created yet (0 bytes)" ""
    }

    $attachLines = @()
    foreach ($line in $logLines) {
        if ($line -match '(?i)attach:.*(missing|failed|skipped|odd|disabled|no stand-in|recipe has|fallback|error)') {
            $attachLines += $line
        }
    }
    if ($attachLines.Count -eq 0) {
        Add-Status "OK" "attach errors: none in bolt-on.log" ""
    } else {
        $lastAttach = @($attachLines | Select-Object -Last 5)
        Add-Status "WARN" "attach errors: $($attachLines.Count) line(s) in bolt-on.log; last $($lastAttach.Count) shown" "Read the attach lines below, check the fitted part model, and check the log; the mod keeps running."
        foreach ($line in $lastAttach) {
            [void]$script:Lines.Add("     $line")
        }
    }

    if ($configOk) {
        $configFallback = @($logLines | Where-Object { $_ -match '(?i)^Bolt-On:\s*config fallback' })
        if ($configFallback.Count -gt 0) {
            Add-Status "WARN" "config log: last start fell back to the Stock set ($($configFallback[$configFallback.Count - 1]))" "Read the log, fix the config problem, then press F3 in game or restart LarpCity."
        }
    }
    if ($keysOk) {
        $keysFallback = @($logLines | Where-Object { $_ -match '(?i)^Bolt-On:\s*keybinds:.*(not found|cannot read|unknown|bad|both use key|no keybind)' })
        if ($keysFallback.Count -gt 0) {
            Add-Status "WARN" "keys log: last start used fallback keys ($($keysFallback[$keysFallback.Count - 1]))" "Fix [keys] in $settingsPath or $keysPath, then press F3 in game or restart LarpCity."
        }
    }

    Show-DoctorResult
} catch {
    Add-Status "FAIL" "doctor error: $($_.Exception.Message)" "Check the path and run tools\doctor.ps1 -Root `"C:\Larp`" again."
    Show-DoctorResult
}

# SPDX-License-Identifier: GPL-3.0-or-later
# Read one LarpCity play-session log set and print PASS/FAIL/UNKNOWN per
# acceptance feature, with one next step for every FAIL or UNKNOWN.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\acceptance.ps1 -Root "C:\Larp"
#
# This script starts nothing and touches no game files. It only reads:
#   <Root>\logs\bolt-on.log
#   <Root>\logs\bolt-on-selfcheck.log
#   <Root>\logs\bolt-on-model-boxes.json
#   <Root>\mods.ini
# and writes the report to <Root>\logs\bolt-on-acceptance.txt.

param(
    [string]$Root = "C:\Larp",
    [string]$OutFile = ""
)

$ErrorActionPreference = "Stop"

function Read-TextFile([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $null
    }
    try {
        return [System.IO.File]::ReadAllText($Path)
    } catch {
        return $null
    }
}

function Split-Lines([string]$Text) {
    if ($null -eq $Text) {
        return @()
    }
    return @($Text -split "\r?\n")
}

function Clean-Detail([string]$Text, [int]$Limit = 260) {
    if ($null -eq $Text) {
        return ""
    }
    $clean = ($Text -replace "\s+", " ").Trim()
    if ($clean.Length -gt $Limit) {
        $clean = $clean.Substring(0, $Limit - 3) + "..."
    }
    return $clean
}

function Parse-ItemsText([string]$Text) {
    $map = @{}
    if ([string]::IsNullOrWhiteSpace($Text)) {
        return $map
    }
    if ($Text.Trim().ToLowerInvariant() -eq "none") {
        return $map
    }
    foreach ($part in $Text.Split(",")) {
        $piece = $part.Trim()
        $match = [regex]::Match($piece, "^([^=]+)=(.+)$")
        if ($match.Success) {
            $map[$match.Groups[1].Value.Trim()] = $match.Groups[2].Value.Trim()
        }
    }
    return $map
}

function Get-Block([string[]]$Lines, [string]$TitlePart) {
    $start = -1
    for ($i = 0; $i -lt $Lines.Count; $i++) {
        $match = [regex]::Match($Lines[$i], "^--- step \d+: (.*?) ---\s*$")
        if ($match.Success -and $match.Groups[1].Value.Contains($TitlePart)) {
            $start = $i
            break
        }
    }
    if ($start -lt 0) {
        return $null
    }
    $block = New-Object System.Collections.ArrayList
    for ($i = $start + 1; $i -lt $Lines.Count; $i++) {
        if ($Lines[$i] -match "^--- step \d+:") {
            break
        }
        [void]$block.Add($Lines[$i])
    }
    $text = (@($block) -join "`n")
    $resultLine = $null
    foreach ($line in $block) {
        if ($line -match "^result:\s*") {
            $resultLine = $line
        }
    }
    $status = "UNKNOWN"
    if ($resultLine) {
        if ($resultLine -match "^result:\s*PASS") {
            $status = "PASS"
        } elseif ($resultLine -match "^result:\s*FAIL") {
            $status = "FAIL"
        } elseif ($resultLine -match "^result:\s*SKIP") {
            $status = "SKIP"
        }
    }
    return [pscustomobject]@{
        Text = $text
        Status = $status
        ResultLine = $resultLine
    }
}

if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
    [Console]::Error.WriteLine("acceptance.ps1: install root not found: " + $Root)
    exit 1
}
$Root = (Resolve-Path -LiteralPath $Root).ProviderPath
$logDir = Join-Path $Root "logs"
$boltPath = Join-Path $logDir "bolt-on.log"
$selfPath = Join-Path $logDir "bolt-on-selfcheck.log"
$boxesPath = Join-Path $logDir "bolt-on-model-boxes.json"
$modsPath = Join-Path $Root "mods.ini"

if ([string]::IsNullOrWhiteSpace($OutFile)) {
    $outPath = Join-Path $logDir "bolt-on-acceptance.txt"
} else {
    $outPath = $OutFile
    if (-not [System.IO.Path]::IsPathRooted($outPath)) {
        $outPath = Join-Path $Root $outPath
    }
    $outPath = [System.IO.Path]::GetFullPath($outPath)
}

$boltExists = Test-Path -LiteralPath $boltPath -PathType Leaf
$selfExists = Test-Path -LiteralPath $selfPath -PathType Leaf
$boxesExists = Test-Path -LiteralPath $boxesPath -PathType Leaf
$modsExists = Test-Path -LiteralPath $modsPath -PathType Leaf

$boltText = Read-TextFile $boltPath
$selfText = Read-TextFile $selfPath
$boxesText = Read-TextFile $boxesPath
$modsText = Read-TextFile $modsPath

$boltLinesAll = @(Split-Lines $boltText)
$selfLines = @(Split-Lines $selfText)

# ---- mods.ini switches ------------------------------------------------
$switchDefaults = @{
    attachments = $true
    spawn_parts = $true
    sounds = $true
    keybinds = $true
    set_config = $true
    set_stock = $false
    set_quiet = $false
    set_long_range = $false
}
$switches = @{}
foreach ($key in $switchDefaults.Keys) {
    $switches[$key] = $switchDefaults[$key]
}
if ($modsText) {
    foreach ($line in (Split-Lines $modsText)) {
        $match = [regex]::Match($line, "^\s*([^#;=\[]+?)\s*=\s*(.*?)\s*(?:[#;].*)?$")
        if (-not $match.Success) {
            continue
        }
        $key = $match.Groups[1].Value.Trim().ToLowerInvariant()
        if (-not $key.StartsWith("bolt_on.")) {
            continue
        }
        $short = $key.Substring(8)
        if (-not $switchDefaults.ContainsKey($short)) {
            continue
        }
        $value = $match.Groups[2].Value.Trim().Trim('"').ToLowerInvariant()
        if (@("1", "true", "on", "yes") -contains $value) {
            $switches[$short] = $true
        } elseif (@("0", "false", "off", "no") -contains $value) {
            $switches[$short] = $false
        }
    }
}
$activeSet = "Config file set"
if ($switches["set_stock"]) {
    $activeSet = "Stock set"
} elseif ($switches["set_quiet"]) {
    $activeSet = "Quiet rifle set"
} elseif ($switches["set_long_range"]) {
    $activeSet = "Long-range rifle set"
}

# ---- latest bolt-on.log session --------------------------------------
$sessionStart = 0
$hasStartLine = $false
for ($i = 0; $i -lt $boltLinesAll.Count; $i++) {
    if ($boltLinesAll[$i] -match "starting as a BBC-mods plugin") {
        $sessionStart = $i
        $hasStartLine = $true
    }
}
if (-not $hasStartLine) {
    $lastTab = -1
    for ($i = 0; $i -lt $boltLinesAll.Count; $i++) {
        if ($boltLinesAll[$i] -match "Bolt-On plugin\s+\d+\.\d+.*\(BBC-mods tab") {
            $lastTab = $i
        }
    }
    if ($lastTab -ge 0) {
        $sessionStart = $lastTab
    }
}
$session = @()
if ($boltLinesAll.Count -gt 0) {
    if ($sessionStart -gt 0) {
        $session = @($boltLinesAll[$sessionStart..($boltLinesAll.Count - 1)])
    } else {
        $session = @($boltLinesAll)
    }
}

$results = New-Object System.Collections.ArrayList

function Add-Result([string]$Name, [string]$Status, [string]$Detail, [string]$Next) {
    [void]$results.Add([pscustomobject]@{
        Name = $Name
        Status = $Status
        Detail = (Clean-Detail $Detail)
        Next = (Clean-Detail $Next)
    })
}

# ---- 1. DLL loaded ----------------------------------------------------
$dllIndex = -1
$dllLine = $null
$idleIndex = -1
$idleLine = $null
for ($i = 0; $i -lt $session.Count; $i++) {
    $line = $session[$i]
    if ($line -match "Bolt-On plugin\s+\d+\.\d+" -or $line -match "starting as a BBC-mods plugin") {
        $dllIndex = $i
        $dllLine = $line
    }
    if ($line -match "bbc_mods\.dll SDK not found|SDK version \d+ is not supported|plugin idle") {
        $idleIndex = $i
        $idleLine = $line
    }
}
if ($idleIndex -gt $dllIndex) {
    Add-Result "DLL loaded" "FAIL" $idleLine "Install the BBC-mods DLLs (bbc_mods.dll and xinput1_4.dll) in Larp\bin, then start LarpCity through xinput1_4.dll and run this script again."
} elseif ($dllLine) {
    Add-Result "DLL loaded" "PASS" $dllLine ""
} elseif (-not $boltExists -or $null -eq $boltText) {
    Add-Result "DLL loaded" "UNKNOWN" "logs\bolt-on.log not found or unreadable" "Start LarpCity through BBC-mods (bin\xinput1_4.dll + bin\bbc_mods.dll), play once, close it, then run this script again."
} else {
    Add-Result "DLL loaded" "UNKNOWN" "no Bolt-On startup line in logs\bolt-on.log" "Check BoltOn.dll is in Larp\bin\mods (or Larp\mods) and BBC-mods is installed, start LarpCity through BBC-mods, then run this script again."
}

# ---- 2. Hook addresses matched ---------------------------------------
$hooksLine = $null
$hooksPlaced = 0
$hooksTotal = 0
$hooksFails = 0
$hooksWeapon = $false
$hooksEvents = $false
$hooksModel = $false
for ($i = $session.Count - 1; $i -ge 0; $i--) {
    $match = [regex]::Match($session[$i], "hooks placed\s+(\d+)\s*/\s*(\d+),\s*scan failures\s+(\d+),\s*features weapon=(true|false)\s+events=(true|false)\s+model=(true|false)")
    if ($match.Success) {
        $hooksLine = $session[$i]
        $hooksPlaced = [int]$match.Groups[1].Value
        $hooksTotal = [int]$match.Groups[2].Value
        $hooksFails = [int]$match.Groups[3].Value
        $hooksWeapon = ($match.Groups[4].Value -eq "true")
        $hooksEvents = ($match.Groups[5].Value -eq "true")
        $hooksModel = ($match.Groups[6].Value -eq "true")
        break
    }
}
if ($hooksLine) {
    if ($hooksTotal -gt 0 -and $hooksPlaced -eq $hooksTotal -and $hooksFails -eq 0 -and $hooksWeapon -and $hooksEvents -and $hooksModel) {
        Add-Result "hook addresses matched" "PASS" $hooksLine ""
    } else {
        Add-Result "hook addresses matched" "FAIL" $hooksLine "Send logs\bolt-on.log and check the game build; one or more hook bytes or scan checks did not match this build."
    }
} elseif ($idleLine) {
    Add-Result "hook addresses matched" "FAIL" $idleLine "Fix DLL loaded first: install BBC-mods 1.0.2.1 (bbc_mods.dll and xinput1_4.dll) and start LarpCity through xinput1_4.dll."
} elseif (-not $boltExists) {
    Add-Result "hook addresses matched" "UNKNOWN" "logs\bolt-on.log not found" "Start LarpCity through BBC-mods, close it after the test, then run this script again."
} else {
    Add-Result "hook addresses matched" "UNKNOWN" "no 'hooks placed' line in logs\bolt-on.log" "Start LarpCity through BBC-mods with the rebuilt BoltOn.dll, close it, then run this script again."
}

# ---- self-check blocks used by later features ------------------------
$followBlock = Get-Block $selfLines "basics: fitted part follows gun move"
$stockBlock = Get-Block $selfLines "basics: gun with no attachments and held gun model untouched"
$soundBlock = Get-Block $selfLines "basics: attached-gun sound call and one shot"
$selfSummaryLine = $null
$selfSummaryMatch = $null
for ($i = 0; $i -lt $selfLines.Count; $i++) {
    if ($selfLines[$i] -match "^summary:") {
        $selfSummaryLine = $selfLines[$i]
        $selfSummaryMatch = [regex]::Match($selfLines[$i], "^summary:\s*(.*)$")
    }
}
$selfNotStarted = $null
for ($i = 0; $i -lt $selfLines.Count; $i++) {
    if ($selfLines[$i] -match "self-check did not start") {
        $selfNotStarted = $selfLines[$i]
    }
}
$selfErrors = -1
$selfSummaryStopped = $false
$selfPartsSpawned = 0
$selfPartsTotal = 0
$selfModelsSpawned = 0
$selfModelsTotal = 0
if ($selfSummaryLine) {
    $summaryParse = [regex]::Match($selfSummaryLine, "stopped \([^)]*\): (\d+) of (\d+) parts spawned, (\d+) of (\d+) recipe models spawned, (\d+) errors")
    if ($summaryParse.Success) {
        $selfSummaryStopped = $true
        $selfPartsSpawned = [int]$summaryParse.Groups[1].Value
        $selfPartsTotal = [int]$summaryParse.Groups[2].Value
        $selfModelsSpawned = [int]$summaryParse.Groups[3].Value
        $selfModelsTotal = [int]$summaryParse.Groups[4].Value
        $selfErrors = [int]$summaryParse.Groups[5].Value
    } else {
        $summaryParse = [regex]::Match($selfSummaryLine, "summary:\s*(\d+) of (\d+) parts spawned, (\d+) of (\d+) recipe models spawned, (\d+) errors")
        if ($summaryParse.Success) {
            $selfPartsSpawned = [int]$summaryParse.Groups[1].Value
            $selfPartsTotal = [int]$summaryParse.Groups[2].Value
            $selfModelsSpawned = [int]$summaryParse.Groups[3].Value
            $selfModelsTotal = [int]$summaryParse.Groups[4].Value
            $selfErrors = [int]$summaryParse.Groups[5].Value
        }
    }
}
$selfFailuresNone = ($null -ne $selfText -and $selfText -match "(?m)^failures:\s*none\s*$")
$selfClean = ($null -ne $selfText -and $selfText -match "test objects left:\s*0;\s*loadout restored:\s*yes")
$selfFirstFailure = $null
for ($i = 0; $i -lt $selfLines.Count; $i++) {
    if ($selfLines[$i] -match "^failures:\s*$") {
        if ($i + 1 -lt $selfLines.Count) {
            $selfFirstFailure = $selfLines[$i + 1]
        }
    }
}

# ---- 3. Held gun detected --------------------------------------------
$matchedLine = $null
$noMatchLine = $null
$modelSwapLine = $null
$modelSwapModeled = 0
$modelSwapShapes = 0
$modelSwapFailedLine = $null
$shotSoundLines = @()
$reloadSoundLines = @()
$shotFailedLine = $null
$reloadFailedLine = $null
$spawnLine = $null
$attachErrorLine = $null

for ($i = 0; $i -lt $session.Count; $i++) {
    $line = $session[$i]
    if ($line -match "sound clip: matched\s+.+?\s+->\s+\S+") {
        $matchedLine = $line
    }
    if ($line -match "sound clip: no gun match") {
        $noMatchLine = $line
    }
    $swap = [regex]::Match($line, "model swap: weapon\s+\d+\s+fitted\s+(\d+)\s+game model\(s\)\s+and\s+(\d+)\s+code shape fallback")
    if ($swap.Success) {
        $modelSwapLine = $line
        $modelSwapModeled = [int]$swap.Groups[1].Value
        $modelSwapShapes = [int]$swap.Groups[2].Value
    }
    if ($line -match "model swap failed|gun model swap hook not verified|model: gun bounding box not available from the game") {
        $modelSwapFailedLine = $line
    }
    if ($line -match "shot sound\s+failed") {
        $shotFailedLine = $line
    } elseif ($line -match "shot sound\s+\S+\s+\((?:clip|recipe)\):\s*(.+)$") {
        $shotSoundLines += $line
    }
    if ($line -match "reload sound\s+failed") {
        $reloadFailedLine = $line
    } elseif ($line -match "reload sound\s+\S+\s+\((?:clip|recipe)\):\s*(.+)$") {
        $reloadSoundLines += $line
    }
    if ($line -match "attach: spawned\s+\S+") {
        $spawnLine = $line
    }
    if ($line -match "handle: path off|attach: missing |attach: .+ failed \(code|attach: .+ recipe has .+ skipped|attach: no stand-in model key available") {
        $attachErrorLine = $line
    }
}

$selfHeldLine = $null
$selfHeldNone = $false
for ($i = 0; $i -lt $selfLines.Count; $i++) {
    if ($selfLines[$i] -match "^held gun:\s*none") {
        $selfHeldNone = $true
    } elseif ($selfLines[$i] -match "^held gun:\s+.+\(weapon id \d+\)") {
        $selfHeldLine = $selfLines[$i]
    }
}

if ($matchedLine) {
    Add-Result "held gun detected" "PASS" $matchedLine ""
} elseif ($selfHeldLine) {
    Add-Result "held gun detected" "PASS" $selfHeldLine ""
} elseif ($modelSwapLine) {
    Add-Result "held gun detected" "PASS" $modelSwapLine ""
} elseif ($noMatchLine -or $selfHeldNone) {
    $evidence = if ($noMatchLine) { $noMatchLine } else { "bolt-on-selfcheck.log: held gun: none" }
    Add-Result "held gun detected" "FAIL" $evidence "Hold one of the 59 guns listed in config.toml; if it is listed, send logs\bolt-on.log with this line."
} elseif (-not $hooksWeapon) {
    Add-Result "held gun detected" "UNKNOWN" "weapon hook is not ready" "Fix hook addresses first, then hold a gun in game for a few seconds and run this script again."
} else {
    Add-Result "held gun detected" "UNKNOWN" "no held-gun match line in this session" "Hold a gun in game for a few seconds, then run this script again."
}

# ---- 4. Attachment spawned -------------------------------------------
if ($spawnLine) {
    Add-Result "attachment spawned" "PASS" $spawnLine ""
} elseif (-not $switches["attachments"]) {
    Add-Result "attachment spawned" "UNKNOWN" "Attachments switch is off in mods.ini" "Turn on Attachments in Mod Settings > Bolt-On, hold a gun with a fitted part, then run this script again."
} elseif (-not $switches["spawn_parts"]) {
    Add-Result "attachment spawned" "UNKNOWN" "Spawn attachment objects switch is off in mods.ini" "Turn on Spawn attachment objects in Mod Settings > Bolt-On, hold a gun with a fitted part, then run this script again."
} elseif ($attachErrorLine) {
    Add-Result "attachment spawned" "FAIL" $attachErrorLine "Read the attach: lines in logs\bolt-on.log, fix the part model/handle issue they name, then hold the gun and run this script again."
} elseif (-not $boltExists) {
    Add-Result "attachment spawned" "UNKNOWN" "logs\bolt-on.log not found" "Fit Muzzle > Suppressor, hold a gun in game for a second, close the game, then run this script again."
} else {
    Add-Result "attachment spawned" "UNKNOWN" "no 'attach: spawned' line in this session" "Fit Muzzle > Suppressor in the Config file set, hold the gun for one second, then run this script again."
}

# ---- 5. Attachment followed the gun ----------------------------------
if ($followBlock) {
    if ($followBlock.Status -eq "PASS") {
        $detail = "self-check step PASS"
        for ($i = 0; $i -lt $selfLines.Count; $i++) {
            if ($selfLines[$i] -match "^relative offset:") {
                $detail = $selfLines[$i]
                break
            }
        }
        Add-Result "attachment followed the gun" "PASS" $detail ""
    } elseif ($followBlock.Status -eq "FAIL") {
        $detail = if ($followBlock.ResultLine) { $followBlock.ResultLine } else { "self-check follow step FAIL" }
        Add-Result "attachment followed the gun" "FAIL" $detail "Read the 'fitted part follows gun move' step in logs\bolt-on-selfcheck.log, fix the reported error, then press F5 and run this script again."
    } else {
        Add-Result "attachment followed the gun" "UNKNOWN" "self-check follow step has no PASS result" "Let the F5 self-check finish completely, then run this script again."
    }
} elseif ($selfNotStarted) {
    Add-Result "attachment followed the gun" "UNKNOWN" $selfNotStarted "Hold a gun in game, press F5, wait for the self-check summary line, then run this script again."
} elseif (-not $selfExists) {
    Add-Result "attachment followed the gun" "UNKNOWN" "logs\bolt-on-selfcheck.log not found" "Hold a gun, press F5, wait for the self-check to finish, then run this script again."
} else {
    Add-Result "attachment followed the gun" "UNKNOWN" "follow step not found in logs\bolt-on-selfcheck.log" "Press F5 again, let the self-check finish, then run this script again."
}

# ---- 6. Part model swapped -------------------------------------------
if ($modelSwapLine -and $modelSwapModeled -ge 1) {
    Add-Result "part model swapped" "PASS" $modelSwapLine ""
} elseif ($modelSwapFailedLine) {
    Add-Result "part model swapped" "FAIL" $modelSwapFailedLine "Read the model swap line in logs\bolt-on.log, check the hook and model setup, then hold the gun again and run this script."
} elseif (-not $switches["attachments"] -or -not $switches["spawn_parts"]) {
    Add-Result "part model swapped" "UNKNOWN" "Attachments or Spawn attachment objects switch is off in mods.ini" "Turn on Attachments and Spawn attachment objects in Mod Settings > Bolt-On, hold a gun with a fitted part, then run this script again."
} elseif ($modelSwapLine) {
    Add-Result "part model swapped" "UNKNOWN" $modelSwapLine "Fit Muzzle > Suppressor in the Config file set, hold the gun for one second, then run this script again."
} elseif (-not $boltExists) {
    Add-Result "part model swapped" "UNKNOWN" "logs\bolt-on.log not found" "Fit Muzzle > Suppressor in the Config file set, hold the gun, close the game, then run this script again."
} else {
    Add-Result "part model swapped" "UNKNOWN" "no model swap line in this session" "Fit Muzzle > Suppressor in the Config file set, hold the gun for one second, then run this script again."
}

# ---- 7. Stock shot unchanged -----------------------------------------
if ($stockBlock) {
    if ($stockBlock.Status -eq "PASS" -and
        $stockBlock.Text -match "stock sound path: no mod sound call with no attachment" -and
        $stockBlock.Text -match "gun with no attachments: 0 extra attachment object\(s\) present") {
        Add-Result "stock shot unchanged" "PASS" "self-check no-attachment step PASS: stock sound path has no mod sound call" ""
    } elseif ($stockBlock.Status -eq "FAIL") {
        $detail = if ($stockBlock.ResultLine) { $stockBlock.ResultLine } else { "self-check no-attachment step FAIL" }
        Add-Result "stock shot unchanged" "FAIL" $detail "Read the no-attachments step in logs\bolt-on-selfcheck.log, fix the reported error, then press F5 and run this script again."
    } else {
        Add-Result "stock shot unchanged" "UNKNOWN" "self-check no-attachment step has no PASS result" "Press F5 again, let the self-check finish, then run this script again."
    }
} elseif ($selfNotStarted) {
    Add-Result "stock shot unchanged" "UNKNOWN" $selfNotStarted "Hold a gun in game, press F5, wait for the self-check summary line, then run this script again."
} elseif (-not $selfExists) {
    Add-Result "stock shot unchanged" "UNKNOWN" "logs\bolt-on-selfcheck.log not found" "Hold a gun, press F5, wait for the self-check to finish, then run this script again."
} else {
    Add-Result "stock shot unchanged" "UNKNOWN" "no-attachment step not found in logs\bolt-on-selfcheck.log" "Press F5 again, let the self-check finish, then run this script again."
}

# ---- 8. Attachment shot differs --------------------------------------
$selfAttachedSoundLine = $null
if ($soundBlock -and $soundBlock.Status -eq "PASS") {
    foreach ($line in ($soundBlock.Text -split "`n")) {
        if ($line -match "sound: attached-gun shot call made") {
            $selfAttachedSoundLine = $line
        }
    }
}
if ($shotFailedLine) {
    Add-Result "attachment shot differs" "FAIL" $shotFailedLine "Read the shot sound line in logs\bolt-on.log, reinstall the sound assets with tools\install-mod.ps1 -Force, then fire one shot and run this script again."
} elseif ($shotSoundLines.Count -gt 0) {
    Add-Result "attachment shot differs" "PASS" $shotSoundLines[$shotSoundLines.Count - 1] ""
} elseif ($selfAttachedSoundLine) {
    Add-Result "attachment shot differs" "PASS" ("self-check: " + $selfAttachedSoundLine) ""
} elseif (-not $switches["sounds"]) {
    Add-Result "attachment shot differs" "UNKNOWN" "Sounds switch is off in mods.ini" "Turn on Shot and reload sounds in Mod Settings > Bolt-On, fire one shot with a muzzle or barrel part fitted, then run this script again."
} elseif ($soundBlock -and $soundBlock.Status -eq "FAIL") {
    $detail = if ($soundBlock.ResultLine) { $soundBlock.ResultLine } else { "self-check attached-gun sound step FAIL" }
    Add-Result "attachment shot differs" "FAIL" $detail "Read the 'attached-gun sound call and one shot' step in logs\bolt-on-selfcheck.log, fix the sound error, then run F5 and this script again."
} elseif (-not $boltExists) {
    Add-Result "attachment shot differs" "UNKNOWN" "logs\bolt-on.log not found" "Fit Muzzle > Suppressor, fire one shot in game, close the game, then run this script again."
} else {
    Add-Result "attachment shot differs" "UNKNOWN" "no shot sound line in this session" "Use the Config file set with Muzzle > Suppressor, hold the gun, fire one shot, then run this script again."
}

# ---- 9. Reload unchanged ---------------------------------------------
$magazineSoundParts = @(
    "magazine.extended", "magazine.drum", "magazine.quickdraw",
    "magazine.taped", "magazine.belt"
)
$segments = New-Object System.Collections.ArrayList
$currentSegment = @{
    ItemsText = $null
    Items = @{}
    HasItems = $false
    Shots = (New-Object System.Collections.ArrayList)
    Reloads = (New-Object System.Collections.ArrayList)
}
[void]$segments.Add($currentSegment)
for ($i = 0; $i -lt $session.Count; $i++) {
    $line = $session[$i]
    $loadout = [regex]::Match($line, "loadout:.*?\bitems\s+(.+?)\s*$")
    if ($loadout.Success) {
        $itemsText = $loadout.Groups[1].Value.Trim()
        $currentSegment = @{
            ItemsText = $itemsText
            Items = (Parse-ItemsText $itemsText)
            HasItems = $true
            Shots = (New-Object System.Collections.ArrayList)
            Reloads = (New-Object System.Collections.ArrayList)
        }
        [void]$segments.Add($currentSegment)
    }
    if ($line -match "shot sound\s+\S+\s+\((?:clip|recipe)\):\s*(.+)$") {
        [void]$currentSegment.Shots.Add($line)
    }
    if ($line -match "reload sound\s+\S+\s+\((?:clip|recipe)\):\s*(.+)$") {
        [void]$currentSegment.Reloads.Add($line)
    }
}
$reloadViolation = $null
$reloadViolationItems = $null
$reloadCandidate = $null
foreach ($segment in $segments) {
    if ($segment.Shots.Count -eq 0 -and $segment.Reloads.Count -eq 0) {
        continue
    }
    if (-not $segment.HasItems) {
        continue
    }
    $values = @()
    foreach ($value in $segment.Items.Values) {
        $values += [string]$value
    }
    $hasMagazineSound = $false
    foreach ($value in $values) {
        if ($magazineSoundParts -contains $value) {
            $hasMagazineSound = $true
        }
    }
    if ($segment.Reloads.Count -gt 0 -and -not $hasMagazineSound) {
        $reloadViolation = $segment.Reloads[$segment.Reloads.Count - 1]
        $reloadViolationItems = $segment.ItemsText
    }
    if ($segment.Shots.Count -gt 0 -and $segment.Reloads.Count -eq 0 -and -not $hasMagazineSound) {
        $reloadCandidate = $segment
    }
}
if ($reloadViolation) {
    Add-Result "reload unchanged" "FAIL" ($reloadViolation + " | loadout items: " + $reloadViolationItems) "Keep Magazine at Standard and fit only a muzzle or barrel part, reload with R; if a reload sound still logs, send logs\bolt-on.log."
} elseif ($reloadFailedLine) {
    Add-Result "reload unchanged" "FAIL" $reloadFailedLine "Read the reload sound line in logs\bolt-on.log, reinstall the sound assets with tools\install-mod.ps1 -Force, then reload and run this script again."
} elseif ($reloadCandidate) {
    $detail = "muzzle/barrel-only loadout logged a shot sound and no reload sound call (stock reload unchanged): " + $reloadCandidate.ItemsText
    Add-Result "reload unchanged" "PASS" $detail ""
} elseif (-not $switches["sounds"]) {
    Add-Result "reload unchanged" "UNKNOWN" "Sounds switch is off in mods.ini" "Turn on Shot and reload sounds in Mod Settings > Bolt-On, set Magazine to Standard, keep Muzzle > Suppressor, fire and reload, then run this script again."
} elseif (-not $boltExists) {
    Add-Result "reload unchanged" "UNKNOWN" "logs\bolt-on.log not found" "Set Magazine > Standard and Muzzle > Suppressor, fire one shot and reload with R, close the game, then run this script again."
} else {
    Add-Result "reload unchanged" "UNKNOWN" "no muzzle/barrel-only shot test with no mod reload call in this session" "Set Magazine > Standard, keep Muzzle > Suppressor in the Config file set, fire one shot and reload with R, then run this script again."
}

# ---- 10/11. Editor opened from Mod Settings / F1 window --------------
$editorRequests = New-Object System.Collections.ArrayList
$editorOpened = @{}
$editorErrors = @{}
$genericPanels = New-Object System.Collections.ArrayList
$unattributedErrors = New-Object System.Collections.ArrayList
$pendingSource = $null
for ($i = 0; $i -lt $session.Count; $i++) {
    $line = $session[$i]
    $request = [regex]::Match($line, "editor: open requested from\s+(.+?)\s*$")
    if ($request.Success) {
        $pendingSource = $request.Groups[1].Value.Trim()
        [void]$editorRequests.Add($pendingSource)
        continue
    }
    $opened = [regex]::Match($line, "editor: panel opened.*opened from\s+(.+?)\)")
    if ($opened.Success) {
        $source = $opened.Groups[1].Value.Trim()
        $editorOpened[$source] = $line
        $pendingSource = $null
        continue
    }
    if ($line -match "editor: panel opened") {
        [void]$genericPanels.Add($line)
        $pendingSource = $null
        continue
    }
    if ($line -match "editor: (window could not be created|assets or config missing|no valid config\.toml loadout is loaded|panel is already open)") {
        if ($pendingSource) {
            $editorErrors[$pendingSource] = $line
        } else {
            [void]$unattributedErrors.Add($line)
        }
        $pendingSource = $null
    }
}

function Find-SourceKey([hashtable]$Map, [string]$Pattern) {
    foreach ($key in $Map.Keys) {
        if ($key -like $Pattern) {
            return $key
        }
    }
    return $null
}

function Get-EditorResult([string]$Label, [string]$SourcePattern, [int]$LegacyIndex, [string]$OpenHint, [string]$UnknownNext) {
    $openedKey = Find-SourceKey $editorOpened $SourcePattern
    if ($openedKey) {
        return @("PASS", $editorOpened[$openedKey], "")
    }
    $errorKey = Find-SourceKey $editorErrors $SourcePattern
    if ($errorKey) {
        $errorLine = $editorErrors[$errorKey]
        if ($errorLine -match "panel is already open") {
            return @("UNKNOWN", $errorLine, "Close the editor panel with Esc first, then " + $OpenHint.ToLowerInvariant() + " and run this script again.")
        } elseif ($errorLine -match "window could not be created") {
            return @("FAIL", $errorLine, "Run LarpCity in windowed or borderless mode and try again; if it still fails, send logs\bolt-on.log and use the Mod Settings fallback controls.")
        } else {
            return @("FAIL", $errorLine, "Run tools\install-mod.ps1 -Root `"$Root`" -Force, restart LarpCity and try again.")
        }
    }
    $requested = $false
    foreach ($requestedSource in $editorRequests) {
        if ($requestedSource -like $SourcePattern) {
            $requested = $true
        }
    }
    if ($requested) {
        return @("UNKNOWN", "open request logged but no result line", "Try " + $OpenHint.ToLowerInvariant() + " again, close the panel with Esc, then run this script again.")
    }
    if ($LegacyIndex -ge 0 -and $genericPanels.Count -gt $LegacyIndex) {
        return @("PASS", ($genericPanels[$LegacyIndex] + " (source not logged; matched by request order)"), "")
    }
    return @("UNKNOWN", "no editor opened line for this control", $UnknownNext)
}

$modSettings = Get-EditorResult "editor opened from Mod Settings" "Mod Settings" 0 `
    "Open the editor from Mod Settings > Bolt-On" `
    "Pause menu > Mod Settings > Bolt-On > turn on Open attachment editor once, close the panel with Esc, then run this script again."
Add-Result "editor opened from Mod Settings" $modSettings[0] $modSettings[1] $modSettings[2]

$f1 = Get-EditorResult "F1 window opened" "F1*" 1 `
    "Press F1 with a gun held" `
    "Hold a gun, close any open panel with Esc, press F1 once, close it with Esc, then run this script again."
if ($f1[0] -eq "UNKNOWN" -and -not $switches["keybinds"]) {
    Add-Result "F1 window opened" "UNKNOWN" "Keybinds switch is off in mods.ini" "Turn on Keybinds in Mod Settings > Bolt-On, hold a gun, press F1, close the panel with Esc, then run this script again."
} else {
    Add-Result "F1 window opened" $f1[0] $f1[1] $f1[2]
}

# ---- 12. Self-check ran ----------------------------------------------
if ($selfNotStarted) {
    Add-Result "self-check ran" "FAIL" $selfNotStarted "Hold a gun in game, press F5, wait for the summary line, then run this script again."
} elseif (-not $selfExists -or $null -eq $selfText) {
    Add-Result "self-check ran" "UNKNOWN" "logs\bolt-on-selfcheck.log not found" "Hold a gun in game, press F5, wait for the summary line, then run this script again."
} elseif (-not $selfSummaryLine) {
    Add-Result "self-check ran" "FAIL" "self-check log has no summary line" "Let the F5 self-check run to completion (do not close the game during it), then run this script again."
} elseif ($selfSummaryStopped) {
    Add-Result "self-check ran" "FAIL" $selfSummaryLine "Press F5 again and wait for the run to finish without pressing F5 or closing the game."
} elseif ($selfErrors -lt 0) {
    Add-Result "self-check ran" "FAIL" ("cannot read summary: " + $selfSummaryLine) "Press F5 again, let the self-check finish, then run this script again."
} elseif ($selfErrors -gt 0 -or -not $selfFailuresNone -or $selfPartsSpawned -lt $selfPartsTotal -or $selfModelsSpawned -lt $selfModelsTotal) {
    $evidence = $selfSummaryLine
    if ($selfFirstFailure) {
        $evidence = $evidence + " | first failure: " + $selfFirstFailure
    } elseif (-not $selfFailuresNone) {
        $evidence = $evidence + " | failures: not none"
    }
    Add-Result "self-check ran" "FAIL" $evidence "Read the first failure in logs\bolt-on-selfcheck.log, fix or report it, then press F5 and run this script again."
} elseif (-not $selfClean) {
    Add-Result "self-check ran" "FAIL" ($selfSummaryLine + " | missing clean restore line") "Check the restore loadout step in logs\bolt-on-selfcheck.log, then press F5 and run this script again."
} else {
    Add-Result "self-check ran" "PASS" $selfSummaryLine ""
}

# ---- 13. Box dump ran -------------------------------------------------
if (-not $boxesExists -or $null -eq $boxesText) {
    $dumpFailed = $null
    foreach ($line in $session) {
        if ($line -match "model box dump: .*write failed") {
            $dumpFailed = $line
        }
    }
    if ($dumpFailed) {
        Add-Result "box dump ran" "FAIL" $dumpFailed "Check write access to Larp\logs, press F7 once, wait for the dump to finish, then run this script again."
    } else {
        Add-Result "box dump ran" "UNKNOWN" "logs\bolt-on-model-boxes.json not found" "Press F7 once in game, wait for the 'model box dump: ... names checked' line in logs\bolt-on.log, then run this script again."
    }
} else {
    $boxJson = $null
    $boxError = $null
    try {
        $boxJson = $boxesText | ConvertFrom-Json
    } catch {
        $boxError = $_.Exception.Message
    }
    if ($null -eq $boxJson) {
        Add-Result "box dump ran" "FAIL" ("bolt-on-model-boxes.json is not valid JSON: " + $boxError) "Press F7 once to write a fresh dump; if the file is still invalid, send logs\bolt-on-model-boxes.json and logs\bolt-on.log."
    } else {
        $propertyNames = @()
        foreach ($property in $boxJson.PSObject.Properties) {
            $propertyNames += $property.Name
        }
        $required = @("planned", "checked", "found", "missing", "stopped", "stop_reason", "rows")
        $absent = @()
        foreach ($name in $required) {
            if ($propertyNames -notcontains $name) {
                $absent += $name
            }
        }
        if ($absent.Count -gt 0) {
            Add-Result "box dump ran" "FAIL" ("JSON is missing field(s): " + ($absent -join ", ")) "Press F7 once to write a fresh dump, then run this script again."
        } else {
            $planned = [int]$boxJson.planned
            $checkedCount = [int]$boxJson.checked
            $foundCount = [int]$boxJson.found
            $missingCount = [int]$boxJson.missing
            $stopped = [bool]$boxJson.stopped
            if ($null -eq $boxJson.rows) {
                $rows = @()
            } else {
                $rows = @($boxJson.rows)
            }
            if ($stopped -or ($planned -gt 0 -and $checkedCount -lt $planned)) {
                Add-Result "box dump ran" "FAIL" ("stopped early: " + $checkedCount + " of " + $planned + " names checked") "Press F7 once in game, wait for the 'model box dump: ... names checked' line in logs\bolt-on.log, then run this script again."
            } elseif ($checkedCount -le 0 -or $planned -le 0) {
                Add-Result "box dump ran" "FAIL" ("checked " + $checkedCount + " of " + $planned + " names") "Press F7 once in game, wait for the dump to finish, then run this script again."
            } elseif ($rows.Count -ne $checkedCount -or ($foundCount + $missingCount) -ne $checkedCount) {
                Add-Result "box dump ran" "FAIL" ("counts do not add up: rows=" + $rows.Count + ", checked=" + $checkedCount + ", found=" + $foundCount + ", missing=" + $missingCount) "Press F7 once to write a fresh dump, then run this script again."
            } else {
                Add-Result "box dump ran" "PASS" ($checkedCount.ToString() + " of " + $planned.ToString() + " names checked, " + $foundCount.ToString() + " found, " + $missingCount.ToString() + " missing") ""
            }
        }
    }
}

# ---- Report -----------------------------------------------------------
$passCount = 0
$failCount = 0
$unknownCount = 0
foreach ($result in $results) {
    if ($result.Status -eq "PASS") {
        $passCount += 1
    } elseif ($result.Status -eq "FAIL") {
        $failCount += 1
    } else {
        $unknownCount += 1
    }
}

$report = New-Object System.Collections.ArrayList
[void]$report.Add("Bolt-On acceptance report")
[void]$report.Add("Root: " + $Root)
[void]$report.Add("Generated: " + (Get-Date).ToString("yyyy-MM-dd HH:mm:ss"))
[void]$report.Add("Reads: bolt-on.log, bolt-on-selfcheck.log, bolt-on-model-boxes.json, mods.ini (read-only; no game files changed)")
[void]$report.Add("Files: bolt-on.log=" + $(if ($boltExists) { "found" } else { "missing" }) +
    ", bolt-on-selfcheck.log=" + $(if ($selfExists) { "found" } else { "missing" }) +
    ", bolt-on-model-boxes.json=" + $(if ($boxesExists) { "found" } else { "missing" }) +
    ", mods.ini=" + $(if ($modsExists) { "found" } else { "missing" }) +
    ", bolt-on.log lines read for latest session=" + $session.Count)
[void]$report.Add("Switches: attachments=" + $(if ($switches["attachments"]) { "on" } else { "off" }) +
    ", spawn_parts=" + $(if ($switches["spawn_parts"]) { "on" } else { "off" }) +
    ", sounds=" + $(if ($switches["sounds"]) { "on" } else { "off" }) +
    ", keybinds=" + $(if ($switches["keybinds"]) { "on" } else { "off" }) +
    ", active set=" + $activeSet)
[void]$report.Add("")
foreach ($result in $results) {
    $line = ("{0,-7} {1}" -f $result.Status, $result.Name)
    if ($result.Detail) {
        $line = $line + " - " + $result.Detail
    }
    [void]$report.Add($line)
    if ($result.Status -ne "PASS") {
        [void]$report.Add("        NEXT: " + $result.Next)
    }
}
[void]$report.Add("")
[void]$report.Add("Summary: " + $passCount + " PASS, " + $failCount + " FAIL, " + $unknownCount + " UNKNOWN")
[void]$report.Add("Report file: " + $outPath)

$outDir = Split-Path -Parent $outPath
if ($outDir -and -not (Test-Path -LiteralPath $outDir -PathType Container)) {
    New-Item -ItemType Directory -Path $outDir -Force | Out-Null
}
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllLines($outPath, [string[]]$report, $utf8NoBom)

foreach ($line in $report) {
    Write-Output $line
}
exit 0

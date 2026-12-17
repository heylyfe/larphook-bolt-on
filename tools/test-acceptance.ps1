# SPDX-License-Identifier: GPL-3.0-or-later
# Tests tools\acceptance.ps1 with fake Larp roots: a complete passing log set,
# a missing-log set (all UNKNOWN with NEXT lines), and a broken hook/self-check
# set (FAIL lines with NEXT lines). It never starts the game or touches a real
# LarpCity install.

param()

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

function Invoke-Acceptance([string]$Root) {
    $oldPreference = $ErrorActionPreference
    try {
        $ErrorActionPreference = "Continue"
        $lines = @()
        & $script:PowerShellExe -NoProfile -ExecutionPolicy Bypass -File $script:Acceptance @("-Root", $Root) 2>&1 | ForEach-Object {
            $lines += "$_"
        }
        $code = $LASTEXITCODE
        return @{ Code = $code; Text = ($lines -join "`n"); Lines = $lines }
    } finally {
        $ErrorActionPreference = $oldPreference
    }
}

$script:PowerShellExe = (Get-Process -Id $PID).Path
if (-not $script:PowerShellExe) {
    $script:PowerShellExe = "powershell.exe"
}
$script:Acceptance = Join-Path $PSScriptRoot "acceptance.ps1"
$tempItems = New-Object System.Collections.ArrayList

try {
    $stamp = [guid]::NewGuid().ToString("N")

    # ---- 1. Complete passing session ---------------------------------
    $root = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-accept-" + $stamp + "-pass")
    $logs = Join-Path $root "logs"
    New-Item -ItemType Directory -Path $logs -Force | Out-Null
    [void]$tempItems.Add($root)
    $gameFile = Join-Path $root "LarpCity.exe"
    Set-Content -LiteralPath $gameFile -Value "game files must not change" -Encoding ASCII
    $gameHash = (Get-FileHash -LiteralPath $gameFile -Algorithm SHA256).Hash

    $boltLog = @(
        "Bolt-On: Bolt-On plugin 1.4.0 starting as a BBC-mods plugin (base=0x140000000, tls_index=0)",
        "Bolt-On: hooks placed 4/4, scan failures 0, features weapon=true events=true model=true; game keeps running",
        "Bolt-On: Bolt-On plugin 1.4.0 (BBC-mods tab Bolt-On, GPL-3.0-or-later; credit BBC-mods)",
        "Bolt-On: keys: keybind file (open_editor 0x70, toggle 0x71, reload 0x72, selfcheck 0x74, dump_boxes 0x76, quick_cycle 0x78, stats_readout 0x79, stand_in_model 0x0)",
        "Bolt-On: loadout: family rifle  damage 93  recoil 60  rounds 30  price 3900  items magazine=magazine.standard, muzzle=muzzle.suppressor",
        "Bolt-On: sound clip: matched Duke 556 -> duke-556",
        "Bolt-On: model swap: weapon 123 fitted 1 game model(s) and 0 code shape fallback(s) to a 0.500 x 0.150 x 0.060 gun box",
        "Bolt-On: attach: spawned muzzle model 0x1234 (model key 0x0000000000000001)",
        "Bolt-On: shot sound suppressed (clip): C:\Larp\mods\BoltOn\assets\sound-clips\attachment_sounds\Duke 556_suppressor.wav",
        "Bolt-On: editor: open requested from Mod Settings",
        "Bolt-On: editor: panel opened (Up/Down: slot; Esc: close; opened from Mod Settings)",
        "Bolt-On: editor: panel closed",
        "Bolt-On: editor: open requested from F1 key",
        "Bolt-On: editor: panel opened (Up/Down: slot; Esc: close; opened from F1 key)",
        "Bolt-On: editor: panel closed"
    )
    Set-Content -LiteralPath (Join-Path $logs "bolt-on.log") -Value $boltLog -Encoding UTF8
    $selfLog = @(
        "Bolt-On self-check",
        "held gun: Duke 556 (weapon id 123) family rifle",
        "",
        "--- step 1: basics: gun with no attachments and held gun model untouched ---",
        "held gun: Duke 556 (weapon id 123) family rifle",
        "gun with no attachments: 0 extra attachment object(s) present, 0 spawn calls made in this step",
        "stock sound path: no mod sound call with no attachment",
        "result: PASS",
        "",
        "--- step 4: basics: fitted part follows gun move ---",
        "relative offset: before [0.0000, 0.0000, 0.0000] after [0.0000, 0.0000, 0.0000] (error 0.0000 m)",
        "moved part world: expected [0.0000, 0.0000, 0.0000] readback [0.0000, 0.0000, 0.0000] (error 0.0000 m)",
        "result: PASS",
        "",
        "--- step 5: basics: attached-gun sound call and one shot ---",
        "sound: attached-gun shot call made case=suppressed source=clip file=C:\Larp\mods\BoltOn\assets\sound-clips\attachment_sounds\Duke 556_suppressor.wav",
        "result: PASS",
        "",
        "--- step 61: summary ---",
        "summary: 58 of 58 parts spawned, 101 of 101 recipe models spawned, 0 errors",
        "failures: none",
        "test objects left: 0; loadout restored: yes"
    )
    Set-Content -LiteralPath (Join-Path $logs "bolt-on-selfcheck.log") -Value $selfLog -Encoding UTF8
    $boxJson = @{
        schema_version = 1
        tool = "bolt-on"
        started_at = "2026-12-16T00:00:00Z"
        generated_at = "2026-12-16T00:00:01Z"
        planned = 2
        checked = 2
        found = 1
        missing = 1
        stopped = $false
        stop_reason = $null
        rows = @(
            @{ name = "muzzle.suppressor"; key = "0x1"; found = $true; model_index = 1; handle = "0x1"; timestamp = "2026-12-16T00:00:00Z" },
            @{ name = "barrel.long"; key = "0x2"; found = $false; model_index = 0; handle = "0x0"; timestamp = "2026-12-16T00:00:01Z" }
        )
    } | ConvertTo-Json -Depth 5
    Set-Content -LiteralPath (Join-Path $logs "bolt-on-model-boxes.json") -Value $boxJson -Encoding UTF8
    Set-Content -LiteralPath (Join-Path $root "mods.ini") -Value @(
        "bolt_on.attachments=1",
        "bolt_on.spawn_parts=1",
        "bolt_on.sounds=1",
        "bolt_on.keybinds=1",
        "bolt_on.set_config=1",
        "bolt_on.set_stock=0"
    ) -Encoding ASCII

    $result = Invoke-Acceptance $root
    $reportPath = Join-Path $logs "bolt-on-acceptance.txt"
    $reportText = if (Test-Path -LiteralPath $reportPath) { Get-Content -LiteralPath $reportPath -Raw } else { "" }
    Check "acceptance exits 0 on a complete session" ($result.Code -eq 0) ("exit " + $result.Code)
    foreach ($feature in @(
        "DLL loaded", "hook addresses matched", "held gun detected", "attachment spawned",
        "attachment followed the gun", "part model swapped", "stock shot unchanged",
        "attachment shot differs", "reload unchanged", "editor opened from Mod Settings",
        "F1 window opened", "self-check ran", "box dump ran"
    )) {
        Check ("acceptance PASS: " + $feature) (
            $result.Text -match ("(?m)^PASS\s{2,}" + [regex]::Escape($feature) + "\b")
        )
    }
    Check "acceptance matching summary" ($result.Text -match "Summary: 13 PASS, 0 FAIL, 0 UNKNOWN")
    Check "acceptance writes logs\bolt-on-acceptance.txt" (
        (Test-Path -LiteralPath $reportPath -PathType Leaf) -and
        $reportText -match "(?m)^PASS\s{2,}DLL loaded" -and
        $reportText -match "Summary: 13 PASS, 0 FAIL, 0 UNKNOWN"
    )
    Check "acceptance prints two error next steps nowhere on all-PASS run" ($result.Text -notmatch "NEXT:")
    Check "acceptance leaves game files unchanged" (
        (Get-FileHash -LiteralPath $gameFile -Algorithm SHA256).Hash -eq $gameHash
    )
    $extraFiles = @(Get-ChildItem -LiteralPath $root -Recurse -File | Where-Object {
        $_.FullName -ne $gameFile -and
        $_.FullName -ne (Join-Path $root "mods.ini") -and
        $_.FullName -notlike (Join-Path $logs "*")
    })
    Check "acceptance creates no files outside logs" ($extraFiles.Count -eq 0) (($extraFiles | ForEach-Object { $_.FullName }) -join ", ")

    # ---- 2. Missing logs: all UNKNOWN with one NEXT each -------------
    $emptyRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-accept-" + $stamp + "-empty")
    New-Item -ItemType Directory -Path $emptyRoot -Force | Out-Null
    [void]$tempItems.Add($emptyRoot)
    $emptyResult = Invoke-Acceptance $emptyRoot
    $emptyReport = Join-Path $emptyRoot "logs\bolt-on-acceptance.txt"
    $unknownLines = @($emptyResult.Lines | Where-Object { $_ -match "^(UNKNOWN|FAIL)\s" })
    $nextLines = @($emptyResult.Lines | Where-Object { $_ -match "^\s+NEXT:\s+\S" })
    Check "acceptance exits 0 with missing logs" ($emptyResult.Code -eq 0) ("exit " + $emptyResult.Code)
    Check "acceptance reports all 13 features UNKNOWN with missing logs" (
        $emptyResult.Text -match "Summary: 0 PASS, 0 FAIL, 13 UNKNOWN" -and
        $unknownLines.Count -eq 13
    )
    Check "acceptance prints one NEXT line for every missing-log UNKNOWN" ($nextLines.Count -eq 13) ("NEXT lines: " + $nextLines.Count)
    Check "acceptance writes the report when logs are missing" (
        (Test-Path -LiteralPath $emptyReport -PathType Leaf) -and
        (Get-Content -LiteralPath $emptyReport -Raw) -match "Summary: 0 PASS, 0 FAIL, 13 UNKNOWN"
    )

    # ---- 3. Broken session: FAIL with next step ----------------------
    $badRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on-accept-" + $stamp + "-bad")
    $badLogs = Join-Path $badRoot "logs"
    New-Item -ItemType Directory -Path $badLogs -Force | Out-Null
    [void]$tempItems.Add($badRoot)
    Set-Content -LiteralPath (Join-Path $badLogs "bolt-on.log") -Value @(
        "Bolt-On: Bolt-On plugin 1.4.0 starting as a BBC-mods plugin (base=0x140000000, tls_index=0)",
        "Bolt-On: hooks placed 3/4, scan failures 1, features weapon=false events=true model=false; game keeps running",
        "Bolt-On: Bolt-On plugin 1.4.0 (BBC-mods tab Bolt-On, GPL-3.0-or-later; credit BBC-mods)",
        "Bolt-On: shot sound suppressed (clip): C:\Larp\mods\BoltOn\assets\sound-clips\attachment_sounds\Duke 556_suppressor.wav",
        "Bolt-On: editor: open requested from Mod Settings",
        "Bolt-On: editor: window could not be created: test failure; mod keeps running; Mod Settings fallback controls are ready"
    ) -Encoding UTF8
    Set-Content -LiteralPath (Join-Path $badLogs "bolt-on-selfcheck.log") -Value @(
        "Bolt-On self-check",
        "--- step 61: summary ---",
        "summary: 57 of 58 parts spawned, 100 of 101 recipe models spawned, 1 errors",
        "failures:",
        "- part 1/58: muzzle.suppressor: spawn failed",
        "test objects left: 0; loadout restored: yes"
    ) -Encoding UTF8
    $badResult = Invoke-Acceptance $badRoot
    Check "acceptance reports FAIL for broken hooks" ($badResult.Text -match "(?m)^FAIL\s{2,}hook addresses matched\b") $badResult.Text
    Check "acceptance reports FAIL for Mod Settings editor error" ($badResult.Text -match "(?m)^FAIL\s{2,}editor opened from Mod Settings\b") $badResult.Text
    Check "acceptance reports FAIL for self-check errors" ($badResult.Text -match "(?m)^FAIL\s{2,}self-check ran\b") $badResult.Text
    $badFailLines = @($badResult.Lines | Where-Object { $_ -match "^FAIL\s" })
    $badNextLines = @($badResult.Lines | Where-Object { $_ -match "^\s+NEXT:\s+\S" })
    Check "acceptance prints a NEXT line for every FAIL" ($badNextLines.Count -ge $badFailLines.Count) ("FAIL " + $badFailLines.Count + ", NEXT " + $badNextLines.Count)
} finally {
    foreach ($item in $tempItems) {
        if (Test-Path -LiteralPath $item) {
            Remove-Item -LiteralPath $item -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

Write-Output ("acceptance tests: " + $script:Passed + " passed, " + $script:Failures + " failed")
if ($script:Failures -gt 0) {
    exit 1
}
exit 0

# SPDX-License-Identifier: GPL-3.0-or-later
# Fresh-install rehearsal for Windows PowerShell and CI.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-install.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-install.ps1 -Dll dist-mod\BoltOn.dll
#
# Makes fake game folders in a temp path, installs with the real
# tools\install-mod.ps1, checks the installed files, runs tools\doctor.ps1
# (installed, missing DLL, missing mod folder, and the real repo), tests
# tools\uninstall-mod.ps1, and runs tools\acceptance.ps1 on a folder with no
# logs. It also checks the bundled BBC-mods v0.7.46 zip: a missing loader is
# installed without overwriting existing files, an existing loader is kept,
# and a fake game with the real loader files and bundled mods installs only
# Bolt-On. It never starts LarpCity and never touches a real game install.

param(
    [string]$Dll,
    [switch]$KeepTemp
)

$ErrorActionPreference = "Stop"
$script:Passed = 0
$script:Failures = 0

function Check([string]$Name, [bool]$Ok, [string]$Detail) {
    if ($Ok) {
        $script:Passed += 1
        if ($Detail) {
            Write-Output ("PASS " + $Name + " (" + $Detail + ")")
        } else {
            Write-Output ("PASS " + $Name)
        }
    } else {
        $script:Failures += 1
        if ($Detail) {
            Write-Output ("FAIL " + $Name + " (" + $Detail + ")")
        } else {
            Write-Output ("FAIL " + $Name)
        }
    }
}

function Invoke-Child([string]$Path, [string[]]$Arguments) {
    $oldPreference = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $lines = @()
        & $script:PowerShellExe -NoProfile -ExecutionPolicy Bypass -File $Path @Arguments 2>&1 | ForEach-Object {
            $lines += "$_"
        }
        $code = $LASTEXITCODE
        return @{ Code = $code; Text = ($lines -join "`n"); Lines = $lines }
    } finally {
        $ErrorActionPreference = $oldPreference
    }
}

function Resolve-FullPath([string]$Path) {
    if (-not [System.IO.Path]::IsPathRooted($Path)) {
        $Path = Join-Path (Get-Location).ProviderPath $Path
    }
    return [System.IO.Path]::GetFullPath($Path)
}

function Get-TreeSnapshot([string]$Root) {
    $rootFull = [System.IO.Path]::GetFullPath($Root).TrimEnd("\")
    $items = @("ROOT")
    $all = @(Get-ChildItem -LiteralPath $rootFull -Recurse -Force -ErrorAction Stop | Sort-Object FullName)
    foreach ($item in $all) {
        $rel = $item.FullName.Substring($rootFull.Length).TrimStart("\")
        if ($item.PSIsContainer) {
            $items += ("D " + $rel)
        } else {
            $hash = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
            $items += ("F " + $rel + " " + $hash)
        }
    }
    return ($items -join "`n")
}

function Get-Sha256Lower([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Count-Wavs([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
        return 0
    }
    return @(Get-ChildItem -LiteralPath $Path -Filter "*.wav" -File -ErrorAction SilentlyContinue).Count
}

function Count-Glbs([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Container)) {
        return 0
    }
    return @(Get-ChildItem -LiteralPath $Path -Filter "*.glb" -File -ErrorAction SilentlyContinue).Count
}

function Test-LoadoutConfig([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $false
    }
    $text = [System.IO.File]::ReadAllText($Path)
    if ($text -notmatch '(?m)^\s*family\s*=\s*"[a-z]+"') { return $false }
    if ($text -notmatch '(?m)^\s*\[items\]\s*$') { return $false }
    if ($text -notmatch '(?m)^\s*muzzle\s*=\s*"[a-z]+\.[a-z0-9-]+"') { return $false }
    if ($text -notmatch '(?m)^\s*magazine\s*=\s*"[a-z]+\.[a-z0-9-]+"') { return $false }
    return $true
}

$script:PowerShellExe = (Get-Process -Id $PID).Path
if (-not $script:PowerShellExe) {
    $script:PowerShellExe = "powershell.exe"
}

$tempBase = $null
try {
    $repo = Split-Path -Parent $PSScriptRoot
    if (-not $Dll) {
        $candidate = Join-Path $repo "dist\BoltOn.dll"
        if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) {
            $candidate = Join-Path $repo "dist-mod\BoltOn.dll"
        }
        $Dll = $candidate
    }
    $Dll = Resolve-FullPath $Dll
    if (-not (Test-Path -LiteralPath $Dll -PathType Leaf)) {
        throw "DLL not found: $Dll (build it with tools\build-mod.ps1 or pass -Dll)"
    }

    $installer = Join-Path $PSScriptRoot "install-mod.ps1"
    $doctor = Join-Path $PSScriptRoot "doctor.ps1"
    $uninstaller = Join-Path $PSScriptRoot "uninstall-mod.ps1"
    $acceptance = Join-Path $PSScriptRoot "acceptance.ps1"
    foreach ($tool in @($installer, $doctor, $uninstaller, $acceptance)) {
        if (-not (Test-Path -LiteralPath $tool -PathType Leaf)) {
            throw "tool script missing: $tool"
        }
    }

    $tempBase = Join-Path ([System.IO.Path]::GetTempPath()) ("bolt-on install test " + [char]0x00E9 + "-" + [Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Path $tempBase -Force | Out-Null
    $fake = Join-Path $tempBase "game"
    $fakeBin = Join-Path $fake "bin"
    New-Item -ItemType Directory -Path $fakeBin -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $fake "LarpCity.exe") -Value "fake game exe" -Encoding ASCII
    $gameFiles = @("larp.exe", "bbc_mods.dll", "xinput1_4.dll")
    foreach ($name in $gameFiles) {
        Set-Content -LiteralPath (Join-Path $fakeBin $name) -Value ("sentinel-" + $name) -NoNewline -Encoding ASCII
    }
    $gameHashes = @{}
    foreach ($name in $gameFiles) {
        $gameHashes[$name] = (Get-FileHash -LiteralPath (Join-Path $fakeBin $name) -Algorithm SHA256).Hash
    }
    $startingSnapshot = Get-TreeSnapshot $fake
    $outsideFile = Join-Path $tempBase "outside-sentinel.txt"
    Set-Content -LiteralPath $outsideFile -Value "do not touch" -Encoding ASCII
    $outsideHash = (Get-FileHash -LiteralPath $outsideFile -Algorithm SHA256).Hash

    # ---- 1. Install into the fake game folder --------------------------
    $installed = Invoke-Child $installer @("-GamePath", $fake, "-Dll", $Dll)
    Check "install-mod.ps1 -GamePath exits 0 on fake folder" (
        $installed.Code -eq 0 -and $installed.Text -match "kept existing BBC-mods loader"
    ) ("exit " + $installed.Code)

    $targetDll = Join-Path $fake "bin\mods\BoltOn.dll"
    Check "bin\mods\BoltOn.dll exists and is non-zero" (
        (Test-Path -LiteralPath $targetDll -PathType Leaf) -and ((Get-Item -LiteralPath $targetDll).Length -gt 0)
    )

    $configPath = Join-Path $fake "mods\BoltOn\config.toml"
    Check "mods\Bolt-On\config.toml exists and parses" (Test-LoadoutConfig $configPath)

    $modelsConfig = Join-Path $fake "mods\BoltOn\config-attachment-models.toml"
    Check "mods\Bolt-On\config-attachment-models.toml exists" (Test-Path -LiteralPath $modelsConfig -PathType Leaf)

    $settingsPath = Join-Path $fake "mods\BoltOn\settings.ini"
    Check "mods\Bolt-On\settings.ini exists with mod_enabled, empty [guns], empty [part_effects] and no reticle choice" (
        (Test-Path -LiteralPath $settingsPath -PathType Leaf) -and
        ((Get-Content -LiteralPath $settingsPath -Raw) -match "(?m)^mod_enabled\s*=\s*1") -and
        ((Get-Content -LiteralPath $settingsPath -Raw) -match "(?m)^\[guns\]\s*$") -and
        ((Get-Content -LiteralPath $settingsPath -Raw) -match "(?m)^\[part_effects\]\s*$") -and
        ((Get-Content -LiteralPath $settingsPath -Raw) -notmatch "(?m)^\s*(muzzle|barrel|optic|underbarrel|laser|magazine|stock|ammo|charm|paint)\.[^\r\n]*=") -and
        ((Get-Content -LiteralPath $settingsPath -Raw) -notmatch "(?m)^reticle_choice\s*=") -and
        ((Get-Content -LiteralPath $settingsPath -Raw) -notmatch "(?m)^\[reticles\]")
    )

    $installedModels = Count-Glbs (Join-Path $fake "mods\BoltOn\assets\models")
    $sourceModels = Count-Glbs (Join-Path $repo "assets\models")
    Check "mods\Bolt-On\assets\models\ has 70 GLB files" (
        $installedModels -eq 70 -and $sourceModels -eq 70
    ) ("installed " + $installedModels + ", repo " + $sourceModels)

    $expectedShots = Count-Wavs (Join-Path $repo "sound-clips")
    $expectedReloads = Count-Wavs (Join-Path $repo "sound-clips\reloads")
    $expectedAttach = Count-Wavs (Join-Path $repo "sound-clips\attachment_sounds")
    $expectedBase = Count-Wavs (Join-Path $repo "assets\sounds\base")
    $gotShots = Count-Wavs (Join-Path $fake "mods\BoltOn\assets")
    $gotReloads = Count-Wavs (Join-Path $fake "mods\BoltOn\assets\reloads")
    $gotAttach = Count-Wavs (Join-Path $fake "mods\BoltOn\assets\attachment_sounds")
    $gotBase = Count-Wavs (Join-Path $fake "mods\BoltOn\assets\sounds\base")
    $expectedClips = $expectedShots + $expectedReloads + $expectedAttach
    $gotClips = $gotShots + $gotReloads + $gotAttach
    Check "sound clips present with the pack count" (
        $expectedClips -eq 970 -and
        $gotClips -eq $expectedClips -and
        $gotShots -eq $expectedShots -and
        $gotReloads -eq $expectedReloads -and
        $gotAttach -eq $expectedAttach -and
        $gotBase -eq $expectedBase -and
        $expectedBase -eq 2
    ) ("clips " + $gotClips + "/" + $expectedClips + ", base " + $gotBase + "/" + $expectedBase + " (shots " + $gotShots + ", reloads " + $gotReloads + ", variants " + $gotAttach + ")")

    $streamDir = Join-Path $fake "mods\BoltOn\stream"
    Check "mods\Bolt-On\stream\ exists" (Test-Path -LiteralPath $streamDir -PathType Container)

    $changedGame = @()
    foreach ($name in $gameFiles) {
        if ((Get-FileHash -LiteralPath (Join-Path $fakeBin $name) -Algorithm SHA256).Hash -ne $gameHashes[$name]) {
            $changedGame += $name
        }
    }
    Check "install leaves game files unchanged" ($changedGame.Count -eq 0) ($changedGame -join ", ")

    $legacySidearm = Join-Path $fake "mods\BoltOn\SideArmSounds"
    $legacyReloads = Join-Path $fake "mods\BoltOn\PistolReloads"
    New-Item -ItemType Directory -Path $legacySidearm -Force | Out-Null
    New-Item -ItemType Directory -Path $legacyReloads -Force | Out-Null
    $legacySidearmWav = Join-Path $legacySidearm "sidearm.1.wav"
    $legacyReloadWav = Join-Path $legacyReloads "reload.1.wav"
    Set-Content -LiteralPath $legacySidearmWav -Value "old-sidearm" -Encoding ASCII
    Set-Content -LiteralPath $legacyReloadWav -Value "old-reload" -Encoding ASCII
    Set-ItemProperty -LiteralPath $legacySidearmWav -Name IsReadOnly -Value $true
    $secondRefused = Invoke-Child $installer @("-GamePath", $fake, "-Dll", $Dll)
    Check "second install without -Force refuses and keeps the install" (
        $secondRefused.Code -ne 0 -and
        $secondRefused.Text -match "already installed" -and
        (Test-Path -LiteralPath $targetDll -PathType Leaf) -and
        (Test-Path -LiteralPath $legacySidearmWav -PathType Leaf) -and
        (Test-Path -LiteralPath $legacyReloadWav -PathType Leaf)
    ) ("exit " + $secondRefused.Code)
    $secondForced = Invoke-Child $installer @("-GamePath", $fake, "-Dll", $Dll, "-Force")
    Check "second install with -Force succeeds" ($secondForced.Code -eq 0) ("exit " + $secondForced.Code)
    if ($secondForced.Code -ne 0) { Write-Output $secondForced.Text }
    Check "install -Force removes old SideArmSounds and PistolReloads folders" (
        -not (Test-Path -LiteralPath $legacySidearm) -and
        -not (Test-Path -LiteralPath $legacyReloads) -and
        $secondForced.Text -match "removed legacy sound folder .*SideArmSounds" -and
        $secondForced.Text -match "removed legacy sound folder .*PistolReloads"
    ) ("still present: " + ((@($legacySidearm, $legacyReloads) | Where-Object { Test-Path -LiteralPath $_ }) -join ", "))

    Set-ItemProperty -LiteralPath $targetDll -Name IsReadOnly -Value $true
    Set-ItemProperty -LiteralPath $settingsPath -Name IsReadOnly -Value $true
    $readOnlyInstall = Invoke-Child $installer @("-GamePath", $fake, "-Dll", $Dll, "-Force")
    Check "install -Force replaces read-only Bolt-On files" (
        $readOnlyInstall.Code -eq 0 -and
        (Test-Path -LiteralPath $targetDll -PathType Leaf) -and
        (Test-Path -LiteralPath $settingsPath -PathType Leaf)
    ) ("exit " + $readOnlyInstall.Code)
    if ($readOnlyInstall.Code -ne 0) { Write-Output $readOnlyInstall.Text }

    $missingGame = Join-Path $tempBase "missing game"
    $missingInstall = Invoke-Child $installer @("-Root", $missingGame, "-Dll", $Dll)
    Check "install-mod.ps1 reports a missing game folder clearly" (
        $missingInstall.Code -ne 0 -and
        $missingInstall.Text -match "LarpCity folder not found"
    ) ("exit " + $missingInstall.Code)
    $missingUninstall = Invoke-Child $uninstaller @("-Root", $missingGame, "-Force")
    Check "uninstall-mod.ps1 reports a missing game folder clearly" (
        $missingUninstall.Code -ne 0 -and
        $missingUninstall.Text -match "game folder not found"
    ) ("exit " + $missingUninstall.Code)
    $missingAcceptance = Invoke-Child $acceptance @("-Root", $missingGame)
    Check "acceptance.ps1 reports a missing game folder clearly" (
        $missingAcceptance.Code -ne 0 -and
        $missingAcceptance.Text -match "install root not found"
    ) ("exit " + $missingAcceptance.Code)

    # ---- 2. Doctor on the fake folder and the real repo ----------------
    $docFake = Invoke-Child $doctor @("-Root", $fake)
    Check "doctor reports OK for installed files on fake folder" (
        $docFake.Code -eq 0 -and
        $docFake.Text -match "OK mod DLL:" -and
        $docFake.Text -match "OK mod folders: mods\\BoltOn, stream," -and
        $docFake.Text -match "OK config: valid" -and
        $docFake.Text -match "OK keys: valid" -and
        $docFake.Text -match "OK models: 70 model files" -and
        $docFake.Text -match "OK parts: 70 catalogue items" -and
        $docFake.Text -notmatch "(?m)^FAIL " -and
        $docFake.Text -notmatch "doctor error"
    ) ("exit " + $docFake.Code)
    if ($docFake.Code -ne 0 -or $docFake.Text -match "(?m)^FAIL " -or $docFake.Text -match "doctor error") {
        Write-Output $docFake.Text
    }

    $configBackup = [System.IO.File]::ReadAllText($configPath)
    try {
        $newSlotConfig = $configBackup.Replace(
            "[items]",
            "[items]`nbipod = `"bipod.harris`"`nbayonet = `"bayonet.blade`"`nflashlight = `"flashlight.torch`"`ngrenade_launcher = `"grenade_launcher.m203`""
        )
        [System.IO.File]::WriteAllText($configPath, $newSlotConfig)
        $docNewSlots = Invoke-Child $doctor @("-Root", $fake)
        Check "doctor accepts config.toml with the four new slots" (
            $docNewSlots.Code -eq 0 -and
            $docNewSlots.Text -match "OK config: valid \(family rifle, 11 items\)" -and
            $docNewSlots.Text -notmatch "(?m)^(FAIL|WARN) config:"
        ) ("exit " + $docNewSlots.Code)
        if ($docNewSlots.Code -ne 0 -or $docNewSlots.Text -notmatch "OK config: valid") {
            Write-Output $docNewSlots.Text
        }

        $dupConfig = $configBackup + "`n[items]`nmuzzle = `"muzzle.suppressor`"`n"
        [System.IO.File]::WriteAllText($configPath, $dupConfig)
        $docDupTable = Invoke-Child $doctor @("-Root", $fake)
        Check "doctor names the duplicate table in its config warning" (
            $docDupTable.Code -eq 0 -and
            $docDupTable.Text -match "WARN config: invalid \(config: duplicate items table\)"
        ) ("exit " + $docDupTable.Code)
        if ($docDupTable.Text -notmatch "duplicate items table") {
            Write-Output $docDupTable.Text
        }
    } finally {
        [System.IO.File]::WriteAllText($configPath, $configBackup)
    }

    $keysTestPath = Join-Path $fake "mods\BoltOn\bolt-on-keys.ini"
    $settingsTestPath = Join-Path $fake "mods\BoltOn\settings.ini"
    $keysBackup = [System.IO.File]::ReadAllText($keysTestPath)
    $settingsBackup = [System.IO.File]::ReadAllText($settingsTestPath)
    try {
        $customSettings = $settingsBackup -replace '(?m)^\[keys\][ \t]*$', "[keys]`neditor_photo = Q`neditor_zoom_in = PLUS`neditor_zoom_out = MINUS"
        [System.IO.File]::WriteAllText($settingsTestPath, $customSettings)
        $docCustomKeys = Invoke-Child $doctor @("-Root", $fake)
        Check "doctor accepts custom editor keys in settings.ini [keys] including PLUS and MINUS" (
            $docCustomKeys.Code -eq 0 -and
            $docCustomKeys.Text -match "OK keys: valid" -and
            $docCustomKeys.Text -match "settings\.ini \[keys\]" -and
            $docCustomKeys.Text -notmatch "(?m)^(FAIL|WARN) keys:"
        ) ("exit " + $docCustomKeys.Code)
        if ($docCustomKeys.Code -ne 0) { Write-Output $docCustomKeys.Text }

        [System.IO.File]::WriteAllText($settingsTestPath, $customSettings.Replace("editor_photo = Q", "editor_photo = F8"))
        $docF8 = Invoke-Child $doctor @("-Root", $fake)
        Check "doctor warns when an editor key in settings.ini uses fixed F8" (
            $docF8.Code -eq 0 -and
            $docF8.Text -match "WARN keys: fallback: editor_photo cannot use F8"
        ) ("exit " + $docF8.Code)
        if ($docF8.Text -notmatch "WARN keys: fallback: editor_photo cannot use F8") { Write-Output $docF8.Text }

        [System.IO.File]::WriteAllText($settingsTestPath, $settingsBackup + "`n[extras`nreload = F9`n")
        $docBadSection = Invoke-Child $doctor @("-Root", $fake)
        Check "doctor warns on a bad section header and keeps reload F3" (
            $docBadSection.Code -eq 0 -and
            $docBadSection.Text -match "WARN keys: fallback: .*bad section header" -and
            $docBadSection.Text -match "reload=F3" -and
            $docBadSection.Text -notmatch "reload=F9"
        ) ("exit " + $docBadSection.Code)
        if ($docBadSection.Text -notmatch "WARN keys: fallback: .*bad section header") { Write-Output $docBadSection.Text }

        [System.IO.File]::WriteAllText($settingsTestPath, $settingsBackup.Replace("open_editor = F1", "open_editor = F1`nopen_editor = G"))
        $docDup = Invoke-Child $doctor @("-Root", $fake)
        Check "doctor warns on a duplicate action in settings.ini [keys]" (
            $docDup.Code -eq 0 -and
            $docDup.Text -match "WARN keys: fallback: .*duplicate action 'open_editor'"
        ) ("exit " + $docDup.Code)
        if ($docDup.Text -notmatch "WARN keys: fallback: .*duplicate action 'open_editor'") { Write-Output $docDup.Text }

        # Old install: no [keys] section in settings.ini, custom keys in bolt-on-keys.ini.
        [System.IO.File]::WriteAllText($settingsTestPath, $settingsBackup.Replace("[keys]", "[notkeys]"))
        [System.IO.File]::WriteAllText($keysTestPath, $keysBackup + "`neditor_photo = Q`neditor_zoom_in = PLUS`neditor_zoom_out = MINUS`n")
        $docOldKeys = Invoke-Child $doctor @("-Root", $fake)
        Check "doctor still accepts old bolt-on-keys.ini fallback when settings.ini has no [keys]" (
            $docOldKeys.Code -eq 0 -and
            $docOldKeys.Text -match "OK keys: valid" -and
            $docOldKeys.Text -match "bolt-on-keys\.ini" -and
            $docOldKeys.Text -notmatch "(?m)^(FAIL|WARN) keys:"
        ) ("exit " + $docOldKeys.Code)
        if ($docOldKeys.Code -ne 0) { Write-Output $docOldKeys.Text }
    } finally {
        [System.IO.File]::WriteAllText($keysTestPath, $keysBackup)
        [System.IO.File]::WriteAllText($settingsTestPath, $settingsBackup)
    }

    $docRepo = Invoke-Child $doctor @("-Root", $repo)
    Check "doctor handles the real repo path with FAIL and no crash" (
        $docRepo.Code -ne 0 -and
        $docRepo.Text -match "(?m)^FAIL game root:" -and
        $docRepo.Text -notmatch "doctor error|Exception|CategoryInfo"
    ) ("exit " + $docRepo.Code)

    # ---- 3. Doctor with BoltOn.dll deleted -----------------------------
    Remove-Item -LiteralPath $targetDll -Force
    $docNoDll = Invoke-Child $doctor @("-Root", $fake)
    Check "doctor reports FAIL when BoltOn.dll is missing" (
        $docNoDll.Code -ne 0 -and
        $docNoDll.Text -match "(?m)^FAIL mod DLL: missing or empty .*BoltOn\.dll" -and
        $docNoDll.Text -notmatch "doctor error|Exception|CategoryInfo"
    ) ("exit " + $docNoDll.Code)
    if ($docNoDll.Code -eq 0) { Write-Output $docNoDll.Text }

    $reinstalled = Invoke-Child $installer @("-GamePath", $fake, "-Dll", $Dll, "-Force")
    Check "install-mod.ps1 restores the deleted DLL" ($reinstalled.Code -eq 0 -and (Test-Path -LiteralPath $targetDll -PathType Leaf)) ("exit " + $reinstalled.Code)

    # ---- 4. Doctor with mods\Bolt-On missing ---------------------------
    $dataDir = Join-Path $fake "mods\BoltOn"
    Remove-Item -LiteralPath $dataDir -Recurse -Force
    $docNoMod = Invoke-Child $doctor @("-Root", $fake)
    Check "doctor reports FAIL and names missing mods\Bolt-On folder" (
        $docNoMod.Code -ne 0 -and
        $docNoMod.Text -match "(?m)^FAIL mod folders: missing .*mods\\BoltOn" -and
        $docNoMod.Text -match "mods\\BoltOn" -and
        $docNoMod.Text -notmatch "doctor error|Exception|CategoryInfo"
    ) ("exit " + $docNoMod.Code)
    if ($docNoMod.Code -eq 0) { Write-Output $docNoMod.Text }

    $reinstalled = Invoke-Child $installer @("-GamePath", $fake, "-Dll", $Dll, "-Force")
    Check "install-mod.ps1 restores the missing mod folder" ($reinstalled.Code -eq 0 -and (Test-Path -LiteralPath $configPath -PathType Leaf)) ("exit " + $reinstalled.Code)

    # ---- 5. Uninstall refuses without -Force, then removes the mod -----
    $refused = Invoke-Child $uninstaller @("-GamePath", $fake)
    Check "uninstall-mod.ps1 refuses without -Force" (
        $refused.Code -ne 0 -and
        $refused.Text -match "Force" -and
        (Test-Path -LiteralPath $targetDll -PathType Leaf)
    ) ("exit " + $refused.Code)

    Set-ItemProperty -LiteralPath $targetDll -Name IsReadOnly -Value $true
    Set-ItemProperty -LiteralPath $settingsPath -Name IsReadOnly -Value $true
    $uninstalled = Invoke-Child $uninstaller @("-GamePath", $fake, "-Force")
    Check "uninstall-mod.ps1 -Force removes read-only Bolt-On files" (
        $uninstalled.Code -eq 0 -and
        $uninstalled.Text -match "removed .*BoltOn\.dll" -and
        $uninstalled.Text -match "removed .*mods\\BoltOn"
    ) ("exit " + $uninstalled.Code)
    if ($uninstalled.Code -ne 0) { Write-Output $uninstalled.Text }

    $afterSnapshot = Get-TreeSnapshot $fake
    Check "uninstall restores fake folder to its starting files" ($afterSnapshot -eq $startingSnapshot)
    if ($afterSnapshot -ne $startingSnapshot) {
        Write-Output ("before:`n" + $startingSnapshot + "`nafter:`n" + $afterSnapshot)
    }

    $outsideHashAfter = (Get-FileHash -LiteralPath $outsideFile -Algorithm SHA256).Hash
    $baseEntries = @(Get-ChildItem -LiteralPath $tempBase -Force | ForEach-Object { $_.Name } | Sort-Object)
    Check "uninstall leaves files outside the game folder untouched" (
        $outsideHashAfter -eq $outsideHash -and
        $baseEntries.Count -eq 2 -and
        $baseEntries -contains "outside-sentinel.txt" -and
        $baseEntries -contains "game"
    ) ($baseEntries -join ", ")

    # ---- 6. Acceptance on the fake folder with no logs -----------------
    $acc = Invoke-Child $acceptance @("-Root", $fake)
    Check "acceptance.ps1 exits 0 with no logs and does not throw" (
        $acc.Code -eq 0 -and
        $acc.Text -notmatch "Exception|CategoryInfo|At line:"
    ) ("exit " + $acc.Code)
    Check "acceptance.ps1 prints UNKNOWN or FAIL lines with no logs" (
        $acc.Text -match "(?m)^(UNKNOWN|FAIL)\s"
    )
    $reportPath = Join-Path $fake "logs\bolt-on-acceptance.txt"
    $reportExists = Test-Path -LiteralPath $reportPath -PathType Leaf
    $featureLines = @()
    if ($reportExists) {
        $reportLines = @(Get-Content -LiteralPath $reportPath -ErrorAction Stop)
        $featureLines = @($reportLines | Where-Object { $_ -match "^(PASS|FAIL|UNKNOWN)\s" })
    }
    Check "acceptance report exists and has one line per feature" (
        $reportExists -and
        $featureLines.Count -eq 13 -and
        @($featureLines | Where-Object { $_ -match "^UNKNOWN\s" }).Count -eq 13
    ) ("lines " + $featureLines.Count)
    if (-not $reportExists) {
        Write-Output $acc.Text
    }

    # ---- 7. Backup restore and mods.ini key cleanup --------------------
    $fake2 = Join-Path $tempBase "game2"
    $fake2BinMods = Join-Path $fake2 "bin\mods"
    New-Item -ItemType Directory -Path $fake2BinMods -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $fake2 "LarpCity.exe") -Value "fake game exe 2" -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fake2 "bin\bbc_mods.dll") -Value "sentinel-bbc" -NoNewline -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fake2 "bin\xinput1_4.dll") -Value "sentinel-xinput" -NoNewline -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fake2 "mods.ini") -Value @("bolt_on.sounds=1", "keep.me=yes") -Encoding ASCII
    $oldDll = Join-Path $fake2BinMods "BoltOn.dll"
    Set-Content -LiteralPath $oldDll -Value "old-dll" -NoNewline -Encoding ASCII
    $fake2Data = Join-Path $fake2 "mods\BoltOn"
    New-Item -ItemType Directory -Path (Join-Path $fake2Data "docs") -Force | Out-Null
    $legacyDll = Join-Path $fake2 "mods\BoltOn.dll"
    Set-Content -LiteralPath $legacyDll -Value "old-legacy-dll" -NoNewline -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fake2Data "main.lua") -Value "old lua" -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fake2Data "docs\OLD.md") -Value "old docs" -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fake2Data "config.toml") -Value "old config" -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fake2Data "settings.ini") -Value "mod_enabled = 0" -Encoding ASCII

    $installed2 = Invoke-Child $installer @("-GamePath", $fake2, "-Dll", $Dll, "-Force")
    $iniBackup = Join-Path $fake2 "mods.ini.bolt-on.bak"
    Check "install -Force over an older install exits 0 and backs up mods.ini" (
        $installed2.Code -eq 0 -and
        (Test-Path -LiteralPath $iniBackup -PathType Leaf)
    ) ("exit " + $installed2.Code)
    Check "install -Force overwrites old config and settings and removes legacy DLL" (
        (Test-LoadoutConfig (Join-Path $fake2Data "config.toml")) -and
        ((Get-Content -LiteralPath (Join-Path $fake2Data "settings.ini") -Raw) -match "(?m)^mod_enabled\s*=\s*1") -and
        -not (Test-Path -LiteralPath $legacyDll)
    )

    # Simulate the mod writing keys and another change after install.
    Set-Content -LiteralPath (Join-Path $fake2 "mods.ini") -Value @("bolt_on.sounds=1", "changed=1") -Encoding ASCII
    Set-ItemProperty -LiteralPath (Join-Path $fake2 "mods.ini") -Name IsReadOnly -Value $true
    $uninstalled2 = Invoke-Child $uninstaller @("-GamePath", $fake2, "-Force")
    $iniText = ""
    if (Test-Path -LiteralPath (Join-Path $fake2 "mods.ini") -PathType Leaf) {
        $iniText = [System.IO.File]::ReadAllText((Join-Path $fake2 "mods.ini"))
    }
    Check "uninstall removes bolt_on keys from mods.ini and keeps other keys" (
        $uninstalled2.Code -eq 0 -and
        $iniText -match "keep\.me=yes" -and
        $iniText -notmatch "(?m)^\s*bolt_on\."
    ) ("exit " + $uninstalled2.Code)
    Check "uninstall restores the mods.ini backup made by install" (
        $iniText -match "keep\.me=yes" -and
        $iniText -notmatch "changed=1" -and
        -not (Test-Path -LiteralPath $iniBackup)
    )
    Check "uninstall removes the old DLL and mod folder" (
        -not (Test-Path -LiteralPath $oldDll) -and
        -not (Test-Path -LiteralPath (Join-Path $fake2 "bin\mods")) -and
        -not (Test-Path -LiteralPath (Join-Path $fake2 "mods\BoltOn"))
    )
    Check "uninstall removes old leftovers, legacy DLL and backups" (
        -not (Test-Path -LiteralPath (Join-Path $fake2Data "main.lua")) -and
        -not (Test-Path -LiteralPath (Join-Path $fake2Data "docs\OLD.md")) -and
        -not (Test-Path -LiteralPath $legacyDll) -and
        @(Get-ChildItem -LiteralPath $fake2 -Recurse -Force -Filter "*.bolt-on.bak" -ErrorAction SilentlyContinue).Count -eq 0
    )

    # ---- 7a. Refused installs leave the game folder unchanged -----------
    $fakeLegacy = Join-Path $tempBase "game-legacy-conflict"
    New-Item -ItemType Directory -Path (Join-Path $fakeLegacy "bin") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $fakeLegacy "mods") -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $fakeLegacy "bin\larp.exe") -Value "fake exe" -NoNewline -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fakeLegacy "mods\BoltOn.dll") -Value "old legacy dll" -NoNewline -Encoding ASCII
    $legacyBefore = Get-TreeSnapshot $fakeLegacy
    $legacyRefused = Invoke-Child $installer @("-GamePath", $fakeLegacy, "-Dll", $Dll)
    $legacyAfter = Get-TreeSnapshot $fakeLegacy
    Check "refused install over an older BoltOn.dll does not unpack BBC-mods files" (
        $legacyRefused.Code -ne 0 -and
        $legacyRefused.Text -match "older Bolt-On copy" -and
        $legacyAfter -eq $legacyBefore -and
        -not (Test-Path -LiteralPath (Join-Path $fakeLegacy "bin\xinput1_4.dll"))
    ) ("exit " + $legacyRefused.Code)

    $fakeInstalled = Join-Path $tempBase "game-installed-conflict"
    New-Item -ItemType Directory -Path (Join-Path $fakeInstalled "bin\mods") -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $fakeInstalled "bin\larp.exe") -Value "fake exe" -NoNewline -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fakeInstalled "bin\mods\BoltOn.dll") -Value "installed dll" -NoNewline -Encoding ASCII
    $installedBefore = Get-TreeSnapshot $fakeInstalled
    $installedRefused = Invoke-Child $installer @("-GamePath", $fakeInstalled, "-Dll", $Dll)
    $installedAfter = Get-TreeSnapshot $fakeInstalled
    Check "refused install over an existing copy does not unpack BBC-mods files" (
        $installedRefused.Code -ne 0 -and
        $installedRefused.Text -match "already installed" -and
        $installedAfter -eq $installedBefore -and
        -not (Test-Path -LiteralPath (Join-Path $fakeInstalled "bin\bbc_mods.dll"))
    ) ("exit " + $installedRefused.Code)

    # ---- 7b. Uninstall leaves unrelated *.bolt-on.bak files alone -------
    $fake3 = Join-Path $tempBase "game-unrelated-bak"
    New-Item -ItemType Directory -Path (Join-Path $fake3 "bin") -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $fake3 "bin\larp.exe") -Value "current game exe" -NoNewline -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fake3 "bin\larp.exe.bolt-on.bak") -Value "unrelated backup" -NoNewline -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fake3 "notes.txt") -Value "keep me" -NoNewline -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $fake3 "notes.txt.bolt-on.bak") -Value "other backup" -NoNewline -Encoding ASCII
    $before3 = Get-TreeSnapshot $fake3
    $uninstalled3 = Invoke-Child $uninstaller @("-GamePath", $fake3, "-Force")
    $after3 = Get-TreeSnapshot $fake3
    $gameText3 = [System.IO.File]::ReadAllText((Join-Path $fake3 "bin\larp.exe"))
    Check "uninstall leaves unrelated *.bolt-on.bak files and game files untouched" (
        $uninstalled3.Code -eq 0 -and
        $after3 -eq $before3 -and
        $gameText3 -eq "current game exe" -and
        (Test-Path -LiteralPath (Join-Path $fake3 "bin\larp.exe.bolt-on.bak") -PathType Leaf)
    ) ("exit " + $uninstalled3.Code)
    if ($after3 -ne $before3) {
        Write-Output ("before:`n" + $before3 + "`nafter:`n" + $after3)
    }

    # ---- 8. BBC-mods v0.7.46 bundle, loader install and real-loader rehearsal --
    $bbcZip = Join-Path $repo "bbc-mods\bbc-mods-universal-0.7.46.zip"
    $bbcZipOk = (Test-Path -LiteralPath $bbcZip -PathType Leaf) -and
        ((Get-Item -LiteralPath $bbcZip).Length -eq 35086559) -and
        ((Get-Sha256Lower $bbcZip) -eq "af398e7d2b2f3f896dd21905b2cd726e43c301fc416b56530e9797609bd23f10")
    Check "bundled BBC-mods zip is the official v0.7.46 release" $bbcZipOk

    $loaderGame = Join-Path $tempBase "loader game"
    $loaderBin = Join-Path $loaderGame "bin"
    New-Item -ItemType Directory -Path $loaderBin -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $loaderGame "LarpCity.exe") -Value "loader game exe" -Encoding ASCII
    $loaderLarp = Join-Path $loaderBin "larp.exe"
    Set-Content -LiteralPath $loaderLarp -Value "sentinel-larp" -NoNewline -Encoding ASCII
    $loaderLarpHash = Get-Sha256Lower $loaderLarp
    $customPackDir = Join-Path $loaderGame "mods\intimacy\packs\keep_me"
    New-Item -ItemType Directory -Path $customPackDir -Force | Out-Null
    $customPackFile = Join-Path $customPackDir "keep.txt"
    Set-Content -LiteralPath $customPackFile -Value "keep this pack" -Encoding ASCII
    $customPackHash = Get-Sha256Lower $customPackFile

    $freshLoader = Invoke-Child $installer @("-GamePath", $loaderGame, "-Dll", $Dll)
    $freshXinput = Join-Path $loaderBin "xinput1_4.dll"
    $freshBbc = Join-Path $loaderBin "bbc_mods.dll"
    $bundledMods = @("custom_radio.dll", "chainsaw.dll", "vi_body.dll", "car_wardrobe.dll", "lucia_emotes.dll")
    $missingBundled = @($bundledMods | Where-Object { -not (Test-Path -LiteralPath (Join-Path $loaderBin ("mods\" + $_)) -PathType Leaf) })
    Check "install-mod.ps1 installs bundled BBC-mods v0.7.46 loader when missing" (
        $freshLoader.Code -eq 0 -and
        $freshLoader.Text -match "installed BBC-mods v0\.7\.46 loader" -and
        (Test-Path -LiteralPath $freshXinput -PathType Leaf) -and
        (Test-Path -LiteralPath $freshBbc -PathType Leaf) -and
        (Get-Sha256Lower $freshXinput) -eq "e04c5b7bf940aa6dcf6da78c2c9a6a3e6188ae7bce13f9c740bbcb6fb4b7a79f" -and
        (Get-Sha256Lower $freshBbc) -eq "cc3ef7f8a3730de13a5991da78602ae4c013acce47b86e8f152d16ddc899e8c7" -and
        $missingBundled.Count -eq 0 -and
        (Test-Path -LiteralPath (Join-Path $loaderGame "mods\BoltOn\settings.ini") -PathType Leaf) -and
        (Test-Path -LiteralPath (Join-Path $loaderGame "mods\body_studio") -PathType Container) -and
        (Test-Path -LiteralPath (Join-Path $loaderGame "mods\lucia_emotes") -PathType Container)
    ) ("exit " + $freshLoader.Code + ", missing bundled: " + ($missingBundled -join ", "))
    if ($freshLoader.Code -ne 0) { Write-Output $freshLoader.Text }
    Check "loader install keeps game exe, larp.exe and existing custom pack unchanged" (
        ((Get-Sha256Lower $loaderLarp) -eq $loaderLarpHash) -and
        ((Get-Sha256Lower $customPackFile) -eq $customPackHash)
    )

    $savedBbcHash = Get-Sha256Lower $freshBbc
    Set-Content -LiteralPath $freshXinput -Value "newer-loader-sentinel" -NoNewline -Encoding ASCII
    $newerHash = Get-Sha256Lower $freshXinput
    $keepLoader = Invoke-Child $installer @("-GamePath", $loaderGame, "-Dll", $Dll, "-Force")
    Check "install -Force keeps an existing loader and does not overwrite it" (
        $keepLoader.Code -eq 0 -and
        $keepLoader.Text -match "kept existing BBC-mods loader" -and
        (Get-Sha256Lower $freshXinput) -eq $newerHash -and
        (Get-Sha256Lower $freshBbc) -eq $savedBbcHash
    ) ("exit " + $keepLoader.Code)
    if ($keepLoader.Code -ne 0) { Write-Output $keepLoader.Text }

    $replaceLoader = Invoke-Child $installer @("-GamePath", $loaderGame, "-Dll", $Dll, "-Force", "-ReplaceBbcMods")
    Check "install -ReplaceBbcMods replaces the loader with bundled v0.7.46" (
        $replaceLoader.Code -eq 0 -and
        $replaceLoader.Text -match "replaced existing BBC-mods loader" -and
        (Get-Sha256Lower $freshXinput) -eq "e04c5b7bf940aa6dcf6da78c2c9a6a3e6188ae7bce13f9c740bbcb6fb4b7a79f" -and
        (Get-Sha256Lower $freshBbc) -eq $savedBbcHash -and
        (Get-Sha256Lower $customPackFile) -eq $customPackHash
    ) ("exit " + $replaceLoader.Code)
    if ($replaceLoader.Code -ne 0) { Write-Output $replaceLoader.Text }

    Remove-Item -LiteralPath $freshBbc -Force
    $partial = Invoke-Child $installer @("-GamePath", $loaderGame, "-Dll", $Dll, "-Force")
    Check "install refuses an incomplete loader without -ReplaceBbcMods" (
        $partial.Code -ne 0 -and
        $partial.Text -match "incomplete" -and
        (Test-Path -LiteralPath $freshXinput -PathType Leaf) -and
        -not (Test-Path -LiteralPath $freshBbc -PathType Leaf)
    ) ("exit " + $partial.Code)
    if ($partial.Code -ne 0) { Write-Output $partial.Text }

    $realGame = Join-Path $tempBase "real bbc game"
    New-Item -ItemType Directory -Path (Join-Path $realGame "bin") -Force | Out-Null
    Set-Content -LiteralPath (Join-Path $realGame "bin\larp.exe") -Value "real-loader-game" -NoNewline -Encoding ASCII
    Set-Content -LiteralPath (Join-Path $realGame "mods.ini") -Value @("custom_radio.on = 1", "keep.me = yes") -Encoding ASCII
    if ($bbcZipOk) {
        Expand-Archive -LiteralPath $bbcZip -DestinationPath $realGame -Force
    }
    $realBefore = Get-TreeSnapshot $realGame
    $realInstall = Invoke-Child $installer @("-GamePath", $realGame, "-Dll", $Dll)
    Check "install with real v0.7.46 loader and bundled mods keeps the loader" (
        $realInstall.Code -eq 0 -and
        $realInstall.Text -match "kept existing BBC-mods loader" -and
        (Test-Path -LiteralPath (Join-Path $realGame "bin\mods\BoltOn.dll") -PathType Leaf) -and
        (Test-Path -LiteralPath (Join-Path $realGame "mods\BoltOn\settings.ini") -PathType Leaf) -and
        (Test-Path -LiteralPath (Join-Path $realGame "bin\mods\custom_radio.dll") -PathType Leaf) -and
        (Test-Path -LiteralPath (Join-Path $realGame "mods\intimacy") -PathType Container)
    ) ("exit " + $realInstall.Code)
    if ($realInstall.Code -ne 0) { Write-Output $realInstall.Text }
    $docReal = Invoke-Child $doctor @("-Root", $realGame)
    Check "doctor reports OK with real v0.7.46 loader and bundled mods" (
        $docReal.Code -eq 0 -and
        $docReal.Text -match "OK BBC-mods:" -and
        $docReal.Text -match "OK mod DLL:" -and
        $docReal.Text -notmatch "(?m)^FAIL "
    ) ("exit " + $docReal.Code)
    if ($docReal.Code -ne 0) { Write-Output $docReal.Text }
    $realUninstall = Invoke-Child $uninstaller @("-GamePath", $realGame, "-Force")
    $realAfter = Get-TreeSnapshot $realGame
    Check "uninstall with real v0.7.46 loader removes Bolt-On only and restores the folder" (
        $realUninstall.Code -eq 0 -and
        $realAfter -eq $realBefore -and
        -not (Test-Path -LiteralPath (Join-Path $realGame "bin\mods\BoltOn.dll")) -and
        -not (Test-Path -LiteralPath (Join-Path $realGame "mods\BoltOn")) -and
        (Test-Path -LiteralPath (Join-Path $realGame "bin\mods\custom_radio.dll") -PathType Leaf) -and
        (Test-Path -LiteralPath (Join-Path $realGame "bin\bbc_mods.dll") -PathType Leaf) -and
        (Test-Path -LiteralPath (Join-Path $realGame "bin\xinput1_4.dll") -PathType Leaf)
    ) ("exit " + $realUninstall.Code)
    if ($realAfter -ne $realBefore) { Write-Output "real loader folder changed after uninstall" }

    $realReinstall = Invoke-Child $installer @("-GamePath", $realGame, "-Dll", $Dll)
    Check "install after uninstall succeeds and restores Bolt-On files" (
        $realReinstall.Code -eq 0 -and
        (Test-Path -LiteralPath (Join-Path $realGame "bin\mods\BoltOn.dll") -PathType Leaf) -and
        (Test-Path -LiteralPath (Join-Path $realGame "mods\BoltOn\settings.ini") -PathType Leaf)
    ) ("exit " + $realReinstall.Code)
    if ($realReinstall.Code -ne 0) { Write-Output $realReinstall.Text }
    $realUninstall2 = Invoke-Child $uninstaller @("-GamePath", $realGame, "-Force")
    $realAfter2 = Get-TreeSnapshot $realGame
    Check "second uninstall restores the real-loader folder again" (
        $realUninstall2.Code -eq 0 -and
        $realAfter2 -eq $realBefore
    ) ("exit " + $realUninstall2.Code)
} catch {
    $script:Failures += 1
    $message = "test-install.ps1: " + $_.Exception.Message
    [Console]::Error.WriteLine($message)
    Write-Output ("FAIL " + $message)
} finally {
    if ($tempBase -and -not $KeepTemp -and (Test-Path -LiteralPath $tempBase)) {
        Remove-Item -LiteralPath $tempBase -Recurse -Force -ErrorAction SilentlyContinue
    }
}

if ($script:Failures -gt 0) {
    [Console]::Error.WriteLine("install rehearsal: " + $script:Failures + " failed, " + $script:Passed + " passed")
    exit 1
}
Write-Output ("install rehearsal: " + $script:Passed + " checks passed")
exit 0

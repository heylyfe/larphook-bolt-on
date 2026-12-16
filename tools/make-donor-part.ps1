# SPDX-License-Identifier: GPL-3.0-or-later
<#
.SYNOPSIS
Makes one donor test part for Bolt-On's stream override.

.DESCRIPTION
Takes a stock attachment model key, extracts that stock drawable from a
THROWAWAY copy of the LarpCity game data with OpenRAGE, and writes it as
<model name>.zdr in the stream folder so the override can be tested without a
new mesh yet (the part should look exactly as before; that proves the stream
hook works).

No game file is edited, renamed, moved or deleted. Read-only on the game copy.

.NOTES
Two ways to give the donor drawable:
  1. Let OpenRAGE extract it:
       .\make-donor-part.ps1 -ModelKey 0x70E99EEAABEE0EC2 -LarpCopy D:\LarpTest `
         -GameData D:\LarpTestGames -GamePath "data.rpf/.../w_at_pi_suppressor_01.#dr"
  2. Point at an already extracted decoded drawable (as `openrage extract` writes it):
       .\make-donor-part.ps1 -ModelKey 0x70E99EEAABEE0EC2 -LarpCopy D:\LarpTest `
         -DonorDr D:\donor\w_at_pi_suppressor_01.#dr -DrFlags "0x00005DAB,0x00011D71"

The script does not run the game. It does not read any LarpCity install unless
you pass that path.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$ModelKey,

    [Parameter(Mandatory = $true)]
    [string]$LarpCopy,

    # Folder of the game data the throwaway LarpCity copy loads. Only used when
    # -DonorDr is not given.
    [string]$GameData,

    # Inner archive path of the model. Get it from OpenRAGE's file tree, e.g.
    # "data.rpf/.../w_at_pi_suppressor_01.#dr".
    [string]$GamePath,

    # Already extracted decoded drawable (skips OpenRAGE extract).
    [string]$DonorDr,

    # Resource flags from `openrage info <path>`: "system,graphics".
    [string]$DrFlags,

    # OpenRAGE command or path. VISE's guide uses `openrage --game <dir> extract`.
    [string]$OpenRAGE = "openrage",

    # Default: <LarpCopy>\mods\BoltOn\stream
    [string]$OutDir
)

$ErrorActionPreference = "Stop"

function ConvertFrom-HexOrDec([string]$Text, [UInt64]$Default) {
    $clean = ($Text.Trim() -replace "_", "")
    if ($clean -match '^0[xX]([0-9A-Fa-f]+)$') {
        return [Convert]::ToUInt64($Matches[1], 16)
    }
    if ($clean -match '^[0-9]+$') {
        return [UInt64]::Parse($clean)
    }
    if ($Text.Trim() -eq "") { return $Default }
    throw "not a number: $Text"
}

# Model key -> stock model name, from the shipped part table in docs/PART-MODELS.md.
function Resolve-ModelName([UInt64]$Key) {
    $docs = Join-Path $PSScriptRoot "..\docs\PART-MODELS.md"
    if (-not (Test-Path -LiteralPath $docs)) {
        throw "cannot find $docs; run this script from the Bolt-On repository tools folder"
    }
    $keyText = ("{0:X16}" -f $Key)
    foreach ($line in Get-Content -LiteralPath $docs) {
        $m = [regex]::Match($line, '\|\s*`(w_[A-Za-z0-9_]+)`\s*\|\s*`0x([0-9A-Fa-f]{16})`\s*\|')
        if ($m.Success -and $m.Groups[2].Value.ToUpperInvariant() -eq $keyText) {
            return $m.Groups[1].Value
        }
    }
    throw ("model key 0x{0} is not in docs/PART-MODELS.md; pass a key from `config-attachment-models.toml`" -f $keyText)
}

# Reads the Flags line `openrage info` prints, e.g. "Flags: 0x00005DAB, 0x00011D71".
function Get-FlagsFromInfo([string]$OpenRAGEExe, [string]$Path) {
    $info = & $OpenRAGEExe info $Path 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) {
        throw "openrage info failed for $Path`n$info"
    }
    $m = [regex]::Match($info, 'Flags:\s*(0x[0-9A-Fa-f]+)\s*,\s*(0x[0-9A-Fa-f]+)')
    if (-not $m.Success) {
        throw "could not find a Flags line in openrage info for $Path`n$info"
    }
    return @([Convert]::ToUInt32($m.Groups[1].Value.Substring(2), 16), [Convert]::ToUInt32($m.Groups[2].Value.Substring(2), 16))
}

# Turns a decoded drawable (system part + graphics part, as OpenRAGE extracts
# it) into the loose .zdr RAGE9 resource the stream override expects:
# 16-byte RSC8 header + system part + graphics part.
# Header layout follows VISE's scripts/stream-prop/drawable_write.py (MIT).
function Convert-DecodedDrawableToZdr([byte[]]$Decoded, [UInt32]$SysFlags, [UInt32]$GfxFlags, [string]$TargetPath) {
    $sysSize = [int64]($SysFlags -band 0x7FFFFFF0)
    $gfxSize = [int64]($Decoded.Length) - $sysSize
    if ($sysSize -le 0 -or $gfxSize -le 0) {
        throw "decoded drawable size $($Decoded.Length) does not fit system size $sysSize from flags $('0x{0:X8}' -f $SysFlags),$('0x{0:X8}' -f $GfxFlags)"
    }
    $expectedGfx = [int64]($GfxFlags -band 0xFFFFFFF0)
    if ($expectedGfx -ne $gfxSize) {
        throw "graphics size $gfxSize does not match flags $('0x{0:X8}' -f $GfxFlags) (expected $expectedGfx); pass the Flags line from `openrage info` for this file"
    }
    $version = [uint32](0x1F00 -bor (([uint32]$SysFlags -band 0xF) -shl 4) -bor ([uint32]$GfxFlags -band 0xF))
    $newSys = [uint32](([uint32]$SysFlags -band 0x8000000F) -bor [uint32]$sysSize)
    $newGfx = [uint32](([uint32]$GfxFlags -band 0xF) -bor [uint32]$gfxSize)
    $header = New-Object byte[] 16
    [BitConverter]::GetBytes([uint32]0x38435352).CopyTo($header, 0)
    [BitConverter]::GetBytes($version).CopyTo($header, 4)
    [BitConverter]::GetBytes($newSys).CopyTo($header, 8)
    [BitConverter]::GetBytes($newGfx).CopyTo($header, 12)
    $out = New-Object byte[] (16 + $Decoded.Length)
    [Array]::Copy($header, 0, $out, 0, 16)
    [Array]::Copy($Decoded, 0, $out, 16, $Decoded.Length)
    $dir = Split-Path -Parent $TargetPath
    if (-not (Test-Path -LiteralPath $dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
    [IO.File]::WriteAllBytes($TargetPath, $out)
    return $out.Length
}

$key = ConvertFrom-HexOrDec $ModelKey 0
if ($key -eq 0) { throw "ModelKey is zero" }
$modelName = Resolve-ModelName $key
if (-not (Test-Path -LiteralPath $LarpCopy)) { throw "LarpCopy not found: $LarpCopy" }
if (-not $OutDir) { $OutDir = Join-Path $LarpCopy "mods\BoltOn\stream" }

$tempDir = $null
try {
    $decodedPath = $DonorDr
    if (-not $decodedPath) {
        if (-not $GameData) { throw "give -GameData (the throwaway copy's game data folder) or -DonorDr" }
        if (-not $GamePath) { throw "give -GamePath (the model's inner archive path, e.g. data.rpf/.../$modelName.#dr) or -DonorDr" }
        $tempDir = Join-Path ([IO.Path]::GetTempPath()) ("bolt-on-donor-" + [Guid]::NewGuid().ToString("N"))
        New-Item -ItemType Directory -Path $tempDir -Force | Out-Null
        Write-Host "Extracting $GamePath from the throwaway copy (read-only)..."
        & $OpenRAGE --game $GameData extract $GamePath -o $tempDir
        if ($LASTEXITCODE -ne 0) { throw "openrage extract failed with exit code $LASTEXITCODE" }
        $found = Get-ChildItem -LiteralPath $tempDir -Recurse -File | Where-Object { $_.Name -like "*.#dr" -or $_.Extension -eq ".#dr" } | Select-Object -First 1
        if (-not $found) {
            $found = Get-ChildItem -LiteralPath $tempDir -Recurse -File | Select-Object -First 1
        }
        if (-not $found) { throw "openrage extract wrote no file into $tempDir" }
        $decodedPath = $found.FullName
    }
    if (-not (Test-Path -LiteralPath $decodedPath)) { throw "donor drawable not found: $decodedPath" }

    $flags = $null
    if ($DrFlags) {
        $parts = $DrFlags.Split(",")
        if ($parts.Length -ne 2) { throw "-DrFlags must be `system,graphics`, e.g. 0x00005DAB,0x00011D71" }
        $flags = @((ConvertFrom-HexOrDec $parts[0] 0), (ConvertFrom-HexOrDec $parts[1] 0))
    } else {
        $flags = Get-FlagsFromInfo $OpenRAGE $decodedPath
    }
    $bytes = [IO.File]::ReadAllBytes($decodedPath)
    $target = Join-Path $OutDir ($modelName + ".zdr")
    $written = Convert-DecodedDrawableToZdr $bytes ([uint32]$flags[0]) ([uint32]$flags[1]) $target
    Write-Host ""
    Write-Host "Wrote $target ($written bytes) for stock model $modelName (key 0x$('{0:X16}' -f $key))."
    Write-Host "This is the stock donor mesh: the part should look the same as before."
    Write-Host "If it still looks right, the stream override works; replace this file later with our own mesh built on the same donor."
    Write-Host ""
    Write-Host "Enable it in $((Join-Path $LarpCopy 'mods\BoltOn\config.toml')):"
    Write-Host ""
    Write-Host "  [stream_overrides]"
    Write-Host "  enabled = true"
    Write-Host "  models = [`"$modelName`"]"
    Write-Host ""
    Write-Host "Then start the throwaway copy, fit that stock model on a gun, and check logs\bolt-on.log for:"
    Write-Host "  stream override: hook placed at +0x258E220; 1 replacement(s) enabled: $modelName ..."
    Write-Host "  stream override: bound 1 replacement file(s) to RawStreamer"
    Write-Host "Press F5 in game and read the part line in logs\bolt-on-selfcheck.log:"
    Write-Host "  stream override: installed=yes file=present will_use=our mesh"
} finally {
    if ($tempDir -and (Test-Path -LiteralPath $tempDir)) {
        Remove-Item -LiteralPath $tempDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

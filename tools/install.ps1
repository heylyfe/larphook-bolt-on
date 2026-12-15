# Install a Bolt-On .larpmod package into a LarpCity folder with PowerShell only.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\install.ps1 -Package dist\larp.bolt-on-1.2.2.larpmod
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\install.ps1 -Package larp.bolt-on-1.2.2.larpmod -Root "C:\Games\Larp"
#
# It extracts the package files into <Larp>\mods\LarpHook\packages\<mod-id>,
# the folder LarpHook reads. The default Larp folder is C:\Larp. It checks
# every archive name before writing anything. If the package is already
# installed, it stops and keeps your files; add -Force to replace it.

param(
    [Parameter(Mandatory = $true, Position = 0)]
    [string]$Package,
    [string]$Root = "C:\Larp",
    [switch]$Force
)

$ErrorActionPreference = "Stop"
$staging = $null

function Test-SafeArchiveName([string]$Name) {
    if (-not $Name -or $Name.EndsWith("/")) {
        return "unexpected folder entry: $Name"
    }
    if ($Name.Contains("\")) {
        return "backslash in entry name: $Name"
    }
    if ($Name.StartsWith("/") -or $Name -match '^[a-zA-Z]:') {
        return "absolute entry name: $Name"
    }
    foreach ($segment in $Name.Split("/")) {
        if (-not $segment -or $segment -eq "." -or $segment -eq "..") {
            return "unsafe path segment in $Name"
        }
        if ($segment -match '[<>:"|?*\x00-\x1f]') {
            return "unsafe Windows character in $Name"
        }
        if ($segment -match '[ .]$') {
            return "name segment ends with a dot or space: $Name"
        }
        if ($segment -match '^(?i)(con|prn|aux|nul|com[1-9]|lpt[1-9])(\..*)?$') {
            return "reserved Windows device name in $Name"
        }
    }
    return $null
}

try {
    if (-not [System.IO.Path]::IsPathRooted($Package)) {
        $Package = Join-Path (Get-Location).ProviderPath $Package
    }
    $Package = [System.IO.Path]::GetFullPath($Package)
    if (-not (Test-Path -LiteralPath $Package -PathType Leaf)) {
        throw "package not found: $Package"
    }

    if (-not [System.IO.Path]::IsPathRooted($Root)) {
        $Root = Join-Path (Get-Location).ProviderPath $Root
    }
    $Root = [System.IO.Path]::GetFullPath($Root)
    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        throw "LarpCity folder not found: $Root"
    }

    $hookDir = Join-Path $Root "mods\LarpHook"
    if (-not (Test-Path -LiteralPath (Join-Path $Root "mods\LarpHook.dll") -PathType Leaf)) {
        Write-Warning "LarpHook.dll was not found in $(Join-Path $Root 'mods'). Install LarpHook first."
    }

    try {
        Add-Type -AssemblyName System.IO.Compression
        Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction Stop
    } catch {
        # Newer PowerShell has the compression types loaded already.
    }

    $archive = [System.IO.Compression.ZipFile]::OpenRead($Package)
    try {
        $seen = @{}
        $total = [long]0
        $manifestEntry = $null
        $wanted = @("main.lua", "mod.toml", "config.toml")

        if ($archive.Entries.Count -gt 4096) {
            throw "package has too many entries: $($archive.Entries.Count)"
        }
        foreach ($entry in $archive.Entries) {
            $problem = Test-SafeArchiveName $entry.FullName
            if ($problem) {
                throw $problem
            }
            $key = $entry.FullName.ToLowerInvariant()
            if ($seen.ContainsKey($key)) {
                throw "duplicate entry name: $($entry.FullName)"
            }
            $seen[$key] = $true
            if ($entry.Length -gt 64MB) {
                throw "entry is over 64 MiB: $($entry.FullName)"
            }
            $total += $entry.Length
            if ($entry.FullName -eq "mod.toml") {
                $manifestEntry = $entry
            }
        }
        if ($total -gt 256MB) {
            throw "package is over 256 MiB"
        }
        foreach ($name in $wanted) {
            if (-not $seen.ContainsKey($name)) {
                throw "package has no root file: $name"
            }
        }
        if (-not $manifestEntry) {
            throw "package has no mod.toml"
        }

        $reader = New-Object System.IO.StreamReader($manifestEntry.Open(), [System.Text.Encoding]::UTF8)
        try {
            $manifestText = $reader.ReadToEnd()
        } finally {
            $reader.Dispose()
        }
        $id = $null
        $version = $null
        if ($manifestText -match '(?m)^id\s*=\s*"([^"]+)"') { $id = $Matches[1] }
        if ($manifestText -match '(?m)^version\s*=\s*"([^"]+)"') { $version = $Matches[1] }
        if (-not $id -or $id -notmatch '^[a-z0-9][a-z0-9._-]*$') {
            throw "mod.toml has no valid id"
        }
        foreach ($segment in $id.Split(".")) {
            if ($segment -eq "..") {
                throw "mod.toml has an unsafe id: $id"
            }
        }

        $packagesDir = Join-Path $hookDir "packages"
        $destination = Join-Path $packagesDir $id
        if ((Test-Path -LiteralPath $destination) -and -not $Force) {
            throw "$id is already installed at $destination. Add -Force to replace it."
        }

        New-Item -ItemType Directory -Path $packagesDir -Force | Out-Null
        $staging = Join-Path $packagesDir ("." + $id + ".staging-" + [Guid]::NewGuid().ToString("N"))
        New-Item -ItemType Directory -Path $staging -Force | Out-Null
        $stagingFull = [System.IO.Path]::GetFullPath($staging)

        foreach ($entry in $archive.Entries) {
            $relative = $entry.FullName.Replace("/", [System.IO.Path]::DirectorySeparatorChar)
            $target = [System.IO.Path]::GetFullPath((Join-Path $stagingFull $relative))
            if (-not $target.StartsWith($stagingFull + [System.IO.Path]::DirectorySeparatorChar, [System.StringComparison]::OrdinalIgnoreCase)) {
                throw "entry escapes the package folder: $($entry.FullName)"
            }
            $parent = Split-Path -Parent $target
            if (-not (Test-Path -LiteralPath $parent)) {
                New-Item -ItemType Directory -Path $parent -Force | Out-Null
            }
            $input = $entry.Open()
            $output = [System.IO.File]::Create($target)
            try {
                $input.CopyTo($output)
            } finally {
                $output.Dispose()
                $input.Dispose()
            }
        }
        $archive.Dispose()
        $archive = $null

        if (Test-Path -LiteralPath $destination) {
            Remove-Item -LiteralPath $destination -Recurse -Force
        }
        Move-Item -LiteralPath $staging -Destination $destination
        $staging = $null

        Write-Output "Installed $id $version to $destination"
        Write-Output "Start LarpCity. LarpHook loads the package at startup."
    } finally {
        if ($archive) { $archive.Dispose() }
        if ($staging -and (Test-Path -LiteralPath $staging)) {
            Remove-Item -LiteralPath $staging -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
} catch {
    [Console]::Error.WriteLine("install.ps1: " + $_.Exception.Message)
    exit 1
}

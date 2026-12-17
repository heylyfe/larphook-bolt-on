# Generate native/bolt-on-mod/src/catalogue.rs from the editor catalogue.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\embed-native-catalogue.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\embed-native-catalogue.ps1 -OutFile C:\temp\catalogue.rs
#
# PowerShell only. Keeps the native mod's item ids, prices, effects, family
# rules and conflicts in step with tools/bolt-on-gui/catalogue.json.

param(
    [string]$OutFile
)

$ErrorActionPreference = "Stop"

try {
    $root = Split-Path -Parent $PSScriptRoot
    if (-not $OutFile) {
        $OutFile = Join-Path $root "native\bolt-on-mod\src\catalogue.rs"
    }

    $json = [System.IO.File]::ReadAllText((Join-Path $root "tools\bolt-on-gui\catalogue.json"))
    $catalogue = $json | ConvertFrom-Json

    function Format-F32($value) {
        $number = [double]$value
        $text = $number.ToString("0.########", [System.Globalization.CultureInfo]::InvariantCulture)
        if (-not $text.Contains(".")) {
            $text = $text + ".0"
        }
        return $text
    }

    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("// Generated from tools/bolt-on-gui/catalogue.json by tools/embed-native-catalogue.ps1.")
    $lines.Add("// Do not edit by hand: change catalogue.json, then run the generator.")
    $lines.Add("")
    $lines.Add("pub const SLOTS: [&str; $($catalogue.slots.Count)] = [")
    foreach ($slot in $catalogue.slots) {
        $lines.Add("    `"$slot`",")
    }
    $lines.Add("];")
    $lines.Add("")
    $lines.Add("pub struct Item {")
    $lines.Add("    pub id: &'static str,")
    $lines.Add("    pub slot: &'static str,")
    $lines.Add("    pub price: i64,")
    $lines.Add("    pub effect: &'static [(&'static str, f32)],")
    $lines.Add("}")
    $lines.Add("")
    $lines.Add("pub const ITEMS: &[Item] = &[")
    foreach ($item in $catalogue.items) {
        $parts = New-Object System.Collections.Generic.List[string]
        $names = @($item.effect.PSObject.Properties.Name) | Sort-Object
        foreach ($name in $names) {
            $value = $item.effect.PSObject.Properties[$name].Value
            $parts.Add("(`"$name`", $(Format-F32 $value))")
        }
        $effect = ($parts -join ", ")
        $price = [int]$item.price
        $lines.Add("    Item { id: `"$($item.id)`", slot: `"$($item.slot)`", price: $price, effect: &[$effect] },")
    }
    $lines.Add("];")
    $lines.Add("")
    $lines.Add("pub const FAMILIES: &[(&str, &[&str])] = &[")
    $familyNames = @($catalogue.families.PSObject.Properties.Name) | Sort-Object
    foreach ($slot in $familyNames) {
        $values = @($catalogue.families.PSObject.Properties[$slot].Value) | ForEach-Object { "`"$_`"" }
        $lines.Add("    (`"$slot`", &[$($values -join ', ')]),")
    }
    $lines.Add("];")
    $lines.Add("")
    $lines.Add("pub const CONFLICTS: &[(&str, &str)] = &[")
    foreach ($pair in $catalogue.conflicts) {
        $lines.Add("    (`"$($pair.a)`", `"$($pair.b)`"),")
    }
    $lines.Add("];")
    $lines.Add("")

    $text = ($lines -join "`n")
    $parent = Split-Path -Parent $OutFile
    if ($parent -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($OutFile, $text, $utf8)
    Write-Output "wrote $OutFile ($($lines.Count) lines)"
} catch {
    [Console]::Error.WriteLine("embed-native-catalogue.ps1: " + $_.Exception.Message)
    exit 1
}

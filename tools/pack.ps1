# Build the Bolt-On package with Windows PowerShell only.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\pack.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\pack.ps1 -OutDir C:\temp\out
#
# The version comes from mod.toml. The package holds main.lua, mod.toml,
# config.toml, settings.ini, assets/models/, assets/sounds/ and the recorded clips under
# assets/ at its root. Clips come from sound-clips/ in the same layout:
# shot WAVs at assets/ root, reloads/ and attachment_sounds/ beside them.
# The zip has forward-slash names, sorted entries and fixed timestamps, so
# the contents and layout are the same on every Windows PC. It uses no
# external zip tool, only .NET from Windows PowerShell.

param(
    [Parameter(Position = 0)]
    [string]$OutDir
)

$ErrorActionPreference = "Stop"

try {
    $root = Split-Path -Parent $PSScriptRoot
    $manifestPath = Join-Path $root "mod.toml"
    $manifest = [System.IO.File]::ReadAllText($manifestPath)
    $version = $null
    if ($manifest -match '(?m)^version\s*=\s*"([^"]+)"') {
        $version = $Matches[1]
    }
    if (-not $version) {
        throw "pack.ps1: no version in mod.toml"
    }

    if (-not $OutDir) {
        $OutDir = Join-Path $root "dist"
    } elseif (-not [System.IO.Path]::IsPathRooted($OutDir)) {
        $OutDir = Join-Path (Get-Location).ProviderPath $OutDir
    }
    $OutDir = [System.IO.Path]::GetFullPath($OutDir)
    $name = "larp.bolt-on-$version.larpmod"
    $output = Join-Path $OutDir $name

    if (-not ("BoltOnPack" -as [type])) {
        Add-Type -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Text;

public static class BoltOnPack
{
    static readonly uint[] CrcTable = MakeCrcTable();
    const ushort DosTime = 0;
    const ushort DosDate = ((2026 - 1980) << 9) | (1 << 5) | 1;

    static uint[] MakeCrcTable()
    {
        uint[] table = new uint[256];
        for (uint n = 0; n < 256; n++)
        {
            uint value = n;
            for (int bit = 0; bit < 8; bit++)
            {
                value = (value & 1) != 0 ? 0xedb88320u ^ (value >> 1) : value >> 1;
            }
            table[n] = value;
        }
        return table;
    }

    static uint Crc32(byte[] data)
    {
        uint crc = 0xffffffffu;
        for (int i = 0; i < data.Length; i++)
        {
            crc = CrcTable[(crc ^ data[i]) & 0xff] ^ (crc >> 8);
        }
        return crc ^ 0xffffffffu;
    }

    static void Put16(byte[] buffer, int at, int value)
    {
        buffer[at] = (byte)(value & 0xff);
        buffer[at + 1] = (byte)((value >> 8) & 0xff);
    }

    static void Put32(byte[] buffer, int at, uint value)
    {
        buffer[at] = (byte)(value & 0xff);
        buffer[at + 1] = (byte)((value >> 8) & 0xff);
        buffer[at + 2] = (byte)((value >> 16) & 0xff);
        buffer[at + 3] = (byte)((value >> 24) & 0xff);
    }

    static byte[] Deflate(byte[] data)
    {
        using (MemoryStream memory = new MemoryStream())
        {
            using (DeflateStream stream = new DeflateStream(memory, CompressionMode.Compress, true))
            {
                stream.Write(data, 0, data.Length);
            }
            return memory.ToArray();
        }
    }

    static void AddFolder(string root, string folder, string prefix, List<string> files)
    {
        string full = Path.Combine(root, folder.Replace('/', Path.DirectorySeparatorChar));
        if (!Directory.Exists(full))
        {
            throw new DirectoryNotFoundException("missing folder: " + folder);
        }
        foreach (string path in Directory.GetFiles(full, "*", SearchOption.AllDirectories))
        {
            string name = path.Substring(full.Length + 1).Replace('\\', '/');
            if (name.ToLowerInvariant().EndsWith(".larpmod"))
            {
                continue;
            }
            // The old gun-model bank is an optional local override, not a package file.
            if ((prefix + "/" + name).StartsWith("assets/models/guns/"))
            {
                continue;
            }
            // Generated WAVs are made at load time from the two base files.
            if ((prefix + "/" + name).StartsWith("assets/sounds/generated/"))
            {
                continue;
            }
            files.Add(prefix + "/" + name);
        }
    }

    static void AddClipFolder(string root, string sub, string prefix, List<string> files)
    {
        string full = sub.Length == 0
            ? Path.Combine(root, "sound-clips")
            : Path.Combine(root, "sound-clips", sub.Replace('/', Path.DirectorySeparatorChar));
        if (!Directory.Exists(full))
        {
            throw new DirectoryNotFoundException("missing sound clip folder: " + (sub.Length == 0 ? "sound-clips" : "sound-clips/" + sub));
        }
        foreach (string path in Directory.GetFiles(full, "*.wav", SearchOption.TopDirectoryOnly))
        {
            files.Add(prefix + "/" + Path.GetFileName(path));
        }
    }

    static string SourcePath(string root, string relative)
    {
        string direct = Path.Combine(root, relative.Replace('/', Path.DirectorySeparatorChar));
        if (File.Exists(direct))
        {
            return direct;
        }
        if (relative.StartsWith("assets/", StringComparison.Ordinal) && relative.EndsWith(".wav", StringComparison.OrdinalIgnoreCase))
        {
            string rest = relative.Substring("assets/".Length);
            if (!rest.StartsWith("sounds/", StringComparison.Ordinal) && !rest.StartsWith("models/", StringComparison.Ordinal))
            {
                string clip = Path.Combine(root, "sound-clips", rest.Replace('/', Path.DirectorySeparatorChar));
                if (File.Exists(clip))
                {
                    return clip;
                }
            }
        }
        return direct;
    }

    public static int Pack(string root, string output)
    {
        List<string> files = new List<string>();
        files.Add("main.lua");
        files.Add("mod.toml");
        files.Add("config.toml");
        files.Add("settings.ini");
        AddFolder(root, "assets/models", "assets/models", files);
        AddFolder(root, "assets/sounds", "assets/sounds", files);
        AddClipFolder(root, "", "assets", files);
        AddClipFolder(root, "reloads", "assets/reloads", files);
        AddClipFolder(root, "attachment_sounds", "assets/attachment_sounds", files);
        files.Sort(StringComparer.Ordinal);

        string parent = Path.GetDirectoryName(output);
        if (parent.Length > 0)
        {
            Directory.CreateDirectory(parent);
        }

        using (FileStream zip = new FileStream(output, FileMode.Create, FileAccess.Write, FileShare.None))
        {
            List<byte[]> central = new List<byte[]>();
            uint offset = 0;
            foreach (string relative in files)
            {
                string source = SourcePath(root, relative);
                byte[] data = File.ReadAllBytes(source);
                byte[] compressed = Deflate(data);
                uint checksum = Crc32(data);
                byte[] name = Encoding.UTF8.GetBytes(relative);

                byte[] local = new byte[30];
                Put32(local, 0, 0x04034b50u);
                Put16(local, 4, 20);
                Put16(local, 6, 0);
                Put16(local, 8, 8);
                Put16(local, 10, DosTime);
                Put16(local, 12, DosDate);
                Put32(local, 14, checksum);
                Put32(local, 18, (uint)compressed.Length);
                Put32(local, 22, (uint)data.Length);
                Put16(local, 26, name.Length);
                Put16(local, 28, 0);
                zip.Write(local, 0, local.Length);
                zip.Write(name, 0, name.Length);
                zip.Write(compressed, 0, compressed.Length);

                byte[] entry = new byte[46 + name.Length];
                Put32(entry, 0, 0x02014b50u);
                Put16(entry, 4, (3 << 8) | 20);
                Put16(entry, 6, 20);
                Put16(entry, 8, 0);
                Put16(entry, 10, 8);
                Put16(entry, 12, DosTime);
                Put16(entry, 14, DosDate);
                Put32(entry, 16, checksum);
                Put32(entry, 20, (uint)compressed.Length);
                Put32(entry, 24, (uint)data.Length);
                Put16(entry, 28, name.Length);
                Put16(entry, 30, 0);
                Put16(entry, 32, 0);
                Put16(entry, 34, 0);
                Put16(entry, 36, 0);
                Put32(entry, 38, 0x01a40000u);
                Put32(entry, 42, offset);
                Buffer.BlockCopy(name, 0, entry, 46, name.Length);
                central.Add(entry);

                offset += (uint)(local.Length + name.Length + compressed.Length);
            }

            uint centralSize = 0;
            foreach (byte[] entry in central)
            {
                zip.Write(entry, 0, entry.Length);
                centralSize += (uint)entry.Length;
            }

            byte[] end = new byte[22];
            Put32(end, 0, 0x06054b50u);
            Put16(end, 4, 0);
            Put16(end, 6, 0);
            Put16(end, 8, files.Count);
            Put16(end, 10, files.Count);
            Put32(end, 12, centralSize);
            Put32(end, 16, offset);
            Put16(end, 20, 0);
            zip.Write(end, 0, end.Length);
        }
        return files.Count;
    }
}
"@
    }

    $maxPackageBytes = 79000000
    $count = [BoltOnPack]::Pack($root, $output)
    $file = Get-Item -LiteralPath $output
    if ($file.Length -gt $maxPackageBytes) {
        Remove-Item -LiteralPath $output -Force
        throw "package is $($file.Length) bytes, over the $maxPackageBytes byte (79 MB) limit"
    }
    $hash = (Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant()

    Write-Output "$count files"
    Write-Output $output
    Write-Output "  $($file.Length) bytes"
    Write-Output "  limit $maxPackageBytes bytes"
    Write-Output "  sha256 $hash"
} catch {
    [Console]::Error.WriteLine("pack.ps1: " + $_.Exception.Message)
    exit 1
}

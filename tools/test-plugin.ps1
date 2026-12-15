# SPDX-License-Identifier: GPL-3.0-or-later
# Check that BoltOn.dll exports bbc_mod_init and that calling it without
# bbc_mods.dll returns safely without crashing.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-plugin.ps1 -Dll dist\BoltOn.dll

param(
    [Parameter(Mandatory = $true)]
    [string]$Dll
)

$ErrorActionPreference = "Stop"

$source = @"
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class BoltOnPluginCheck
{
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr LoadLibraryW(string path);

    [DllImport("kernel32.dll", CharSet = CharSet.Ansi, SetLastError = true)]
    public static extern IntPtr GetProcAddress(IntPtr module, string name);

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate void BbcInitDelegate(UIntPtr titleBase, uint tlsIndex);

    public static string Run(string dllPath)
    {
        IntPtr module = LoadLibraryW(dllPath);
        if (module == IntPtr.Zero)
        {
            throw new Win32Exception(Marshal.GetLastWin32Error(), "LoadLibraryW failed for " + dllPath);
        }
        IntPtr entry = GetProcAddress(module, "bbc_mod_init");
        if (entry == IntPtr.Zero)
        {
            throw new Exception("DLL does not export bbc_mod_init");
        }
        if (GetProcAddress(module, "larphook_mod_entry") != IntPtr.Zero)
        {
            throw new Exception("DLL still exports the old launcher entry larphook_mod_entry");
        }
        BbcInitDelegate init = (BbcInitDelegate)Marshal.GetDelegateForFunctionPointer(entry, typeof(BbcInitDelegate));
        init(UIntPtr.Zero, 0u);
        return "bbc_mod_init export ok; entry returned safely without bbc_mods.dll";
    }
}
"@

try {
    if (-not (Test-Path -LiteralPath $Dll -PathType Leaf)) {
        throw "DLL not found: $Dll"
    }
    $Dll = [System.IO.Path]::GetFullPath($Dll)
    if (-not ("BoltOnPluginCheck" -as [type])) {
        Add-Type -TypeDefinition $source -Language CSharp
    }
    Write-Output ([BoltOnPluginCheck]::Run($Dll))
} catch {
    [Console]::Error.WriteLine("test-plugin.ps1: " + $_.Exception.Message)
    exit 1
}

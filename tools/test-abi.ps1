# Call the built BoltOn.dll through the C ABI with a fake host.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File tools\test-abi.ps1 -Dll dist\BoltOn.dll -Mode valid
#   ... -Mode mismatch
#   ... -Mode badhost
#
# PowerShell only: Add-Type supplies the fake host callbacks, LoadLibraryW and
# GetProcAddress call the real DLL export. Run each mode in its own process.

param(
    [Parameter(Mandatory = $true)]
    [string]$Dll,
    [ValidateSet("valid", "mismatch", "badhost")]
    [string]$Mode = "valid",
    [string]$Root
)

$ErrorActionPreference = "Stop"

$source = @"
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class BoltOnAbiCheck
{
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr LoadLibraryW(string path);

    [DllImport("kernel32.dll", CharSet = CharSet.Ansi, SetLastError = true)]
    public static extern IntPtr GetProcAddress(IntPtr module, string name);

    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate uint EntryDelegate(IntPtr host);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate void LogDelegate(IntPtr user, uint level, IntPtr message);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate int WeaponReadDelegate(IntPtr user, IntPtr state);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate int WeaponWriteDelegate(IntPtr user, IntPtr state);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate int WeaponRestoreDelegate(IntPtr user, uint weaponId);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate int SoundPlayDelegate(IntPtr user, IntPtr path, uint channel, float volume);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate int ModelSwapDelegate(IntPtr user, uint weaponId, IntPtr path);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate uint PollEventsDelegate(IntPtr user);
    [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
    public delegate int KeyDownDelegate(IntPtr user, uint vk);

    [StructLayout(LayoutKind.Sequential, Pack = 0)]
    public struct HostApi
    {
        public uint abi_version;
        public uint struct_size;
        public IntPtr user;
        public IntPtr game_version;
        public IntPtr log;
        public IntPtr weapon_read;
        public IntPtr weapon_write;
        public IntPtr weapon_restore;
        public IntPtr sound_play;
        public IntPtr model_swap;
        public IntPtr poll_events;
        public IntPtr key_down;
    }

    const int WeaponStateSize = 352;

    static IntPtr weaponState;
    static IntPtr hostMemory;
    static IntPtr versionMemory;
    static string logs = "";
    static int writes = 0;
    static int restores = 0;
    static int soundCalls = 0;
    static int modelCalls = 0;
    static uint lastWeaponId = 0;
    static uint lastRounds = 0;
    static float lastDamage = 0;
    static string lastMuzzle = "";
    static string lastModel = "";
    static bool holdLog = true;

    // Keep delegates alive while the worker thread runs.
    static LogDelegate logDelegate = LogCallback;
    static WeaponReadDelegate readDelegate = ReadCallback;
    static WeaponWriteDelegate writeDelegate = WriteCallback;
    static WeaponRestoreDelegate restoreDelegate = RestoreCallback;
    static SoundPlayDelegate soundDelegate = SoundCallback;
    static ModelSwapDelegate modelDelegate = ModelCallback;
    static PollEventsDelegate pollDelegate = PollCallback;
    static KeyDownDelegate keyDelegate = KeyCallback;

    static void LogCallback(IntPtr user, uint level, IntPtr message)
    {
        string text = Marshal.PtrToStringAnsi(message);
        if (text == null) { text = ""; }
        lock (logs) { logs = logs + "[" + level + "] " + text + "\n"; }
    }

    static void WriteU32(IntPtr ptr, int offset, uint value)
    {
        Marshal.WriteInt32(new IntPtr(ptr.ToInt64() + offset), unchecked((int)value));
    }

    static void WriteFloat(IntPtr ptr, int offset, float value)
    {
        byte[] bytes = BitConverter.GetBytes(value);
        Marshal.Copy(bytes, 0, new IntPtr(ptr.ToInt64() + offset), 4);
    }

    static float ReadFloat(IntPtr ptr, int offset)
    {
        byte[] bytes = new byte[4];
        Marshal.Copy(new IntPtr(ptr.ToInt64() + offset), bytes, 0, 4);
        return BitConverter.ToSingle(bytes, 0);
    }

    static string ReadSlot(IntPtr ptr, int index)
    {
        byte[] bytes = new byte[32];
        Marshal.Copy(new IntPtr(ptr.ToInt64() + 16 + index * 32), bytes, 0, 32);
        int len = 0;
        while (len < bytes.Length && bytes[len] != 0) { len = len + 1; }
        return Encoding.UTF8.GetString(bytes, 0, len);
    }

    static int ReadCallback(IntPtr user, IntPtr state)
    {
        byte[] zeros = new byte[WeaponStateSize];
        Marshal.Copy(zeros, 0, state, zeros.Length);
        WriteU32(state, 0, WeaponStateSize);
        WriteU32(state, 4, 7);
        WriteU32(state, 8, 7); // equipped | slots valid | stats valid
        WriteU32(state, 12, 30);
        for (int i = 0; i < 10; i = i + 1) { WriteFloat(state, 304 + i * 4, 100.0f); }
        WriteFloat(state, 304 + 10 * 4, 1.0f);
        WriteFloat(state, 304 + 11 * 4, 1.0f);
        return 0;
    }

    static int WriteCallback(IntPtr user, IntPtr state)
    {
        lastWeaponId = unchecked((uint)Marshal.ReadInt32(state, 4));
        lastRounds = unchecked((uint)Marshal.ReadInt32(state, 12));
        lastDamage = ReadFloat(state, 304);
        lastMuzzle = ReadSlot(state, 0);
        Interlocked.Increment(ref writes);
        return 0;
    }

    static int RestoreCallback(IntPtr user, uint weaponId)
    {
        Interlocked.Increment(ref restores);
        return 0;
    }

    static int SoundCallback(IntPtr user, IntPtr path, uint channel, float volume)
    {
        Interlocked.Increment(ref soundCalls);
        return 0;
    }

    static int ModelCallback(IntPtr user, uint weaponId, IntPtr path)
    {
        lastModel = Marshal.PtrToStringAnsi(path);
        Interlocked.Increment(ref modelCalls);
        return 0;
    }

    static uint PollCallback(IntPtr user) { return 0; }
    static int KeyCallback(IntPtr user, uint vk) { return 0; }

    static void Check(bool condition, string message)
    {
        if (!condition) { throw new Exception("ABI check failed: " + message); }
    }

    public static string Run(string dllPath, string mode, string root)
    {
        Environment.SetEnvironmentVariable("BOLT_ON_ROOT", root);
        string keys = Path.Combine(root, "bolt-on-keys.ini");
        if (File.Exists(keys)) { Environment.SetEnvironmentVariable("BOLT_ON_KEYS", keys); }
        else { Environment.SetEnvironmentVariable("BOLT_ON_KEYS", ""); }

        weaponState = Marshal.AllocHGlobal(WeaponStateSize);
        byte[] zeros = new byte[WeaponStateSize];
        Marshal.Copy(zeros, 0, weaponState, zeros.Length);

        string version = mode == "mismatch" ? "9.9.9" : "1.3.1";
        versionMemory = Marshal.StringToHGlobalAnsi(version);
        hostMemory = Marshal.AllocHGlobal(Marshal.SizeOf(typeof(HostApi)));
        HostApi api = new HostApi();
        api.abi_version = mode == "badhost" ? 2u : 1u;
        api.struct_size = (uint)Marshal.SizeOf(typeof(HostApi));
        api.user = IntPtr.Zero;
        api.game_version = versionMemory;
        api.log = Marshal.GetFunctionPointerForDelegate(logDelegate);
        api.weapon_read = Marshal.GetFunctionPointerForDelegate(readDelegate);
        api.weapon_write = Marshal.GetFunctionPointerForDelegate(writeDelegate);
        api.weapon_restore = Marshal.GetFunctionPointerForDelegate(restoreDelegate);
        api.sound_play = Marshal.GetFunctionPointerForDelegate(soundDelegate);
        api.model_swap = Marshal.GetFunctionPointerForDelegate(modelDelegate);
        api.poll_events = Marshal.GetFunctionPointerForDelegate(pollDelegate);
        api.key_down = Marshal.GetFunctionPointerForDelegate(keyDelegate);
        Check(api.struct_size == 88u, "HostApi managed size is " + api.struct_size + ", expected 88");
        Marshal.StructureToPtr(api, hostMemory, false);

        IntPtr module = LoadLibraryW(dllPath);
        if (module == IntPtr.Zero)
        {
            throw new Win32Exception(Marshal.GetLastWin32Error(), "LoadLibraryW failed for " + dllPath);
        }
        IntPtr entryPtr = GetProcAddress(module, "larphook_mod_entry");
        Check(entryPtr != IntPtr.Zero, "DLL does not export larphook_mod_entry");
        EntryDelegate entry = (EntryDelegate)Marshal.GetDelegateForFunctionPointer(entryPtr, typeof(EntryDelegate));
        uint result = entry(hostMemory);

        if (mode == "badhost")
        {
            Check(result == 0u, "wrong ABI version should return 0, got " + result);
            return "badhost ok: larphook_mod_entry returned 0";
        }

        Check(result == 1u, "larphook_mod_entry should return 1, got " + result);

        if (mode == "mismatch")
        {
            Thread.Sleep(300);
            string logText = logs;
            Check(writes == 0, "version mismatch must not write the weapon");
            Check(modelCalls == 0, "version mismatch must not swap the model");
            Check(soundCalls == 0, "version mismatch must not play sounds");
            Check(logText.Contains("does not match 1.3.1"), "missing version log: " + logText);
            Check(logText.Contains("hooks off, game keeps running"), "missing degrade log: " + logText);
            return "mismatch ok: returned 1, logged version mismatch, no hooks called";
        }

        int waited = 0;
        while (writes == 0 && waited < 4000)
        {
            Thread.Sleep(50);
            waited += 50;
        }
        string validLog = logs;
        Check(writes >= 1, "fake host saw no weapon_write; log:\n" + validLog);
        Check(lastWeaponId == 7u, "weapon id should be 7, got " + lastWeaponId);
        Check(lastMuzzle == "muzzle.suppressor", "muzzle slot should be muzzle.suppressor, got " + lastMuzzle);
        Check(Math.Abs(lastDamage - 93.0f) < 0.05f, "damage stat should be 93, got " + lastDamage);
        Check(lastRounds == 48u, "rounds should be 48, got " + lastRounds);
        Check(modelCalls >= 1, "model_swap was not called; log:\n" + validLog);
        Check(lastModel.EndsWith("rifle.glb", StringComparison.OrdinalIgnoreCase), "model path should end with rifle.glb, got " + lastModel);
        Check(validLog.Contains("Bolt-On native"), "missing registration log");
        Check(validLog.Contains("applied to weapon 7"), "missing apply log: " + validLog);
        return "valid ok: returned 1, " + writes + " weapon write(s), damage " + lastDamage +
            ", muzzle " + lastMuzzle + ", rounds " + lastRounds + ", model " + lastModel;
    }
}
"@

try {
    if (-not (Test-Path -LiteralPath $Dll -PathType Leaf)) {
        throw "DLL not found: $Dll"
    }
    $Dll = [System.IO.Path]::GetFullPath($Dll)
    $repo = Split-Path -Parent $PSScriptRoot
    if (-not $Root) {
        $Root = $repo
    }
    if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
        throw "root not found: $Root"
    }
    $Root = [System.IO.Path]::GetFullPath($Root)
    if (-not ("BoltOnAbiCheck" -as [type])) {
        Add-Type -TypeDefinition $source -Language CSharp
    }
    $report = [BoltOnAbiCheck]::Run($Dll, $Mode, $Root)
    Write-Output $report
} catch {
    [Console]::Error.WriteLine("test-abi.ps1: " + $_.Exception.Message)
    exit 1
}

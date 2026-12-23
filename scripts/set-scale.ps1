param(
    [ValidateSet(100, 125, 150, 175, 200)][int]$Percent = 100
)

Add-Type @"
using System;
using System.Runtime.InteropServices;

public static class DisplayScale
{
    [StructLayout(LayoutKind.Sequential)]
    public struct LUID { public uint Low; public int High; }

    [StructLayout(LayoutKind.Sequential)]
    public struct HEADER { public int Type; public int Size; public LUID Adapter; public uint Id; }

    [StructLayout(LayoutKind.Sequential)]
    public struct GET { public HEADER Header; public int Min; public int Cur; public int Max; }

    [StructLayout(LayoutKind.Sequential)]
    public struct SET { public HEADER Header; public int Rel; }

    [StructLayout(LayoutKind.Sequential)]
    public struct RATIONAL { public uint N; public uint D; }

    [StructLayout(LayoutKind.Sequential)]
    public struct SOURCE { public LUID Adapter; public uint Id; public uint ModeIdx; public uint Flags; }

    [StructLayout(LayoutKind.Sequential)]
    public struct TARGET
    {
        public LUID Adapter; public uint Id; public uint ModeIdx; public int Tech; public int Rot; public int Scal;
        public RATIONAL Rate; public int Order; public int Avail; public uint Flags;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct PATH { public SOURCE Source; public TARGET Target; public uint Flags; }

    [StructLayout(LayoutKind.Sequential, Size = 64)]
    public struct MODE { public int Type; public uint Id; public LUID Adapter; }

    [DllImport("user32.dll")] static extern int GetDisplayConfigBufferSizes(uint flags, out uint paths, out uint modes);
    [DllImport("user32.dll")] static extern int QueryDisplayConfig(uint flags, ref uint paths, [Out] PATH[] pathArray, ref uint modes, [Out] MODE[] modeArray, IntPtr topology);
    [DllImport("user32.dll")] static extern int DisplayConfigGetDeviceInfo(ref GET packet);
    [DllImport("user32.dll")] static extern int DisplayConfigSetDeviceInfo(ref SET packet);

    static readonly int[] Steps = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };

    public static string Apply(int percent)
    {
        uint pathCount, modeCount;
        GetDisplayConfigBufferSizes(2, out pathCount, out modeCount);
        var paths = new PATH[pathCount];
        var modes = new MODE[modeCount];
        QueryDisplayConfig(2, ref pathCount, paths, ref modeCount, modes, IntPtr.Zero);
        var source = paths[0].Source;
        var get = new GET();
        get.Header.Type = -3;
        get.Header.Size = Marshal.SizeOf(typeof(GET));
        get.Header.Adapter = source.Adapter;
        get.Header.Id = source.Id;
        DisplayConfigGetDeviceInfo(ref get);
        int recommended = -get.Min;
        int target = Array.IndexOf(Steps, percent);
        int rel = target - recommended;
        string before = Steps[recommended + get.Cur] + "%";
        if (rel < get.Min || rel > get.Max) return "unsupported before=" + before;
        var set = new SET();
        set.Header.Type = -4;
        set.Header.Size = Marshal.SizeOf(typeof(SET));
        set.Header.Adapter = source.Adapter;
        set.Header.Id = source.Id;
        set.Rel = rel;
        int code = DisplayConfigSetDeviceInfo(ref set);
        return "before=" + before + " set=" + percent + "% code=" + code;
    }
}
"@

[DisplayScale]::Apply($Percent)

Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class PW
{
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool GetWindowDisplayAffinity(IntPtr h, out uint a);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] static extern IntPtr GetLong(IntPtr h, int i);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    public static List<string> Dump(uint wantPid)
    {
        var rows = new List<string>();
        EnumWindows((h, l) =>
        {
            uint pid; GetWindowThreadProcessId(h, out pid);
            if (pid != wantPid || !IsWindowVisible(h)) return true;
            var t = new StringBuilder(128); GetWindowText(h, t, 128);
            var c = new StringBuilder(128); GetClassName(h, c, 128);
            RECT r; GetWindowRect(h, out r);
            uint aff; GetWindowDisplayAffinity(h, out aff);
            long ex = GetLong(h, -20).ToInt64();
            rows.Add(string.Format("{0,-14} {1,-22} {2,5}x{3,-5} at {4},{5}  affinity={6} topmost={7} layered={8} transparent={9} noredirect={10}",
                t, c, r.R - r.L, r.B - r.T, r.L, r.T, aff, (ex & 8) != 0, (ex & 0x80000) != 0, (ex & 0x20) != 0, (ex & 0x200000) != 0));
            return true;
        }, IntPtr.Zero);
        return rows;
    }
}
"@
$p = Get-Process pomar -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -or $true } | Select-Object -First 1
$targets = Get-CimInstance Win32_Process -Filter "Name='pomar.exe'" | Where-Object { $_.CommandLine -notmatch 'watchdog' }
foreach ($t in $targets) { [PW]::Dump([uint32]$t.ProcessId) }

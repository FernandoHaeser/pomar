param(
    [int]$Cycles = 50,
    [int]$PearX = 1092,
    [int]$PearY = 1010,
    [int]$Pad = 30
)
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class SS
{
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, UIntPtr e);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    public static int FaceCount;
    public static int GlassMatches;
    public static int GlassCount;
    public static RECT Face;
    public static void Scan(int pad)
    {
        FaceCount = 0; GlassMatches = 0; GlassCount = 0;
        var glass = new List<RECT>();
        EnumWindows((h, l) =>
        {
            if (!IsWindowVisible(h)) return true;
            var t = new StringBuilder(128); GetWindowText(h, t, 128);
            var c = new StringBuilder(128); GetClassName(h, c, 128);
            RECT r; GetWindowRect(h, out r);
            if (t.ToString() == "Pomar Settings") { FaceCount++; Face = r; }
            if (c.ToString() == "PomarGlass") glass.Add(r);
            return true;
        }, IntPtr.Zero);
        foreach (var g in glass)
        {
            if (FaceCount > 0 && Math.Abs(g.L - (Face.L - pad)) <= 1 && Math.Abs(g.T - (Face.T - pad)) <= 1 && Math.Abs(g.R - (Face.R + pad)) <= 1 && Math.Abs(g.B - (Face.B + pad)) <= 1) GlassMatches++;
        }
        GlassCount = glass.Count;
    }
    public static void Click(int x, int y)
    {
        SetCursorPos(x - 4, y); System.Threading.Thread.Sleep(80);
        SetCursorPos(x, y); System.Threading.Thread.Sleep(150);
        mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(40);
        mouse_event(4, 0, 0, 0, UIntPtr.Zero);
    }
    public static void Key(byte vk)
    {
        keybd_event(vk, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(30);
        keybd_event(vk, 0, 2, UIntPtr.Zero);
    }
    public static void Chord(byte mod, byte vk)
    {
        keybd_event(mod, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(30);
        keybd_event(vk, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(30);
        keybd_event(vk, 0, 2, UIntPtr.Zero); System.Threading.Thread.Sleep(30);
        keybd_event(mod, 0, 2, UIntPtr.Zero);
    }
    public static void Drag(int x0, int y0, int x1, int y1, int steps)
    {
        SetCursorPos(x0, y0); System.Threading.Thread.Sleep(40);
        mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(40);
        for (int i = 1; i <= steps; i++) { SetCursorPos(x0 + (x1 - x0) * i / steps, y0 + (y1 - y0) * i / steps); System.Threading.Thread.Sleep(12); }
        mouse_event(4, 0, 0, 0, UIntPtr.Zero);
    }
}
"@
$failures = @()
function Check([string]$label, [bool]$expectOpen) {
    [SS]::Scan($Pad)
    if ($expectOpen) {
        if ([SS]::FaceCount -ne 1) { $script:failures += "$label faces=$([SS]::FaceCount)" }
        elseif ([SS]::GlassMatches -lt 1) { $script:failures += "$label glass not aligned face=$([SS]::Face.L),$([SS]::Face.T)" }
    } else {
        if ([SS]::FaceCount -ne 0) { $script:failures += "$label face still visible" }
    }
}
for ($i = 1; $i -le $Cycles; $i++) {
    [SS]::Click($PearX, $PearY)
    Start-Sleep -Milliseconds 900
    Check "open#$i" $true
    [SS]::Scan($Pad)
    [SS]::Click([SS]::Face.L + 33, [SS]::Face.T + 35)
    Start-Sleep -Milliseconds 700
    Check "close#$i" $false
}
"open/close cycles: $Cycles, failures so far: $($failures.Count)"
[SS]::Click($PearX, $PearY)
Start-Sleep -Milliseconds 900
[SS]::Scan($Pad)
$fx = ([SS]::Face.L + [SS]::Face.R) / 2
$fy = [SS]::Face.T + 20
for ($d = 0; $d -lt 8; $d++) {
    [SS]::Drag([int]$fx, [int]$fy, [int]($fx + 300 - 80 * $d), [int]($fy + 120 - 30 * $d), 8)
    Start-Sleep -Milliseconds 150
    Check "drag#$d" $true
    [SS]::Scan($Pad)
    $fx = ([SS]::Face.L + [SS]::Face.R) / 2
    $fy = [SS]::Face.T + 20
}
for ($k = 0; $k -lt 3; $k++) {
    [SS]::Click($PearX, $PearY)
    Start-Sleep -Milliseconds 200
    Check "reopen-while-open#$k" $true
}
"drag + reopen-while-open done, failures: $($failures.Count)"
[SS]::Scan($Pad)
$left = [SS]::Face.L
$top = [SS]::Face.T
[SS]::Click($left + 90, $top + 123)
Start-Sleep -Milliseconds 200
for ($r = 0; $r -lt 25; $r++) {
    [SS]::Drag($left + 535, $top + 201, $left + 670, $top + 201, 4)
    [SS]::Drag($left + 670, $top + 201, $left + 535, $top + 201, 4)
}
Check "after-blur-slider-bursts" $true
[SS]::Click($left + 90, $top + 157)
Start-Sleep -Milliseconds 200
for ($r = 0; $r -lt 8; $r++) {
    [SS]::Drag($left + 535, $top + 166, $left + 670, $top + 166, 6)
    Start-Sleep -Milliseconds 120
    [SS]::Drag($left + 670, $top + 166, $left + 535, $top + 166, 6)
    Start-Sleep -Milliseconds 120
}
Start-Sleep -Milliseconds 600
Check "after-icon-size-resize-with-window-open" $true
for ($r = 0; $r -lt 40; $r++) { [SS]::Click($left + 703, $top + 471) }
Start-Sleep -Milliseconds 400
Check "after-toggle-burst" $true
for ($r = 0; $r -lt 3; $r++) {
    [SS]::Chord(0x12, 0x20)
    Start-Sleep -Milliseconds 500
    [SS]::Chord(0x12, 0x20)
    Start-Sleep -Milliseconds 500
}
Check "after-alt-space" $true
if (-not (Get-Process pomar -ErrorAction SilentlyContinue)) { $failures += "pomar process died" }
"stress phases done, failures: $($failures.Count)"
[SS]::Scan($Pad)
[SS]::Click([SS]::Face.L + 33, [SS]::Face.T + 35)
Start-Sleep -Milliseconds 800
Check "final-close" $false
if ($failures.Count -eq 0) { "PASS" } else { $failures | Select-Object -First 20 }

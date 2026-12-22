param(
    [string]$Region = "0,0,1920,60",
    [string]$Steps = "",
    [int]$TailMs = 500,
    [string]$Strip = "",
    [int]$StripEvery = 2,
    [int]$StripMax = 24,
    [double]$Threshold = 0.15
)
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Probe
{
    [StructLayout(LayoutKind.Sequential)] struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort vk, scan; public uint flags, time; public IntPtr extra; }
    [StructLayout(LayoutKind.Explicit)] struct INPUTUNION { [FieldOffset(0)] public MOUSEINPUT mi; [FieldOffset(0)] public KEYBDINPUT ki; }
    [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public INPUTUNION u; }
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint n, INPUT[] inputs, int size);
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
    [StructLayout(LayoutKind.Sequential)] struct POINT { public int x, y; }

    static readonly Stopwatch Clock = Stopwatch.StartNew();
    static int curX, curY;

    static void Mouse(uint flags, int x, int y)
    {
        var input = new INPUT[1];
        input[0].type = 0;
        input[0].u.mi = new MOUSEINPUT { dx = x, dy = y, dwFlags = flags };
        SendInput(1, input, Marshal.SizeOf(typeof(INPUT)));
    }

    public static void MoveTo(int x, int y)
    {
        int w = GetSystemMetrics(0), h = GetSystemMetrics(1);
        Mouse(0x0001 | 0x8000, (int)((x + 0.5) * 65535.0 / w), (int)((y + 0.5) * 65535.0 / h));
        curX = x; curY = y;
    }

    public static void Glide(int x, int y, int steps, int stepMs)
    {
        POINT p; GetCursorPos(out p);
        int sx = p.x, sy = p.y;
        for (int i = 1; i <= steps; i++)
        {
            double t = (double)i / steps;
            t = t * t * (3 - 2 * t);
            MoveTo((int)Math.Round(sx + (x - sx) * t), (int)Math.Round(sy + (y - sy) * t));
            Thread.Sleep(stepMs);
        }
    }

    public static void Down(bool right) { Mouse(right ? 0x0008u : 0x0002u, 0, 0); }
    public static void Up(bool right) { Mouse(right ? 0x0010u : 0x0004u, 0, 0); }

    public static void Key(ushort vk)
    {
        var down = new INPUT[1];
        down[0].type = 1; down[0].u.ki = new KEYBDINPUT { vk = vk };
        SendInput(1, down, Marshal.SizeOf(typeof(INPUT)));
        Thread.Sleep(60);
        var up = new INPUT[1];
        up[0].type = 1; up[0].u.ki = new KEYBDINPUT { vk = vk, flags = 2 };
        SendInput(1, up, Marshal.SizeOf(typeof(INPUT)));
    }

    static ushort VkOf(string name)
    {
        switch (name.ToLower())
        {
            case "alt": return 0x12; case "ctrl": return 0x11; case "shift": return 0x10; case "win": return 0x5B;
            case "space": return 0x20; case "enter": return 0x0D; case "esc": return 0x1B; case "tab": return 0x09;
            case "down": return 0x28; case "up": return 0x26; case "left": return 0x25; case "right": return 0x27;
            case "backspace": return 0x08;
        }
        if (name.Length == 1) return (ushort)char.ToUpper(name[0]);
        return 0;
    }

    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code, uint type);

    static void KeyEvent(ushort vk, bool up)
    {
        var input = new INPUT[1];
        input[0].type = 1; input[0].u.ki = new KEYBDINPUT { vk = vk, scan = (ushort)MapVirtualKey(vk, 0), flags = up ? 2u : 0u };
        SendInput(1, input, Marshal.SizeOf(typeof(INPUT)));
    }

    public static void Chord(string text)
    {
        var parts = text.Split('+');
        var codes = new List<ushort>();
        foreach (var part in parts) codes.Add(VkOf(part));
        foreach (var code in codes) { KeyEvent(code, false); Thread.Sleep(12); }
        Thread.Sleep(50);
        for (int i = codes.Count - 1; i >= 0; i--) { KeyEvent(codes[i], true); Thread.Sleep(8); }
    }

    public static void Type(string text, int delayMs)
    {
        foreach (char c in text)
        {
            var input = new INPUT[2];
            input[0].type = 1; input[0].u.ki = new KEYBDINPUT { vk = 0, scan = c, flags = 4 };
            input[1].type = 1; input[1].u.ki = new KEYBDINPUT { vk = 0, scan = c, flags = 4 | 2 };
            SendInput(2, input, Marshal.SizeOf(typeof(INPUT)));
            Thread.Sleep(delayMs);
        }
    }

    public class Frame { public double T; public byte[] Data; public double Diff; }

    static List<Frame> frames = new List<Frame>();
    static volatile bool capturing;
    static Thread captureThread;
    static int rx, ry, rw, rh;

    public static void StartCapture(int x, int y, int w, int h)
    {
        rx = x; ry = y; rw = w; rh = h;
        frames = new List<Frame>();
        capturing = true;
        captureThread = new Thread(CaptureLoop) { IsBackground = true, Priority = ThreadPriority.AboveNormal };
        captureThread.Start();
    }

    public static string Error = "";

    static void CaptureLoop()
    {
        try { CaptureInner(); } catch (Exception e) { Error = e.ToString(); capturing = false; }
    }

    static void CaptureInner()
    {
        using (var bmp = new Bitmap(rw, rh, PixelFormat.Format32bppRgb))
        using (var g = Graphics.FromImage(bmp))
        {
            byte[] prev = null;
            while (capturing)
            {
                g.CopyFromScreen(rx, ry, 0, 0, new Size(rw, rh), CopyPixelOperation.SourceCopy);
                double t = Clock.Elapsed.TotalMilliseconds;
                var data = bmp.LockBits(new Rectangle(0, 0, rw, rh), ImageLockMode.ReadOnly, PixelFormat.Format32bppRgb);
                var bytes = new byte[data.Stride * rh];
                Marshal.Copy(data.Scan0, bytes, 0, bytes.Length);
                bmp.UnlockBits(data);
                double diff = 0;
                if (prev != null)
                {
                    long sum = 0;
                    for (int i = 0; i < bytes.Length; i += 4) sum += Math.Abs(bytes[i] - prev[i]) + Math.Abs(bytes[i + 1] - prev[i + 1]) + Math.Abs(bytes[i + 2] - prev[i + 2]);
                    diff = sum / (double)(bytes.Length / 4) / 3.0;
                }
                lock (frames) frames.Add(new Frame { T = t, Data = bytes, Diff = diff });
                prev = bytes;
            }
        }
    }

    public static List<Frame> StopCapture()
    {
        capturing = false;
        captureThread.Join();
        return frames;
    }

    public static double Now() { return Clock.Elapsed.TotalMilliseconds; }

    public static void SaveStrip(List<Frame> list, int every, int max, string path)
    {
        var picked = new List<Frame>();
        for (int i = 0; i < list.Count && picked.Count < max; i += every) picked.Add(list[i]);
        int cols = Math.Min(6, picked.Count);
        int rows = (picked.Count + cols - 1) / cols;
        int cw = rw, ch = rh;
        using (var sheet = new Bitmap(cols * cw, rows * ch))
        using (var g = Graphics.FromImage(sheet))
        {
            g.Clear(Color.Black);
            for (int i = 0; i < picked.Count; i++)
            {
                using (var b = new Bitmap(rw, rh, PixelFormat.Format32bppRgb))
                {
                    var d = b.LockBits(new Rectangle(0, 0, rw, rh), ImageLockMode.WriteOnly, PixelFormat.Format32bppRgb);
                    Marshal.Copy(picked[i].Data, 0, d.Scan0, picked[i].Data.Length);
                    b.UnlockBits(d);
                    g.DrawImage(b, (i % cols) * cw, (i / cols) * ch);
                }
            }
            sheet.Save(path, ImageFormat.Png);
        }
    }
}
"@

$parts = $Region.Split(",") | ForEach-Object { [int]$_ }
[Probe]::StartCapture($parts[0], $parts[1], $parts[2], $parts[3])
Start-Sleep -Milliseconds 250
$marks = New-Object System.Collections.ArrayList
$t0 = [Probe]::Now()
foreach ($raw in ($Steps -split ";")) {
    $step = $raw.Trim()
    if ($step -eq "") { continue }
    $name, $arg = $step -split ":", 2
    $values = @(if ($arg) { $arg.Split(",") })
    $start = [Probe]::Now()
    switch ($name) {
        "move" { [Probe]::MoveTo([int]$values[0], [int]$values[1]) }
        "glide" { [Probe]::Glide([int]$values[0], [int]$values[1], [int]$values[2], [int]$values[3]) }
        "down" { [Probe]::Down($false) }
        "up" { [Probe]::Up($false) }
        "rdown" { [Probe]::Down($true) }
        "rup" { [Probe]::Up($true) }
        "click" { [Probe]::Down($false); Start-Sleep -Milliseconds 45; [Probe]::Up($false) }
        "rclick" { [Probe]::Down($true); Start-Sleep -Milliseconds 45; [Probe]::Up($true) }
        "esc" { [Probe]::Key(0x1B) }
        "chord" { [Probe]::Chord($values[0]) }
        "type" { [Probe]::Type($values[0], [int]$values[1]) }
        "wait" { Start-Sleep -Milliseconds ([int]$values[0]) }
    }
    $null = $marks.Add([pscustomobject]@{ Step = $step; Start = $start; End = [Probe]::Now() })
}
Start-Sleep -Milliseconds $TailMs
$frames = [Probe]::StopCapture()
if ([Probe]::Error) { "capture error: " + [Probe]::Error; return }
$base = $frames[0].T
$count = $frames.Count
$span = ($frames[$count - 1].T - $base) / 1000.0
"frames=$count capture_fps=$([math]::Round($count / $span, 1))"
for ($i = 0; $i -lt $marks.Count; $i++) {
    $m = $marks[$i]
    $until = if ($i + 1 -lt $marks.Count) { $marks[$i + 1].Start } else { [double]::MaxValue }
    $window = $frames | Where-Object { $_.T -ge $m.Start -and $_.T -lt $until -and $_.Diff -gt $Threshold }
    if (-not $window) { "{0,-28} no change" -f $m.Step; continue }
    $first = ($window | Select-Object -First 1).T
    $last = ($window | Select-Object -Last 1).T
    $times = @($window | ForEach-Object { $_.T })
    $maxGap = 0.0
    for ($k = 1; $k -lt $times.Count; $k++) { $gap = $times[$k] - $times[$k - 1]; if ($gap -gt $maxGap) { $maxGap = $gap } }
    $slow = 0
    for ($k = 1; $k -lt $times.Count; $k++) { if (($times[$k] - $times[$k - 1]) -gt 25.0) { $slow++ } }
    "{0,-28} from_input+{1,6:N1}ms first_change  settle+{2,6:N1}ms  changed_frames={3,3}  max_gap={4,5:N1}ms  gaps>25ms={5}" -f $m.Step, ($first - $m.Start), ($last - $m.Start), $times.Count, $maxGap, $slow
}
if ($Strip) {
    $changing = New-Object System.Collections.Generic.List[Probe+Frame]
    foreach ($f in $frames) { if ($f.Diff -gt $Threshold) { $changing.Add($f) } }
    [Probe]::SaveStrip($changing, $StripEvery, $StripMax, $Strip)
    "strip=$Strip ($($changing.Count) changing frames)"
}

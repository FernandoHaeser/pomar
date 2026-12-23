param(
    [string]$OutDir = "$PWD\frames",
    [int]$X = 560,
    [int]$Y = 120,
    [int]$Width = 800,
    [int]$Height = 520,
    [int]$DurationMs = 700,
    [switch]$NoTrigger
)
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Drawing, System.Windows.Forms -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading;
public static class FrameSeq
{
    [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    public static void Chord(byte mod, byte vk)
    {
        keybd_event(mod, 0, 0, UIntPtr.Zero); Thread.Sleep(20);
        keybd_event(vk, 0, 0, UIntPtr.Zero); Thread.Sleep(20);
        keybd_event(vk, 0, 2, UIntPtr.Zero); Thread.Sleep(20);
        keybd_event(mod, 0, 2, UIntPtr.Zero);
    }
    public static List<KeyValuePair<long, Bitmap>> Record(int x, int y, int w, int h, int durationMs, Action trigger)
    {
        var frames = new List<KeyValuePair<long, Bitmap>>();
        var watch = Stopwatch.StartNew();
        bool fired = false;
        while (watch.ElapsedMilliseconds < durationMs)
        {
            if (!fired && watch.ElapsedMilliseconds > 60) { fired = true; trigger(); watch.Restart(); }
            var bmp = new Bitmap(w, h);
            using (var g = Graphics.FromImage(bmp)) g.CopyFromScreen(x, y, 0, 0, bmp.Size);
            frames.Add(new KeyValuePair<long, Bitmap>(fired ? watch.ElapsedMilliseconds : -1, bmp));
        }
        return frames;
    }
    public static double Difference(Bitmap a, Bitmap b)
    {
        double sum = 0; int n = 0;
        for (int yy = 0; yy < a.Height; yy += 6)
            for (int xx = 0; xx < a.Width; xx += 6)
            {
                var p = a.GetPixel(xx, yy); var q = b.GetPixel(xx, yy);
                sum += Math.Abs(p.R - q.R) + Math.Abs(p.G - q.G) + Math.Abs(p.B - q.B); n++;
            }
        return sum / n;
    }
}
"@
New-Item -ItemType Directory -Force $OutDir | Out-Null
$trigger = if ($NoTrigger) { [Action]{ } } else { [Action]{ [FrameSeq]::Chord(0x12, 0x20) } }
$frames = [FrameSeq]::Record($X, $Y, $Width, $Height, $DurationMs, $trigger)
$base = $frames[0].Value
$first = -1
$i = 0
foreach ($f in $frames) {
    $diff = [FrameSeq]::Difference($base, $f.Value)
    if ($first -lt 0 -and $f.Key -ge 0 -and $diff -gt 3) { $first = $f.Key }
    $f.Value.Save((Join-Path $OutDir ("f{0:D3}_{1}ms_d{2:N1}.png" -f $i, $f.Key, $diff)))
    $i++
}
"frames: $($frames.Count); first visible change after trigger: $first ms"

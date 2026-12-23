param([int[]]$HoverX = @(), [int]$Settle = 700, [int]$ProbeX = 0)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @"
using System;
using System.Drawing;
using System.Runtime.InteropServices;
public class Cur { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); }
public class TileMeter
{
    static bool Cream(Color c) { return c.R >= 235 && c.G >= 205 && c.B >= 120 && c.B <= 225 && c.R - c.B >= 20; }
    static bool White(Color c) { return c.R >= 235 && c.G >= 235 && c.B >= 235; }
    public static double[] Measure(Bitmap bmp, int near)
    {
        int w = bmp.Width, h = bmp.Height;
        int bestStart = -1, bestEnd = -1;
        for (int y = 5; y < h - 10; y += 2)
        {
            int start = -1;
            int from = Math.Max(0, near - 90), to = Math.Min(w, near + 90);
            for (int x = from; x <= to; x++)
            {
                bool hit = x < to && Cream(bmp.GetPixel(x, y));
                if (hit && start < 0) start = x;
                if (!hit && start >= 0)
                {
                    if (x - 1 - start >= 24 && x - 1 - start > bestEnd - bestStart) { bestStart = start; bestEnd = x - 1; }
                    start = -1;
                }
            }
        }
        if (bestStart < 0) return null;
        double center = (bestStart + bestEnd) / 2.0;
        int bottom = -1;
        for (int y = 0; y < h; y++) if (Cream(bmp.GetPixel((int)center, y))) bottom = y;
        double sum = 0, weight = 0;
        for (int y = 156; y <= 186; y++)
        {
            var lum = new double[61];
            for (int i = 0; i < 61; i++) { Color c = bmp.GetPixel((int)center - 30 + i, y); lum[i] = 0.3 * c.R + 0.59 * c.G + 0.11 * c.B; }
            var sorted = (double[])lum.Clone(); Array.Sort(sorted);
            double baseline = sorted[30];
            for (int i = 0; i < 61; i++) { double d = lum[i] - baseline - 22; if (d > 0) { sum += d * (center - 30 + i); weight += d; } }
        }
        int count = weight > 0 ? 1 : 0;
        return new double[] { center, count == 0 ? double.NaN : sum / weight, bestEnd - bestStart + 1, bottom };
    }
}
"@
function Grab($x, $y, $w, $h) {
    $b = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($x, $y, 0, 0, $b.Size)
    $g.Dispose()
    $b
}
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$stripY = $screen.Bottom - 190
foreach ($hx in $HoverX) {
    [Cur]::SetCursorPos($hx - 30, $screen.Bottom - 50) | Out-Null
    Start-Sleep -Milliseconds 120
    [Cur]::SetCursorPos($hx, $screen.Bottom - 50) | Out-Null
    Start-Sleep -Milliseconds $Settle
    $bmp = Grab 0 $stripY $screen.Width 190
    $m = [TileMeter]::Measure($bmp, $ProbeX)
    if ($m -eq $null) { "hover=$hx not found" } else { "hover={0} tile_center={1} tile_width={2} bottom={5} dot_center={3:N2} deviation_px={4:N2}" -f $hx, $m[0], $m[2], $m[1], ($m[1] - $m[0]), $m[3] }
    $bmp.Dispose()
}
[Cur]::SetCursorPos(10, 400) | Out-Null

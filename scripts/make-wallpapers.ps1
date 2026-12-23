param([string]$OutDir = "$PSScriptRoot\..\shots\wallpapers", [int]$Width = 1920, [int]$Height = 1080)
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force $OutDir | Out-Null

function New-Wallpaper($name, $top, $bottom, $blobs) {
    $bmp = New-Object System.Drawing.Bitmap($Width, $Height)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $rect = New-Object System.Drawing.Rectangle(0, 0, $Width, $Height)
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($rect, $top, $bottom, 90)
    $g.FillRectangle($brush, $rect)
    foreach ($b in $blobs) {
        $path = New-Object System.Drawing.Drawing2D.GraphicsPath
        $path.AddEllipse($b[0], $b[1], $b[2], $b[2])
        $pgb = New-Object System.Drawing.Drawing2D.PathGradientBrush($path)
        $pgb.CenterColor = [System.Drawing.Color]::FromArgb(210, $b[3], $b[4], $b[5])
        $pgb.SurroundColors = @([System.Drawing.Color]::FromArgb(0, $b[3], $b[4], $b[5]))
        $g.FillPath($pgb, $path)
    }
    $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(60, 255, 255, 255), 3)
    for ($i = 0; $i -lt 9; $i++) {
        $g.DrawArc($pen, -200 + $i * 40, 600 + $i * 22, 2400, 700, 190, 160)
    }
    $bmp.Save("$OutDir\$name.png", [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
}

New-Wallpaper "aurora" ([System.Drawing.Color]::FromArgb(10, 18, 48)) ([System.Drawing.Color]::FromArgb(20, 70, 90)) @(
    @(100, -200, 1100, 40, 220, 160), @(900, 100, 1300, 120, 80, 230), @(1300, 500, 900, 240, 60, 160))
New-Wallpaper "dune" ([System.Drawing.Color]::FromArgb(255, 232, 196)) ([System.Drawing.Color]::FromArgb(246, 170, 120)) @(
    @(-100, 300, 1200, 255, 250, 235), @(1000, -200, 1100, 255, 205, 150), @(1100, 600, 1000, 235, 120, 90))
New-Wallpaper "meadow" ([System.Drawing.Color]::FromArgb(120, 175, 220)) ([System.Drawing.Color]::FromArgb(60, 130, 80)) @(
    @(200, 100, 900, 255, 255, 255), @(1000, 700, 1100, 40, 100, 50), @(1200, -100, 800, 250, 220, 120))
Write-Output "ok"

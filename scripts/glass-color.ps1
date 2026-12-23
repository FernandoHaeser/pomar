param(
    [Parameter(Mandatory)][string]$Backdrop,
    [Parameter(Mandatory)][string]$Shot,
    [int[]]$BackdropRect = @(40, 30, 340, 56),
    [int[]]$ShotRect = @(790, 125, 340, 40)
)
Add-Type -AssemblyName System.Drawing
function Get-Mean([string]$path, [int[]]$r) {
    $bmp = New-Object System.Drawing.Bitmap($path)
    $sum = @(0.0, 0.0, 0.0)
    $n = 0
    for ($y = $r[1]; $y -lt $r[1] + $r[3]; $y += 2) {
        for ($x = $r[0]; $x -lt $r[0] + $r[2]; $x += 2) {
            $c = $bmp.GetPixel($x, $y)
            $sum[0] += $c.R; $sum[1] += $c.G; $sum[2] += $c.B; $n++
        }
    }
    $bmp.Dispose()
    return @(($sum[0] / $n), ($sum[1] / $n), ($sum[2] / $n))
}
$b = Get-Mean $Backdrop $BackdropRect
$g = Get-Mean $Shot $ShotRect
"backdrop mean RGB: {0:N1} {1:N1} {2:N1}" -f $b[0], $b[1], $b[2]
"glass mean RGB:    {0:N1} {1:N1} {2:N1}" -f $g[0], $g[1], $g[2]
$dist = [math]::Sqrt(($b[0]-$g[0])*($b[0]-$g[0]) + ($b[1]-$g[1])*($b[1]-$g[1]) + ($b[2]-$g[2])*($b[2]-$g[2]))
"distance: {0:N1}" -f $dist
$spread = ($g | Measure-Object -Maximum -Minimum)
"glass channel spread (max-min): {0:N1}" -f ($spread.Maximum - $spread.Minimum)

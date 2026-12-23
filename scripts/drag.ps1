param([int]$X, [int]$Y, [int]$ToX, [int]$ToY, [int]$Steps = 12, [switch]$Hold)
Add-Type @"
using System.Runtime.InteropServices;
public class Drag {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, System.UIntPtr extra);
}
"@
[Drag]::SetCursorPos($X - 4, $Y) | Out-Null
Start-Sleep -Milliseconds 100
[Drag]::SetCursorPos($X, $Y) | Out-Null
Start-Sleep -Milliseconds 150
[Drag]::mouse_event(0x0002, 0, 0, 0, [System.UIntPtr]::Zero)
Start-Sleep -Milliseconds 100
for ($i = 1; $i -le $Steps; $i++) {
    [Drag]::SetCursorPos([int]($X + ($ToX - $X) * $i / $Steps), [int]($Y + ($ToY - $Y) * $i / $Steps)) | Out-Null
    Start-Sleep -Milliseconds 40
}
Start-Sleep -Milliseconds 300
if (-not $Hold) { [Drag]::mouse_event(0x0004, 0, 0, 0, [System.UIntPtr]::Zero) }

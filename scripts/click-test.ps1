param([int]$X, [int]$FromBottom = 45, [switch]$Right)
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System.Runtime.InteropServices;
public class Native2 {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, System.UIntPtr e);
}
"@
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
[Native2]::SetCursorPos($X - 20, $bounds.Bottom - $FromBottom) | Out-Null
Start-Sleep -Milliseconds 150
[Native2]::SetCursorPos($X, $bounds.Bottom - $FromBottom) | Out-Null
Start-Sleep -Milliseconds 400
$down = 2; $up = 4
if ($Right) { $down = 8; $up = 16 }
[Native2]::mouse_event($down, 0, 0, 0, [System.UIntPtr]::Zero)
Start-Sleep -Milliseconds 60
[Native2]::mouse_event($up, 0, 0, 0, [System.UIntPtr]::Zero)

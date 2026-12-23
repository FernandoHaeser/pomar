param([int]$X, [int]$Y, [switch]$Right, [int]$Wait = 700)
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System.Runtime.InteropServices;
public class Mouse {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, System.UIntPtr extra);
}
"@
[Mouse]::SetCursorPos($X - 6, $Y) | Out-Null
Start-Sleep -Milliseconds 80
[Mouse]::SetCursorPos($X, $Y) | Out-Null
Start-Sleep -Milliseconds 120
if ($Right) { $down = 0x0008; $up = 0x0010 } else { $down = 0x0002; $up = 0x0004 }
[Mouse]::mouse_event($down, 0, 0, 0, [System.UIntPtr]::Zero)
Start-Sleep -Milliseconds 60
[Mouse]::mouse_event($up, 0, 0, 0, [System.UIntPtr]::Zero)
Start-Sleep -Milliseconds $Wait

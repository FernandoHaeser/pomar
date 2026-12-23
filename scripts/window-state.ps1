Add-Type @"
using System;
using System.Runtime.InteropServices;
public class W2 {
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
}
"@
$p = Get-Process powershell | Where-Object { $_.MainWindowTitle -eq 'PomarTestWindow' } | Select-Object -First 1
if (-not $p) { "alive=False"; exit }
if ($args -contains 'focus') { [W2]::SetForegroundWindow($p.MainWindowHandle) | Out-Null }
"alive=True iconic=$([W2]::IsIconic($p.MainWindowHandle)) zoomed=$([W2]::IsZoomed($p.MainWindowHandle))"

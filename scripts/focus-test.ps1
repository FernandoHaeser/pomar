param([string]$Action = "start")
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
}
"@
if ($Action -eq "start") {
    $p = Start-Process notepad -PassThru
    Start-Sleep -Seconds 3
    $n = Get-Process notepad | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    [Win]::SetForegroundWindow($n.MainWindowHandle) | Out-Null
    "handle=$($n.MainWindowHandle) pid=$($n.Id)"
} else {
    $n = Get-Process notepad -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
    if ($n) { "iconic=$([Win]::IsIconic($n.MainWindowHandle)) zoomed=$([Win]::IsZoomed($n.MainWindowHandle)) alive=True" } else { "alive=False" }
}

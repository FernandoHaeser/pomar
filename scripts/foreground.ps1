Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class Fg {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
}
"@
$h = [Fg]::GetForegroundWindow(); $sb = New-Object System.Text.StringBuilder 256
[void][Fg]::GetWindowText($h, $sb, 256); $pid2 = 0; [void][Fg]::GetWindowThreadProcessId($h, [ref]$pid2)
"fg=$h pid=$pid2 title=$($sb.ToString())"

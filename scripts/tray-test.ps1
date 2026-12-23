param([string]$Message = "left")
Add-Type @"
using System;
using System.Text;
using System.Runtime.InteropServices;
public class T {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  public static IntPtr Find(string title) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => { var sb = new StringBuilder(64); GetWindowText(h, sb, 64); if (sb.ToString() == title) { found = h; return false; } return true; }, IntPtr.Zero);
    return found;
  }
}
"@
$h = [T]::Find("Pomar Tray")
if ($h -eq [IntPtr]::Zero) { "tray window not found"; exit 1 }
[T]::SetCursorPos(1500, 900) | Out-Null
$l = if ($Message -eq "left") { 0x202 } else { 0x205 }
[T]::PostMessage($h, 0x8001, [IntPtr]::Zero, [IntPtr]$l) | Out-Null
"posted $Message to $h"

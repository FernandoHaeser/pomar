param([int]$X = 860, [int]$FromBottom = 45, [string]$Out)
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System.Runtime.InteropServices;
public class Native { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); }
"@
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
[Native]::SetCursorPos($X - 40, $bounds.Bottom - $FromBottom) | Out-Null
Start-Sleep -Milliseconds 100
[Native]::SetCursorPos($X, $bounds.Bottom - $FromBottom) | Out-Null
Start-Sleep -Milliseconds 900
& "$PSScriptRoot\capture.ps1" -Out $Out -Height 200

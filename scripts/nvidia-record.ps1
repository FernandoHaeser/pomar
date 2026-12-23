param([string]$Label = "test", [int]$Seconds = 3)
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Threading;
public static class NvKeys {
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  public static void Chord(byte mod, byte key) { keybd_event(mod, 0, 0, UIntPtr.Zero); Thread.Sleep(40); keybd_event(key, 0, 0, UIntPtr.Zero); Thread.Sleep(60); keybd_event(key, 0, 2, UIntPtr.Zero); Thread.Sleep(40); keybd_event(mod, 0, 2, UIntPtr.Zero); }
}
"@
$root = Join-Path ([Environment]::GetFolderPath("MyVideos")) "NVIDIA"
$before = @(Get-ChildItem $root -Recurse -Include *.mp4 -EA 0 | % FullName)
[NvKeys]::Chord(0x12, 0x78)
Start-Sleep -Seconds $Seconds
[NvKeys]::Chord(0x12, 0x78)
Start-Sleep -Seconds 4
$new = Get-ChildItem $root -Recurse -Include *.mp4 -EA 0 | ? { $before -notcontains $_.FullName }
"[$Label] new files: " + (@($new).Count)
$new | % { "{0} {1} bytes" -f $_.FullName, $_.Length }

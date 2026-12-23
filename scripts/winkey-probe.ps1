param(
    [string]$Scenario = "tap",
    [int]$GapMs = 400,
    [int]$HoldMs = 60
)
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Threading;
public static class WinKeys
{
    [StructLayout(LayoutKind.Sequential)] public struct KEYBDINPUT { public ushort vk; public ushort scan; public uint flags; public uint time; public IntPtr extra; }
    [StructLayout(LayoutKind.Explicit)] public struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KEYBDINPUT ki; [FieldOffset(32)] public long pad; }
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint n, INPUT[] inputs, int size);
    [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int vk);
    [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint type);
    public static uint LastResult; public static int LastError;
    public static void Send(ushort vk, bool up)
    {
        uint flags = (up ? 2u : 0u);
        if (vk == 0x5B || vk == 0x5C) flags |= 1u;
        var input = new INPUT[1];
        input[0].type = 1;
        input[0].ki = new KEYBDINPUT { vk = vk, scan = (ushort)MapVirtualKey(vk, 0), flags = flags };
        LastResult = SendInput(1, input, Marshal.SizeOf(typeof(INPUT)));
        LastError = Marshal.GetLastWin32Error();
    }
    public static void Tap(ushort vk, int holdMs) { Send(vk, false); Thread.Sleep(holdMs); Send(vk, true); }
    public static bool Held(int vk) { return (GetAsyncKeyState(vk) & 0x8000) != 0; }
}
"@
$win = 0x5B
$esc = 0x1B

function Snapshot([string]$label) {
    $fg = & "$PSScriptRoot\foreground.ps1" | Select-Object -Last 1
    $launcherVisible = (& "$PSScriptRoot\list-windows.ps1" | Select-String "Pomar Launcher" | Select-Object -First 1) -match "vis=True"
    "{0,-34} launcher_visible={1,-5} win_held={2,-5} {3}" -f $label, $launcherVisible, [WinKeys]::Held($win), $fg
}

function Reset-State {
    [WinKeys]::Tap($esc, 60)
    Start-Sleep -Milliseconds 500
    [WinKeys]::Tap($esc, 60)
    Start-Sleep -Milliseconds 400
}

function Release-All { [WinKeys]::Send(0x5B, $true); [WinKeys]::Send(0x5C, $true) }
$scenarios = if ($Scenario -eq "all") { @("tap", "double", "rapid", "hold", "afteresc") } else { @($Scenario) }
try {
foreach ($Scenario in $scenarios) {
"== $Scenario"
if ($Scenario -eq "rapid") { $GapMs = 80; $Scenario = "double" }
switch ($Scenario) {
    "tap" { Reset-State; Snapshot "start"; [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 700; Snapshot "after Win" }
    "double" {
        Reset-State; Snapshot "start"
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds $GapMs; Snapshot "after 1st Win (gap $GapMs)"
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 700; Snapshot "after 2nd Win"
    }
    "quick" {
        Reset-State
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds $GapMs
        [WinKeys]::Tap($win, $HoldMs); "sendinput result=$([WinKeys]::LastResult) err=$([WinKeys]::LastError)"; Start-Sleep -Milliseconds 800
        Snapshot "after Win, Win (gap $GapMs)"
    }
    "diag" {
        Reset-State
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 300
        [WinKeys]::Tap(0x10, 40); Start-Sleep -Milliseconds 300
        [WinKeys]::Tap(0x41, 40); Start-Sleep -Milliseconds 300
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 300
        [WinKeys]::Tap(0x41, 40); Start-Sleep -Milliseconds 300
        Snapshot "diag"
    }
    "diag2" {
        Reset-State
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 2500
        [WinKeys]::Tap(0x41, 40); Start-Sleep -Milliseconds 300
        [WinKeys]::Tap(0x10, 40); Start-Sleep -Milliseconds 300
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 800
        Snapshot "diag2"
    }
    "diag3" {
        Start-Sleep -Milliseconds 600
        [WinKeys]::Tap(0x41, 40); Start-Sleep -Milliseconds 300
        [WinKeys]::Tap(0x10, 40); Start-Sleep -Milliseconds 300
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 300
        [WinKeys]::Tap(0x41, 40); Start-Sleep -Milliseconds 300
        Snapshot "diag3"
    }
    "diag4" {
        for ($i = 0; $i -lt 16; $i++) { [WinKeys]::Tap(0x41, 30); Start-Sleep -Milliseconds 250 }
    }
    "combos" {
        Reset-State; Snapshot "start"
        [WinKeys]::Send($win, $false); Start-Sleep -Milliseconds 40; [WinKeys]::Tap(0x58, 40); Start-Sleep -Milliseconds 40; [WinKeys]::Send($win, $true); Start-Sleep -Milliseconds 700; Snapshot "after Win+X"
        [WinKeys]::Tap($esc, 60); Start-Sleep -Milliseconds 400
        [WinKeys]::Send($win, $false); Start-Sleep -Milliseconds 40; [WinKeys]::Tap(0x44, 40); Start-Sleep -Milliseconds 40; [WinKeys]::Send($win, $true); Start-Sleep -Milliseconds 900; Snapshot "after Win+D (show desktop)"
        [WinKeys]::Send($win, $false); Start-Sleep -Milliseconds 40; [WinKeys]::Tap(0x44, 40); Start-Sleep -Milliseconds 40; [WinKeys]::Send($win, $true); Start-Sleep -Milliseconds 900; Snapshot "after Win+D again (restore)"
    }
    "hold" {
        Reset-State; Snapshot "start"
        [WinKeys]::Send($win, $false); Start-Sleep -Milliseconds 1500; Snapshot "while holding 1.5s"
        [WinKeys]::Send($win, $true); Start-Sleep -Milliseconds 700; Snapshot "after release"
    }
    "afteresc" {
        Reset-State
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 600; Snapshot "after Win"
        [WinKeys]::Tap($esc, 60); Start-Sleep -Milliseconds 500; Snapshot "after Esc"
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 700; Snapshot "after Win again"
    }
    "unfocused" {
        Reset-State
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 600; Snapshot "after Win"
        $notepad = Start-Process "$env:WINDIR\System32\notepad.exe" -PassThru; Start-Sleep -Milliseconds 1500; Snapshot "notepad opened (launcher unfocused)"
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 700; Snapshot "after Win"
        [WinKeys]::Tap($win, $HoldMs); Start-Sleep -Milliseconds 700; Snapshot "after Win again"
        if ($notepad) { Stop-Process -Id $notepad.Id -Force -ErrorAction SilentlyContinue }
    }
}
Release-All
Start-Sleep -Milliseconds 300
}
} finally {
    Release-All
}

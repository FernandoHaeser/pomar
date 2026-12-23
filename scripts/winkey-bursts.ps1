param(
    [int]$Bursts = 200,
    [int]$Seed = 7,
    [int]$MinTaps = 5,
    [int]$MaxTaps = 10,
    [switch]$SelfMask
)
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
public static class Burst
{
    [StructLayout(LayoutKind.Sequential)] public struct KEYBDINPUT { public ushort vk; public ushort scan; public uint flags; public uint time; public IntPtr extra; }
    [StructLayout(LayoutKind.Explicit)] public struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KEYBDINPUT ki; [FieldOffset(32)] public long pad; }
    [DllImport("user32.dll")] static extern uint SendInput(uint n, INPUT[] inputs, int size);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int vk);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll")] static extern bool QueryFullProcessImageName(IntPtr h, uint flags, StringBuilder name, ref int size);
    static readonly string[] StartHosts = { "searchhost.exe", "startmenuexperiencehost.exe", "shellhost.exe", "searchapp.exe" };
    static volatile bool watching;
    static Thread watcher;
    public static volatile int Seen;
    public static bool Trace;
    public static bool SelfMask;
    public static int Sent;
    public static int Failed;
    public static string LastHost = "";

    static void Send(ushort vk, bool up)
    {
        uint flags = up ? 2u : 0u;
        if (vk == 0x5B || vk == 0x5C) flags |= 1u;
        var input = new INPUT[1];
        input[0].type = 1;
        input[0].ki = new KEYBDINPUT { vk = vk, scan = 0, flags = flags };
        long t0 = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds() % 100000;
        uint sent = SendInput(1, input, Marshal.SizeOf(typeof(INPUT)));
        long t1 = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds() % 100000;
        if (sent != 1) Failed++;
        if (Trace) Console.WriteLine("SEND vk=" + vk.ToString("x") + " up=" + up + " t=" + t0 + " took=" + (t1 - t0) + " state=" + ((GetAsyncKeyState(vk) & 0x8000) != 0));
        Sent++;
    }

    static string ForegroundImage()
    {
        uint pid;
        GetWindowThreadProcessId(GetForegroundWindow(), out pid);
        if (pid == 0) return "";
        IntPtr h = OpenProcess(0x1000, false, pid);
        if (h == IntPtr.Zero) return "";
        try
        {
            var sb = new StringBuilder(520);
            int size = sb.Capacity;
            if (!QueryFullProcessImageName(h, 0, sb, ref size)) return "";
            string path = sb.ToString();
            int slash = path.LastIndexOf('\\');
            return (slash >= 0 ? path.Substring(slash + 1) : path).ToLowerInvariant();
        }
        finally { CloseHandle(h); }
    }

    public static void StartWatching()
    {
        Seen = 0; LastHost = ""; watching = true;
        watcher = new Thread(() =>
        {
            while (watching)
            {
                string image = ForegroundImage();
                if (Array.IndexOf(StartHosts, image) >= 0) { Seen++; LastHost = image; }
                Thread.Sleep(3);
            }
        });
        watcher.IsBackground = true;
        watcher.Start();
    }

    public static void StopWatching() { watching = false; if (watcher != null) watcher.Join(); }

    public static void Run(int taps, Random random)
    {
        for (int i = 0; i < taps; i++)
        {
            Send(0x5B, false);
            if (SelfMask) { Send(0xE8, false); Send(0xE8, true); }
            Thread.Sleep(random.Next(8, 60));
            Send(0x5B, true);
            Thread.Sleep(random.Next(15, 170));
        }
    }

    public static void Tap(ushort vk) { Send(vk, false); Thread.Sleep(40); Send(vk, true); }
    public static void ReleaseAll() { Send(0x5B, true); Send(0x5C, true); }
    public static string Foreground() { return ForegroundImage(); }
}
"@
$random = New-Object System.Random($Seed)
[Burst]::Trace = ($Bursts -le 2)
[Burst]::SelfMask = $SelfMask.IsPresent
$startOpened = 0
$totalTaps = 0
$samples = @()
try {
    for ($i = 1; $i -le $Bursts; $i++) {
        $taps = $random.Next($MinTaps, $MaxTaps + 1)
        $totalTaps += $taps
        [Burst]::StartWatching()
        [Burst]::Run($taps, $random)
        Start-Sleep -Milliseconds 900
        [Burst]::StopWatching()
        $seen = [Burst]::Seen
        if ($seen -gt 0) { $startOpened++; $samples += "burst $i taps=$taps polls=$seen host=$([Burst]::LastHost)" }
        [Burst]::Tap(0x1B); Start-Sleep -Milliseconds 250
        [Burst]::Tap(0x1B); Start-Sleep -Milliseconds 350
    }
}
finally {
    [Burst]::ReleaseAll()
}
"bursts=$Bursts taps=$totalTaps start_menu_opened=$startOpened sendinput_calls=$([Burst]::Sent) failed=$([Burst]::Failed)"
$samples | Select-Object -First 10

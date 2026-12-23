param([int]$Seconds = 10, [string]$Label = "idle", [switch]$Sweep, [switch]$ToggleCc)
Add-Type @"
using System.Runtime.InteropServices;
public class M3 {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, System.UIntPtr e);
}
"@
function Get-PomarProcs {
    $main = Get-Process pomar -ErrorAction SilentlyContinue
    $web = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -match 'Pomar.WebView2' } | ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }
    @($main) + @($web) | Where-Object { $_ }
}
$procs = Get-PomarProcs
$ids = $procs | ForEach-Object { $_.Id }
$cpu0 = ($procs | Measure-Object -Property CPU -Sum).Sum
$mainCpu0 = (Get-Process pomar).CPU
$sw = [Diagnostics.Stopwatch]::StartNew()
$gpuSamples = @()
$end = (Get-Date).AddSeconds($Seconds)
$i = 0
while ((Get-Date) -lt $end) {
    if ($Sweep) {
        $x = 700 + [int](520 * (1 + [Math]::Sin($i / 6.0)) / 1)
        [M3]::SetCursorPos($x, 1040) | Out-Null
    }
    if ($ToggleCc -and ($i % 60 -eq 0)) {
        [M3]::SetCursorPos(1742, 15) | Out-Null
        Start-Sleep -Milliseconds 50
        [M3]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [M3]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    }
    if ($i % 20 -eq 0) {
        try {
            $s = (Get-Counter '\GPU Engine(*)\Utilization Percentage' -ErrorAction Stop).CounterSamples | Where-Object { $ids | ForEach-Object { $InstanceName = $_ } ; $false }
            $total = 0
            foreach ($c in (Get-Counter '\GPU Engine(*)\Utilization Percentage').CounterSamples) {
                if ($c.InstanceName -match 'pid_(\d+)_' -and ($ids -contains [int]$Matches[1])) { $total += $c.CookedValue }
            }
            $gpuSamples += $total
        } catch {}
    }
    Start-Sleep -Milliseconds 33
    $i++
}
$procs2 = Get-PomarProcs
$cpu1 = ($procs2 | Measure-Object -Property CPU -Sum).Sum
$mainCpu1 = (Get-Process pomar).CPU
$wall = $sw.Elapsed.TotalSeconds
$cores = [Environment]::ProcessorCount
$mem = [Math]::Round((($procs2 | Measure-Object -Property WorkingSet64 -Sum).Sum) / 1MB, 1)
$gpuAvg = if ($gpuSamples.Count) { [Math]::Round(($gpuSamples | Measure-Object -Average).Average, 2) } else { "n/a" }
"{0}: pomar.exe CPU {1:N2}% of one core; all Pomar processes CPU {2:N2}% of one core ({3:N2}% of {4} logical cores); GPU engines avg {5}%; working set {6} MB; processes {7}" -f $Label, (($mainCpu1 - $mainCpu0) / $wall * 100), (($cpu1 - $cpu0) / $wall * 100), (($cpu1 - $cpu0) / $wall * 100 / $cores), $cores, $gpuAvg, $mem, $procs2.Count

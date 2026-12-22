param([string]$Sandbox, [string]$Exe, [string[]]$ExeArgs = @(), [switch]$Wait)
$env:APPDATA = Join-Path $Sandbox "appdata"
$env:LOCALAPPDATA = Join-Path $Sandbox "local"
$env:USERPROFILE = Join-Path $Sandbox "home"
foreach ($dir in @($env:APPDATA, $env:LOCALAPPDATA, $env:USERPROFILE)) { New-Item -ItemType Directory -Force $dir | Out-Null }
if ($Wait) {
    $splat = @{ FilePath = $Exe; PassThru = $true }
if ($ExeArgs) { $splat.ArgumentList = $ExeArgs }
    $process = Start-Process @splat -Wait
    "exit code: $($process.ExitCode)"
} else {
    $splat = @{ FilePath = $Exe; PassThru = $true }
    if ($ExeArgs) { $splat.ArgumentList = $ExeArgs }
    $process = Start-Process @splat
    "pid: $($process.Id)"
}

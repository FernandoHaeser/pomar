param([string]$Sandbox, [string]$Exe, [string[]]$ExeArgs = @(), [switch]$Wait)
$env:APPDATA = Join-Path $Sandbox "appdata"
$env:LOCALAPPDATA = Join-Path $Sandbox "local"
$env:USERPROFILE = Join-Path $Sandbox "home"
foreach ($dir in @($env:APPDATA, $env:LOCALAPPDATA, $env:USERPROFILE)) { New-Item -ItemType Directory -Force $dir | Out-Null }
if ($Wait) {
    $process = Start-Process -FilePath $Exe -ArgumentList $ExeArgs -PassThru -Wait
    "exit code: $($process.ExitCode)"
} else {
    $process = Start-Process -FilePath $Exe -ArgumentList $ExeArgs -PassThru
    "pid: $($process.Id)"
}

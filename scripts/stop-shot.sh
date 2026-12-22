#!/usr/bin/env bash
taskkill //f //im pomar.exe >/dev/null 2>&1 || true
"$(cd "$(dirname "$0")/.." && pwd)/target/release/pomar.exe" --restore-taskbar >/dev/null 2>&1 || true
powershell -NoProfile -c "Get-CimInstance Win32_Process | Where-Object { \$_.Name -eq 'powershell.exe' -and \$_.CommandLine -match 'backdrop-windo[w]\.ps1' } | ForEach-Object { Stop-Process -Id \$_.ProcessId -Force }"
powershell -NoProfile -c "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Where-Object { \$_.CommandLine -match 'Pomar.WebView2' } | ForEach-Object { Stop-Process -Id \$_.ProcessId -Force }"
sleep 1

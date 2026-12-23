#!/usr/bin/env bash
root="$(cd "$(dirname "$0")/.." && pwd)"
pidfile="$root/shots/run/shot.pids"
[ -f "$pidfile" ] || exit 0
while read -r pid; do
  [ -n "$pid" ] || continue
  powershell -NoProfile -Command '
    $p = Get-Process -Id ([int]$args[0]) -ErrorAction SilentlyContinue
    if ($p) {
      if ($p.MainWindowHandle -ne 0) { [void]$p.CloseMainWindow(); [void]$p.WaitForExit(3000) }
      if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
    }' "$pid" >/dev/null 2>&1 || true
done <"$pidfile"
"$root/target/release/pomar.exe" --restore-taskbar >/dev/null 2>&1 || true
rm -f "$pidfile"
sleep 1

#!/usr/bin/env bash
set -e
root="$(cd "$(dirname "$0")/.." && pwd)"
wall="${1:-aurora}"
cfg="${2:-$root/shots/run/cfg.json}"
shift 2 || true
"$root/scripts/stop-shot.sh"
mkdir -p "$root/shots/run"
pidfile="$root/shots/run/shot.pids"
: >"$pidfile"
exe="$root/target/release/pomar.exe"
launch() {
  powershell -NoProfile -Command '$p = Start-Process -PassThru -WindowStyle Hidden -FilePath $args[0] -ArgumentList $args[1..($args.Length - 1)]; $p.Id' "$@"
}
backdrop_pid="$(launch powershell -NoProfile -File "$root/scripts/backdrop-window.ps1" -Image "$root/shots/wallpapers/$wall.png" | tr -d '\r')"
echo "$backdrop_pid" >>"$pidfile"
sleep 3
pomar_pid="$(launch "$exe" --config "$cfg" --capturable --backdrop "$root/shots/wallpapers/$wall.png" "$@" | tr -d '\r')"
echo "$pomar_pid" >>"$pidfile"
sleep 7

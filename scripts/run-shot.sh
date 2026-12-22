#!/usr/bin/env bash
set -e
root="$(cd "$(dirname "$0")/.." && pwd)"
wall="${1:-aurora}"
cfg="${2:-$root/shots/run/cfg.json}"
shift 2 || true
"$root/scripts/stop-shot.sh"
(powershell -File "$root/scripts/backdrop-window.ps1" -Image "$root/shots/wallpapers/$wall.png" >/dev/null 2>&1 &)
sleep 3
("$root/target/release/pomar.exe" --config "$cfg" --capturable --backdrop "$root/shots/wallpapers/$wall.png" "$@" >"$root/shots/run/out.log" 2>&1 &)
sleep 7

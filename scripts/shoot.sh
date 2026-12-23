#!/usr/bin/env bash
set -e
root="$(cd "$(dirname "$0")/.." && pwd)"
wall="${1:-meadow}"
name="${2:-shot}"
shift 2 || true
"$root/scripts/run-shot.sh" "$wall" "$root/shots/run/cfg.json" "$@" >/dev/null 2>&1
powershell -NoProfile -File "$root/scripts/capture.ps1" -Out "$root/shots/run/$name-full.png" -Height 1080 -Y 0 >/dev/null
"$root/scripts/stop-shot.sh"
powershell -NoProfile -File "$root/scripts/crop.ps1" -In "$root/shots/run/$name-full.png" -Out "$root/shots/run/$name-dock.png" -X 560 -Y 940 -W 800 -H 140 -Scale 1.6
powershell -NoProfile -File "$root/scripts/crop.ps1" -In "$root/shots/run/$name-full.png" -Out "$root/shots/run/$name-bar.png" -X 0 -Y 0 -W 960 -H 60 -Scale 1.6
powershell -NoProfile -File "$root/scripts/crop.ps1" -In "$root/shots/run/$name-full.png" -Out "$root/shots/run/$name-barr.png" -X 1300 -Y 0 -W 620 -H 60 -Scale 1.6

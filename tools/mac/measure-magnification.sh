#!/bin/bash
set -u

if [ "$#" -ne 2 ]; then
  echo "usage: tools/mac/measure-magnification.sh <largesize> <output.json>"
  exit 2
fi

largesize="$1"
output="$2"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
build_dir="$(mktemp -d)"
sweep="$build_dir/dock-sweep"

had_large=0
had_magnification=0
previous_large=""
previous_magnification=""
if previous_large="$(defaults read com.apple.dock largesize 2>/dev/null)"; then had_large=1; fi
if previous_magnification="$(defaults read com.apple.dock magnification 2>/dev/null)"; then had_magnification=1; fi

restore() {
  if [ "$had_large" = 1 ]; then
    defaults write com.apple.dock largesize -int "$previous_large"
  else
    defaults delete com.apple.dock largesize 2>/dev/null
  fi
  if [ "$had_magnification" = 1 ]; then
    defaults write com.apple.dock magnification -bool "$previous_magnification"
  else
    defaults delete com.apple.dock magnification 2>/dev/null
  fi
  killall Dock
  rm -rf "$build_dir"
}

swiftc -O "$here/dock-sweep.swift" -o "$sweep" || exit 1
trap restore EXIT INT TERM

"$sweep" rest > "${output%.json}.rest.json" || exit 1
defaults write com.apple.dock magnification -bool true
defaults write com.apple.dock largesize -int "$largesize"
killall Dock
sleep 3
"$sweep" sweep "${SWEEP_FROM:-330}" "${SWEEP_TO:-1190}" "${SWEEP_STEP:-20}" > "$output"

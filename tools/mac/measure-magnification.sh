#!/bin/bash
set -u

if [ "$#" -ne 2 ]; then
  echo "usage: tools/mac/measure-magnification.sh <largesize> <output.json>"
  exit 2
fi

if [ -n "${CI:-}" ]; then
  echo "refusing to change Dock preferences in CI"
  exit 2
fi

largesize="$1"
output="$2"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
build_dir="$(mktemp -d)"
sweep="$build_dir/dock-sweep"
domain="com.apple.dock"
keys=(largesize magnification)

snapshot_state=()
snapshot_type=()
snapshot_value=()
child_pid=""
mutated=0
restored=0

take_snapshot() {
  local index key output_text status type_text
  for index in "${!keys[@]}"; do
    key="${keys[$index]}"
    output_text="$(defaults read "$domain" "$key" 2>&1)"
    status=$?
    if [ "$status" -eq 0 ]; then
      type_text="$(defaults read-type "$domain" "$key" 2>&1)" || { echo "cannot read type of $key: $type_text"; return 1; }
      case "$type_text" in
        *integer*) snapshot_type[$index]="int" ;;
        *boolean*) snapshot_type[$index]="bool" ;;
        *) echo "unsupported type for $key: $type_text"; return 1 ;;
      esac
      snapshot_state[$index]="present"
      snapshot_value[$index]="$output_text"
    elif [ "$status" -eq 1 ] && printf '%s' "$output_text" | grep -q "does not exist"; then
      snapshot_state[$index]="absent"
    else
      echo "cannot read $key (exit $status): $output_text"
      return 1
    fi
  done
  return 0
}

restore_preferences() {
  local index key failed=0 value
  for index in "${!keys[@]}"; do
    key="${keys[$index]}"
    if [ "${snapshot_state[$index]}" = "present" ]; then
      value="${snapshot_value[$index]}"
      if [ "${snapshot_type[$index]}" = "bool" ]; then
        if [ "$value" = "1" ]; then value="true"; else value="false"; fi
      fi
      defaults write "$domain" "$key" "-${snapshot_type[$index]}" "$value" || failed=1
    else
      defaults delete "$domain" "$key" 2>/dev/null
    fi
  done
  killall Dock || failed=1
  return "$failed"
}

cleanup() {
  local status=$?
  trap '' INT TERM
  if [ -n "$child_pid" ] && kill -0 "$child_pid" 2>/dev/null; then
    kill "$child_pid" 2>/dev/null
    wait "$child_pid" 2>/dev/null
  fi
  if [ "$mutated" -eq 1 ] && [ "$restored" -eq 0 ]; then
    restored=1
    restore_preferences || { echo "restoring Dock preferences failed"; [ "$status" -eq 0 ] && status=1; }
  fi
  rm -rf "$build_dir"
  exit "$status"
}

run_child() {
  "$@" &
  child_pid=$!
  wait "$child_pid"
  local status=$?
  child_pid=""
  return "$status"
}

take_snapshot || exit 1
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

swiftc -O "$here/dock-sweep.swift" -o "$sweep" || exit 1
run_child "$sweep" rest > "${output%.json}.rest.json" || exit 1
mutated=1
defaults write "$domain" magnification -bool true || exit 1
defaults write "$domain" largesize -int "$largesize" || exit 1
killall Dock || exit 1
sleep 3
run_child "$sweep" sweep "${SWEEP_FROM:-330}" "${SWEEP_TO:-1190}" "${SWEEP_STEP:-20}" > "$output"

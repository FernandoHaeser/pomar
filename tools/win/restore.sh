#!/bin/sh
set -eu

. "$(dirname "$0")/common.sh"

require_real_test_dir

local_build="target/release/pomar.exe"
if [ -f "$local_build" ] && [ ! -L "$local_build" ] && [ ! -L "target" ] && [ ! -L "target/release" ]; then
  echo "using $local_build"
  exec "$local_build" --restore-taskbar
fi

exe=""
for candidate in "$POMAR_TEST_DIR"/pr-*/pomar.exe; do
  [ -f "$candidate" ] || continue
  [ ! -L "$candidate" ] || continue
  [ ! -L "${candidate%/*}" ] || continue
  saved_file="$candidate.sha256"
  [ -f "$saved_file" ] && [ ! -L "$saved_file" ] || continue
  read -r saved_hash < "$saved_file" || continue
  actual_hash="$(hash_of "$candidate")"
  [ "$actual_hash" = "$saved_hash" ] || { echo "skipping $candidate: hash differs from the one try-pr.sh saved" >&2; continue; }
  if [ -z "$exe" ] || [ "$candidate" -nt "$exe" ]; then
    exe="$candidate"
  fi
done

[ -n "$exe" ] || fail "no verified pomar.exe found (target/release or $POMAR_TEST_DIR/pr-*). Run 'make build' or 'make try PR=<n>' first."

echo "using $exe (hash rechecked)"
exec "$exe" --restore-taskbar

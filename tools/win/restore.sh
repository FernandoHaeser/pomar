#!/bin/sh
set -eu

. "$(dirname "$0")/common.sh"

require_real_test_dir

local_build="target/release/pomar.exe"
if [ -f "$local_build" ] && [ ! -L "$local_build" ] && [ ! -L "target" ] && [ ! -L "target/release" ]; then
  if ( require_owned_by_me "$local_build" ) >/dev/null 2>&1; then
    echo "using $local_build (local build, no hash check)"
    exec "$local_build" --restore-taskbar
  fi
  echo "skipping $local_build: not owned by the current user" >&2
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
    exe_saved_hash="$saved_hash"
  fi
done

[ -n "$exe" ] || fail "no verified pomar.exe found (target/release or $POMAR_TEST_DIR/pr-*). Run 'make build' or 'make try PR=<n>' first."

last_hash="$(hash_of "$exe")"
[ "$last_hash" = "$exe_saved_hash" ] || fail "$exe changed after it was selected. Not running it."

echo "using $exe (hash rechecked)"
exec "$exe" --restore-taskbar

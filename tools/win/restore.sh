#!/bin/sh
set -eu

. "$(dirname "$0")/common.sh"

exe=""
for candidate in "target/release/pomar.exe" "$POMAR_TEST_DIR"/pr-*/pomar.exe; do
  [ -f "$candidate" ] || continue
  if [ -z "$exe" ] || [ "$candidate" -nt "$exe" ]; then
    exe="$candidate"
  fi
done

[ -n "$exe" ] || fail "no pomar.exe found in target/release or $POMAR_TEST_DIR/pr-*. Run 'make build' or 'make try PR=<n>' first."

echo "using $exe"
exec "$exe" --restore-taskbar

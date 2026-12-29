#!/bin/sh
set -eu

. "$(dirname "$0")/common.sh"

require_real_test_dir
mkdir -p "$POMAR_TEST_DIR"
chmod 700 "$POMAR_TEST_DIR" 2>/dev/null || true
require_real_test_dir

if [ -f "$POMAR_TEST_CONFIG" ]; then
  echo "test config already exists: $POMAR_TEST_CONFIG"
  exit 0
fi

printf '%s\n' '{' '  "hide_windows_taskbar": false,' '  "dock": { "icon_style": "original" },' '  "icon_overrides": {}' '}' > "$POMAR_TEST_CONFIG"
echo "created $POMAR_TEST_CONFIG"

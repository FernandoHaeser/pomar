#!/bin/sh
set -eu

. "$(dirname "$0")/common.sh"

[ -n "$POMAR_LOCAL_DATA" ] || fail "LOCALAPPDATA is not set. Not removing anything."

if [ ! -e "$POMAR_TEST_DIR" ] && [ ! -L "$POMAR_TEST_DIR" ]; then
  echo "nothing to remove: $POMAR_TEST_DIR does not exist"
  exit 0
fi

refuse_links "$POMAR_TEST_DIR"
require_owned_by_me "$POMAR_TEST_DIR"
[ -d "$POMAR_TEST_DIR" ] || fail "$POMAR_TEST_DIR is not a directory. Not removing."

parent_dir="${POMAR_TEST_DIR%/*}/"
resolved_parent="$(cd "$parent_dir" && pwd -P)" || fail "cannot resolve $parent_dir"
resolved_dir="$(cd "$POMAR_TEST_DIR" && pwd -P)" || fail "cannot resolve $POMAR_TEST_DIR"
expected="${resolved_parent%/}/${POMAR_TEST_DIR##*/}"

[ "$resolved_dir" = "$expected" ] || fail "resolved path $resolved_dir is not $expected. Not removing."

printf 'Delete %s and everything inside? [y/N] ' "$POMAR_TEST_DIR"
read -r answer || answer=""
case "$answer" in
  y | Y | yes | YES) ;;
  *) echo "kept"; exit 0 ;;
esac

rm -rf "$POMAR_TEST_DIR"
echo "removed $POMAR_TEST_DIR"

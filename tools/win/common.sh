POMAR_TOOL_DIRS="/usr/bin:/mingw64/bin"
PATH="$POMAR_TOOL_DIRS:$PATH"
export PATH

POMAR_REPO="FernandoHaeser/pomar"
POMAR_TEST_DIR="C:/pomar-teste"
POMAR_TEST_CONFIG="$POMAR_TEST_DIR/config.json"

fail() {
  echo "error: $1" >&2
  exit 1
}

refuse_links() {
  current="$1"
  while [ -n "$current" ] && [ "$current" != "/" ] && [ "$current" != "." ]; do
    [ ! -L "$current" ] || fail "$current is a symbolic link. Refusing to touch $1."
    parent="${current%/*}"
    [ "$parent" != "$current" ] || break
    current="$parent"
  done
}

require_real_test_dir() {
  refuse_links "$POMAR_TEST_DIR"
  [ ! -e "$POMAR_TEST_DIR" ] || [ -d "$POMAR_TEST_DIR" ] || fail "$POMAR_TEST_DIR is not a directory"
}

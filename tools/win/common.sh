POMAR_TOOL_DIRS="/usr/bin:/mingw64/bin"
PATH="$POMAR_TOOL_DIRS:$PATH"
export PATH

POMAR_REPO="FernandoHaeser/pomar"
POMAR_LOCAL_DATA="$(printf '%s' "${LOCALAPPDATA:-}" | tr '\\' '/')"
POMAR_TEST_DIR="$POMAR_LOCAL_DATA/pomar-teste"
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

owner_of() {
  stat -c %u "$1" 2>/dev/null && return 0
  set -- $(ls -nd "$1")
  echo "$3"
}

require_owned_by_me() {
  me="$(id -u)" || fail "cannot read the current user id"
  owner="$(owner_of "$1")" || fail "cannot read the owner of $1"
  [ -n "$owner" ] && [ "$owner" = "$me" ] || fail "$1 is not owned by the current user (owner $owner, you $me). Refusing to use it."
}

require_real_test_dir() {
  [ -n "$POMAR_LOCAL_DATA" ] || fail "LOCALAPPDATA is not set. Cannot locate the test folder."
  refuse_links "$POMAR_TEST_DIR"
  [ ! -e "$POMAR_TEST_DIR" ] || [ -d "$POMAR_TEST_DIR" ] || fail "$POMAR_TEST_DIR is not a directory"
  if [ -e "$POMAR_TEST_DIR" ]; then
    require_owned_by_me "$POMAR_TEST_DIR"
  fi
}

hash_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    hash_output="$(sha256sum "$1")" || fail "could not hash $1"
  else
    hash_output="$(shasum -a 256 "$1")" || fail "could not hash $1"
  fi
  hash_value="${hash_output%% *}"
  [ "${#hash_value}" -eq 64 ] || fail "unexpected hash output for $1"
  echo "$hash_value"
}

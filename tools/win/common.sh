POMAR_TOOL_DIRS="/usr/bin:/mingw64/bin"
PATH="$POMAR_TOOL_DIRS:$PATH"
export PATH
umask 077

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

windows_path_of() {
  if command -v cygpath >/dev/null 2>&1; then
    cygpath -w "$1"
  else
    echo "$1"
  fi
}

secure_private_dir() {
  if command -v icacls >/dev/null 2>&1; then
    secure_user="$(whoami)" || fail "cannot read the current user name"
    MSYS2_ARG_CONV_EXCL="*" icacls "$(windows_path_of "$1")" /inheritance:r /grant:r "$secure_user:(OI)(CI)F" "*S-1-5-18:(OI)(CI)F" "*S-1-5-32-544:(OI)(CI)F" >/dev/null || fail "could not restrict the permissions of $1"
  else
    chmod 700 "$1" || fail "could not restrict the permissions of $1"
  fi
}

require_private_dir() {
  if command -v icacls >/dev/null 2>&1; then
    check_user="$(whoami)" || fail "cannot read the current user name"
    acl_output="$(MSYS2_ARG_CONV_EXCL="*" icacls "$(windows_path_of "$1")")" || fail "could not read the permissions of $1"
    escaped_user="$(printf '%s' "$check_user" | sed 's/[][\\.*^$(){}?+|\/]/\\&/g')"
    other_principals="$(printf '%s\n' "$acl_output" | grep ':(' | grep -v -E "(NT AUTHORITY\\\\SYSTEM|BUILTIN\\\\Administrators|$escaped_user):\\(")" || true
    [ -z "$other_principals" ] || fail "$1 grants access to other principals. Refusing to use it. Remove them or run 'make clean-test'."
  else
    mode_line="$(ls -ld "$1")" || fail "could not read the permissions of $1"
    set -- $mode_line
    case "$1" in
      d???------*) ;;
      *) fail "$mode_line: the test folder must be private (mode 0700). Refusing to use it." ;;
    esac
  fi
}

require_real_test_dir() {
  [ -n "$POMAR_LOCAL_DATA" ] || fail "LOCALAPPDATA is not set. Cannot locate the test folder."
  refuse_links "$POMAR_TEST_DIR"
  [ ! -e "$POMAR_TEST_DIR" ] || [ -d "$POMAR_TEST_DIR" ] || fail "$POMAR_TEST_DIR is not a directory"
  if [ -e "$POMAR_TEST_DIR" ]; then
    require_owned_by_me "$POMAR_TEST_DIR"
    require_private_dir "$POMAR_TEST_DIR"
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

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

windows_user_name() {
  if system_dir="$(cygpath -S 2>/dev/null)" && [ -x "$system_dir/whoami.exe" ]; then
    system_user="$("$system_dir/whoami.exe")" || return 1
    printf '%s\n' "$system_user" | tr -d '\r'
  else
    whoami
  fi
}

lowercase() {
  printf '%s' "$1" | tr '[:upper:]' '[:lower:]'
}

secure_private_dir() {
  if command -v icacls >/dev/null 2>&1; then
    secure_user="$(windows_user_name)" || fail "cannot read the current user name"
    MSYS2_ARG_CONV_EXCL="*" icacls "$(windows_path_of "$1")" /inheritance:r /grant:r "$secure_user:(OI)(CI)F" "*S-1-5-18:(OI)(CI)F" "*S-1-5-32-544:(OI)(CI)F" >/dev/null || fail "could not restrict the permissions of $1"
  else
    chmod 700 "$1" || fail "could not restrict the permissions of $1"
  fi
}

require_private_dir() {
  if command -v icacls >/dev/null 2>&1; then
    check_user="$(windows_user_name)" || fail "cannot read the current user name"
    acl_dir="$(windows_path_of "$1")"
    acl_output="$(MSYS2_ARG_CONV_EXCL="*" icacls "$acl_dir")" || fail "could not read the permissions of $1"
    user_seen=0
    ace_count=0
    while IFS= read -r acl_line; do
      case "$acl_line" in
        *":("*) ;;
        *) continue ;;
      esac
      case "$acl_line" in
        "$acl_dir "*) acl_line="${acl_line#"$acl_dir "}" ;;
      esac
      principal="${acl_line%%:(*}"
      while [ "${principal# }" != "$principal" ]; do principal="${principal# }"; done
      ace_count=$((ace_count + 1))
      case "$principal" in
        "NT AUTHORITY\\SYSTEM" | "BUILTIN\\Administrators") ;;
        *)
          [ "$(lowercase "$principal")" = "$(lowercase "$check_user")" ] || fail "$1 grants access to '$principal'. Refusing to use it. Remove it or run 'make clean-test'."
          user_seen=1
          ;;
      esac
    done <<EOF_ACL
$acl_output
EOF_ACL
    [ "$ace_count" -gt 0 ] && [ "$user_seen" -eq 1 ] || fail "could not confirm that $1 is accessible only by $check_user, SYSTEM and Administrators. Refusing to use it."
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

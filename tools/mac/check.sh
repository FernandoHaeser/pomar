#!/usr/bin/env bash
set -u

TARGET="x86_64-pc-windows-msvc"
REQUIRED_NODE_MAJOR=22

run_rust=1
run_node=1

usage() {
  echo "usage: tools/mac/check.sh [--no-rust] [--no-node]"
}

for arg in "$@"; do
  case "$arg" in
    --no-rust) run_rust=0 ;;
    --no-node) run_node=0 ;;
    -h | --help) usage; exit 0 ;;
    *) usage; exit 2 ;;
  esac
done

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$repo_root" || exit 2

failures=()
skipped=()

step() {
  local name="$1"
  shift
  echo
  echo "==> $name"
  if "$@"; then
    echo "ok: $name"
  else
    echo "FAILED: $name"
    failures+=("$name")
  fi
}

prepare_rust_path() {
  if command -v rustup >/dev/null 2>&1; then
    local cargo_path
    cargo_path="$(rustup which cargo 2>/dev/null || true)"
    if [ -n "$cargo_path" ]; then
      PATH="$(dirname "$cargo_path"):$PATH"
    fi
  fi
  PATH="$HOME/.cargo/bin:$PATH"
  export PATH
}

xwin_ready() {
  if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo not found"
    return 1
  fi
  if ! cargo xwin --version >/dev/null 2>&1; then
    echo "cargo-xwin not installed (cargo install cargo-xwin --locked)"
    return 1
  fi
  if ! rustup target list --installed 2>/dev/null | grep -qx "$TARGET"; then
    echo "rustup target $TARGET missing (rustup target add $TARGET)"
    return 1
  fi
  return 0
}

run_rust_checks() {
  prepare_rust_path
  if ! command -v cargo >/dev/null 2>&1; then
    echo "FAILED: cargo not found"
    failures+=("cargo available")
    return
  fi
  step "cargo fmt --check" cargo fmt --check
  local reason
  if reason="$(xwin_ready)"; then
    export XWIN_ACCEPT_LICENSE="${XWIN_ACCEPT_LICENSE:-1}"
    step "cargo xwin clippy ($TARGET)" \
      cargo xwin clippy --target "$TARGET" --workspace --all-targets --locked -- -D warnings
  else
    echo
    echo "SKIPPED: cargo xwin clippy ($reason)"
    skipped+=("cargo xwin clippy")
  fi
}

load_node() {
  local major=""
  if command -v node >/dev/null 2>&1; then
    major="$(node --version | sed -E 's/^v([0-9]+).*/\1/')"
  fi
  if [ -n "$major" ] && [ "$major" -ge "$REQUIRED_NODE_MAJOR" ]; then
    return 0
  fi
  export NVM_DIR="${NVM_DIR:-$HOME/.nvm}"
  if [ -s "$NVM_DIR/nvm.sh" ]; then
    . "$NVM_DIR/nvm.sh"
    nvm use "$REQUIRED_NODE_MAJOR" >/dev/null 2>&1 || true
  fi
  if command -v node >/dev/null 2>&1; then
    major="$(node --version | sed -E 's/^v([0-9]+).*/\1/')"
  else
    major=""
  fi
  if [ -z "$major" ] || [ "$major" -lt "$REQUIRED_NODE_MAJOR" ]; then
    echo "node $REQUIRED_NODE_MAJOR or newer required, found: $(node --version 2>/dev/null || echo none)"
    echo "install with: nvm install $REQUIRED_NODE_MAJOR && nvm use $REQUIRED_NODE_MAJOR"
    return 1
  fi
  return 0
}

run_node_checks() {
  if ! load_node; then
    failures+=("node >= $REQUIRED_NODE_MAJOR")
    return
  fi
  echo "using node $(node --version)"
  step "node --test tests/*.test.mjs" node --test tests/*.test.mjs
}

[ "$run_rust" -eq 1 ] && run_rust_checks
[ "$run_node" -eq 1 ] && run_node_checks

echo
if [ "${#skipped[@]}" -gt 0 ]; then
  echo "skipped: ${skipped[*]}"
fi
if [ "${#failures[@]}" -gt 0 ]; then
  echo "check failed: ${failures[*]}"
  exit 1
fi
echo "check passed"

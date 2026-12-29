#!/bin/sh
set -eu

pr="$1"
test_dir="$2"
config="$3"

fail() {
  echo "error: $1" >&2
  exit 1
}

command -v gh >/dev/null 2>&1 || fail "gh not found. Install GitHub CLI and run 'gh auth login'."

case "$pr" in
  '' | *[!0-9]*) fail "PR must be a number, got '$pr'" ;;
esac

sha="$(gh pr view "$pr" --json headRefOid --jq .headRefOid)" || fail "could not read PR #$pr"
[ -n "$sha" ] || fail "PR #$pr has no head commit"

run_id="$(gh run list --workflow CI --commit "$sha" --status success --limit 1 --json databaseId --jq '.[0].databaseId // empty')" || fail "could not list CI runs"
[ -n "$run_id" ] || fail "PR #$pr has no successful CI run for its head commit ${sha}. Wait for CI to pass, or push a new commit."

artifact="pomar-$sha.exe"
out_dir="$test_dir/pr-$pr"
rm -rf "$out_dir"
mkdir -p "$out_dir"

gh run download "$run_id" --name "$artifact" --dir "$out_dir" || fail "artifact $artifact not available on run $run_id (expired after 7 days, or the PR predates the exe artifact). Re-run CI."
exe="$out_dir/pomar.exe"
[ -f "$exe" ] || fail "artifact $artifact does not contain pomar.exe"

expected="$(gh run view "$run_id" --log | grep -o 'SHA256 [0-9a-f]\{64\}' | head -n 1 | cut -d' ' -f2)"
[ -n "$expected" ] || fail "SHA256 not found in the logs of run $run_id (logs may have expired). Not running the exe."

if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum "$exe" | cut -d' ' -f1)"
else
  actual="$(shasum -a 256 "$exe" | cut -d' ' -f1)"
fi

if [ "$actual" != "$expected" ]; then
  rm -f "$exe"
  fail "SHA256 mismatch for $artifact. expected $expected, got $actual. Exe deleted, not running."
fi

echo "SHA256 ok: $actual (run $run_id, PR #$pr, $sha)"
exec "$exe" --config "$config" --keep-taskbar

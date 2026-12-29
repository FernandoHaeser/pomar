#!/bin/sh
set -eu

. "$(dirname "$0")/common.sh"

mode="${1:-pr}"
case "$mode" in
  pr)
    pr="${PR:-}"
    case "$pr" in
      '' | *[!0-9]* | 0*) fail "usage: make try PR=<number> (digits only, got '$pr')" ;;
    esac
    [ "${#pr}" -le 9 ] || fail "PR number too long"
    label="PR #$pr"
    folder_name="pr-$pr"
    ;;
  main)
    pr=""
    label="branch main"
    folder_name="pr-main"
    ;;
  *) fail "usage: try-pr.sh [pr|main]" ;;
esac

command -v gh >/dev/null 2>&1 || fail "gh not found. Install GitHub CLI and run 'gh auth login'."

"${BASH:-sh}" "$(dirname "$0")/test-config.sh"
require_real_test_dir

scratch_dir="$POMAR_TEST_DIR/.try-tmp"
out_dir="$POMAR_TEST_DIR/$folder_name"
refuse_links "$scratch_dir"
refuse_links "$out_dir"
rm -rf "$scratch_dir"
mkdir -p "$scratch_dir"
refuse_links "$scratch_dir"
trap 'rm -rf "$scratch_dir"' EXIT

if [ "$mode" = "pr" ]; then
  gh pr view "$pr" --repo "$POMAR_REPO" --json headRefOid,headRefName,headRepository,headRepositoryOwner \
    --jq '[.headRefOid, .headRefName, .headRepositoryOwner.login, .headRepository.name] | @tsv' \
    > "$scratch_dir/pr.tsv" || fail "could not read PR #$pr in $POMAR_REPO"

  IFS="	" read -r sha branch head_owner head_name < "$scratch_dir/pr.tsv" || fail "unexpected PR data"

  case "$sha" in
    *[!0-9a-f]* | '') fail "unexpected head commit '$sha'" ;;
  esac
  [ "${#sha}" -eq 40 ] || fail "unexpected head commit '$sha'"
  [ "$head_owner/$head_name" = "$POMAR_REPO" ] || fail "PR #$pr head is $head_owner/$head_name, not $POMAR_REPO. Fork PRs are not supported."

  gh api "repos/$POMAR_REPO/actions/runs?head_sha=$sha&status=success&per_page=100" \
    --jq ".workflow_runs[] | select(.name == \"CI\" and .conclusion == \"success\" and .head_sha == \"$sha\" and (.event == \"push\" or .event == \"pull_request\") and .head_repository.full_name == \"$POMAR_REPO\") | [.created_at, .id, .event, .head_branch, .head_sha] | @tsv" \
    > "$scratch_dir/runs.tsv" || fail "could not list CI runs"
else
  branch="main"
  sha=""
  gh api "repos/$POMAR_REPO/actions/runs?branch=main&event=push&status=success&per_page=100" \
    --jq ".workflow_runs[] | select(.name == \"CI\" and .conclusion == \"success\" and .event == \"push\" and .head_branch == \"main\" and .head_repository.full_name == \"$POMAR_REPO\") | [.created_at, .id, .event, .head_branch, .head_sha] | @tsv" \
    > "$scratch_dir/runs.tsv" || fail "could not list CI runs"
fi

sort -r "$scratch_dir/runs.tsv" > "$scratch_dir/runs.sorted" || fail "could not sort CI runs"

run_id=""
run_event=""
run_sha=""
while IFS="	" read -r created run_candidate event_candidate branch_candidate sha_candidate; do
  if [ "$branch_candidate" = "$branch" ]; then
    run_id="$run_candidate"
    run_event="$event_candidate"
    run_sha="$sha_candidate"
    break
  fi
done < "$scratch_dir/runs.sorted"

[ -n "$run_id" ] || fail "$label has no successful CI run (push or pull_request) on branch $branch in $POMAR_REPO. Wait for CI to pass."
case "$run_sha" in
  *[!0-9a-f]* | '') fail "unexpected run commit '$run_sha'" ;;
esac
[ "${#run_sha}" -eq 40 ] || fail "unexpected run commit '$run_sha'"
if [ "$mode" = "main" ]; then
  sha="$run_sha"
fi
[ "$run_sha" = "$sha" ] || fail "run $run_id commit $run_sha differs from $sha"
case "$run_id" in
  *[!0-9]*) fail "unexpected run id '$run_id'" ;;
esac

gh api "repos/$POMAR_REPO/actions/runs/$run_id/artifacts" \
  --jq '.artifacts[] | select(.expired == false) | .name' \
  > "$scratch_dir/artifacts.txt" || fail "could not list artifacts of run $run_id"

grep -E '^pomar-[0-9a-f]{40}\.exe$' "$scratch_dir/artifacts.txt" > "$scratch_dir/artifact.txt" || true
artifact_count="$(wc -l < "$scratch_dir/artifact.txt" | tr -d ' ')"
[ "$artifact_count" = "1" ] || fail "run $run_id has $artifact_count pomar-<sha>.exe artifacts (expected 1). It may have expired (7 days) or predate the exe artifact."
artifact="$(cat "$scratch_dir/artifact.txt")"

if [ "$run_event" = "push" ] && [ "$artifact" != "pomar-$sha.exe" ]; then
  fail "push run $run_id artifact is $artifact, expected pomar-$sha.exe"
fi

gh api "repos/$POMAR_REPO/actions/runs/$run_id/jobs" \
  --jq '.jobs[] | select(.name == "check" and .conclusion == "success") | .id' \
  > "$scratch_dir/jobs.txt" || fail "could not list jobs of run $run_id"
job_count="$(wc -l < "$scratch_dir/jobs.txt" | tr -d ' ')"
[ "$job_count" = "1" ] || fail "run $run_id has $job_count successful 'check' jobs (expected 1)"
job_id="$(cat "$scratch_dir/jobs.txt")"
case "$job_id" in
  '' | *[!0-9]*) fail "unexpected job id '$job_id'" ;;
esac

gh api "repos/$POMAR_REPO/actions/jobs/$job_id/logs" > "$scratch_dir/job.log.raw" || fail "could not read the log of job $job_id (logs may have expired)"
tr -d '\r' < "$scratch_dir/job.log.raw" > "$scratch_dir/job.log" || fail "could not read job log"

grep -E '^[^ ]+ SHA256 [0-9a-f]{64}$' "$scratch_dir/job.log" > "$scratch_dir/hash-lines.txt" || true
hash_count="$(wc -l < "$scratch_dir/hash-lines.txt" | tr -d ' ')"
[ "$hash_count" = "1" ] || fail "job $job_id log has $hash_count SHA256 lines (expected exactly 1). Not running the exe."
expected="$(cut -d' ' -f3 "$scratch_dir/hash-lines.txt")"

download_dir="$scratch_dir/download"
mkdir -p "$download_dir"

gh run download "$run_id" --repo "$POMAR_REPO" --name "$artifact" --dir "$download_dir" || fail "could not download $artifact from run $run_id"
staged_exe="$download_dir/pomar.exe"
[ -f "$staged_exe" ] || fail "artifact $artifact does not contain pomar.exe"
[ ! -L "$staged_exe" ] || fail "artifact $artifact contains a link instead of pomar.exe"

actual="$(hash_of "$staged_exe")"

[ "$actual" = "$expected" ] || fail "SHA256 mismatch for $artifact. expected $expected, got $actual. Not running the exe."

refuse_links "$out_dir"
rm -rf "$out_dir"
mkdir -p "$out_dir"
refuse_links "$out_dir"
exe="$out_dir/pomar.exe"
mv "$staged_exe" "$exe" || { rm -rf "$out_dir"; fail "could not store the verified exe"; }

printf '%s\n' "$expected" > "$exe.sha256" || { rm -rf "$out_dir"; fail "could not save the verified hash"; }
final_hash="$(hash_of "$exe")"
[ "$final_hash" = "$expected" ] || { rm -rf "$out_dir"; fail "SHA256 of the stored exe differs from the verified hash. Not running the exe."; }

echo "SHA256 ok: $actual (run $run_id, job $job_id, $label, $run_event)"
rm -rf "$scratch_dir"
trap - EXIT
exec "$exe" --config "$POMAR_TEST_CONFIG" --keep-taskbar

#!/usr/bin/env bash
set -u

usage() {
  echo "usage: tools/media/optimize.sh [--dry-run] [path ...]"
  echo "Shrinks .gif with gifsicle and .png with oxipng, in place, for the given files or folders."
  echo "Default path: docs/img. Missing tools are skipped with a notice."
}

dry_run=0
paths=()
for arg in "$@"; do
  case "$arg" in
    -h | --help) usage; exit 0 ;;
    --dry-run) dry_run=1 ;;
    -*) usage; exit 2 ;;
    *) paths+=("$arg") ;;
  esac
done

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
if [ "${#paths[@]}" -eq 0 ]; then
  paths=("$repo_root/docs/img")
fi

have_gifsicle=0
have_oxipng=0
command -v gifsicle > /dev/null 2>&1 && have_gifsicle=1
command -v oxipng > /dev/null 2>&1 && have_oxipng=1

[ "$have_gifsicle" -eq 1 ] || echo "notice: gifsicle not installed; GIFs will be skipped (brew install gifsicle, or scoop install gifsicle)"
[ "$have_oxipng" -eq 1 ] || echo "notice: oxipng not installed; PNGs will be skipped (brew install oxipng, or scoop install oxipng)"

file_size() {
  wc -c < "$1" | tr -d ' '
}

collect_files() {
  local path
  for path in "${paths[@]}"; do
    if [ -d "$path" ]; then
      find "$path" -type f \( -iname '*.gif' -o -iname '*.png' \) -print
    elif [ -f "$path" ]; then
      echo "$path"
    else
      echo "skip: not found: $path" >&2
    fi
  done
}

total_before=0
total_after=0
processed=0

shrink() {
  local file="$1"
  local before after tmp
  before="$(file_size "$file")"
  if [ "$dry_run" -eq 1 ]; then
    echo "would optimize: $file ($before bytes)"
    return 0
  fi
  tmp="$(mktemp "${TMPDIR:-/tmp}/pomar-media.XXXXXX")" || return 1
  case "$file" in
    *.[gG][iI][fF])
      [ "$have_gifsicle" -eq 1 ] || { rm -f "$tmp"; return 0; }
      if ! gifsicle -O3 --colors 256 "$file" -o "$tmp"; then
        rm -f "$tmp"
        echo "FAILED: $file"
        return 1
      fi
      ;;
    *.[pP][nN][gG])
      [ "$have_oxipng" -eq 1 ] || { rm -f "$tmp"; return 0; }
      if ! oxipng -o 4 --strip safe --quiet --out "$tmp" "$file"; then
        rm -f "$tmp"
        echo "FAILED: $file"
        return 1
      fi
      ;;
    *) rm -f "$tmp"; return 0 ;;
  esac
  after="$(file_size "$tmp")"
  if [ "$after" -gt 0 ] && [ "$after" -lt "$before" ]; then
    cat "$tmp" > "$file"
    total_before=$((total_before + before))
    total_after=$((total_after + after))
    echo "shrunk: $file $before -> $after bytes"
  else
    total_before=$((total_before + before))
    total_after=$((total_after + before))
    echo "kept: $file $before bytes (no gain)"
  fi
  rm -f "$tmp"
  processed=$((processed + 1))
}

status=0
while IFS= read -r file; do
  shrink "$file" || status=1
done < <(collect_files)

if [ "$dry_run" -eq 0 ]; then
  echo "files processed: $processed; total $total_before -> $total_after bytes"
fi
exit "$status"

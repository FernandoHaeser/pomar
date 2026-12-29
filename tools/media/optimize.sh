#!/usr/bin/env bash
set -u

usage() {
  echo "usage: tools/media/optimize.sh [--dry-run] [path ...]"
  echo "Shrinks .gif with gifsicle and .png with oxipng, only for the given files or folders."
  echo "Default path: docs/img. Allowed locations: docs/img and docs/media inside the repository."
  echo "Symbolic links and files with more than one hard link are refused."
  echo "Exit codes: 0 ok, 1 an optimizer or write failed, 2 bad usage or refused path, 3 required tool missing."
}

dry_run=0
args=()
for arg in "$@"; do
  case "$arg" in
    -h | --help) usage; exit 0 ;;
    --dry-run) dry_run=1 ;;
    --) ;;
    -*) usage; exit 2 ;;
    *) args+=("$arg") ;;
  esac
done

script_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)"
repo_root="$script_root"
if [ -n "${POMAR_MEDIA_REPO_ROOT:-}" ]; then
  repo_root="$(cd "$POMAR_MEDIA_REPO_ROOT" 2> /dev/null && pwd -P)" || { echo "error: POMAR_MEDIA_REPO_ROOT is not a folder" >&2; exit 2; }
fi

allowed_roots=("$repo_root/docs/img" "$repo_root/docs/media")

if [ "${#args[@]}" -eq 0 ]; then
  args=("$repo_root/docs/img")
fi

PHYSICAL=""

physical_dir() {
  local out
  out="$(cd -- "$1" 2> /dev/null && { pwd -P; printf x; })" || return 1
  [ -n "$out" ] || return 1
  out="${out%x}"
  PHYSICAL="${out%$'\n'}"
}

inside_allowed_root() {
  local candidate="$1" root
  for root in "${allowed_roots[@]}"; do
    case "$candidate" in
      "$root" | "$root"/*) return 0 ;;
    esac
  done
  return 1
}

RESOLVED=""

resolve_argument() {
  local arg="$1" parent base resolved
  case "$arg" in
    /*) ;;
    *) arg="./$arg" ;;
  esac
  if [ -L "$arg" ]; then
    echo "error: refusing symbolic link: $arg" >&2
    return 2
  fi
  if [ -d "$arg" ]; then
    physical_dir "$arg" || return 2
    resolved="$PHYSICAL"
  elif [ -f "$arg" ]; then
    parent="${arg%/*}"
    [ -n "$parent" ] || parent="/"
    base="${arg##*/}"
    physical_dir "$parent" || return 2
    resolved="${PHYSICAL%/}/$base"
  else
    echo "error: not found: $arg" >&2
    return 2
  fi
  if ! inside_allowed_root "$resolved"; then
    echo "error: refusing path outside docs/img and docs/media: $arg" >&2
    return 2
  fi
  RESOLVED="$resolved"
}

is_supported() {
  case "$1" in
    *.[gG][iI][fF] | *.[pP][nN][gG]) return 0 ;;
  esac
  return 1
}

files=()
refused=0
for arg in "${args[@]}"; do
  RESOLVED=""
  if ! resolve_argument "$arg"; then
    refused=1
    continue
  fi
  resolved="$RESOLVED"
  if [ -d "$resolved" ]; then
    while IFS= read -r -d '' found; do
      files+=("$found")
    done < <(find "$resolved" -type f \( -iname '*.gif' -o -iname '*.png' \) -print0)
  elif is_supported "$resolved"; then
    files+=("$resolved")
  else
    echo "error: unsupported file type (only .gif and .png): $arg" >&2
    refused=1
  fi
done

if [ "$refused" -ne 0 ]; then
  exit 2
fi
if [ "${#files[@]}" -eq 0 ]; then
  echo "error: no .gif or .png files to process" >&2
  exit 2
fi

need_gifsicle=0
need_oxipng=0
for file in "${files[@]}"; do
  case "$file" in
    *.[gG][iI][fF]) need_gifsicle=1 ;;
    *.[pP][nN][gG]) need_oxipng=1 ;;
  esac
done

missing=0
if [ "$need_gifsicle" -eq 1 ] && ! command -v gifsicle > /dev/null 2>&1; then
  echo "error: gifsicle not installed (brew install gifsicle, or scoop install gifsicle)" >&2
  missing=1
fi
if [ "$need_oxipng" -eq 1 ] && ! command -v oxipng > /dev/null 2>&1; then
  echo "error: oxipng not installed (brew install oxipng, or scoop install oxipng)" >&2
  missing=1
fi
if [ "$missing" -ne 0 ]; then
  exit 3
fi

for file in "${files[@]}"; do
  if [ -L "$file" ]; then
    echo "error: refusing symbolic link: $file" >&2
    exit 2
  fi
  if [ -n "$(find "$file" -maxdepth 0 -links +1 -print)" ]; then
    echo "error: refusing file with more than one hard link: $file" >&2
    exit 2
  fi
done

file_size() {
  wc -c < "$1" | tr -d ' '
}

total_before=0
total_after=0
processed=0
failed=0
tmp=""

# shellcheck disable=SC2329
cleanup() {
  [ -n "$tmp" ] && rm -f -- "$tmp"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

shrink() {
  local file="$1" dir before after
  before="$(file_size "$file")"
  if [ "$dry_run" -eq 1 ]; then
    echo "would optimize: $file ($before bytes)"
    return 0
  fi
  dir="${file%/*}"
  tmp="$(mktemp "$dir/.optimize.XXXXXX")" || { echo "FAILED: cannot create temp file in $dir"; tmp=""; return 1; }
  case "$file" in
    *.[gG][iI][fF])
      gifsicle -O3 --colors 256 "$file" -o "$tmp" > /dev/null || { echo "FAILED: gifsicle on $file"; rm -f -- "$tmp"; tmp=""; return 1; }
      ;;
    *.[pP][nN][gG])
      oxipng -o 4 --strip safe --quiet --out "$tmp" "$file" > /dev/null || { echo "FAILED: oxipng on $file"; rm -f -- "$tmp"; tmp=""; return 1; }
      ;;
  esac
  after="$(file_size "$tmp")"
  total_before=$((total_before + before))
  if [ "$after" -gt 0 ] && [ "$after" -lt "$before" ]; then
    chmod 644 "$tmp" || { echo "FAILED: chmod on temp for $file"; rm -f -- "$tmp"; tmp=""; return 1; }
    if mv -f -- "$tmp" "$file"; then
      tmp=""
      total_after=$((total_after + after))
      echo "shrunk: $file $before -> $after bytes"
    else
      echo "FAILED: could not replace $file"
      rm -f -- "$tmp"
      tmp=""
      return 1
    fi
  else
    rm -f -- "$tmp"
    tmp=""
    total_after=$((total_after + before))
    echo "kept: $file $before bytes (no gain)"
  fi
  processed=$((processed + 1))
}

for file in "${files[@]}"; do
  shrink "$file" || failed=1
done

if [ "$dry_run" -eq 0 ]; then
  echo "files processed: $processed; total $total_before -> $total_after bytes"
fi
exit "$failed"

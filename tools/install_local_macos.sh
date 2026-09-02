#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source_app="$repo_root/target/release/bundle/macos/WakFocus.app"
target_app="/Applications/WakFocus.app"

skip_build=false
launch=false
for argument in "$@"; do
  case "$argument" in
    --skip-build) skip_build=true ;;
    --launch) launch=true ;;
    *)
      printf 'Unknown option: %s\n' "$argument" >&2
      exit 2
      ;;
  esac
done

if [[ "$skip_build" != true ]]; then
  (
    cd "$repo_root/apps/desktop"
    CI=true pnpm tauri build
  )
fi

if [[ ! -x "$source_app/Contents/MacOS/WakFocus" ]]; then
  printf 'Missing release app: %s\n' "$source_app" >&2
  exit 1
fi

codesign --verify --deep --strict "$source_app"

pkill -TERM -x WakFocus 2>/dev/null || true
for _ in {1..50}; do
  if ! pgrep -x WakFocus >/dev/null; then
    break
  fi
  sleep 0.1
done
if pgrep -x WakFocus >/dev/null; then
  printf 'WakFocus did not stop; installation aborted.\n' >&2
  exit 1
fi

# ditto replaces matching bundle contents without deleting unrelated paths.
ditto "$source_app" "$target_app"
codesign --verify --deep --strict "$target_app"

if [[ "$launch" != true ]]; then
  printf 'Installed %s without launching it.\n' "$target_app"
  exit 0
fi

open -n "$target_app"

for _ in {1..50}; do
  pid="$(pgrep -x WakFocus || true)"
  if [[ -n "$pid" ]]; then
    command_path="$(ps -p "$pid" -o command=)"
    if [[ "$command_path" == "$target_app/Contents/MacOS/WakFocus" ]]; then
      printf 'Installed and launched %s (PID %s)\n' "$target_app" "$pid"
      exit 0
    fi
  fi
  sleep 0.1
done

printf 'Installed app did not launch from %s\n' "$target_app" >&2
exit 1

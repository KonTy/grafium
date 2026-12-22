#!/usr/bin/env bash
# Print Grafium's isolated Cargo target directory for the current checkout.
# Worktree paths are hashed so separate source worktrees never share a cache.
# CARGO_TARGET_DIR, when set, wins and is made absolute.
set -euo pipefail

if [[ -n "${CARGO_TARGET_DIR:-}" && $# -eq 0 ]]; then
  realpath -m -- "$CARGO_TARGET_DIR"
  exit
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
checkout="${1:-$repo_root}"
checkout="$(cd "$checkout" && pwd -P)"
key="$(printf '%s' "$checkout" | sha256sum | cut -c1-12)"
# The development machine keeps builds on its own disk; elsewhere use the cache dir.
default_root="${XDG_CACHE_HOME:-$HOME/.cache}/grafium/builds"
[[ -d /mnt/development/builds ]] && default_root=/mnt/development/builds/grafium
build_root="$(realpath -m -- "${GRAFIUM_BUILD_ROOT:-$default_root}")"
printf '%s\n' "$build_root/worktrees/$key/target"

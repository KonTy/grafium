#!/usr/bin/env bash
# Print Grafium's isolated Cargo target directory for the current checkout.
# Worktree paths are hashed so separate source worktrees never share a cache.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
checkout="${1:-$repo_root}"
checkout="$(cd "$checkout" && pwd -P)"
key="$(printf '%s' "$checkout" | sha256sum | cut -c1-12)"
build_root="${GRAFIUM_BUILD_ROOT:-/mnt/development/builds/grafium}"
printf '%s\n' "$build_root/worktrees/$key/target"

#!/usr/bin/env bash
# Run Cargo or a Cargo subcommand with this checkout's isolated build output.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$("$repo_root/scripts/cargo-target-dir.sh" "$repo_root")}"
cd "$repo_root"
exec "$@"

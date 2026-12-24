#!/usr/bin/env bash
# Install a locally-built Grafium into ~/.local for day-to-day use.
#
# Exists because deploying by hand kept drifting: the binary got copied to
# ~/.local/bin while the llama.cpp/ggml shared objects it dynamically links
# against were left behind from an older build. Same soname, different code —
# so it still *links* and starts, and the breakage only shows up later as
# subtly wrong inference behaviour. Copying both together, from one build
# directory into an immutable application bundle is the point of this script.
#
# Usage:  scripts/deploy-local.sh [build-dir]
#   build-dir defaults to this checkout's isolated Cargo target/release.
#
# Nothing is kept that we can rebuild: once the new build is installed, older
# installed builds and their launcher backups are deleted, and so is the
# checkout's Cargo build cache.
#   GRAFIUM_KEEP_BUILDS=N        keep the newest N installed builds (default 1)
#   GRAFIUM_KEEP_BUILD_CACHE=1   keep the build cache (superseded artifacts are
#                                still pruned), e.g. before another build
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
target_dir="$("$repo_root/scripts/cargo-target-dir.sh")"
build_dir="${1:-$target_dir/release}"
bin_dir="$HOME/.local/bin"
lib_dir="$HOME/.local/lib"
app_lib_dir="$lib_dir/grafium"

binary="$build_dir/grafium"
if [[ ! -x "$binary" ]]; then
  echo "error: no built binary at $binary" >&2
  echo "hint: scripts/cargo-isolated.sh cargo build --release -p grafium --features <...>" >&2
  exit 1
fi

# Refuse to install a binary older than the frontend it is supposed to contain.
#
# The UI is embedded at compile time, so a binary built before the last
# `npm run build` ships the *previous* interface. Nothing about that looks
# wrong: the build succeeds, the app starts, and it is simply the old UI —
# which reads as "my change did nothing" and sends you hunting a bug that
# isn't there.
dist_dir="$repo_root/ui/dist"
if [[ -d "$dist_dir" ]]; then
  newer="$(find "$dist_dir" -type f -newer "$binary" -print -quit 2>/dev/null || true)"
  if [[ -n "$newer" ]]; then
    echo "error: $dist_dir is newer than $binary" >&2
    echo "       the binary embeds the frontend, so this would install a stale UI" >&2
    echo "hint:  scripts/cargo-isolated.sh cargo build --release -p grafium   # after npm run build" >&2
    exit 1
  fi
fi

# After a fresh build the unversioned libllama.so beside the binary dangles:
# llama-cpp-sys-2 hard-links it there without the versioned file it points to.
# The link shares its inode with the original, which identifies the output
# directory of exactly this build.
library_dirs=("$build_dir" "$build_dir/bundled-libs")
if [[ -L "$build_dir/libllama.so" && -d "$build_dir/build" ]]; then
  while IFS= read -r library; do
    library_dirs+=("$(dirname "$library")")
  done < <(find "$build_dir/build" -name libllama.so -samefile "$build_dir/libllama.so")
fi
library_path="$(IFS=:; echo "${library_dirs[*]}")"

mkdir -p "$bin_dir" "$app_lib_dir"

# Refuse to install a binary compiled from a different revision than the
# checkout it is being deployed from.
#
# This is the counterpart to the frontend check above, for the same class of
# invisible failure. Cargo will happily leave an older `target/release/grafium`
# in place when a rebuild is skipped or fails after the previous one
# succeeded, and nothing about the resulting deploy looks wrong — you get a
# working app that is simply not the code you just wrote, which reads as "my
# change did nothing".
#
# The binary reports its own revision via `--version` (see
# `ui/src-tauri/build.rs`), so this compares what is actually inside it
# against HEAD rather than trusting timestamps.
head_sha=""
version_line=""
if git -C "$repo_root" rev-parse --git-dir >/dev/null 2>&1; then
  head_sha="$(git -C "$repo_root" rev-parse --short=7 HEAD)"

  # A binary built before stamping existed does not understand `--version`
  # and would try to open its GUI instead, so cap how long this can block.
  runner=(env "LD_LIBRARY_PATH=$library_path${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}")
  command -v timeout >/dev/null 2>&1 && runner=(timeout 20s "${runner[@]}")
  version_line="$("${runner[@]}" "$binary" --version 2>/dev/null </dev/null || true)"
  built_sha="$(sed -n 's/.*commit \([0-9a-f]\{7,\}\).*/\1/p' <<<"$version_line")"

  if [[ -z "$built_sha" ]]; then
    echo "warning: $binary does not report a revision; cannot verify it is current" >&2
  elif [[ "$built_sha" != "$head_sha" ]]; then
    echo "error: binary was built from commit $built_sha, but this checkout is at $head_sha" >&2
    echo "       installing it would deploy code that is not what you have checked out" >&2
    echo "hint:  cd ui && npm run build && cd .. && scripts/cargo-isolated.sh cargo build --release -p grafium" >&2
    exit 1
  fi

  if [[ -n "$(git -C "$repo_root" status --porcelain --untracked-files=no)" ]]; then
    echo "warning: working tree has uncommitted changes; the build may not match commit $head_sha" >&2
  fi

  # Being in sync with the *checkout* still leaves you behind everyone else.
  # Note this reads the local remote-tracking ref, which a `git fetch` has to
  # have updated to mean anything.
  if upstream="$(git -C "$repo_root" rev-parse --abbrev-ref --symbolic-full-name '@{upstream}' 2>/dev/null)"; then
    behind="$(git -C "$repo_root" rev-list --count 'HEAD..@{upstream}' 2>/dev/null || echo 0)"
    if [[ "$behind" -gt 0 ]]; then
      echo "warning: HEAD is $behind commit(s) behind $upstream — you are deploying old code" >&2
      echo "         (run 'git fetch' first; this compares against the last fetched state)" >&2
    fi
  fi
fi

# Each build is immutable. Never overwrite mapped native libraries beneath a
# running process, or pair its old executable with a new library generation.
# The executable keeps the `grafium` name so the window's WM class, the
# launcher and the single desktop entry all agree on one identity.
stage="$(mktemp -d "$app_lib_dir/build.XXXXXXXX")"
cp "$binary" "$stage/grafium"
chmod +x "$stage/grafium"
library_stage="$(mktemp -d "$stage/.libs.XXXXXXXX")"
if ! python3 "$repo_root/scripts/linux-private-libs.py" collect \
    "$stage/grafium" "$library_stage" \
    "${library_dirs[@]/#/--library-path=}"; then
  echo "error: could not collect the private native dependency closure; existing installation is unchanged" >&2
  exit 1
fi
find "$library_stage" -mindepth 1 -maxdepth 1 -type f -exec mv -t "$stage" {} +
rmdir "$library_stage"
if [[ -f "$repo_root/ui/src-tauri/resources/handwriting-model/model.json" ]]; then
  cp -r "$repo_root/ui/src-tauri/resources/handwriting-model" "$stage/handwriting-model"
fi
python3 "$repo_root/scripts/linux-private-libs.py" validate "$stage/grafium" "$stage"
copied="$(find "$stage" -maxdepth 1 -type f -name '*.so*' | wc -l)"

staged_version="$(timeout 20s env LD_LIBRARY_PATH="$stage" "$stage/grafium" --version </dev/null)"
if [[ -n "$version_line" && "$staged_version" != "$version_line" ]]; then
  echo "error: staged binary identity differs; existing installation is unchanged" >&2
  exit 1
fi

# Keep a verifiable receipt of the displaced entry points, not a binary copy.
# An old immutable build is retained only when a live process still maps it.
transition="$(mktemp -d "$app_lib_dir/transition.XXXXXXXX")"
receipt="$transition/PREVIOUS_SHA256SUMS"
if [[ -e "$bin_dir/grafium" || -L "$bin_dir/grafium" ]]; then
  sha256sum "$bin_dir/grafium" >"$receipt"
  old_binary="$(sed -n 's/^exec \"\?\([^\" ]*\).*$/\1/p' "$bin_dir/grafium" | head -1)"
  if [[ -z "$old_binary" || ! -x "$old_binary" ]]; then
    old_binary="$(readlink -f "$bin_dir/grafium")"
  fi
  if [[ -n "$old_binary" && -x "$old_binary" ]]; then
    sha256sum "$old_binary" >>"$receipt"
  fi
fi
[[ -e "$receipt" ]] && sha256sum --check --quiet "$receipt"

bash "$repo_root/scripts/install-desktop.sh" "$transition/desktop"

launcher="$(mktemp "$bin_dir/.grafium-launcher.XXXXXXXX")"
{
  echo '#!/bin/bash'
  printf 'exec %q "$@"\n' "$stage/grafium"
} >"$launcher"
chmod +x "$launcher"
sync -f "$stage"
mv -fT "$launcher" "$bin_dir/grafium"
# Grafium installs exactly one entry point. An older deploy also wrote a
# `grafium-bin` launcher; it is backed up above, so drop it rather than leave
# a second command that silently runs a different build.
rm -f "$bin_dir/grafium-bin"
sync -f "$bin_dir"

echo "installed: $stage ($copied native libraries)"
echo "ok: run 'grafium' (or use the desktop entry); running instances were not interrupted"

# Remove older installations: we can always rebuild. A build that a running
# Grafium still executes or maps is kept until a later deploy.
keep_builds="${GRAFIUM_KEEP_BUILDS:-1}"
if [[ ! "$keep_builds" =~ ^[1-9][0-9]*$ ]]; then
  echo "warning: GRAFIUM_KEEP_BUILDS must be a positive integer; keeping 1 build" >&2
  keep_builds=1
fi
build_in_use() {
  # A process's maps list resolved paths, including when the install path
  # itself traverses a symlink.
  local canonical
  canonical="$(readlink -f "$1")"
  grep -qsF -- "$canonical/" /proc/[0-9]*/maps
}
generation=0
removed_builds=0
while IFS= read -r -d '' build; do
  generation=$((generation + 1))
  if (( generation <= keep_builds )) || [[ "$build" == "$stage" ]] || build_in_use "$build"; then
    continue
  fi
  rm -rf -- "$build"
  removed_builds=$((removed_builds + 1))
done < <(find "$app_lib_dir" -mindepth 1 -maxdepth 1 -type d -name 'build.*' -printf '%T@ %p\0' |
         sort -z -n -r | cut -z -d ' ' -f 2-)
if (( removed_builds > 0 )); then
  echo "removed $removed_builds older build(s); keeping the newest $keep_builds"
fi
if [[ -e "$receipt" ]]; then
  mv -f "$receipt" "$app_lib_dir/PREVIOUS_SHA256SUMS"
  sync -f "$app_lib_dir/PREVIOUS_SHA256SUMS"
fi
rm -rf -- "$transition"

# The checkout's build cache goes too, once its isolated build is installed.
if [[ -d "$target_dir" ]] &&
   [[ "$(cd "$build_dir" && pwd -P)/" == "$(cd "$target_dir" && pwd -P)/"* ]]; then
  if [[ "${GRAFIUM_KEEP_BUILD_CACHE:-}" == "1" ]]; then
    if ! CARGO_TARGET_DIR="$target_dir" python3 "$repo_root/scripts/prune-build-cache.py" "$repo_root"; then
      echo "warning: build cache pruning failed; the installation itself succeeded" >&2
    fi
  elif ! bash "$repo_root/scripts/clear-build-cache.sh" "$target_dir"; then
    echo "warning: clearing the build cache failed; the installation itself succeeded" >&2
  fi
fi

# Always end by stating exactly what is now installed, so the answer to
# "which build am I testing?" is visible at deploy time instead of needing to
# be reconstructed later.
if [[ -n "$version_line" ]]; then
  echo "installed build: $version_line"
elif [[ -n "$head_sha" ]]; then
  echo "installed build: commit $head_sha (binary predates --version support)"
fi

#!/usr/bin/env bash
# Build Grafium's distributable packages: Linux bundles and/or an Android APK.
#
# Exists because both targets need environment fixes that are invisible until
# the build fails, and neither failure names its real cause.
#
# Linux/AppImage needs two:
#
#   * LD_LIBRARY_PATH must include the build directory. `llm-local` links
#     llama.cpp and GGML dynamically on purpose (see core/Cargo.toml: two
#     *static* vendored GGML copies collide at link time once `media` and
#     `llm-local` are both on). linuxdeploy resolves the binary's needed
#     libraries against the system loader path only, so it aborts with
#     "Could not find dependency: libggml-base.so.0" even though the .so is
#     sitting right next to the binary it just inspected. The .deb and .rpm
#     bundlers do not care — they copy from the build directory directly —
#     which is why AppImage can be the only target that fails.
#
#   * NO_STRIP=1, because linuxdeploy ships its own 2024-era binutils and
#     modern toolchains emit `.relr.dyn` relocation sections it cannot parse.
#     It then fails every system library it tries to strip, with
#     "unknown type [0x13] section `.relr.dyn'". Stripping is only a size
#     optimization, so skipping it costs disk and nothing else.
#
# Android needs the SDK/NDK exported, and — the subtle one — rustup's cargo
# rather than a distro-packaged /usr/bin/cargo. `rustup target add` installs
# the Android std into ~/.rustup, but a system Rust has its own sysroot under
# /usr and will never see it. The failure is a baffling "can't find crate for
# `core`" naming a target `rustup target list` swears is installed.
#
# Usage:  scripts/build-release.sh [linux|android|all]
#   Defaults to linux. Builds are serial on purpose: every target runs the
#   same `npm run build` into ui/dist, so two at once race and one reads a
#   hashed asset the other has already replaced.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CARGO_TARGET_DIR="$("$repo_root/scripts/cargo-target-dir.sh")"
export CARGO_TARGET_DIR
target_dir="$CARGO_TARGET_DIR"
target="${1:-linux}"

if [[ -z "${SOURCE_DATE_EPOCH:-}" ]]; then
  if SOURCE_DATE_EPOCH="$(git -C "$repo_root" show -s --format=%ct HEAD)"; then
    export SOURCE_DATE_EPOCH
  else
    echo "error: could not determine SOURCE_DATE_EPOCH from the Grafium revision" >&2
    exit 1
  fi
fi
if [[ ! "$SOURCE_DATE_EPOCH" =~ ^[0-9]+$ ]]; then
  echo "error: SOURCE_DATE_EPOCH must be a non-negative integer" >&2
  exit 1
fi

case "$target" in
  linux | android | all) ;;
  *)
    echo "usage: scripts/build-release.sh [linux|android|all]" >&2
    exit 2
    ;;
esac

need() {
  command -v "$1" >/dev/null 2>&1 || {
    echo "error: $1 is not installed" >&2
    exit 1
  }
}

build_linux() {
  need cargo-tauri
  export PATH="$repo_root/scripts/glslc-compat:$PATH"
  echo "==> Building Linux bundles"
  cd "$repo_root"
  # llama-cpp-sys-2 hard-links its shared libraries into this directory
  # while its build script runs, but assumes Cargo created it already.
  mkdir -p "$target_dir/release/build/deps"
  NO_STRIP=1 \
    LD_LIBRARY_PATH="$target_dir/release${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
    cargo tauri build --no-bundle
  cargo build --release -p grafium
  python3 "$repo_root/scripts/linux-private-libs.py" collect \
    "$target_dir/release/grafium" \
    "$target_dir/release/bundled-libs" \
    --library-path "$target_dir/release"
  local tauri_override="$target_dir/tauri-bundle-override.json"
  python3 "$repo_root/scripts/tauri-bundle-config.py" "$tauri_override" \
    --target-dir "$target_dir"
  NO_STRIP=1 \
    LD_LIBRARY_PATH="$target_dir/release/bundled-libs${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
    cargo tauri bundle --config "$tauri_override"
  echo "==> Linux bundles in $target_dir/release/bundle"
}

build_android() {
  # Prefer rustup's toolchain; a system cargo has no Android std.
  if [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    PATH="$HOME/.cargo/bin:$PATH"
    export PATH
  fi
  local tauri_cli="$repo_root/ui/node_modules/.bin/tauri"
  if [[ ! -x "$tauri_cli" ]]; then
    echo "error: $tauri_cli is missing; run 'npm --prefix ui ci' first" >&2
    exit 1
  fi

  : "${ANDROID_HOME:=$HOME/Android/Sdk}"
  if [[ ! -d "$ANDROID_HOME" ]]; then
    echo "error: no Android SDK at $ANDROID_HOME (set ANDROID_HOME)" >&2
    exit 1
  fi
  export ANDROID_HOME

  if [[ -z "${NDK_HOME:-}" ]]; then
    # Pick the highest installed NDK rather than pinning a version that
    # quietly stops existing after an SDK manager update.
    # `|| true` matters: with `set -e -o pipefail` a missing ndk/ directory
    # makes find exit 1, which would kill the script here and never reach the
    # diagnostic below -- the exact case that message exists to explain.
    NDK_HOME="$(find "$ANDROID_HOME/ndk" -maxdepth 1 -mindepth 1 -type d 2>/dev/null |
      sort -V | tail -1 || true)"
  fi
  if [[ -z "$NDK_HOME" || ! -d "$NDK_HOME" ]]; then
    echo "error: no Android NDK found under $ANDROID_HOME/ndk (set NDK_HOME)" >&2
    exit 1
  fi
  ANDROID_HOME="$(cd "$ANDROID_HOME" && pwd)"
  NDK_HOME="$(cd "$NDK_HOME" && pwd)"

  # Tauri 2 currently chooses the newest NDK it finds under ANDROID_HOME and
  # ignores NDK_HOME. Expose an isolated SDK view containing the requested NDK
  # only. Keep its absolute path stable: Gradle caches transformed SDK classpath
  # entries, so deleting a random temporary path after a build makes the next
  # run reference a missing android.jar.
  local isolated_android_sdk="$target_dir/android-sdk-view"
  rm -rf -- "$isolated_android_sdk"
  mkdir -p "$isolated_android_sdk"
  for entry in "$ANDROID_HOME"/* "$ANDROID_HOME"/.[!.]*; do
    [[ -e "$entry" || -L "$entry" ]] || continue
    name="$(basename "$entry")"
    [[ "$name" == "ndk" ]] && continue
    ln -s "$entry" "$isolated_android_sdk/$name"
  done
  mkdir "$isolated_android_sdk/ndk"
  ln -s "$NDK_HOME" "$isolated_android_sdk/ndk/$(basename "$NDK_HOME")"

  export ANDROID_HOME="$isolated_android_sdk"
  export ANDROID_SDK_ROOT="$isolated_android_sdk"
  export NDK_HOME
  export ANDROID_NDK_HOME="$NDK_HOME"
  export ANDROID_NDK_ROOT="$NDK_HOME"

  if [[ -z "${JAVA_HOME:-}" ]] && [[ -d /usr/lib/jvm/java-17-openjdk ]]; then
    export JAVA_HOME=/usr/lib/jvm/java-17-openjdk
  fi

  echo "==> Building Android APK (NDK: $(basename "$NDK_HOME"))"
  cd "$repo_root/ui"
  # `android init` is idempotent and gen/ is gitignored, so regenerate rather
  # than assuming a previous run left a usable project behind.
  npm exec -- tauri android init >/dev/null
  "$repo_root/scripts/prepare-android.sh"
  npm exec -- tauri android build --apk --target aarch64

  apk="$repo_root/ui/src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk"
  [[ -f "$apk" ]] || {
    echo "error: Android APK was not produced at $apk" >&2
    exit 1
  }
  python3 "$repo_root/scripts/audit-android-apk.py" \
    "$apk" \
    --output "$(dirname "$apk")/android-package-report.json" \
    --expect-package com.grafium.app \
    --expect-abi arm64-v8a
  cp \
    "$(dirname "$apk")/android-package-report.json" \
    "$(dirname "$apk")/oppo-integration.json"
}

case "$target" in
  linux) build_linux ;;
  android) build_android ;;
  all)
    build_linux
    build_android
    ;;
esac

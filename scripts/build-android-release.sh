#!/usr/bin/env bash
# Build the reproducible, unsigned Grafium Android release APK (com.grafium.app).
#
# This is the single build path for the APK published on GitHub releases and
# for F-Droid's recipe (fdroid/com.grafium.app.yml). F-Droid rebuilds it from
# the same tag and only ships our signed APK when its own build is
# byte-identical to ours once the signature is removed, so everything that can
# leak the build machine into the APK is pinned or normalized here.
#
# Pinned toolchain (override only to experiment; a mismatch is an error):
#   Rust 1.100.0 (rustup), tauri-cli 2.11.1 built from source with
#   `cargo install tauri-cli --version 2.11.1 --locked`, Android NDK
#   27.0.12077973, JDK 21 (Debian trixie's default-jdk, as on F-Droid's
#   buildserver). Gradle 8.14.3 and AGP 8.11.0 come from the tauri-cli 2.11.1
#   project template; npm dependencies from ui/package-lock.json.
#
# Environment:
#   ANDROID_HOME / ANDROID_SDK_ROOT  Android SDK (default ~/Android/Sdk)
#   NDK_HOME                         defaults to $ANDROID_HOME/ndk/27.0.12077973
#   JAVA_HOME                        a JDK 21
#   GRAFIUM_TAURI_CLI                path to the cargo-tauri 2.11.1 binary
#   GRAFIUM_ANDROID_TARGETS          Tauri targets, default "aarch64" (arm64-v8a)
#   GRAFIUM_SKIP_NPM_CI=1            reuse an existing ui/node_modules
#   GRADLE_USER_HOME                 Gradle cache (default ~/.gradle)
#   GRAFIUM_GRADLE                   Gradle launcher to use instead of the generated
#                                    wrapper (F-Droid passes its gradlew-fdroid); it
#                                    still runs the wrapper's pinned Gradle version
#
# Output: <Cargo target dir>/android-release/ (see scripts/cargo-target-dir.sh)
#         grafium-<version>-<abis>-unsigned.apk
# Sign it with scripts/sign-android-release.sh.
set -euo pipefail

readonly RUST_VERSION="1.100.0"
readonly TAURI_CLI_VERSION="2.11.1"
readonly NDK_VERSION="27.0.12077973"
readonly JDK_MAJOR="21"

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
CARGO_TARGET_DIR="$("$repo_root/scripts/cargo-target-dir.sh")"
export CARGO_TARGET_DIR
target_dir="$CARGO_TARGET_DIR"
cd "$repo_root"

die() { echo "error: $*" >&2; exit 1; }

# --- Toolchain -------------------------------------------------------------
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export NDK_HOME="${NDK_HOME:-$ANDROID_HOME/ndk/$NDK_VERSION}"
[[ -d "$ANDROID_HOME/platforms" ]] || die "Android SDK not found at $ANDROID_HOME"
ndk_revision="$(sed -n 's/^Pkg.Revision *= *//p' "$NDK_HOME/source.properties" 2>/dev/null || true)"
[[ "$ndk_revision" == "$NDK_VERSION" ]] ||
  die "NDK $NDK_VERSION required at NDK_HOME (found '${ndk_revision:-none}' at $NDK_HOME)"
ndk_real="$(cd "$NDK_HOME" && pwd -P)"
# tauri-cli always replaces NDK_HOME with the newest NDK under
# $ANDROID_HOME/ndk, so give it an SDK view in which the pinned NDK is the only
# one. Everything else links back to the real SDK.
sdk_view="$target_dir/android-sdk-view"
rm -rf "$sdk_view"
mkdir -p "$sdk_view/ndk"
for entry in "$ANDROID_HOME"/*; do
  [[ "$(basename "$entry")" == ndk ]] || ln -s "$(realpath "$entry")" "$sdk_view/$(basename "$entry")"
done
ln -s "$ndk_real" "$sdk_view/ndk/$NDK_VERSION"
export ANDROID_HOME="$sdk_view" ANDROID_SDK_ROOT="$sdk_view" NDK_HOME="$sdk_view/ndk/$NDK_VERSION"

if [[ -z "${JAVA_HOME:-}" ]]; then
  for candidate in /usr/lib/jvm/java-21-openjdk /usr/lib/jvm/java-21-openjdk-amd64 /usr/lib/jvm/temurin-21-jdk-amd64; do
    [[ -x "$candidate/bin/java" ]] && { export JAVA_HOME="$candidate"; break; }
  done
fi
[[ -x "${JAVA_HOME:-}/bin/java" ]] || die "set JAVA_HOME to a JDK $JDK_MAJOR"
java_major="$("$JAVA_HOME/bin/java" -XshowSettings:properties -version 2>&1 |
  sed -n 's/^ *java.specification.version = //p')"
[[ "$java_major" == "$JDK_MAJOR" ]] || die "JDK $JDK_MAJOR required, JAVA_HOME is JDK $java_major"
export PATH="$JAVA_HOME/bin:$PATH"

# rustup's proxies must win over any distribution cargo/rustc earlier on PATH.
export CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export RUSTUP_TOOLCHAIN="$RUST_VERSION"
export PATH="$CARGO_HOME/bin:$PATH"
cargo_home_real="$(cd "$CARGO_HOME" && pwd -P)"
command -v rustup >/dev/null || die "rustup is required to select Rust $RUST_VERSION"
rustup toolchain list | grep -q "^$RUST_VERSION-" ||
  rustup toolchain install "$RUST_VERSION" --profile minimal
rustc_version="$(rustc --version)"
[[ "$rustc_version" == "rustc $RUST_VERSION "* ]] || die "expected Rust $RUST_VERSION, got $rustc_version"

read -r -a tauri_targets <<<"${GRAFIUM_ANDROID_TARGETS:-aarch64}"
rust_triples=()
abis=()
for target in "${tauri_targets[@]}"; do
  case "$target" in
    aarch64) rust_triples+=(aarch64-linux-android); abis+=(arm64-v8a) ;;
    armv7) rust_triples+=(armv7-linux-androideabi); abis+=(armeabi-v7a) ;;
    x86_64) rust_triples+=(x86_64-linux-android); abis+=(x86_64) ;;
    i686) rust_triples+=(i686-linux-android); abis+=(x86) ;;
    *) die "unknown Android target '$target'" ;;
  esac
done
rustup target add --toolchain "$RUST_VERSION" "${rust_triples[@]}"

tauri_cli="${GRAFIUM_TAURI_CLI:-$(command -v cargo-tauri || true)}"
[[ -x "$tauri_cli" ]] ||
  die "cargo-tauri $TAURI_CLI_VERSION not found; run: cargo install tauri-cli --version $TAURI_CLI_VERSION --locked"
[[ "$("$tauri_cli" --version)" == "tauri-cli $TAURI_CLI_VERSION" ]] ||
  die "tauri-cli $TAURI_CLI_VERSION required, $tauri_cli is $("$tauri_cli" --version)"
# Gradle's Rust task calls back into the same CLI through `cargo tauri`.
tauri_cli_dir="$(mktemp -d)"
trap 'rm -rf "$tauri_cli_dir"' EXIT
ln -s "$tauri_cli" "$tauri_cli_dir/cargo-tauri"
export PATH="$tauri_cli_dir:$PATH"

# --- Determinism -----------------------------------------------------------
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct)}"
export TZ=UTC LC_ALL=C.UTF-8 LANG=C.UTF-8
umask 022
export CARGO_INCREMENTAL=0
export CARGO_PROFILE_RELEASE_STRIP=symbols
export CARGO_PROFILE_RELEASE_DEBUG=0
# RUSTFLAGS replaces the per-target flags tauri-cli sets, so repeat its
# -landroid/-llog/-lOpenSLES link arguments. Paths are remapped so neither the
# checkout location, build directory nor CARGO_HOME ends up in panic messages or symbols.
rustflags=(
  -Clink-arg=-landroid -Clink-arg=-llog -Clink-arg=-lOpenSLES
  "--remap-path-prefix=$repo_root=/grafium"
  "--remap-path-prefix=$cargo_home_real=/cargo"
  "--remap-path-prefix=$target_dir=/grafium/target"
  "--remap-path-prefix=$NDK_HOME=/ndk"
  "--remap-path-prefix=$ndk_real=/ndk"
  -Clink-arg=-Wl,--build-id=none
  -Clink-arg=-Wl,-z,max-page-size=16384
)
export RUSTFLAGS="${rustflags[*]}"
prefix_maps="-ffile-prefix-map=$repo_root=/grafium -ffile-prefix-map=$cargo_home_real=/cargo -ffile-prefix-map=$target_dir=/grafium/target -ffile-prefix-map=$NDK_HOME=/ndk -ffile-prefix-map=$ndk_real=/ndk"
export CFLAGS="${CFLAGS:+$CFLAGS }$prefix_maps"
export CXXFLAGS="${CXXFLAGS:+$CXXFLAGS }$prefix_maps"
export GRADLE_OPTS="${GRADLE_OPTS:+$GRADLE_OPTS }-Dorg.gradle.daemon=false"

# The build stamp records whether tracked files differ from the commit; a
# reproducible release must be built from an unmodified tag.
# Same pathspec as ui/src-tauri/build.rs: F-Droid's scanner deletes the
# deprecated android/ companion's Gradle wrapper, which is not a build input.
if [[ -n "$(git status --porcelain --untracked-files=no -- ':(top,exclude)android')" &&
  "${GRAFIUM_ALLOW_DIRTY:-0}" != 1 ]]; then
  die "tracked files are modified; commit first (or GRAFIUM_ALLOW_DIRTY=1 for a non-release build)"
fi

# --- Build -----------------------------------------------------------------
cd "$repo_root/ui"
if [[ "${GRAFIUM_SKIP_NPM_CI:-0}" != 1 ]]; then
  npm ci --no-audit --no-fund
fi

# The generated project is a build output; regenerate it from the pinned
# tauri-cli template every time so stale files cannot leak in.
rm -rf "$repo_root/ui/src-tauri/gen/android"
cargo tauri android init --ci --skip-targets-install
"$repo_root/scripts/prepare-android.sh"
if [[ -n "${GRAFIUM_GRADLE:-}" ]]; then
  gradle_bin="$(command -v "$GRAFIUM_GRADLE")" || die "GRAFIUM_GRADLE not found: $GRAFIUM_GRADLE"
  # A wrapper, not a symlink: tauri-cli rewrites gradlew's line endings in
  # place, which would otherwise write through to the system launcher.
  gradlew="$repo_root/ui/src-tauri/gen/android/gradlew"
  rm -f "$gradlew"
  printf '#!/bin/sh\nexec %q "$@"\n' "$gradle_bin" >"$gradlew"
  chmod 0755 "$gradlew"
fi
cargo tauri android build --ci --apk --target "${tauri_targets[@]}"

version="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' \
  "$repo_root/ui/src-tauri/tauri.conf.json")"
apk="$repo_root/ui/src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk"
[[ -f "$apk" ]] || die "Gradle did not produce $apk"
out_dir="$target_dir/android-release"
abi_label="$(IFS=-; echo "${abis[*]}")"
out="$out_dir/grafium-$version-$abi_label-unsigned.apk"
install -D -m 0644 "$apk" "$out"
echo "unsigned APK: $out"
sha256sum "$out"

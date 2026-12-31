#!/usr/bin/env bash
# Qualify the actual RPM through DNF on clean, supported Fedora installations.
set -euo pipefail

if [[ $# != 3 ]]; then
  echo "usage: bash scripts/smoke-linux-rpm.sh PACKAGE VERSION ARCH" >&2
  exit 2
fi

package="$(realpath "$1")"
version="$2"
arch="$3"
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
target_dir="${CARGO_TARGET_DIR:-}"
if [[ -z "$target_dir" && "$package" == */release/bundle/rpm/* ]]; then
  target_dir="${package%/release/bundle/rpm/*}"
fi
if [[ -z "$target_dir" ]]; then
  target_dir="$("$repo_root/scripts/cargo-target-dir.sh" "$repo_root")"
fi
test -s "$package"
test -d "$target_dir/release/bundled-libs"
test "$(rpm -qp --queryformat '%{NAME}' "$package")" = grafium
test "$(rpm -qp --queryformat '%{VERSION}' "$package")" = "$version"
test "$(rpm -qp --queryformat '%{ARCH}' "$package")" = "$arch"
rpm -qlp "$package"
rpm -qp --requires "$package"

for fedora in 44 45; do
  docker run --rm \
    --volume "$package:/tmp/grafium.rpm:ro" \
    --volume "$repo_root/scripts/linux-private-libs.py:/tmp/linux-private-libs.py:ro" \
    --volume "$target_dir/release/bundled-libs:/expected-libs:ro" \
    --env "EXPECTED_VERSION=$version" \
    --env "EXPECTED_ARCH=$arch" \
    "fedora:$fedora" bash -euo pipefail -c '
      dnf -y install /tmp/grafium.rpm python3 binutils diffutils
      test "$(rpm -q --queryformat "%{VERSION}" grafium)" = "$EXPECTED_VERSION"
      test "$(rpm -q --queryformat "%{ARCH}" grafium)" = "$EXPECTED_ARCH"
      test -x /usr/bin/grafium
      test -f /usr/share/applications/Grafium.desktop
      test -f /usr/lib/Grafium/libllama.so.0
      test -x /usr/lib/Grafium/grafium-speech-worker
      test -f /usr/lib/Grafium/libggml-vulkan.so.0
      for library in /expected-libs/*.so*; do
        cmp "$library" "/usr/lib/Grafium/${library##*/}"
      done
      env -u LD_LIBRARY_PATH python3 /tmp/linux-private-libs.py validate \
        /usr/bin/grafium /usr/lib/Grafium
      env -u LD_LIBRARY_PATH /usr/bin/grafium --version | tee /tmp/version
      grep -F "Grafium $EXPECTED_VERSION (commit " /tmp/version
    '
done

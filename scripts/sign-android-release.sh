#!/usr/bin/env bash
# Sign an unsigned Grafium release APK with the release key.
#
#   scripts/sign-android-release.sh <unsigned.apk> [signed.apk]
#
# Key material is never read from the repository. Configure it with:
#   GRAFIUM_KEYSTORE       PKCS#12 keystore (default
#                          /mnt/development/keys/grafium/grafium-release.p12)
#   GRAFIUM_KEYSTORE_PASS  file holding the keystore password (default: the
#                          keystore path with .password instead of .p12)
#   GRAFIUM_KEY_ALIAS      key alias (default grafium)
#
# Uses only zipalign and apksigner, so the signed APK is the unsigned one plus
# an APK Signature Scheme v2/v3 block, which is what F-Droid compares against.
set -euo pipefail

die() { echo "error: $*" >&2; exit 1; }
[[ $# -ge 1 && $# -le 2 ]] || die "usage: $0 <unsigned.apk> [signed.apk]"
unsigned="$1"
[[ -f "$unsigned" ]] || die "no such APK: $unsigned"
signed="${2:-${unsigned%-unsigned.apk}.apk}"
[[ "$signed" != "$unsigned" ]] || signed="${unsigned%.apk}-signed.apk"

keystore="${GRAFIUM_KEYSTORE:-/mnt/development/keys/grafium/grafium-release.p12}"
password_file="${GRAFIUM_KEYSTORE_PASS:-${keystore%.p12}.password}"
alias="${GRAFIUM_KEY_ALIAS:-grafium}"
[[ -f "$keystore" ]] || die "keystore not found: $keystore"
[[ -f "$password_file" ]] || die "password file not found: $password_file"

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
case "$(realpath "$keystore")" in
  "$repo_root"/*) die "refusing to use a keystore inside the repository" ;;
esac

android_home="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
build_tools="${GRAFIUM_BUILD_TOOLS:-$(ls -d "$android_home"/build-tools/* | sort -V | tail -1)}"
[[ -x "$build_tools/apksigner" ]] || die "apksigner not found in $build_tools"

aligned="$(mktemp --suffix=.apk)"
trap 'rm -f "$aligned"' EXIT
# AGP already emits a 16 KiB-aligned APK. Re-aligning it, here or in apksigner,
# would change the bytes F-Droid compares against its own build, so only align
# when needed and have apksigner preserve the alignment.
if "$build_tools/zipalign" -c -P 16 4 "$unsigned" >/dev/null; then
  cp "$unsigned" "$aligned"
else
  "$build_tools/zipalign" -P 16 -f 4 "$unsigned" "$aligned"
fi
"$build_tools/apksigner" sign \
  --ks "$keystore" --ks-type PKCS12 --ks-key-alias "$alias" \
  --ks-pass "file:$password_file" \
  --v1-signing-enabled false --v2-signing-enabled true --v3-signing-enabled true \
  --v4-signing-enabled false --alignment-preserved true \
  --out "$signed" "$aligned"
"$build_tools/apksigner" verify --verbose --print-certs "$signed"
echo "signed APK: $signed"
sha256sum "$signed"

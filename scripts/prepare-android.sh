#!/usr/bin/env bash
# Apply Grafium's tracked Android customizations to Tauri's generated project.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
android_root="$repo_root/ui/src-tauri/gen/android/app/src/main"
manifest="$android_root/AndroidManifest.xml"
tracked="$repo_root/ui/src-tauri/android"

# Desktop-only checkouts do not have a generated Android project.
[[ -f "$manifest" ]] || exit 0

for source in "$tracked"/*.kt; do
  install -D -m 0644 "$source" "$android_root/java/com/grafium/app/$(basename "$source")"
done
# Retired JNI wrapper: canonical-CFI uploads now prepare the native narration queue.
rm -f "$android_root/java/com/grafium/app/ReaderEpubNative.kt"
while IFS= read -r -d '' source; do
  install -D -m 0644 "$source" "$android_root/res/${source#"$tracked/res/"}"
done < <(find "$tracked/res" -type f -print0)
while IFS= read -r -d '' source; do
  install -D -m 0644 "$source" "$android_root/assets/${source#"$tracked/assets/"}"
done < <(find "$tracked/assets" -type f -print0)
for source in "$tracked"/tests/*.kt; do
  install -D -m 0644 "$source" "$android_root/../test/java/com/grafium/app/$(basename "$source")"
done
# Offline handwriting model (built by prepare-handwriting-model.sh, not tracked).
# HandwritingModel.kt unpacks it to app storage on first launch.
model_src="$repo_root/ui/src-tauri/resources/handwriting-model"
rm -rf "$android_root/assets/handwriting-model"
if [[ -f "$model_src/model.json" ]]; then
  mkdir -p "$android_root/assets/handwriting-model"
  cp "$model_src"/*.json "$model_src"/*.safetensors "$model_src"/NOTICE.txt "$android_root/assets/handwriting-model/"
fi
install -D -m 0644 "$repo_root/ui/tests/fixtures/private-reader-position.json" \
  "$android_root/../test/resources/private-reader-position.json"
install -m 0644 "$tracked/AndroidManifest.xml" "$manifest"
install -m 0644 "$tracked/reader-rules.pro" "$repo_root/ui/src-tauri/gen/android/app/reader-rules.pro"

# sherpa-onnx is an in-process offline runtime, not Android's system/cloud TTS.
# Gradle resolves the upstream release AAR from JitPack (a plain repackaging of
# the GitHub release asset), so no prebuilt binary lives in the tree; Gradle
# dependency verification pins its SHA-256. Voice models remain separate
# explicit user imports/downloads.
rm -f "$repo_root/ui/src-tauri/gen/android/app/libs/sherpa-onnx-1.13.8.aar"
install -d "$repo_root/ui/src-tauri/gen/android/gradle"
cat >"$repo_root/ui/src-tauri/gen/android/gradle/verification-metadata.xml" <<'XML'
<?xml version="1.0" encoding="UTF-8"?>
<verification-metadata xmlns="https://schema.gradle.org/dependency-verification"
                       xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
                       xsi:schemaLocation="https://schema.gradle.org/dependency-verification https://schema.gradle.org/dependency-verification/dependency-verification-1.3.xsd">
   <configuration>
      <verify-metadata>false</verify-metadata>
      <verify-signatures>false</verify-signatures>
      <trusted-artifacts>
         <!-- Google Maven and Maven Central only; the JitPack artifact below is pinned. -->
         <trust group="^(?!com[.]github[.]k2-fsa[.]sherpa-onnx$).*$" regex="true"/>
      </trusted-artifacts>
   </configuration>
   <components>
      <component group="com.github.k2-fsa.sherpa-onnx" name="sherpa-onnx" version="v1.13.8">
         <artifact name="sherpa-onnx-v1.13.8.aar">
            <sha256 value="633c24321e06b1fe79feafa03ea16cbc0f8a286641e2da3559bac91bdb13bd96" origin="k2-fsa/sherpa-onnx v1.13.8 GitHub release"/>
         </artifact>
      </component>
   </components>
</verification-metadata>
XML

# Keep dependency versions tracked, idempotently injected into either generated DSL.
python3 - "$repo_root/ui/src-tauri/gen/android/app" <<'PY'
import pathlib
import sys
root = pathlib.Path(sys.argv[1])
gradle = root / "build.gradle.kts"
if not gradle.exists():
    gradle = root / "build.gradle"
if not gradle.exists():
    raise SystemExit("error: generated Android app Gradle build is missing")
start = "// BEGIN GRAFIUM PRIVATE READER"
end = "// END GRAFIUM PRIVATE READER"
text = gradle.read_text()
if start in text:
    before, rest = text.split(start, 1)
    _, after = rest.split(end, 1)
    text = before.rstrip() + after
text = text.rstrip() + """

// BEGIN GRAFIUM PRIVATE READER
repositories {
    maven("https://jitpack.io") {
        content { includeModule("com.github.k2-fsa.sherpa-onnx", "sherpa-onnx") }
    }
}
android {
    // Stored uncompressed so the 600 MB model unpacks as a straight copy.
    androidResources { noCompress += listOf("safetensors") }
}
dependencies {
    implementation("androidx.media3:media3-exoplayer:1.5.1")
    implementation("androidx.media3:media3-session:1.5.1")
    implementation("androidx.webkit:webkit:1.12.1")
    implementation("com.github.k2-fsa.sherpa-onnx:sherpa-onnx:v1.13.8@aar")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.14.1")
}
// END GRAFIUM PRIVATE READER
"""
gradle.write_text(text)
PY

grep -q 'android.permission.MANAGE_EXTERNAL_STORAGE' "$manifest" ||
  { echo "error: Android manifest is missing persistent storage access" >&2; exit 1; }

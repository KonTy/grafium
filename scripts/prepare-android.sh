#!/usr/bin/env bash
# Apply Grafium's tracked Android customizations to Tauri's generated project.
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
android_root="$repo_root/ui/src-tauri/gen/android/app/src/main"
manifest="$android_root/AndroidManifest.xml"
tracked="$repo_root/ui/src-tauri/android"

# Desktop-only checkouts do not have a generated Android project.
[[ -f "$manifest" ]] || exit 0
rm -f "$android_root/assets/build-receipt.json"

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

license_dir="$android_root/assets/licenses"
rm -rf "$license_dir"
mkdir -p "$license_dir"
python3 - "$repo_root" "$license_dir" <<'PY'
import hashlib
import json
import os
from pathlib import Path
import sys

repo = Path(sys.argv[1])
root = Path(sys.argv[2])
sources = [
    (
        "assets/licenses/Grafium-AGPL-3.0.txt",
        "AGPL-3.0-only",
        "LICENSE",
    ),
    (
        "assets/licenses/reader-runtime-notices.txt",
        "multiple; see per-component notices",
        "ui/src-tauri/android/assets/reader-runtime-notices.txt",
    ),
]
if os.environ.get("GRAFIUM_ANDROID_SKIP_FRONTEND_LICENSES") != "1":
    sources.extend([
        (
            "assets/licenses/frontend/NOTICE.txt",
            "multiple; see per-component inventory",
            "ui/public/book-reader/NOTICE.txt",
        ),
        (
            "assets/licenses/frontend/Foliate-LICENSE.txt",
            "MIT",
            "ui/vendor/foliate-js/LICENSE",
        ),
        (
            "assets/licenses/frontend/PDFjs-LICENSE.txt",
            "Apache-2.0",
            "ui/node_modules/pdfjs-dist/LICENSE",
        ),
        (
            "assets/licenses/frontend/DOMPurify-LICENSE.txt",
            "Apache-2.0 OR MPL-2.0",
            "ui/node_modules/dompurify/LICENSE",
        ),
        (
            "assets/licenses/frontend/zipjs-LICENSE.txt",
            "BSD-3-Clause",
            "ui/node_modules/@zip.js/zip.js/LICENSE",
        ),
        (
            "assets/licenses/frontend/fflate-LICENSE.txt",
            "MIT",
            "ui/node_modules/fflate/LICENSE",
        ),
        (
            "assets/licenses/frontend/noble-hashes-LICENSE.txt",
            "MIT",
            "ui/node_modules/@noble/hashes/LICENSE",
        ),
        (
            "assets/licenses/frontend/cmaps-LICENSE.txt",
            "upstream PDF.js CMap notice",
            "ui/node_modules/pdfjs-dist/cmaps/LICENSE",
        ),
        (
            "assets/licenses/frontend/standard_fonts-LICENSE_FOXIT.txt",
            "upstream PDF.js font notice",
            "ui/node_modules/pdfjs-dist/standard_fonts/LICENSE_FOXIT",
        ),
        (
            "assets/licenses/frontend/standard_fonts-LICENSE_LIBERATION.txt",
            "upstream PDF.js font notice",
            "ui/node_modules/pdfjs-dist/standard_fonts/LICENSE_LIBERATION",
        ),
        (
            "assets/licenses/frontend/wasm-LICENSE_JBIG2.txt",
            "upstream PDF.js WASM notice",
            "ui/node_modules/pdfjs-dist/wasm/LICENSE_JBIG2",
        ),
        (
            "assets/licenses/frontend/wasm-LICENSE_OPENJPEG.txt",
            "upstream PDF.js WASM notice",
            "ui/node_modules/pdfjs-dist/wasm/LICENSE_OPENJPEG",
        ),
        (
            "assets/licenses/frontend/wasm-LICENSE_PDFJS_JBIG2.txt",
            "upstream PDF.js WASM notice",
            "ui/node_modules/pdfjs-dist/wasm/LICENSE_PDFJS_JBIG2",
        ),
        (
            "assets/licenses/frontend/wasm-LICENSE_PDFJS_OPENJPEG.txt",
            "upstream PDF.js WASM notice",
            "ui/node_modules/pdfjs-dist/wasm/LICENSE_PDFJS_OPENJPEG",
        ),
        (
            "assets/licenses/frontend/wasm-LICENSE_PDFJS_QCMS.txt",
            "upstream PDF.js WASM notice",
            "ui/node_modules/pdfjs-dist/wasm/LICENSE_PDFJS_QCMS",
        ),
        (
            "assets/licenses/frontend/wasm-LICENSE_QCMS.txt",
            "upstream PDF.js WASM notice",
            "ui/node_modules/pdfjs-dist/wasm/LICENSE_QCMS",
        ),
    ])
files = []
for path, license_id, source in sources:
    local = repo / source
    if not local.is_file():
        raise SystemExit(f"missing Android distribution license source: {local}")
    content = local.read_bytes()
    destination = root / path.removeprefix("assets/licenses/")
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(content)
    files.append({
        "path": path,
        "license": license_id,
        "source": source,
        "bytes": len(content),
        "sha256": hashlib.sha256(content).hexdigest(),
    })
manifest = {
    "schemaVersion": 1,
    "application": {
        "name": "Grafium",
        "source": "https://github.com/KonTy/grafium",
        "license": "AGPL-3.0-only",
    },
    "files": files,
}
(root / "manifest.json").write_text(
    json.dumps(manifest, indent=2, sort_keys=True) + "\n",
    encoding="utf-8",
)
PY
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
         <!-- Google Maven and Maven Central; prebuilt native runtimes below are pinned. -->
         <trust group="^(?!(com[.]github[.]k2-fsa[.]sherpa-onnx|org[.]jellyfin[.]media3)$).*$" regex="true"/>
      </trusted-artifacts>
   </configuration>
   <components>
      <component group="com.github.k2-fsa.sherpa-onnx" name="sherpa-onnx" version="v1.13.8">
         <artifact name="sherpa-onnx-v1.13.8.aar">
            <sha256 value="633c24321e06b1fe79feafa03ea16cbc0f8a286641e2da3559bac91bdb13bd96" origin="k2-fsa/sherpa-onnx v1.13.8 GitHub release"/>
         </artifact>
      </component>
      <component group="org.jellyfin.media3" name="media3-ffmpeg-decoder" version="1.5.0+1">
         <artifact name="media3-ffmpeg-decoder-1.5.0+1.aar">
            <sha256 value="6b58e4576492be77fc8f9540db0a38793df45319d0659039904f161f7780a328" origin="Maven Central"/>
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
    implementation("androidx.media3:media3-ui:1.5.1")
    implementation("org.jellyfin.media3:media3-ffmpeg-decoder:1.5.0+1")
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

#!/usr/bin/env bash
# Fetch the bundled handwriting model and lay it out as a model folder.
#
# The model is too big for git, so it is downloaded from a pinned Hugging Face
# revision, every file is checked against a SHA-256 below, and the weights are
# stored as f16 (half the size; the engine widens them again while loading).
# To bundle a different model, change the pins here, or point
# GRAFIUM_HANDWRITING_MODEL_DIR at a ready folder (model.json + files).
#
# Output: ui/src-tauri/resources/handwriting-model/ (git-ignored).
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${GRAFIUM_HANDWRITING_OUT:-$repo_root/ui/src-tauri/resources/handwriting-model}"
revision="eaacaf452b06415df8f10bb6fad3a4c11e609406"
base="https://huggingface.co/microsoft/trocr-base-handwritten/resolve/$revision"
config_sha="4c779f24e063c437c3dafd5b2e6c9f59f2fa2bd1dbb4ae6a30153bbbbf19e647"
vocab_sha="06b4d46c8e752d410213d9548eb27a54db70fda0319b6271fb8d59dead5e1cab"
weights_sha="25a40cddc7e6120140a3d5b9e3dd3878a92ada7b4f312953ab22edc19c2a5acc"

if [[ -n "${GRAFIUM_HANDWRITING_MODEL_DIR:-}" ]]; then
  rm -rf "$out"; mkdir -p "$(dirname "$out")"
  cp -r "$GRAFIUM_HANDWRITING_MODEL_DIR" "$out"
  echo "handwriting model copied from $GRAFIUM_HANDWRITING_MODEL_DIR"
  exit 0
fi

if [[ -f "$out/model.json" && -f "$out/.complete" ]]; then
  echo "handwriting model already prepared: $out"
  exit 0
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

fetch() { # name sha
  curl -fsSL --retry 3 -o "$work/$1" "$base/$1"
  echo "$2  $work/$1" | sha256sum --check --quiet
}
fetch config.json "$config_sha"
fetch vocab.json "$vocab_sha"
fetch model.safetensors "$weights_sha"

(cd "$repo_root" && cargo run --release -q -p grafium-handwriting --example to_f16 -- \
  "$work/model.safetensors" "$work/model16.safetensors")

rm -rf "$out"; mkdir -p "$out"
cp "$work/config.json" "$work/vocab.json" "$out/"
mv "$work/model16.safetensors" "$out/model.safetensors"
cat >"$out/model.json" <<JSON
{"id":"trocr-base-handwritten","name":"TrOCR base (handwritten)","engine":"trocr-candle-v1","license":"MIT","languages":["en"],"settings":{"max_tokens":96}}
JSON
cp "$repo_root/crates/handwriting/MODEL_NOTICE.txt" "$out/NOTICE.txt"
touch "$out/.complete"
echo "handwriting model ready: $out ($(du -sh "$out" | cut -f1))"

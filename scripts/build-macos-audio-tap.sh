#!/usr/bin/env bash
# Usage: ./scripts/build-macos-audio-tap.sh [output-path]
# Compiles the macOS 14.2+ CoreAudio Process Tap + AVAudioEngine audio helper.
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "Error: build-macos-audio-tap.sh must be run on macOS." >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC="$ROOT_DIR/crates/khairn-audio/macos/khairn_audio_tap.swift"
OUT="${1:-$ROOT_DIR/target/khairn-audio-tap}"

mkdir -p "$(dirname "$OUT")"

/usr/bin/swiftc -O \
  -framework CoreAudio \
  -framework AVFoundation \
  -framework AudioToolbox \
  -framework EventKit \
  -framework Foundation \
  "$SRC" \
  -o "$OUT"

echo "Built macOS audio tap helper: $OUT"

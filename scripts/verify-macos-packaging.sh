#!/usr/bin/env bash
# Usage: ./scripts/verify-macos-packaging.sh
# Validates macOS Info.plist permissions, Entitlements.plist, Swift tap source, and icon.icns.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

fail=0

PLIST="packaging/macos/Info.plist"
TAURI_PLIST="apps/desktop/src-tauri/Info.plist"
ENTITLEMENTS="packaging/macos/Entitlements.plist"
ICNS="apps/desktop/src-tauri/icons/icon.icns"
SWIFT_TAP="crates/khairn-audio/macos/khairn_audio_tap.swift"
DMG_BG_SCRIPT="scripts/generate-macos-dmg-bg.py"

for req in "$PLIST" "$TAURI_PLIST" "$ENTITLEMENTS" "$ICNS" "$SWIFT_TAP" "$DMG_BG_SCRIPT"; do
  if [[ ! -f "$req" ]]; then
    echo "FAIL: missing macOS packaging file $req"
    fail=1
  fi
done

if python3 - "$PLIST" "$TAURI_PLIST" "$ENTITLEMENTS" <<'PY'
import plistlib, sys

with open(sys.argv[1], "rb") as f:
    p = plistlib.load(f)
assert p.get("CFBundleIdentifier") == "dev.khairn.App", "bad CFBundleIdentifier"
assert p.get("LSMinimumSystemVersion") == "14.2", "bad LSMinimumSystemVersion"
assert p.get("NSMicrophoneUsageDescription"), "missing NSMicrophoneUsageDescription"
assert p.get("NSAudioCaptureUsageDescription"), "missing NSAudioCaptureUsageDescription"

with open(sys.argv[2], "rb") as f:
    tp = plistlib.load(f)
assert tp.get("LSMinimumSystemVersion") == "14.2", "bad tauri Info.plist LSMinimumSystemVersion"
assert tp.get("NSMicrophoneUsageDescription"), "missing tauri NSMicrophoneUsageDescription"
assert tp.get("NSAudioCaptureUsageDescription"), "missing tauri NSAudioCaptureUsageDescription"

with open(sys.argv[3], "rb") as f:
    ent = plistlib.load(f)
assert ent.get("com.apple.security.device.audio-input") is True, "missing audio-input entitlement"
PY
then
  echo "PASS: macOS Info.plist and Entitlements.plist valid"
else
  echo "FAIL: macOS plist validation failed"
  fail=1
fi

if [[ -f "$ICNS" ]]; then
  echo "PASS: macOS icon.icns present"
fi

if [[ -f "$SWIFT_TAP" ]]; then
  echo "PASS: CoreAudio Process Tap sidecar source present"
fi

if [[ -f "$DMG_BG_SCRIPT" ]]; then
  if python3 -m py_compile "$DMG_BG_SCRIPT"; then
    echo "PASS: DMG installer background generator valid"
  else
    echo "FAIL: DMG installer background generator syntax error"
    fail=1
  fi
fi

exit "$fail"

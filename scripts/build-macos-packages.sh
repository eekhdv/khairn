#!/usr/bin/env bash
# Usage: ./scripts/build-macos-packages.sh [version]
# Builds Khairn.app, .app.tar.gz, .dmg, and khairn-cli tarball on macOS 14.2+ (arm64).
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "Error: build-macos-packages.sh must be run on macOS." >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${1:-0.1.0}"
VERSION="${VERSION#v}"
OUT_DIR="$ROOT_DIR/dist/release"
STAGE_DIR="$ROOT_DIR/target/macos-package-stage"
APP_DIR="$STAGE_DIR/Khairn.app"
DMG_STAGE="$STAGE_DIR/dmg"

"$ROOT_DIR/scripts/verify-macos-packaging.sh"

rm -rf "$STAGE_DIR"
mkdir -p "$OUT_DIR" "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources" "$DMG_STAGE"

# 1. Build frontend bundle
cd "$ROOT_DIR/apps/desktop"
if [[ ! -d node_modules ]]; then
  pnpm install --frozen-lockfile
fi
pnpm build

# 2. Build macOS CoreAudio Process Tap sidecar and release Rust binaries
cd "$ROOT_DIR"
"$ROOT_DIR/scripts/build-macos-audio-tap.sh" "$ROOT_DIR/target/khairn-audio-tap"
cargo build --release --offline -p khairn-desktop --features custom-protocol || \
  cargo build --release -p khairn-desktop --features custom-protocol
cargo build --release --offline -p khairn-cli || \
  cargo build --release -p khairn-cli

# 3. Assemble Khairn.app bundle
cp "$ROOT_DIR/packaging/macos/Info.plist" "$APP_DIR/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$APP_DIR/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $VERSION" "$APP_DIR/Contents/Info.plist"
cp "$ROOT_DIR/apps/desktop/src-tauri/icons/icon.icns" "$APP_DIR/Contents/Resources/icon.icns"
cp "$ROOT_DIR/target/release/khairn-desktop" "$APP_DIR/Contents/MacOS/khairn-desktop"
cp "$ROOT_DIR/target/khairn-audio-tap" "$APP_DIR/Contents/MacOS/khairn-audio-tap"
chmod +x "$APP_DIR/Contents/MacOS/khairn-desktop" "$APP_DIR/Contents/MacOS/khairn-audio-tap"

# 4. Ad-hoc sign bundle with audio input entitlement
/usr/bin/codesign --force --deep --sign - \
  --entitlements "$ROOT_DIR/packaging/macos/Entitlements.plist" \
  "$APP_DIR"
/usr/bin/codesign --verify --deep --strict "$APP_DIR"

# 5. Archive Khairn.app and khairn CLI tarballs
tar -C "$STAGE_DIR" -czf "$OUT_DIR/Khairn_${VERSION}_macos_arm64.app.tar.gz" "Khairn.app"
tar -C "$ROOT_DIR/target/release" -czf "$OUT_DIR/khairn-cli_${VERSION}_macos_arm64.tar.gz" "khairn"

# 6. Build DMG installer
cp -R "$APP_DIR" "$DMG_STAGE/Khairn.app"
ln -s /Applications "$DMG_STAGE/Applications"
DMG_PATH="$OUT_DIR/Khairn_${VERSION}_macos_arm64.dmg"
rm -f "$DMG_PATH"
/usr/bin/hdiutil create -volname "Khairn" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_PATH"

echo "Built macOS artifacts in $OUT_DIR:"
ls -lh "$OUT_DIR"/Khairn_"${VERSION}"_macos_arm64.* "$OUT_DIR"/khairn-cli_"${VERSION}"_macos_arm64.tar.gz

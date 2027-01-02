#!/usr/bin/env bash
# Usage: ./scripts/build-macos-packages.sh [version]
# Builds Khairn.app, .app.tar.gz, styled .dmg, and khairn-cli tarball on macOS 14.2+ (arm64).
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "Error: build-macos-packages.sh must be run on macOS." >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="${1:-0.7.0}"
VERSION="${VERSION#v}"
OUT_DIR="$ROOT_DIR/dist/release"
STAGE_DIR="$ROOT_DIR/target/macos-package-stage"
APP_DIR="$STAGE_DIR/Khairn.app"
DMG_STAGE="$STAGE_DIR/dmg"
DMG_RW="$STAGE_DIR/Khairn_rw.dmg"

"$ROOT_DIR/scripts/verify-macos-packaging.sh"

rm -rf "$STAGE_DIR"
mkdir -p "$OUT_DIR" "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources" "$DMG_STAGE/.background"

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

# 6. Build Chrome-inspired styled DMG installer
python3 "$ROOT_DIR/scripts/generate-macos-dmg-bg.py" "$DMG_STAGE/.background/installer-bg.png"
cp -R "$APP_DIR" "$DMG_STAGE/Khairn.app"
ln -s /Applications "$DMG_STAGE/Applications"

DMG_PATH="$OUT_DIR/Khairn_${VERSION}_macos_arm64.dmg"
rm -f "$DMG_PATH" "$DMG_RW"

# Detach any stale Khairn DMG mounts so Khairn_rw.dmg always mounts at /Volumes/Khairn.
shopt -s nullglob
for existing_vol in /Volumes/Khairn /Volumes/Khairn\ [0-9]*; do
  if [[ -d "$existing_vol" ]]; then
    /usr/bin/hdiutil detach "$existing_vol" -quiet \
      || /usr/bin/hdiutil detach "$existing_vol" -force -quiet \
      || true
  fi
done
shopt -u nullglob

/usr/bin/hdiutil create -volname "Khairn" -srcfolder "$DMG_STAGE" -ov -format UDRW "$DMG_RW"

ATTACH_OUT="$(/usr/bin/hdiutil attach -readwrite -noverify -noautoopen "$DMG_RW")"
MOUNT_DIR="$(echo "$ATTACH_OUT" | awk -F'\t' '/\/Volumes\//{print $NF; exit}')"

if [[ -n "$MOUNT_DIR" && -d "$MOUNT_DIR" ]]; then
  VOL_NAME="$(basename "$MOUNT_DIR")"
  BG_POSIX="$MOUNT_DIR/.background/installer-bg.png"
  # Apply Finder icon layout with a bounded wait so headless CI runners never stall.
  if ! OSA_ERR="$(/usr/bin/osascript <<OSA 2>&1
with timeout of 20 seconds
  tell application "Finder"
    tell disk "$VOL_NAME"
      open
      set current view of container window to icon view
      set toolbar visible of container window to false
      set statusbar visible of container window to false
      set bounds of container window to {240, 180, 900, 600}
      set viewOptions to icon view options of container window
      set arrangement of viewOptions to not arranged
      set icon size of viewOptions to 128
      set background picture of viewOptions to (POSIX file "$BG_POSIX" as alias)
      set position of item "Khairn.app" of container window to {175, 200}
      set position of item "Applications" of container window to {485, 200}
      update without registering applications
      delay 1.5
      close
      delay 0.5
    end tell
  end tell
end timeout
OSA
  )"; then
    echo "Warning: Finder DMG layout styling failed: $OSA_ERR" >&2
  fi
  sync
  /usr/bin/hdiutil detach "$MOUNT_DIR" -quiet || /usr/bin/hdiutil detach "$MOUNT_DIR" -force -quiet || true
fi

/usr/bin/hdiutil convert "$DMG_RW" -format UDZO -imagekey zlib-level=9 -ov -o "$DMG_PATH"
rm -f "$DMG_RW"

(
  cd "$OUT_DIR"
  shasum -a 256 \
    "Khairn_${VERSION}_macos_arm64.dmg" \
    "Khairn_${VERSION}_macos_arm64.app.tar.gz" \
    "khairn-cli_${VERSION}_macos_arm64.tar.gz" > SHA256SUMS-macos-arm64.txt
)

echo "Built macOS artifacts in $OUT_DIR:"
ls -lh "$OUT_DIR"/Khairn_"${VERSION}"_macos_arm64.* "$OUT_DIR"/khairn-cli_"${VERSION}"_macos_arm64.tar.gz "$OUT_DIR"/SHA256SUMS-macos-arm64.txt

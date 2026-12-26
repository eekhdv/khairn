#!/usr/bin/env bash
# Usage: ./scripts/build-linux-packages.sh
# Builds Khairn .deb and AppImage packages on a Linux host using pnpm and Tauri v2.
set -euo pipefail

if [[ "$(uname -s)" != "Linux" ]]; then
  echo "Error: build-linux-packages.sh must be run on Linux (detected: $(uname -s))." >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
"$ROOT_DIR/scripts/verify-linux-packaging.sh"

cd "$ROOT_DIR/apps/desktop"
pnpm install --frozen-lockfile
pnpm build
pnpm tauri build --bundles deb,appimage

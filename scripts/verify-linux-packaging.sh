#!/usr/bin/env bash
# Usage: ./scripts/verify-linux-packaging.sh
# Validates Linux desktop entry, AppStream MetaInfo XML, and least-privilege Flatpak manifest.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

fail=0

DESKTOP="packaging/linux/dev.khairn.App.desktop"
METAINFO="packaging/linux/dev.khairn.App.metainfo.xml"
FLATPAK="packaging/linux/flatpak/dev.khairn.App.yml"

for req in "$DESKTOP" "$METAINFO" "$FLATPAK"; do
  if [[ ! -f "$req" ]]; then
    echo "FAIL: missing packaging manifest $req"
    fail=1
  fi
done

for field in "^Name=Khairn$" "^Exec=khairn-desktop$" "^Icon=dev.khairn.App$" "^Terminal=false$" "^Type=Application$"; do
  if grep -qE "$field" "$DESKTOP"; then
    echo "PASS: desktop entry has $field"
  else
    echo "FAIL: desktop entry missing $field"
    fail=1
  fi
done

if python3 - "$METAINFO" <<'PY'
import sys, xml.etree.ElementTree as ET
tree = ET.parse(sys.argv[1])
root = tree.getroot()
assert root.tag == "component", f"unexpected root tag: {root.tag}"
comp_id = root.findtext("id")
assert comp_id == "dev.khairn.App", f"unexpected id: {comp_id}"
assert root.find("content_rating") is not None, "missing content_rating"
assert root.find("releases/release") is not None, "missing release entry"
PY
then
  echo "PASS: AppStream MetaInfo XML valid"
else
  echo "FAIL: AppStream MetaInfo XML invalid"
  fail=1
fi

if grep -q -- "app-id: dev.khairn.App" "$FLATPAK" \
  && grep -q -- "--filesystem=xdg-run/pipewire-0" "$FLATPAK" \
  && grep -q -- "--talk-name=org.freedesktop.secrets" "$FLATPAK"; then
  echo "PASS: Flatpak manifest declares app-id, PipeWire, and Secret Service"
else
  echo "FAIL: Flatpak manifest missing required metadata or permissions"
  fail=1
fi

if grep -q -- "--share=network" "$FLATPAK"; then
  echo "FAIL: Flatpak manifest must NOT grant --share=network (Zero-Cloud Network Law)"
  fail=1
else
  echo "PASS: Flatpak manifest enforces zero-network sandbox"
fi

exit "$fail"

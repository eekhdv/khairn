#!/usr/bin/env bash
# Usage: ./scripts/check-boundaries.sh
# Verifies Khairn's architecture, privacy, and multi-agent governance invariants.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

fail=0

check_absent() {
  local label="$1"
  shift
  if grep -rnE "$@" >/dev/null 2>&1; then
    echo "FAIL: $label"
    grep -rnE "$@" || true
    fail=1
  else
    echo "PASS: $label"
  fi
}

check_absent "no @tauri-apps/api imports outside shared/api" \
  --include="*.ts" --include="*.tsx" --exclude-dir=api "@tauri-apps/api" apps/desktop/src

check_absent "no cross-feature imports in apps/desktop/src/features" \
  --include="*.ts" --include="*.tsx" 'from ["'\''](@/features/|\.\./\.\./)' apps/desktop/src/features

check_absent "no println!/dbg! in crates/" \
  --include="*.rs" 'println!|dbg!' crates

check_absent "no console.log in apps/desktop/src" \
  --include="*.ts" --include="*.tsx" 'console\.log' apps/desktop/src

check_absent "no stale foresight- or foresight:// identifiers in code" \
  --include="*.rs" --include="*.ts" --include="*.tsx" --include="*.toml" --include="*.json" \
  'foresight-|foresight://' crates apps

if [[ -e package-lock.json || -e yarn.lock || -e apps/desktop/package-lock.json || -e apps/desktop/yarn.lock ]]; then
  echo "FAIL: forbidden npm/yarn lockfile found (use pnpm-lock.yaml only)"
  fail=1
else
  echo "PASS: pnpm-only lockfile discipline"
fi

agents_bytes="$(wc -c < AGENTS.md | tr -d ' ')"
if (( agents_bytes >= 24000 )); then
  echo "FAIL: AGENTS.md is ${agents_bytes} bytes (must be < 24000)"
  fail=1
else
  echo "PASS: AGENTS.md size (${agents_bytes} bytes < 24000)"
fi

if python3 - <<'PY'
import re, sys, json, pathlib

def read(p):
    return pathlib.Path(p).read_text(encoding="utf-8")

cargo = read("Cargo.toml")
m = re.search(r'(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"', cargo)
if not m:
    print("FAIL: could not read workspace version from Cargo.toml")
    sys.exit(1)
ver = m.group(1)

checks = []
pkg_ver = json.loads(read("apps/desktop/package.json")).get("version")
checks.append(("apps/desktop/package.json", pkg_ver))

tauri_ver = json.loads(read("apps/desktop/src-tauri/tauri.conf.json")).get("version")
checks.append(("apps/desktop/src-tauri/tauri.conf.json", tauri_ver))

plist = read("packaging/macos/Info.plist")
for key in ("CFBundleShortVersionString", "CFBundleVersion"):
    pm = re.search(rf'<key>{key}</key>\s*<string>([^<]+)</string>', plist)
    checks.append((f"packaging/macos/Info.plist:{key}", pm.group(1) if pm else None))

meta = read("packaging/linux/dev.khairn.App.metainfo.xml")
mm = re.search(r'<release\s+version="([^"]+)"', meta)
checks.append(("packaging/linux/dev.khairn.App.metainfo.xml", mm.group(1) if mm else None))

bmac = read("scripts/build-macos-packages.sh")
bm = re.search(r'VERSION="\$\{1:-([^}]+)\}"', bmac)
checks.append(("scripts/build-macos-packages.sh", bm.group(1) if bm else None))

rel = read(".github/workflows/release.yml")
dm = re.search(r'default:\s*"([^"]+)"', rel)
checks.append((".github/workflows/release.yml:default", dm.group(1) if dm else None))
raw_matches = re.findall(r'\$\{RAW:-([^}]+)\}', rel)
for idx, rm in enumerate(raw_matches, 1):
    checks.append((f".github/workflows/release.yml:RAW-{idx}", rm))
if len(raw_matches) < 2:
    checks.append((".github/workflows/release.yml:RAW-count", f"{len(raw_matches)}"))

bad = [(name, got) for name, got in checks if got != ver]
if bad:
    print(f"FAIL: version mismatch against Cargo.toml ({ver}):")
    for name, got in bad:
        print(f"  {name}: got {got!r}")
    sys.exit(1)
print(f"PASS: version parity across all manifests ({ver})")
PY
then
  :
else
  fail=1
fi

exit "$fail"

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

exit "$fail"

# `scripts`

Repository automation, verification, and packaging helper scripts.

- **Responsibility**: Repeatable dev setup, architecture boundary checks, packaging builds, and eval runners (shell or Python).
- **Allowed Dependencies**: Standard POSIX/bash tools, Cargo, pnpm, Python stdlib, macOS `swiftc`/`hdiutil`/`codesign`.
- **Forbidden Dependencies**: No hardcoded local user home paths, no secrets, no scripts that download or commit model weights into the repo.
- **Files & Naming Convention**: `kebab-case.sh` or `kebab-case.py` with executable bit set and a short usage comment at the top.

## Available Scripts

- `./scripts/check-boundaries.sh` — Verifies Hexagonal/FSD import boundaries, zero-cloud/logging hygiene, `pnpm`-only lockfiles, zero stale `foresight-*` refs, and `AGENTS.md` byte budget.
- `./scripts/verify-linux-packaging.sh` — Validates `.desktop`, AppStream MetaInfo XML, and least-privilege Flatpak manifest (enforces zero network share).
- `./scripts/build-linux-packages.sh` — Builds `.deb` and `AppImage` artifacts on a Linux host using `pnpm` and Tauri v2.
- `./scripts/build-macos-audio-tap.sh` — Compiles the macOS 14.2+ CoreAudio Process Tap (`CATapDescription`) + `AVAudioEngine` Swift sidecar.
- `./scripts/generate-macos-dmg-bg.py` — Generates the Chrome-inspired `@2x` macOS DMG installer background using Khairn's Cairn palette.
- `./scripts/verify-macos-packaging.sh` — Validates macOS `Info.plist`, `Entitlements.plist`, `icon.icns`, Swift sidecar source, and DMG background generator.
- `./scripts/build-macos-packages.sh` — Assembles, ad-hoc signs, and archives `Khairn.app`, styled `.dmg`, and `khairn-cli` on macOS.

# `scripts`

Repository automation, verification, and packaging helper scripts.

- **Responsibility**: Repeatable dev setup, architecture boundary checks, packaging builds, and eval runners (shell or Python).
- **Allowed Dependencies**: Standard POSIX/bash tools, Cargo, pnpm, Python stdlib.
- **Forbidden Dependencies**: No hardcoded local user home paths, no secrets, no scripts that download or commit model weights into the repo.
- **Files & Naming Convention**: `kebab-case.sh` or `kebab-case.py` with executable bit set and a short usage comment at the top.

## Available Scripts

- `./scripts/check-boundaries.sh` — Verifies Hexagonal/FSD import boundaries, zero-cloud/logging hygiene, `pnpm`-only lockfiles, zero stale `foresight-*` refs, and `AGENTS.md` byte budget.

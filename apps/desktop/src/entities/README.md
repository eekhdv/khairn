# `apps/desktop/src/entities`

Shared domain UI models and read-only display components reused across features.

- **Responsibility**: Present canonical domain concepts (`meeting`, `transcript-segment`, `note`, `citation`, `context-card`, `knowledge-source`) consistently across multiple feature slices without coupling features together.
- **Allowed Dependencies**: `shared/ui`, `shared/lib`, `shared/api/types.ts`, `styles/*`.
- **Forbidden Dependencies**: Never import from `features/*` or `app/`; never invoke Tauri IPC directly (pass callbacks or data via props).
- **Files & Naming Convention**: `entities/<entity>/<PascalCase>.tsx`, `entities/<entity>/index.ts` (named exports only).

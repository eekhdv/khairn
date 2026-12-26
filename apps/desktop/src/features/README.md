# `apps/desktop/src/features`

Self-contained product features organized using Feature-Sliced Design (FSD).

- **Responsibility**: 7 cohesive slices — `meeting-live`, `meeting-history`, `hybrid-notes`, `context-cards`, `live-qa`, `knowledge-base`, `models-settings` — each owning its own UI components, hooks, and store.
- **Allowed Dependencies**: `entities/*`, `shared/*`, `styles/*`.
- **Forbidden Dependencies**: **Zero cross-feature imports** (`features/a` must never import from `features/b`); compose multiple features only in `app/`. Zero direct `@tauri-apps/api` imports. Must obey [`docs/DESIGN_SYSTEM.md`](../../../../docs/DESIGN_SYSTEM.md).
- **Files & Naming Convention**: `<feature>/components/PascalCase.tsx`, `<feature>/hooks/useCamelCase.ts`, `<feature>/store/<feature>Store.ts`, public barrel `<feature>/index.ts`.

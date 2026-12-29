# `apps/desktop/src/app`

Top-level React application shell, 3-zone adaptive layout, routing, and global providers.

- **Responsibility**: Wire theme/error-boundary providers, assemble the calm 3-zone layout (collapsible Left Rail, Center `68ch` Notes Sanctuary with whisper-thin bottom audio bar, on-demand Right Context Rail hidden when idle, overlay rails on narrow/zoomed viewports), host the compact always-on-top **`QuickNotesWindow`** (`?window=quick-notes`), compose all 7 features (`meeting-live`, `meeting-history`, `hybrid-notes`, `context-cards`, `live-qa`, `knowledge-base`, `models-settings`), and register global shortcuts (`Cmd/Ctrl + \`, `T`, `K`, `,`).
- **Allowed Dependencies**: `features/*`, `entities/*`, `shared/*`, `styles/*`.
- **Forbidden Dependencies**: Direct `@tauri-apps/api` imports (use `shared/api/*`), business logic, or violating [`docs/DESIGN_SYSTEM.md`](../../../../docs/DESIGN_SYSTEM.md).
- **Files & Naming Convention**: `App.tsx`, `QuickNotesWindow.tsx`, `providers.tsx`, `routes.tsx`, `WorkspaceLayout.tsx` (named exports only).

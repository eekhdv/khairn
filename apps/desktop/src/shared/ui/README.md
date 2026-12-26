# `apps/desktop/src/shared/ui`

Pure, reusable, domain-agnostic design-system primitives (buttons, badges, split panes, `DiffSpan`, modals).

- **Responsibility**: Accessible, keyboard-friendly UI primitives styled exclusively with tokens from `src/styles/tokens.css`, including reduced-motion support for diff animations.
- **Allowed Dependencies**: React, `shared/lib/*`, CSS tokens from `styles/`.
- **Forbidden Dependencies**: Zero business logic, zero imports from `shared/api/`, `entities/`, `features/`, or `app/`.
- **Files & Naming Convention**: `<PascalCase>.tsx` and co-located `<PascalCase>.test.tsx` (named exports only).

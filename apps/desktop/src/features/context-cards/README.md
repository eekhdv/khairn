# `features/context-cards`

On-demand ambient proactive Context Cards rail (hidden completely when idle).

- **Responsibility**: Display deduplicated, citation-backed Context Cards pushed via `khairn://context/card`, support pinning/dismissing, and open cited source excerpts with reduced-motion accessibility.
- **Allowed Dependencies**: `entities/*`, `shared/api/context.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden Dependencies**: Other `features/*`, direct `@tauri-apps/api` imports; never render a card without at least one verified `Citation` or show empty placeholder boxes during a live meeting.
- **Files & Naming Convention**: `components/PascalCase.tsx`, `hooks/useCamelCase.ts`, `store/contextCardsStore.ts`, `index.ts`.

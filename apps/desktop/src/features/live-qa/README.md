# `features/live-qa`

On-demand Live & Post-Meeting Q&A panel (`Cmd/Ctrl + K`) with streaming responses and inline citations.

- **Responsibility**: Submit scoped `P1` questions (`currentMeeting` / `knowledgeBase` / `all`), stream deltas via `khairn://qa/token`, support immediate cancellation, and render clickable citation pills plus explicit "not found" state when ungrounded.
- **Allowed Dependencies**: `entities/*`, `shared/api/qa.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden Dependencies**: Other `features/*`, direct `@tauri-apps/api` imports; must follow [`docs/DESIGN_SYSTEM.md`](../../../../../docs/DESIGN_SYSTEM.md).
- **Files & Naming Convention**: `components/PascalCase.tsx`, `hooks/useCamelCase.ts`, `store/liveQaStore.ts`, `index.ts`.

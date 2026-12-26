# `features/knowledge-base`

Local Knowledge Sources management view and hybrid search explorer.

- **Responsibility**: Link/remove local folders, PDFs, DOCX, Markdown, HTML bookmarks, and `.ics` calendars (plus future image/slide decks); display calm per-source indexing status (`pending`/`indexed`/`error`) and progress; run local hybrid searches (`kb_search`).
- **Allowed Dependencies**: `entities/*`, `shared/api/kb.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden Dependencies**: Other `features/*`, direct `@tauri-apps/api` imports; no cloud upload controls; must follow [`docs/DESIGN_SYSTEM.md`](../../../../../docs/DESIGN_SYSTEM.md).
- **Files & Naming Convention**: `components/PascalCase.tsx`, `hooks/useCamelCase.ts`, `store/knowledgeBaseStore.ts`, `index.ts`.

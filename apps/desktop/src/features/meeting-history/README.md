# `features/meeting-history`

Chronological meeting archive, cross-meeting search, saved-audio playback/deletion, and Markdown export.

- **Responsibility**: Browse past meetings in a calm, scannable list; run instant local hybrid search (`history_search`) across transcripts and notes; open archived meetings in read/review mode; play or delete saved local audio (`meeting_delete_audio`) without affecting transcripts/notes; trigger Markdown export.
- **Allowed Dependencies**: `entities/*`, `shared/api/meeting.ts`, `shared/api/notes.ts`, `shared/api/history.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden Dependencies**: Other `features/*`, direct `@tauri-apps/api` imports; must follow [`docs/DESIGN_SYSTEM.md`](../../../../../docs/DESIGN_SYSTEM.md).
- **Files & Naming Convention**: `components/PascalCase.tsx`, `hooks/useCamelCase.ts`, `store/meetingHistoryStore.ts`, `index.ts`.

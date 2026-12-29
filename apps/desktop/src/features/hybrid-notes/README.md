# `features/hybrid-notes`

Unified `68ch` Meeting Canvas card combining borderless editable title, auto-expanding multiline Layer 0 notes, gentle inline Layer 1 AI diff washes, and an optional footer slot.

- **Responsibility**: Let users edit the meeting title and type multiline Layer 0 shorthand bullets freely (immutable to AI, synced cleanly to `shorthand_blocks`), render Layer 1 AI-enhanced expansions with soft settling `DiffSpan` washes when present, and expose a `footer` slot for composition in `app/`.
- **Allowed Dependencies**: `entities/*`, `shared/api/notes.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden Dependencies**: Other `features/*`, direct `@tauri-apps/api` imports; never overwrite user Layer 0 editor buffer while focused from incoming IPC events; must follow [`docs/DESIGN_SYSTEM.md`](../../../../../docs/DESIGN_SYSTEM.md).
- **Files & Naming Convention**: `components/PascalCase.tsx`, `hooks/useCamelCase.ts`, `store/hybridNotesStore.ts`, `index.ts`.

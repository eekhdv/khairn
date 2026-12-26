# `features/hybrid-notes`

Calm `68ch` shorthand-to-enhanced note sanctuary with gentle inline AI diff washes.

- **Responsibility**: Let users type Layer 0 shorthand bullets freely (immutable to AI), render Layer 1 AI-enhanced expansions with soft settling `DiffSpan` washes, trigger manual enhance, and export clean Markdown — with zero multi-row formatting ribbons.
- **Allowed Dependencies**: `entities/*`, `shared/api/notes.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden Dependencies**: Other `features/*`, direct `@tauri-apps/api` imports; never overwrite user Layer 0 input buffer from incoming IPC events; must follow [`docs/DESIGN_SYSTEM.md`](../../../../../docs/DESIGN_SYSTEM.md).
- **Files & Naming Convention**: `components/PascalCase.tsx`, `hooks/useCamelCase.ts`, `store/hybridNotesStore.ts`, `index.ts`.

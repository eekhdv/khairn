# `apps/desktop/src/shared/api`

The **sole** boundary allowed to import `@tauri-apps/api` and talk to the Rust backend.

- **Responsibility**: Expose strictly typed async command wrappers and event subscription helpers matching [`docs/IPC_CONTRACTS.md`](../../../../../docs/IPC_CONTRACTS.md), plus canonical TypeScript DTOs (`types.ts`) and `IpcError` guards.
- **Allowed Dependencies**: `@tauri-apps/api`, TypeScript stdlib.
- **Forbidden Dependencies**: No React UI components, no imports from `entities/`, `features/`, or `app/`, no external `fetch()` calls to non-local URLs.
- **Files & Naming Convention**: `<domain>.ts` (`kebab-case.ts`), `types.ts`, `index.ts` (named exports only).

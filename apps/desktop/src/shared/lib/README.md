# `apps/desktop/src/shared/lib`

Pure, domain-free TypeScript utility modules named by concrete capability.

- **Responsibility**: Focused pure functions (e.g., `format-timestamp.ts`, `debounce.ts`, `validate-loopback-url.ts`).
- **Allowed Dependencies**: TypeScript stdlib only.
- **Forbidden Dependencies**: No React hooks/components, no Tauri IPC, no catch-all `utils.ts` or `helpers.ts` grab-bags.
- **Files & Naming Convention**: `<capability>.ts` (`kebab-case.ts`) with co-located `<capability>.test.ts` (named exports only).

# `features/meeting-live`

Floating Frosted Pebble Dock, 3-stone cairn cadence meter, quiet `Last` header strip popover, upward audio source picker, and inline Live Transcript footer.

- **Responsibility**: Provide the morphing bottom-center recording dock (Idle, Armed with ambient wash, Recording with `tabular-nums` timer, 3-stone meter, segment counter toggle, and trace-free Discard), inline `Saving`/`Saved` button transitions, ending-grace wrap-up banner (`Keep recording` / `Stop now`), quiet header `Last` strip popover with refusal-summary guard, and cross-view top-bar Stop pill.
- **Allowed dependencies**: `entities/*`, `shared/api/meeting.ts`, `shared/api/transcript.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden dependencies**: Other `features/*` and direct `@tauri-apps/api` imports. Follow [`docs/DESIGN_SYSTEM.md`](../../../../../docs/DESIGN_SYSTEM.md).

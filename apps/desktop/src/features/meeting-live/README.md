# `features/meeting-live`

Minimalist Hero Recording Stage (`76px` circular Record/Stop button, `⌘R` / `Ctrl+R` shortcut, live waveform), custom sage-mint Audio Source popover, quiet `Last meeting` preview card, and inline Live Transcript disclosure footer.

- **Responsibility**: Provide the primary centered Record/Stop hero action, live dual-channel RMS waveform driven by `khairn://meeting/audio-levels`, custom accessible audio source selector (`Mic + System`, `Mic only`, `Demo replay`), cross-tab top-bar Stop pill (visible only off the `Meeting` tab while recording), calm *"Headphones recommended"* echo hint, and expandable Live Transcript footer (`Cmd/Ctrl + T`).
- **Allowed Dependencies**: `entities/*`, `shared/api/meeting.ts`, `shared/api/transcript.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden Dependencies**: Other `features/*`, direct `@tauri-apps/api` imports; must follow [`docs/DESIGN_SYSTEM.md`](../../../../../docs/DESIGN_SYSTEM.md).
- **Files & Naming Convention**: `components/PascalCase.tsx`, `hooks/useCamelCase.ts`, `store/meetingLiveStore.ts`, `index.ts`.

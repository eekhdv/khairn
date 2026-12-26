# `features/meeting-live`

Minimalist manual Start/Stop recording controls, whisper-thin bottom audio bar, echo-risk hint, and expandable Live Transcript drawer.

- **Responsibility**: Provide the single calm `Start` / `Stop` pill (manual trigger in v1; auto-detection post-v1), subtle dual-channel audio activity indicator (`SelfUser` / `RemoteParticipants`), calm *"Headphones recommended"* echo hint, and collapsible Live Transcript drawer (`Cmd/Ctrl + T`).
- **Allowed Dependencies**: `entities/*`, `shared/api/meeting.ts`, `shared/api/transcript.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden Dependencies**: Other `features/*`, direct `@tauri-apps/api` imports; must follow [`docs/DESIGN_SYSTEM.md`](../../../../../docs/DESIGN_SYSTEM.md).
- **Files & Naming Convention**: `components/PascalCase.tsx`, `hooks/useCamelCase.ts`, `store/meetingLiveStore.ts`, `index.ts`.

# `features/models-settings`

Inline borderless architectural Settings view covering Auto-record, Watched apps, Audio, Local AI mode packs, Workspace preferences, and Advanced diagnostics.

- **Responsibility**: Render hairline-divided settings sections directly on the main canvas (`max-width: 600px`): Auto-record switch, Ask-first switch, notched grace slider (`15s`, `20s`, `30s`, `Off`), monochrome watched app toggles with `+ Add process` and suppressed-app recovery, 14-tick live microphone check (active only while Settings is open), Follow device switches toggle, audio retention, transcription language, Local AI mode packs (offline notice included), theme, floating Quick Notes toggle, and collapsible loopback endpoint/model import tools.
- **Allowed dependencies**: `entities/*`, `shared/api/settings.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden dependencies**: Other `features/*`, direct `@tauri-apps/api` imports, and non-loopback inference URLs.

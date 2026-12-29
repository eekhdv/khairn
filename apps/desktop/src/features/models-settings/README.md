# `features/models-settings`

Hardware probe display, `Lite` / `Balanced` / `Pro` runtime profile selector, audio retention toggle, and theme/privacy settings.

- **Responsibility**: Show detected Linux/macOS GPU/RAM capabilities, installed local models (`Ollama` loopback, `llama.cpp`, `LiteRT-LM`, `whisper.cpp`), audio device selection, **Open floating notes window on record** switch (default `true`), global **Save audio locally by default** switch (default `true`), transcription language, theme (`system` / `light` / `dark`), and loopback-only endpoint config.
- **Allowed Dependencies**: `entities/*`, `shared/api/models.ts`, `shared/api/settings.ts`, `shared/ui/*`, `shared/lib/*`.
- **Forbidden Dependencies**: Other `features/*`, direct `@tauri-apps/api` imports; never allow configuring non-loopback inference URLs.
- **Files & Naming Convention**: `components/PascalCase.tsx`, `hooks/useCamelCase.ts`, `store/modelsSettingsStore.ts`, `index.ts`.

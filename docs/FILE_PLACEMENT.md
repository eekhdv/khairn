# File Placement & Naming Rules (`docs/FILE_PLACEMENT.md`)

> Every human and AI agent MUST place new files identically using this decision tree and routing table. If an artifact genuinely does not fit any row, **stop and propose a structural update to `ARCHITECTURE.md` + an ADR** instead of inventing an ad-hoc folder.

---

## 1. Quick Decision Tree

1. **Is it a pure business type, ID, error, or trait with zero I/O?** -> `crates/khairn-domain/src/`
2. **Does it touch PipeWire, PulseAudio, ring buffers, echo-cancel, or WAV replay?** -> `crates/khairn-audio/src/`
3. **Does it perform VAD or convert audio frames to text?** -> `crates/khairn-stt/src/`
4. **Does it schedule compute or run LLM / embedding inference (loopback Ollama, `llama.cpp`, LiteRT-LM)?** -> `crates/khairn-inference/src/`
5. **Does it watch folders, parse documents/slides, chunk text, or execute hybrid RRF search?** -> `crates/khairn-rag/src/`
6. **Does it manage layered hybrid notes, diff ops, synthesis prompts, or citation formatting?** -> `crates/khairn-notes/src/`
7. **Does it read/write SQLite, migrations, `FTS5`, `sqlite-vec`, recordings metadata, or XDG paths?** -> `crates/khairn-storage/src/`
8. **Does it expose Tauri IPC commands, emit `khairn://` events, or wire concrete crates together?** -> `apps/desktop/src-tauri/src/`
9. **Is it a headless CLI subcommand or eval runner?** -> `apps/cli/src/`
10. **Is it React UI or client state?** -> follow rows 11–18 below (and obey [`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md)).

---

## 2. Exhaustive Artifact Routing Table

| Artifact Kind | Exact Directory | Filename Pattern | Registration / Export Rule |
|---|---|---|---|
| Domain entity / value object | `crates/khairn-domain/src/` | `snake_case.rs` (e.g. `meeting.rs`, `transcript.rs`) | Re-export in `lib.rs` |
| Port trait (hexagonal interface) | `crates/khairn-domain/src/ports/` | `<capability>_port.rs` (e.g. `audio_capture_port.rs`, `call_detector_port.rs`) | Re-export in `ports/mod.rs` and `lib.rs` |
| Domain error enum | `crates/khairn-domain/src/` | `errors.rs` | One typed `thiserror` enum per capability |
| Audio backend adapter / detector / mic meter | `crates/khairn-audio/src/` | `<backend>_adapter.rs`, `call_detector.rs`, `mic_meter.rs` | Gate OS deps with `#[cfg(target_os = ...)]` |
| macOS CoreAudio Tap sidecar | `crates/khairn-audio/macos/` | `khairn_audio_tap.swift` | Built via `scripts/build-macos-audio-tap.sh` |
| STT engine adapter / VAD / fbank / diarizer / metrics | `crates/khairn-stt/src/` | `<engine>_adapter.rs` / `vad_gate.rs` / `fbank.rs` / `diarizer.rs` / `metrics.rs` | Implement `SttEngine` (and optional `StreamingSttSession`) from `khairn-domain` |
| LLM / embedding runtime adapter | `crates/khairn-inference/src/` | `<runtime>_adapter.rs` (e.g. `ollama_loopback_adapter.rs`, `llama_cpp_adapter.rs`, `litert_adapter.rs`) | Implement `LlmEngine` / `EmbeddingEngine` |
| Inference scheduler / loopback guard | `crates/khairn-inference/src/` | `scheduler.rs`, `loopback_guard.rs` | Unit-test pre-emption & non-loopback rejection |
| Document / image / slide parser | `crates/khairn-rag/src/parsers/` | `<format>_parser.rs` (e.g. `pdf_parser.rs`, `markdown_parser.rs`) | Register in `parsers/mod.rs`; emit `modality` tag |
| Chunker / watcher / RRF fusion / calendar sync core | `crates/khairn-rag/src/` | `chunker.rs`, `watcher.rs`, `rrf_ranker.rs`, `calendar_sync.rs` | BLAKE3 content hash per chunk; loopback/CalDAV decoding pure |
| Layered note AST / diff engine | `crates/khairn-notes/src/` | `note_ast.rs`, `diff_ops.rs` | Never mutate Layer 0 shorthand |
| Prompt template | `crates/khairn-notes/src/prompts/` | `<task>_prompt.md` or `<task>_prompt.rs` | Include version header + golden test |
| SQLite migration | `crates/khairn-storage/migrations/` | `NNNN_short_snake_desc.sql` (e.g. `0001_initial_schema.sql`) | Forward-only; never edit applied migrations |
| SQLite repository | `crates/khairn-storage/src/` | `<entity>_repo.rs` (e.g. `meeting_repo.rs`, `settings_repo.rs`) | Parameterized queries only |
| XDG / Secret Service path resolver | `crates/khairn-storage/src/` | `paths.rs`, `secrets.rs` | Respect `$XDG_*_HOME/khairn` |
| Tauri IPC command handler | `apps/desktop/src-tauri/src/commands/` | `<domain>.rs` or `<domain>/mod.rs` (e.g. `meeting/{mod,utterance_buffer,stt_prompt,diarizer_worker,recording_worker}.rs`) | Register in `main.rs` / `lib.rs` + update `docs/IPC_CONTRACTS.md` |
| Tauri event emitter | `apps/desktop/src-tauri/src/` | `events.rs` | Channel string must match `khairn://<domain>/<event>` |
| Tauri composition root / tray / windows | `apps/desktop/src-tauri/src/` | `app_state.rs`, `auto_record.rs`, `calendar.rs`, `tray.rs`, `quick_notes_window.rs`, `call_toast_window.rs`, `lib.rs` | Wire concrete adapters to domain traits |
| Frontend root shell / router / providers | `apps/desktop/src/app/` | `App.tsx`, `providers.tsx`, `routes.tsx` | Named exports only |
| Feature UI component | `apps/desktop/src/features/<feature>/components/` | `PascalCase.tsx` (`meeting-live`, `meeting-history`, `hybrid-notes`, `context-cards`, `live-qa`, `knowledge-base`, `models-settings`) | Re-export public API from feature `index.ts`; obey `DESIGN_SYSTEM.md` |
| Feature hook | `apps/desktop/src/features/<feature>/hooks/` | `useCamelCase.ts` (e.g. `useLiveTranscript.ts`) | Only used inside feature or via `index.ts` |
| Feature state store | `apps/desktop/src/features/<feature>/store/` | `<feature>Store.ts` | Named hook `use<Feature>Store` |
| Shared domain UI entity / view model | `apps/desktop/src/entities/<entity>/` | `PascalCase.tsx` / `kebab-case.ts` | Re-export via `index.ts` |
| Typed Tauri IPC API wrapper | `apps/desktop/src/shared/api/` | `<domain>.ts` (e.g. `meeting.ts`, `history.ts`, `settings.ts`, `types.ts`) | **Only** location allowed to import `@tauri-apps/api` |
| Pure design-system primitive | `apps/desktop/src/shared/ui/` | `PascalCase.tsx` (e.g. `Button.tsx`, `Switch.tsx`, `NotchedSlider.tsx`, `DiffSpan.tsx`) | Zero business logic, zero IPC imports |
| Pure domain-free TS helper | `apps/desktop/src/shared/lib/` | `kebab-case.ts` (e.g. `format-timestamp.ts`) | Named by concrete capability; zero React state |
| Global styles & design tokens | `apps/desktop/src/styles/` | `tokens.css`, `global.css` | CSS variables matching `docs/DESIGN_SYSTEM.md` |
| Headless CLI subcommand | `apps/cli/src/commands/` | `<verb>_<noun>.rs` | Registered in `apps/cli/src/main.rs` |
| Cross-crate integration test | `tests/integration/` | `<flow>_test.rs` (e.g. `replay_to_notes_test.rs`) | Must run offline with fixtures |
| Golden test fixture | `tests/fixtures/` | `<scenario>/<name>.{wav,md,pdf,json}` | Synthetic/public only — **never** personal recordings |
| Linux packaging manifest | `packaging/linux/` | `dev.khairn.App.desktop`, `*.metainfo.xml`, `flatpak/` | Referenced by `scripts/` |
| macOS packaging manifest | `packaging/macos/` | `Info.plist`, `Entitlements.plist` | Referenced by `scripts/` |
| Dev / build / verify script | `scripts/` | `kebab-case.sh` or `kebab-case.py` | Document usage in `scripts/README.md` |
| Architecture Decision Record | `docs/adr/` | `NNNN-kebab-title.md` | Add row to `docs/adr/README.md` |
| Vendored pure-Rust dependency | `vendor/<crate>/` | `UPSTREAM.md` + unmodified `src/` | Exclude from root workspace fmt/clippy; never commit model weights |

---

## 3. Forbidden Paths & Structural Smells

Never create any of the following:
- `utils/`, `helpers/`, `common/`, `misc/`, `stuff/`, `tmp/`, `scratch/`
- `package-lock.json` or `yarn.lock` (`pnpm` + `pnpm-lock.yaml` only)
- Stale `foresight-*` crate/file names or `foresight://` event strings
- God files (`manager.rs`, `service.rs`, `AppContext.tsx` dumping unrelated logic)
- Cross-feature imports inside `apps/desktop/src/features/`
- Direct `@tauri-apps/api` imports outside `apps/desktop/src/shared/api/`
- Tool-specific duplicate docs (e.g., copying `AGENTS.md` into `CLAUDE.md` or `.cursor/rules/`)
- Committed AI model weights (`*.gguf`, `*.litertlm`, `*.onnx`), databases (`*.db`), or real audio recordings (`*.wav`) outside synthetic fixtures

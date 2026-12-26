# Coding Style & Quality Standards (`docs/CODING_STYLE.md`)

> Canonical style guide for Rust, TypeScript/React, `pnpm`, SQL, and testing in **Khairn** (`khairn`). Every LLM agent and human contributor follows these exact conventions.

---

## 1. Rust (`crates/*`, `apps/desktop/src-tauri`, `apps/cli`)

### 1.1 Safety & Lints
- **DO**: Place `#![forbid(unsafe_code)]` at the top of every crate `lib.rs` that does not wrap C/C++ FFI directly.
- **DO**: Isolate `unsafe` strictly inside dedicated FFI adapter modules (e.g., `pipewire_ffi.rs`, `litert_ffi.rs`), allow only with `#![deny(unsafe_op_in_unsafe_fn)]`, and document every `unsafe` block with a `// SAFETY: ...` invariant comment.
- **DON'T**: Sprinkle `unsafe` inside domain, storage, notes, or IPC handler code.

### 1.2 Error Handling
- **DO**: Define typed error enums with `thiserror::Error` inside `crates/khairn-*` so callers can match deterministically.
- **DO**: Use `anyhow::Result` *only* at binary entrypoints (`apps/cli/src/main.rs`) or startup initialization. Map errors to `IpcError` at `apps/desktop/src-tauri/src/commands/`.
- **DON'T**: Call `.unwrap()` or `.expect()` in production code paths. (Acceptable only inside `#[cfg(test)]` or mathematically proven compile-time constants with comment.)

### 1.3 Privacy-Safe Logging (`tracing`)
- **DO**: Use structured `tracing` events with scalar metadata (`meeting_id`, `segment_count`, `duration_ms`, `profile`).
- **DO**: Always redact sensitive payloads via `#[instrument(skip(audio_pcm, transcript_text, shorthand_text, query))]`.
- **DON'T**: Use `println!` / `dbg!` in library crates or log raw audio, transcripts, document text, or user notes at any log level.

```rust
// DO
#[tracing::instrument(skip(self, transcript_text), fields(meeting_id = %meeting_id, chars = transcript_text.len()))]
pub async fn enhance_notes(&self, meeting_id: MeetingId, transcript_text: &str) -> Result<EnhancedBlock, NotesError> {
    // ...
}

// DON'T
pub async fn enhance_notes(&self, meeting_id: String, transcript_text: &str) -> anyhow::Result<EnhancedBlock> {
    tracing::info!("enhancing for {meeting_id}: {transcript_text}"); // leaks private meeting content
    Ok(self.llm.run(transcript_text).await.unwrap()) // panics & uses anyhow in crate API
}
```

### 1.4 Concurrency & Real-Time Audio
- **DO**: Run CPU-bound parsing/hashing/embedding/SQLite operations on `tokio::task::spawn_blocking` or dedicated worker threads so async executors stay responsive.
- **DO**: Keep real-time audio callbacks lock-free, allocation-free, and log-free (push to pre-allocated ring buffers).
- **DON'T**: Hold a `std::sync::MutexGuard` across an `.await` point.

---

## 2. TypeScript, React & Package Manager (`apps/desktop/src`)

### 2.1 Package Manager
- **DO**: Use **`pnpm`** exclusively (`pnpm install`, `pnpm add`, `pnpm test`, `pnpm typecheck`). Commit `pnpm-lock.yaml`.
- **DON'T**: Run `npm install` or `yarn`, or commit `package-lock.json` / `yarn.lock`.

### 2.2 Type Safety & Exports
- **DO**: Keep `"strict": true` and `"noUncheckedIndexedAccess": true` in `tsconfig.json`.
- **DO**: Use **named exports only** (`export function ContextCardItem(...)`, `export const useNotesStore = ...`).
- **DO**: Use discriminated unions for UI states (`{ kind: "idle" } | { kind: "loading" } | { kind: "error"; error: IpcError } | { kind: "ready"; data: T }`).
- **DON'T**: Use `any`, `@ts-ignore`, non-null assertions (`!`) on external IPC payloads, or `export default` (except required config files like `vite.config.ts`).

### 2.3 Architecture Boundaries (Feature-Sliced Design)
- **DO**: Import strictly downward: `app` -> `features/*` -> `entities/*` -> `shared/*` / `styles/*`.
- **DO**: Wrap every Tauri `invoke` and `listen` call inside `apps/desktop/src/shared/api/<domain>.ts`.
- **DON'T**: Import from one feature folder into another (`features/hybrid-notes` importing `features/meeting-history`). Move shared domain displays to `entities/` or compose them in `app/`.
- **DON'T**: Import `@tauri-apps/api` anywhere outside `apps/desktop/src/shared/api/`.

```tsx
// DO — inside features/hybrid-notes/components/EnhancedNoteView.tsx
import { enhanceNotesNow } from "@/shared/api/notes";
import { DiffSpan } from "@/shared/ui/DiffSpan";
import type { EnhancedBlock } from "@/entities/note";

export function EnhancedNoteView({ block }: { block: EnhancedBlock }) {
  return <DiffSpan ops={block.diffOps} />;
}

// DON'T — bypasses IPC wrapper and couples across features
import { invoke } from "@tauri-apps/api/core";
import { ContextCardList } from "../../context-cards/components/ContextCardList";
```

### 2.4 Styling, Calm HIG Design & Accessibility
- **DO**: Follow [`docs/DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md) and consume semantic tokens from `apps/desktop/src/styles/tokens.css`.
- **DO**: Use `tabular-nums` on timers/timestamps, keep notes at `max-width: 68ch` / `line-height: 1.65`, include keyboard navigation, `aria-live="polite"` for new transcript/context cards, and `prefers-reduced-motion` fallbacks.
- **DON'T**: Hardcode hex colors, add purple/neon AI gradients, add persistent empty-state sidebars during calls, or stack full-screen `backdrop-filter: blur(...)` layers that stutter on Linux WebKitGTK.

---

## 3. SQL & SQLite (`crates/khairn-storage`)

- **DO**: Number migrations sequentially (`0001_initial_schema.sql`, `0002_add_slide_ocr.sql`), strictly forward-only.
- **DO**: Enable `PRAGMA journal_mode = WAL;`, `PRAGMA foreign_keys = ON;`, and `PRAGMA busy_timeout = 5000;` on every connection.
- **DO**: Store timestamps as UTC Unix epoch milliseconds (`INTEGER NOT NULL`, column suffix `_ms`).
- **DO**: Track `embedding_model_id` and `embedding_dim` in `embedding_index_meta` and `modality` (`'text' | 'image' | 'slide'`) on `document_chunks`.
- **DO**: Use parameterized queries exclusively (`params![...]`).
- **DON'T**: Edit an already-applied migration or interpolate user text/paths into SQL strings.

---

## 4. Testing Standards

- **Co-location**:
  - Rust unit tests: `#[cfg(test)] mod tests` at the bottom of the same `.rs` file.
  - TS/React unit tests: `<FileName>.test.ts(x)` next to the source file.
  - Cross-crate tests: `tests/integration/<flow>_test.rs`.
- **Naming**: `given_<context>_when_<action>_then_<outcome>` (Rust) or `it("returns grounded citation when chunk matches", ...)` (TS).
- **Offline determinism**: Default test suites (`cargo test --workspace`, `pnpm test`) MUST pass with **no microphone, no GPU, no installed model weights, and no network access**, using `WavReplayAudioAdapter` and `Mock*Engine`.
- **Required regression tests** for security/privacy invariants:
  - `loopback_guard`: rejects `https://api.openai.com`, `http://192.168.1.5:11434`, `http://example.com`; accepts `http://127.0.0.1:11434`, `http://[::1]:8080`, Unix sockets.
  - `note_ast`: proves AI enhancement never modifies any Layer 0 `shorthand_blocks` text.

---

## 5. Git Commits

Use **Conventional Commits** scoped to crate or layer:
- `feat(audio): add pipewire dual-channel sink monitor adapter`
- `fix(rag): skip re-embedding when blake3 chunk hash matches`
- `docs(adr): accept calm minimalist HIG design system`
- `chore(arch): rebrand to khairn, add meeting-history and calm HIG design system`

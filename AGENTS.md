# Khairn (`khairn`) — Agent Constitution (`AGENTS.md`)

> **Living Docs Role: CONSTITUTION** — This is the **single canonical instruction file** for ALL AI coding agents (Claude Code, OpenAI Codex, Google Antigravity, Cursor, GitHub Copilot) and human contributors working in this repository.
>
> Tool-specific files (`CLAUDE.md`, `GEMINI.md`, `.cursor/rules/*`, `.github/copilot-instructions.md`, `.agents/rules/*`) are thin signposts pointing here. **Never duplicate or fork rules inside tool-specific files.**

---

## 1. Mandatory Startup Protocol (Before Planning or Editing)

Every AI agent starting work in this repository MUST follow this sequence:

1. **Read the Map**: Skim [`ARCHITECTURE.md`](ARCHITECTURE.md) and the boundary `README.md` of every folder you plan to touch.
2. **Check Status & Delete-Zone**: Read [`docs/STATUS.md`](docs/STATUS.md) for current milestone, active blockers, and intentionally removed paths (do NOT recreate items in the delete-zone).
3. **Check Placement, Style & UI Rules**: Consult [`docs/FILE_PLACEMENT.md`](docs/FILE_PLACEMENT.md) before creating any file or folder, [`docs/CODING_STYLE.md`](docs/CODING_STYLE.md) before writing Rust/TypeScript/SQL/tests, and [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md) before touching any React component or CSS.
4. **Verify Against Code & Decisions**: Check relevant ADRs in [`docs/adr/README.md`](docs/adr/README.md) and [`docs/IPC_CONTRACTS.md`](docs/IPC_CONTRACTS.md) when crossing the Rust/UI boundary. Treat docs as context — always verify concrete facts against live code, tests, and Git.

---

## 2. The 5 Hard Architectural & Privacy Invariants

Violating any of these requires stopping and getting explicit user approval + a new ADR:

1. **Zero-Cloud Network Law** ([ADR-0003](docs/adr/0003-pluggable-local-ai-zero-cloud.md))
   - Zero telemetry, zero analytics, zero cloud LLM/STT/embedding calls, zero remote vector DBs.
   - Any optional HTTP inference client MUST pass loopback validation (`127.0.0.1`, `::1`, or local Unix socket only). Non-loopback endpoints are hard-rejected.
2. **Hexagonal Dependency Direction** ([ADR-0001](docs/adr/0001-rust-core-tauri-react-stack.md))
   - `crates/khairn-domain` imports **zero** sibling `khairn-*` crates, **zero** I/O, **zero** SQLite, **zero** PipeWire/HTTP, and **zero** Tauri types.
   - Adapter crates depend on `khairn-domain` traits — never on another adapter's concrete implementation.
   - Frontend enforces one-way Feature-Sliced Design: `styles`/`shared` -> `entities` -> `features/*` -> `app`. Zero cross-feature imports. Zero `@tauri-apps/api` imports outside `apps/desktop/src/shared/api/`.
3. **Non-Destructive User Shorthand Law** ([ADR-0005](docs/adr/0005-priority-scheduler-layered-notes.md))
   - Layer 0 (`shorthand_blocks`) is user-owned ground truth. AI pipelines MUST ONLY read Layer 0 and write Layer 1 (`enhanced_blocks`) with linked provenance and diff ops.
4. **Grounded Citations Law** ([ADR-0004](docs/adr/0004-sqlite-hybrid-rag-fts5-vec.md))
   - Every Context Card and Live Q&A factual claim must attach structured `Citation` records pointing to real local chunks or transcript segments. If evidence is missing, explicitly state it was not found.
5. **Zero-Allocation Real-Time Audio Callback Law** ([ADR-0002](docs/adr/0002-pipewire-dual-channel-audio.md))
   - Real-time PipeWire/audio capture callbacks MUST NOT allocate on the heap, lock mutexes, perform disk/network I/O, or write logs. Push PCM samples into pre-allocated lock-free ring buffers only.

---

## 3. Quick File-Placement Routing (Full Table: [`docs/FILE_PLACEMENT.md`](docs/FILE_PLACEMENT.md))

| You are adding... | Put it in... | Naming |
|---|---|---|
| Domain entity, ID, error, or port trait | `crates/khairn-domain/src/` | `snake_case.rs` |
| PipeWire, CoreAudio Tap, echo-cancel, WAV replay | `crates/khairn-audio/src/` (`macos/` Swift sidecar) | `snake_case.rs` |
| VAD, `whisper.cpp`, streaming ASR | `crates/khairn-stt/src/` | `snake_case.rs` |
| Scheduler, loopback Ollama, `llama.cpp`, LiteRT-LM | `crates/khairn-inference/src/` | `snake_case.rs` |
| `inotify` watcher, doc parsers, chunker, RRF | `crates/khairn-rag/src/` | `snake_case.rs` |
| Layered note AST, diff ops, synthesis prompts | `crates/khairn-notes/src/` | `snake_case.rs` |
| SQLite migrations, `FTS5`, `sqlite-vec`, XDG paths | `crates/khairn-storage/src/` | `snake_case.rs` / `NNNN_desc.sql` |
| Tauri command handlers & event emitters | `apps/desktop/src-tauri/src/` | `snake_case.rs` |
| Feature UI, hooks, feature store | `apps/desktop/src/features/<feature>/` | `PascalCase.tsx` / `useCamelCase.ts` |
| Shared domain display components/types | `apps/desktop/src/entities/` | `PascalCase.tsx` / `kebab-case.ts` |
| Typed Tauri IPC wrappers | `apps/desktop/src/shared/api/` | `kebab-case.ts` |
| Pure UI design-system primitives | `apps/desktop/src/shared/ui/` | `PascalCase.tsx` |
| Headless eval/debug CLI commands | `apps/cli/src/` | `snake_case.rs` |
| Cross-crate integration tests / fixtures | `tests/integration/`, `tests/fixtures/` | `snake_case.rs` |
| Architectural decisions | `docs/adr/` | `NNNN-kebab-title.md` |

**Forbidden directories & files**: Never create `utils/`, `helpers/`, `common/`, `misc/`, `shared/misc/`, `temp/`, root-level scratch files, `package-lock.json`, or `yarn.lock` (`pnpm` is mandatory). Give every module a domain-specific name.

---

## 4. Core Coding Style & Design Summary

- **Rust**: `#![forbid(unsafe_code)]` by default (`unsafe` isolated to FFI adapters with `// SAFETY:` comments). Use `thiserror` in `crates/*` (never `anyhow` in library APIs). Zero `.unwrap()` / `.expect()` in production paths. Structured `tracing` logs with `skip(...)` on transcripts, notes, and PCM audio.
- **TypeScript / React**: Use **`pnpm`** exclusively. `strict: true`, `noUncheckedIndexedAccess: true`, zero `any`. Named exports only (no `export default` except tool configs). All Tauri IPC calls strictly wrapped in `apps/desktop/src/shared/api/`.
- **UI & Tactile Instrument Design** ([`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md)): Warm Chalk / Matte Graphite tokens from `styles/tokens.css`, semantic Khairn logo colors (periwinkle, sage, lavender, coral), borderless hairline canvas, `56px` collapsible rail, Floating Frosted Pebble Dock, Right Rail hidden when idle, local font stacks only (zero Google Fonts), zero empty-state boxes during calls.
- **SQL**: Forward-only numbered migrations, `WAL` + `foreign_keys = ON`, parameterized queries only, UTC epoch milliseconds (`INTEGER NOT NULL`).
- **Tests**: Co-locate unit tests (`#[cfg(test)] mod tests`, `*.test.ts(x)`). All default tests MUST pass offline with zero mic, GPU, or network required (`WavReplayAudioAdapter` + `Mock*Engine`).

---

## 5. Living Docs Update Rules & Definition of Done

Before declaring any task finished:

1. **Structural change** (new crate, feature, boundary, or data flow) -> update [`ARCHITECTURE.md`](ARCHITECTURE.md) and the affected folder's `README.md` in the same change.
2. **IPC command or event change** -> update [`docs/IPC_CONTRACTS.md`](docs/IPC_CONTRACTS.md) in the same change.
3. **Hard-to-reverse decision or dependency choice** -> add an ADR in [`docs/adr/`](docs/adr/) and index it in [`docs/adr/README.md`](docs/adr/README.md).
4. **Milestone, blocker, or intentional deletion** -> update [`docs/STATUS.md`](docs/STATUS.md) (including the delete-zone table).
5. **Verification**: Run relevant tests/lints/typechecks (once code exists) and report exact commands + outcomes. Use Conventional Commits (`feat(audio): ...`, `fix(rag): ...`, `chore(arch): ...`, `docs(adr): ...`).

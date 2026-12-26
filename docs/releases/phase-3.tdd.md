# Phase 3 TDD Evidence Report (`docs/releases/phase-3.tdd.md`)

**Date**: 2026-12-26
**Phase**: Phase 3 — Loopback Ollama & `llama.cpp` Adapters, 4-Tier Scheduler Execution, Revisioned Hybrid Notes & Calm Settling Diff Wash

## 1. User Journeys Covered

1. As a privacy-focused user, Khairn connects strictly to loopback-only local inference servers (`127.0.0.1`, `::1`, or absolute `unix:///`) and hard-rejects cloud, LAN, wildcard, and hostname URLs at the socket layer (zero DNS, zero TLS).
2. As a user with a local GGUF model, `llama.cpp` runs via explicit argv with GPU offloading tuned per `Lite` / `Balanced` / `Pro` profile and strips EOS tokens cleanly.
3. As a user taking shorthand notes during a meeting, Khairn expands bullets using the versioned prompt (`shorthand_enhance_prompt.md`), increments Layer 1 revisions (`0 -> 1 -> 2`), aligns leading/mid/trailing AI insertions via `DiffOp`, supports cooperative `P1` cancellation, and **never mutates Layer 0 shorthand**.
4. As a user configuring Khairn, I can choose `Lite` / `Balanced` / `Pro`, inspect active runtime status (`khairn://models/status`), and see gentle inline diff washes settle automatically (respecting `prefers-reduced-motion`).

## 2. RED → GREEN Test Specification

| # | What is guaranteed | Test / File | RED Evidence | GREEN Evidence |
|---|---|---|---|---|
| 1 | `parse_loopback_target` parses TCP `SocketAddr` + `base_path` & Unix socket; rejects cloud/LAN/localhost | `crates/khairn-inference/src/loopback_guard.rs` | Verified pre-implementation | `PASS` |
| 2 | `OllamaLoopbackAdapter` rejects remote URLs, executes real loopback TCP `/api/generate` & `/api/embeddings`, enforces 4 MiB response cap & rejects HTTP 500 | `crates/khairn-inference/src/ollama_loopback_adapter.rs` | Stub returned `Failed("not implemented")` (fixed TCP coalesced write + `shutdown(Write)` after observing RST on macOS) | `PASS` |
| 3 | `build_llama_args` tunes `-ngl` (`0` / `24` / `99`) with explicit argv; `parse_llama_cpp_stdout` strips EOS markers; missing GGUF returns `ModelNotInstalled` | `crates/khairn-inference/src/llama_cpp_adapter.rs` | `FAILED` (`build_llama_args`, `parse_llama_cpp_stdout`) | `PASS` |
| 4 | `resolve_llm_engine` chooses `MockLlmEngine` when unset, profile-matched `OllamaLoopbackAdapter` when loopback set, rejects cloud URLs | `crates/khairn-inference/src/runtime_router.rs` | `FAILED` (all 3 router tests) | `PASS` |
| 5 | `InferenceScheduler` exposes `check_cancelled()` and per-tier `SchedulerSnapshot` | `crates/khairn-inference/src/scheduler.rs` | Unit test | `PASS` |
| 6 | `compute_inline_diff` preserves anchor words across leading, mid-sentence, and trailing AI insertions | `crates/khairn-notes/src/diff_ops.rs` | Verified with new test | `PASS` |
| 7 | `next_revision` increments `0 -> 1 -> 2` and `synthesize_meeting_notes` honors cooperative cancellation | `crates/khairn-notes/src/note_ast.rs` | Compile-time fix (`FnMut`) + stubbed empty Vec | `PASS` |
| 8 | End-to-end replay -> STT -> SQLite -> real loopback Ollama rev1 & rev2 -> byte-for-byte Layer 0 immutability -> Markdown export | `tests/integration/replay_to_notes_test.rs` | Integration test | `PASS` |
| 9 | `HybridNotesCanvas` shows `data-revision`, calm `Enhancing…` status, and `Remove bullet` action | `apps/desktop/src/features/hybrid-notes/components/HybridNotesCanvas.test.tsx` | `FAILED` | `PASS` |
| 10 | `SettingsView` shows `Active runtime: mock-local`, switches `Hardware profile`, and rejects non-loopback endpoint | `apps/desktop/src/features/models-settings/components/SettingsView.test.tsx` | `FAILED` (`Unable to find /mock-local/`) | `PASS` |

## 3. ECC Review Audit Summary (`rust-reviewer`, `react-reviewer`, `security-reviewer`)

- **Security (`security-reviewer`)**:
  - `OllamaLoopbackAdapter` connects exclusively via verified loopback `SocketAddr` or Unix socket — zero DNS lookup, zero TLS, zero external HTTP crate.
  - Hard 4 MiB response cap (`MAX_RESPONSE_BYTES`) prevents unbounded memory allocation from a misbehaving local server.
  - `LlamaCppEngine` executes explicit argv (`Command::args`) — zero shell interpolation.
- **Rust (`rust-reviewer`)**:
  - Zero `unsafe`, zero `.unwrap()` / `.expect()` in production paths, `tracing::instrument(skip(...))` redacting prompts & completions, zero Clippy warnings (`-D warnings`).
  - Coalesced single-buffer HTTP write avoids Nagle/RST edge cases on macOS loopback TCP.
- **React (`react-reviewer`)**:
  - Synced `endpointDraft` in `SettingsView` via `useEffect([settings.loopbackEndpoint])` to avoid stale prop state.
  - Added `clearTimeout` cleanup on the 1.8s debounced auto-enhance timer and `let active = true;` guards on `onModelsStatus` / `getModelsStatus`.
  - Added `prefers-reduced-motion`-safe `@keyframes khairn-diff-settle`.
- **Known gaps (Phase 4/5)**:
  - Live `llama.cpp` GGUF execution and real `ollama serve` testing require a local model download on the user's Linux/macOS host.
  - Dense vector retrieval (`sqlite-vec`) and proactive Context Cards land in Phase 4.

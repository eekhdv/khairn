# Project Status & Delete-Zone (`docs/STATUS.md`)

> **Living Docs Role: STATUS** — Tracks current phase, roadmap milestones, active blockers, and intentionally removed paths (so AI agents do not recreate them).

**Last Updated**: 2026-12-31
**Current Phase**: **v0.7.0 Ready** (Recording Pause/Resume, pure-Rust remote speaker diarization, and zero-cloud local calendar sync)

---

## 1. Milestone Roadmap

| Phase | Goal | Status | Exit Gate |
|---|---|---|---|
| **Phase 0** | Deep concept analysis, `khairn` identity, Calm HIG design system, `ARCHITECTURE.md`, ADRs `0001`–`0006`, folder hierarchy (incl. `meeting-history`), multi-LLM governance | **Complete** | Clean baseline Git commit; zero stale `foresight-*` refs |
| **Phase 1** | Bootstrap Cargo workspace (`khairn-domain`, `audio`, `stt`, `inference`, `rag`, `notes`, `storage`, `cli`, `desktop`, `integration-tests`) + Tauri v2 shell + React/`pnpm` Calm HIG scaffold + `Mock*Engine` & `WavReplayAudioAdapter` + saved-by-default audio setting | **Complete** | `cargo build/clippy/test --workspace --offline` (33/33 passed), `khairn replay-demo`, `pnpm typecheck/test/build` (8/8 passed) |
| **Phase 2** | Linux `PipeWire` dual-channel adapter + topology probe, stereo WAV recording writer, streaming `Partial`→`Final` `TranscriptStabilizer` + `whisper.cpp` adapter, path-traversal hardened storage + `delete_meeting`, Tauri tracing & events, `meeting-history` archive review UI, boundary script, GitHub Actions CI, Developer Quickstart README | **Complete** | `check-boundaries.sh` (7/7), `cargo fmt/clippy/test` (44/44 passed, 0 warnings), `pnpm typecheck/test/build` (12/12 passed), `docs/releases/phase-2.tdd.md` |
| **Phase 3** | Socket-level loopback **`Ollama`** adapter (`TcpStream`/`UnixStream`, 4 MiB cap) + **`llama.cpp`** argv adapter + `RuntimeRouter`/`RuntimeStatus` + versioned prompt + word-aligned `DiffOp` + revisioned `synthesize_meeting_notes` with `P1` cooperative cancellation + calm settling diff wash + `SettingsView` profile selector + CLI `--endpoint`/`--model` | **Complete** | `check-boundaries.sh` (7/7), `cargo fmt/clippy/test` (57/57 passed, 0 warnings, real loopback TCP test), `pnpm typecheck/test/build` (13/13 passed), `docs/releases/phase-3.tdd.md` |
| **Phase 4** | Local RAG (`FTS5` + safe dense cosine vector blobs + RRF pruning/reranking, migration `0002`, `embedding_index_meta`, MD/TXT/HTML/`.ics`/PDF/DOCX parsers, safe scanner/change tracker, proactive `ContextCardGate`, grounded Live Q&A, Tauri IPC + CLI `rag-demo`, Knowledge/Cards/Q&A UI, golden eval suite) | **Complete** | `check-boundaries.sh` (7/7), `cargo fmt/clippy/test` (75/75 passed, 0 warnings), `pnpm typecheck/test/build` (19/19 passed), `rag_eval_test` gates green, `docs/releases/phase-4.tdd.md` |
| **Phase 5** | **`LiteRT-LM`** (`Gemma 4` + `EmbeddingGemma 2`), Linux packaging (`.deb`, `AppImage`, zero-network Flatpak, `.desktop`, AppStream XML), Secret Service (`secret-tool` stdin), **image & slide multimodal indexing** (`.pptx`/`.odp`/`.png`/`.jpg`/`.webp`/`.svg`), hardware profile auto-detection | **Complete** | `check-boundaries.sh` (7/7), `verify-linux-packaging.sh` (PASS), `cargo fmt/clippy/test` (93/93 passed, 0 warnings), `pnpm typecheck/test/build` (19/19 passed), `docs/releases/phase-5.tdd.md` |
| **UX & Quick Notes** | WCAG 2.2 AA contrast & token fixes, native `<dialog>` focus trapping, destructive `ConfirmDialog` & Undo toast, keyboard-expandable citations, responsive overlay rails (`320px` & 200% zoom), pre-meeting draft preservation, and always-on-top floating **Quick Notes** companion window (enabled by default, Settings switch) | **Complete** | `check-boundaries.sh`, `cargo clippy/test`, `tsc/vitest/vite build`, WCAG contrast check, live browser verification |
| **v0.3.0 Redesign & Polish** | Pure neutral light/dark theme (`ADR-0008`), hero recording stage (`⌘R`/`Ctrl+R`, waveform, custom audio source popover), unified title + multiline notes card with inline transcript footer, instant `< 50 ms` Stop, non-blocking queued `.md` export, short-clip/refusal summary guard, macOS `v0.3.0` `.dmg` | **Complete** | `check-boundaries.sh` (7/7), `cargo fmt/clippy/test`, `tsc/vitest` (22/22, 50/50), `vite build`, browser check, GitHub release `v0.3.0` |
| **v0.4.0** | Native local embeddings: `llama-embedding` with `EmbeddingGemma` (`Q8_0`), bundled packs, and auto-reindex on model change ([#1](https://github.com/eekhdv/khairn/issues/1), [#2](https://github.com/eekhdv/khairn/issues/2), [#3](https://github.com/eekhdv/khairn/issues/3)) | **Complete** | `check-boundaries.sh` (7/7), `cargo fmt/clippy/test` (124/124 passed, 0 warnings), `pnpm typecheck/test/build` (22/22, 51/51), `docs/releases/v0.4.0.tdd.md` |
| **v0.5.0** | Fast EN/RU speech backend: benchmark `tinyasr`, `Parakeet TDT 0.6B v3`, and `whisper.cpp` (`ADR-0009`), wire `tinyasr` streaming into Lite and Balanced packs ([#4](https://github.com/eekhdv/khairn/issues/4), [#5](https://github.com/eekhdv/khairn/issues/5)) | **Complete** | `check-boundaries.sh` (7/7), `cargo fmt/clippy/test` (148/148 passed, 0 warnings in Khairn crates), `pnpm typecheck/test/build` (22/22, 52/52), `docs/releases/v0.5.0.tdd.md` |
| **v0.6.0** | Metadata-only call detection, Auto-Record state machine, 3-state system tray, floating call toast, staged WAV discard, and tactile Warm Chalk / Matte Graphite UI redesign (`ADR-0010`, `ADR-0011`, [#6](https://github.com/eekhdv/khairn/issues/6)) | **Complete** | `check-boundaries.sh`, `verify-*-packaging.sh`, `cargo fmt/clippy/test`, `pnpm typecheck/test/build`, `docs/releases/v0.6.0.tdd.md` |
| **v0.7.0** | Recording Pause/Resume with stream release, pure-Rust `tract-onnx` remote speaker diarization + rename, and zero-cloud local calendar sync (`ADR-0012`, `ADR-0013`, [#7](https://github.com/eekhdv/khairn/issues/7), [#8](https://github.com/eekhdv/khairn/issues/8)) | **Complete** | `check-boundaries.sh`, `verify-*-packaging.sh`, `cargo fmt/clippy/test`, `pnpm typecheck/test/build`, `docs/releases/v0.7.0.tdd.md` |
| **v0.8.0** | Custom summary templates, faster long-meeting review, and monthly/yearly calendar recurrence | Planned | Separate ADR if new dependency introduced |

---

## 2. Locked-In Decisions (Resolved Pre-Phase 1)

- **Identity**: `khairn` (`kh` *Khadiev* + `cairn` calm/harmony). Desktop ID `dev.khairn.App`. Event prefix `khairn://`.
- **Package manager**: **`pnpm`** exclusively (`pnpm-lock.yaml`, pinned `pnpm@10.34.5`).
- **Capture trigger**: Manual **Start / Stop** in v1; auto-detection post-v1.
- **Audio retention**: **Saved locally by default** (`retain_audio_by_default = true`), globally configurable, individually deletable per meeting (canonicalized containment inside `recordings_dir`).
- **Inference rollout**: `Mock*Engine` -> loopback `Ollama` -> `llama.cpp` -> `LiteRT-LM`.
- **Speaker diarization**: Dual-channel (`SelfUser` / `RemoteParticipants`) in v1; multi-speaker remote diarization deferred post-v1.
- **Multimodal RAG**: Text docs in v1; **image & slide indexing** on Phase 5 roadmap (day-1 `modality` column in schema).
- **UI**: Calm minimalist HIG + Foresight design system ([`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md), [ADR-0006](adr/0006-calm-minimalist-hig-design-system.md)) with dedicated `meeting-history` slice.

---

## 3. Active Environment Notes

- **Development host**: Phase 0–5 built and verified on **macOS (arm64)** using `rustup` stable (`rustc 1.101.0`, `/opt/homebrew/opt/rustup/bin`) and `node v22.23.4` / `pnpm 10.34.5`. Live Linux PipeWire, WebKitGTK, `.deb`/AppImage/Flatpak builds, `secret-tool`, `whisper.cpp`, `llama.cpp`, `LiteRT-LM`, and `ollama serve` smoke tests run on a Linux host with local models installed.
- **Follow-up quality tooling**: Consider adding `eslint-plugin-react-hooks` and coverage packages (`@vitest/coverage-v8`, `cargo-llvm-cov`) in Phase 4.

---

## 4. Delete-Zone (Intentionally Removed / Forbidden Concepts)

Do **not** create or re-introduce items listed here without an approved ADR superseding the cited decision.

| Path or Concept | Why Excluded / Removed | Canonical Replacement | Revisit Condition |
|---|---|---|---|
| `crates/foresight-*` & `foresight://` identifiers | Project renamed to `khairn` | `crates/khairn-*` & `khairn://` | Never |
| `package-lock.json` / `yarn.lock` | `pnpm` is the sole canonical JS package manager | `pnpm-lock.yaml` | Never |
| Cloud LLM / STT fallback clients | Violates Zero-Cloud Network Law ([ADR-0003](adr/0003-pluggable-local-ai-zero-cloud.md)) | Local runtimes + loopback-only guard | Never (fundamental product invariant) |
| Meeting bot / headless browser call joiner | Violates botless capture thesis ([ADR-0002](adr/0002-pipewire-dual-channel-audio.md)) | PipeWire mic + sink monitor | Never |
| Single mutable note field overwritten by AI | Destroys user shorthand intent ([ADR-0005](adr/0005-priority-scheduler-layered-notes.md)) | Layer 0 `shorthand_blocks` + Layer 1 `enhanced_blocks` | Never |
| Neon/purple AI gradients, dense toolbars, empty sidebars | Violates Cairn calm HIG philosophy ([ADR-0006](adr/0006-calm-minimalist-hig-design-system.md)) | [`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md) tokens & progressive disclosure | Never |
| Generic `utils/`, `helpers/`, `common/`, `misc/` folders | Causes AI agents to dump unrelated code | Domain-specific modules per [`FILE_PLACEMENT.md`](FILE_PLACEMENT.md) | Never |
| External vector DB daemon (Qdrant/Chroma/Postgres) | Unnecessary ops burden on desktop ([ADR-0004](adr/0004-sqlite-hybrid-rag-fts5-vec.md)) | Embedded SQLite `FTS5` + `sqlite-vec` | Only if single-user corpus exceeds 500k chunks |

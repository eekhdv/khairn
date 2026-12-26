# Khairn (`khairn`)

A calm, minimalist, **100% on-device meeting & knowledge companion for Linux** — inspired by **Google AI Edge Foresight** and Apple's Human Interface Guidelines.

> **Name**: **`khairn`** = **`kh`** (*Khadiev*) + **`cairn`** (a balanced stack of stones marking a trail — a metaphor for calm, clarity, and harmony).

- **Zero meeting bots**: Intentional **manual Start / Stop** capture (call auto-detection planned post-v1) using **PipeWire** microphone (`SelfUser`) + system sink monitor (`RemoteParticipants`).
- **Zero cloud**: Audio, transcripts, personal files, embeddings, and LLM inference never leave your machine.
- **Audio saved locally by default**: Stored under `$XDG_DATA_HOME/khairn/recordings/`, globally configurable (transcribe-and-discard option), and deletable per meeting without losing notes or transcripts.
- **Hybrid note-taking**: Type quick shorthand bullets during a meeting; local AI expands them with a calm inline diff wash without ever overwriting your text.
- **Local RAG & proactive Context Cards**: Index local PDFs, DOCX, Markdown, HTML bookmarks, `.ics` files, **slides (`.pptx`, `.odp`)**, and **images (`.png`, `.jpg`, `.webp`, `.svg`)** into embedded SQLite (`FTS5` + safe dense cosine vector blobs fused via RRF) for citation-backed Context Cards and Live Q&A.
- **Calm, minimalist workspace**: Dedicated [`meeting-history`](apps/desktop/src/features/meeting-history/README.md) archive slice, collapsible rail, `68ch` notes sanctuary, and on-demand Context Rail hidden when idle.

> **Current status**: **Phase 5 Complete (v1.0 Feature-Complete)** — PipeWire dual-channel capture, streaming STT stabilizer + `whisper.cpp`, loopback Ollama + `llama.cpp` + `LiteRT-LM`, hybrid multimodal RAG + proactive Context Cards + grounded Q&A, Secret Service, hardware auto-detection, and Linux packaging manifests (`.desktop`, AppStream XML, zero-network Flatpak, `.deb`/AppImage). See [`docs/STATUS.md`](docs/STATUS.md).

---

## Developer Quickstart

Prerequisites: **Rust stable** (`cargo`, `clippy`, `rustfmt`), **Node.js 22+**, and **`pnpm`** (via Corepack). All default checks run **100% offline** with zero mic, GPU, or model weights required.

```bash
# 1. Verify architecture, privacy, governance & Linux packaging manifests
./scripts/check-boundaries.sh
./scripts/verify-linux-packaging.sh

# 2. Frontend (strict pnpm)
cd apps/desktop
pnpm install --frozen-lockfile
pnpm typecheck && pnpm test && pnpm build
cd ../..

# 3. Rust workspace (offline tests, lints, formatting)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 4. Headless CLI smoke tests
cargo run -p khairn-cli -- probe
cargo run -p khairn-cli -- probe-audio
cargo run -p khairn-cli -- models
cargo run -p khairn-cli -- check-loopback http://127.0.0.1:11434
cargo run -p khairn-cli -- rag-demo tests/fixtures/rag-golden "What is the enterprise SLA uptime target?"
cargo run -p khairn-cli -- replay-demo
```

---

## Documentation Map

| Document | Purpose |
|---|---|
| [`AGENTS.md`](AGENTS.md) | **Canonical Constitution** for all AI coding agents (Claude, Codex, Antigravity, Cursor, Copilot) & contributors |
| [`ARCHITECTURE.md`](ARCHITECTURE.md) | System architecture, Mermaid diagrams, hexagonal crate DAG, data model, "Find X" table |
| [`docs/CONCEPT_ANALYSIS.md`](docs/CONCEPT_ANALYSIS.md) | Deep teardown of Google AI Edge Foresight, Linux adaptation matrix, v1 vs. roadmap |
| [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md) | Calm minimalist HIG + Foresight UI layout, tokens, typography, and anti-patterns |
| [`docs/FILE_PLACEMENT.md`](docs/FILE_PLACEMENT.md) | Exact folder & naming rules for every file type |
| [`docs/CODING_STYLE.md`](docs/CODING_STYLE.md) | Rust, TypeScript/React, `pnpm`, SQL, and testing DO/DON'T conventions |
| [`docs/IPC_CONTRACTS.md`](docs/IPC_CONTRACTS.md) | Tauri command/event schemas (`khairn://`) & structured error envelope |
| [`docs/STATUS.md`](docs/STATUS.md) | Current phase, roadmap, blockers, and delete-zone |
| [`docs/adr/README.md`](docs/adr/README.md) | Architecture Decision Records (`0001`–`0006`) |

---

## Working With Any AI Coding Assistant

This repo enforces one unified rulebook across tools so every assistant places files, writes code, and designs UI identically:

- **OpenAI Codex / general agents**: reads `AGENTS.md`
- **Claude Code**: reads `CLAUDE.md` -> points to `AGENTS.md`
- **Google Antigravity / Gemini**: reads `GEMINI.md` & `.agents/rules/coding-standards.md` -> points to `AGENTS.md`
- **Cursor**: reads `.cursor/rules/00-constitution.mdc` -> points to `AGENTS.md`
- **GitHub Copilot**: reads `.github/copilot-instructions.md` -> points to `AGENTS.md`

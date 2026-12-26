# ADR-0001: Use Rust Modular Workspace + Tauri v2 + React 19/TypeScript (`pnpm`)

**Date**: 2026-12-26
**Status**: accepted
**Deciders**: Project owner, Lead Architect

## Context

**Khairn** (`khairn`) requires low-latency, real-time audio capture, native C/C++ bindings for on-device ML runtimes (`whisper.cpp`, `llama.cpp`, `LiteRT-LM`), embedded SQLite with vector extensions, low idle RAM footprint on Linux laptops, and a calm minimalist desktop UI with inline diff animations. It also needs a clean headless CLI for automated evaluation and CI testing without launching a window.

## Decision

We build the core engine as a modular **Rust Cargo workspace** (`crates/khairn-*`) following Hexagonal Architecture, wrap it in a thin **Tauri v2** desktop shell (`apps/desktop/src-tauri`) with a **React 19 + TypeScript** frontend (`apps/desktop/src`, managed strictly with **`pnpm`**), and expose a sibling **headless CLI** (`apps/cli`, package `khairn-cli`).

## Alternatives Considered

### Alternative 1: Flutter + Dart + C++ FFI (mirroring Google Foresight macOS)
- **Pros**: Closest to Google's original macOS codebase; unified widget library across desktop/mobile.
- **Cons**: Heavier Linux GTK embedding quirks, smaller ecosystem for `PipeWire`/`sqlite-vec`/document parsers, weaker AI coding-assistant ergonomics compared to Rust + TS.
- **Why not**: Rust provides stronger memory/concurrency safety for real-time audio callbacks and multi-threaded inference scheduling, plus native ecosystem support for Linux system tooling.

### Alternative 2: Electron + Python Sidecar
- **Pros**: Fast initial prototyping; abundant Python ML libraries.
- **Cons**: High idle memory (hundreds of MB before loading any AI model), brittle Python environment packaging across Linux distros, slower IPC for real-time audio/transcription.
- **Why not**: Poor resource budget for an app whose entire value proposition is running local AI models alongside Zoom/Meet on user laptops.

## Consequences

### Positive
- Single strongly-typed core shared by desktop UI and headless CLI/evals.
- Low binary size and minimal idle RAM footprint on Linux.
- Compile-time enforcement of hexagonal crate boundaries and deterministic JS installs via `pnpm-lock.yaml`.

### Negative
- Two primary languages (Rust + TypeScript) and an explicit IPC contract layer (`docs/IPC_CONTRACTS.md`).
- WebKitGTK rendering differences across Linux distros require periodic smoke checks.

### Risks
- Rust compile times can grow as native C/C++ ML crates are added; mitigate via feature flags (`pipewire`, `llama-cpp`, `litert`, `whisper-cpp`) and mock adapters for fast unit tests.

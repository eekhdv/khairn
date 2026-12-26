<div align="center">
  <img src="docs/assets/khairn-logo.png" width="136" alt="Khairn logo" />
  <h1>Khairn</h1>
  <p>A local meeting and knowledge companion for Linux. Captures PipeWire audio, writes transcripts, expands shorthand notes, and answers questions from your files without sending data off your machine.</p>

  <p>
    <img src="https://img.shields.io/badge/Rust-1.88%2B-3a3a3a?style=flat-square&logo=rust" alt="Rust 1.88+" />
    <img src="https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Audio-PipeWire-5c7c66?style=flat-square" alt="PipeWire" />
    <img src="https://img.shields.io/badge/Network-Local%20only-4f6356?style=flat-square" alt="Local only" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-6b7280?style=flat-square" alt="MIT License" /></a>
  </p>

  <p>
    <a href="#quick-start">Quick start</a> &middot;
    <a href="#what-it-does">What it does</a> &middot;
    <a href="#local-runtimes">Local runtimes</a> &middot;
    <a href="#cli">CLI</a> &middot;
    <a href="#linux-packaging">Linux packaging</a> &middot;
    <a href="#architecture">Architecture</a> &middot;
    <a href="#contributing">Contributing</a>
  </p>
</div>

## Why Khairn exists

Most meeting note apps expect you to invite a bot into your call or upload private audio to a cloud server, and very few care about Linux desktop audio. Khairn records directly from your PipeWire microphone and sink monitor, runs speech recognition and language models on your own hardware, and keeps every citation tied to a real transcript line or local file.

The name combines `kh` (from Khadiev) with `cairn`, the small stack of stones people leave along a trail. The app follows the same idea: quiet when you do not need it, grounded in real sources when you do.

## What it does

| Area | Behavior |
| --- | --- |
| Dual-channel audio | Manual start and stop over PipeWire, separating your microphone (`SelfUser`) from system playback (`RemoteParticipants`). Recordings save locally under `$XDG_DATA_HOME/khairn/recordings/` by default, can be turned off globally, and can be deleted per meeting without removing transcripts or notes. |
| Layered notes | Your shorthand stays untouched in its own layer. Local AI writes expanded drafts and word-level inline diffs into a separate layer, so nothing overwrites what you typed. |
| Local multimodal search | Indexes Markdown, TXT, PDF, DOCX, HTML, `.ics` calendars, PPTX/ODP slides, and PNG/JPEG/WEBP/SVG images inside one SQLite WAL database using `FTS5` lexical search plus dense vector cosine similarity fused with Reciprocal Rank Fusion. |
| Proactive Context Cards and Q&A | Context Cards appear in a collapsible right rail only when the conversation shifts onto something present in your files. Live Q&A cites exact spans (`L1-L4`, `Slide 3`, `Image`, `00:42`) and returns `"Not found in the current transcript or linked sources."` instead of guessing when nothing matches. |
| Meeting history | Dedicated archive view with cross-meeting full-text search, transcript review, Markdown export, and per-meeting audio deletion. |
| Zero-cloud policy | Remote model URLs are rejected by a loopback validator. Only `127.0.0.1`, `::1`, or local `unix:///` endpoints pass. The Flatpak manifest omits network sharing altogether. |

## Quick start

You need Rust stable (`rustup`, 1.88+), Node.js 22+, and `pnpm` (enabled via Corepack). Desktop builds on Linux also need Tauri GTK and WebKit libraries (`libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `pkg-config`).

All tests and CLI demos run completely offline without a microphone, GPU, or model weights.

### 1. Clone and check workspace invariants

```bash
git clone <your-repo-url>
cd khairn
./scripts/check-boundaries.sh
./scripts/verify-linux-packaging.sh
```

### 2. Run tests

```bash
cargo test --workspace

cd apps/desktop
corepack enable
pnpm install --frozen-lockfile
pnpm typecheck && pnpm test && pnpm build
cd ../..
```

### 3. Try the CLI

```bash
cargo run -p khairn-cli -- probe
cargo run -p khairn-cli -- probe-audio
cargo run -p khairn-cli -- models
cargo run -p khairn-cli -- check-loopback http://127.0.0.1:11434
cargo run -p khairn-cli -- rag-demo tests/fixtures/rag-golden "What is the enterprise SLA uptime target?"
cargo run -p khairn-cli -- replay-demo
```

### 4. Launch the desktop app

```bash
cd apps/desktop
pnpm tauri dev
```

### 5. Connect a real local model (optional)

Start Ollama on loopback, then enter `http://127.0.0.1:11434` under Settings:

```bash
ollama pull gemma4:e4b
ollama pull embeddinggemma
ollama serve
```

You can also place `.litertlm`, `.gguf`, or `whisper` model files inside `$XDG_DATA_HOME/khairn/models/` and run `khairn models` to confirm Khairn detects them.

## Local runtimes

| Runtime | Use case | Notes |
| --- | --- | --- |
| Built-in mock engines | Offline tests, CI, and UI preview | Deterministic replay, feature-hashed embeddings, no weights needed |
| Loopback Ollama | Fast local development | Enforced socket-level loopback guard, 4 MiB response cap, zero DNS or TLS |
| `llama.cpp` | Local GGUF models | Explicit argv subprocess across CPU, Vulkan, CUDA, or ROCm |
| `LiteRT-LM` | Local `Gemma 4` and `EmbeddingGemma 2` bundles | Discovers `.litertlm` files in `$XDG_DATA_HOME/khairn/models/` |

Khairn probes logical CPUs, RAM, and GPU drivers (`cuda`, `rocm`, `vulkan`, or `cpu`) to recommend a hardware profile:

| Profile | Typical machine | Default Ollama tag | Default LiteRT-LM file |
| --- | --- | --- | --- |
| Lite | Under 6 CPUs or under 12 GB RAM | `gemma4:e2b` | `gemma-4-e2b-it.litertlm` |
| Balanced | 6+ CPUs with 12 GB+ RAM | `gemma4:e4b` | `gemma-4-e4b-it.litertlm` |
| Pro | 12+ CPUs, or 24 GB+ RAM with GPU | `gemma4:12b` | `gemma-4-12b-it.litertlm` |

## CLI

`khairn-cli` builds the `khairn` binary for headless testing and scripting:

- `khairn probe` prints host OS, architecture, CPU count, RAM, GPU backend, and recommended profile.
- `khairn probe-audio` inspects Linux PipeWire or PulseAudio sources and echo-cancellation nodes.
- `khairn models [--dir <path>]` lists installed `.litertlm`, `.gguf`, and `whisper` model files with BLAKE3 prefixes.
- `khairn check-loopback <url>` verifies whether an inference endpoint passes the zero-cloud guard.
- `khairn rag-demo <path> <question>` indexes a local file or directory into an in-memory SQLite store and prints grounded citations.
- `khairn replay-demo [--endpoint <url>] [--model <tag>]` runs the synthetic audio to transcript to notes to Markdown flow.

## Linux packaging

Validate the `.desktop` entry, AppStream MetaInfo XML, and least-privilege Flatpak manifest on any OS:

```bash
./scripts/verify-linux-packaging.sh
```

Build `.deb` and `AppImage` artifacts on a Linux host:

```bash
./scripts/build-linux-packages.sh
```

The Flatpak manifest at `packaging/linux/flatpak/dev.khairn.App.yml` grants PipeWire (`xdg-run/pipewire-0`) and Secret Service (`org.freedesktop.secrets`) access while omitting network sharing.

## Architecture

Khairn uses a hexagonal Rust Cargo workspace paired with a Feature-Sliced Design React frontend (`apps/desktop/src`, managed with `pnpm`):

| Document | Contents |
| --- | --- |
| [`ARCHITECTURE.md`](ARCHITECTURE.md) | System boundaries, crate dependency graph, data model |
| [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md) | Layout zones, color tokens, typography, motion rules |
| [`docs/IPC_CONTRACTS.md`](docs/IPC_CONTRACTS.md) | Tauri commands, `khairn://` events, error envelope |
| [`docs/FILE_PLACEMENT.md`](docs/FILE_PLACEMENT.md) | Routing table for where every new file belongs |
| [`docs/CODING_STYLE.md`](docs/CODING_STYLE.md) | Rust, TypeScript, React, `pnpm`, and SQL conventions |
| [`docs/STATUS.md`](docs/STATUS.md) | Current status, roadmap, and removed concepts |
| [`docs/adr/README.md`](docs/adr/README.md) | Architecture decision records (`0001` through `0006`) |
| [`AGENTS.md`](AGENTS.md) | Shared contributor rules read by AI coding tools |

## Contributing

Read [`docs/FILE_PLACEMENT.md`](docs/FILE_PLACEMENT.md) and [`docs/CODING_STYLE.md`](docs/CODING_STYLE.md) before opening a pull request. The workspace enforces `#![forbid(unsafe_code)]`, bans `.unwrap()` and `.expect()` in Rust, isolates `@tauri-apps/api` inside `apps/desktop/src/shared/api/`, and uses `pnpm` as its only JavaScript package manager.

Before pushing, run:

```bash
./scripts/check-boundaries.sh
./scripts/verify-linux-packaging.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Live Linux testing on PipeWire, WebKitGTK, `.deb`/AppImage/Flatpak builds, and local GPU runtimes is especially helpful because recent builds were verified on macOS (arm64).

## License

MIT License. See [`LICENSE`](LICENSE) for details.

<div align="center">
  <img src="docs/assets/khairn-logo.png" width="136" alt="Khairn logo" />
  <h1>Khairn</h1>
  <p>A local meeting and knowledge companion for Linux and macOS. Captures dual-channel audio, writes transcripts, expands shorthand notes, and answers questions from your files without sending data off your machine.</p>

  <p>
    <img src="https://img.shields.io/badge/Rust-1.88%2B-3a3a3a?style=flat-square&logo=rust" alt="Rust 1.88+" />
    <img src="https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/OS-Linux%20%7C%20macOS%2014.2%2B-5c7c66?style=flat-square" alt="Linux and macOS 14.2+" />
    <img src="https://img.shields.io/badge/Network-Local%20only-4f6356?style=flat-square" alt="Local only" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-6b7280?style=flat-square" alt="MIT License" /></a>
  </p>

  <p>
    <a href="#quick-start">Quick start</a> &middot;
    <a href="#what-it-does">What it does</a> &middot;
    <a href="#downloads-and-packaging">Downloads</a> &middot;
    <a href="#local-runtimes">Local runtimes</a> &middot;
    <a href="#cli">CLI</a> &middot;
    <a href="#architecture">Architecture</a> &middot;
    <a href="#contributing">Contributing</a>
  </p>
</div>

## Why Khairn exists

Most meeting note apps expect you to invite a bot into your call or upload private audio to a cloud server, and very few care about Linux desktop audio or driver-free macOS capture. Khairn records directly from PipeWire on Linux or CoreAudio Process Tap (`CATapDescription`) on macOS 14.2+, runs speech recognition and language models on your own hardware, and keeps every citation tied to a real transcript line or local file.

The name combines `kh` (from Khadiev) with `cairn`, the small stack of stones people leave along a trail. The app follows the same idea: quiet when you do not need it, grounded in real sources when you do.

## What it does

| Area | Behavior |
| --- | --- |
| Dual-channel audio | Manual start and stop with PipeWire on Linux and CoreAudio Process Tap plus `AVAudioEngine` on macOS 14.2+, separating your microphone (`SelfUser`) from system playback (`RemoteParticipants`). Recordings save locally under your OS data directory (`$XDG_DATA_HOME/khairn/recordings/` or `~/Library/Application Support/dev.khairn.khairn/recordings/`) by default, can be turned off globally, and can be deleted per meeting without removing transcripts or notes. |
| Layered notes | Your shorthand stays untouched in its own layer. Local AI writes expanded drafts and word-level inline diffs into a separate layer, so nothing overwrites what you typed. |
| Local multimodal search | Indexes Markdown, TXT, PDF, DOCX, HTML, `.ics` calendars, PPTX/ODP slides, and PNG/JPEG/WEBP/SVG images inside one SQLite WAL database using `FTS5` lexical search plus dense vector cosine similarity fused with Reciprocal Rank Fusion. |
| Proactive Context Cards and Q&A | Context Cards appear in a collapsible right rail only when the conversation shifts onto something present in your files. Live Q&A cites exact spans (`L1-L4`, `Slide 3`, `Image`, `00:42`) and returns `"Not found in the current transcript or linked sources."` instead of guessing when nothing matches. |
| Meeting history | Dedicated archive view with cross-meeting full-text search, transcript review, Markdown export, and per-meeting audio deletion. |
| OS key storage | Stores optional secrets via Secret Service (`secret-tool` stdin) on Linux and Keychain (`/usr/bin/security -i` stdin) on macOS so values never appear in command arguments. |
| Zero-cloud policy | Remote model URLs are rejected by a loopback validator. Only `127.0.0.1`, `::1`, or local `unix:///` endpoints pass. The Flatpak manifest omits network sharing altogether. |

## Downloads and packaging

GitHub Actions builds downloadable binaries on every push (`ci.yml`) and attaches versioned assets plus `SHA256SUMS.txt` on every `v*` tag (`release.yml`):

| Platform | Artifacts |
| --- | --- |
| macOS 14.2+ (Apple Silicon) | `Khairn_<version>_macos_arm64.dmg`, `Khairn_<version>_macos_arm64.app.tar.gz`, `khairn-cli_<version>_macos_arm64.tar.gz` |
| Linux (`x86_64`) | `khairn_<version>_amd64.deb`, `khairn_<version>_amd64.AppImage`, `khairn-cli_<version>_linux_x86_64.tar.gz` |

On macOS, pre-release builds are ad-hoc signed. If Gatekeeper blocks first launch, right-click `Khairn.app` and pick Open, or run:

```bash
xattr -dr com.apple.quarantine /Applications/Khairn.app
```

When you start a dual-channel recording on macOS 14.2+, the system prompts for Microphone and System Audio Recording access. Khairn does not request Screen Recording permission.

To build packages locally:

```bash
# macOS (builds Khairn.app, .app.tar.gz, .dmg, and khairn-cli)
./scripts/build-macos-packages.sh 0.1.0

# Linux (builds .deb and .AppImage)
./scripts/build-linux-packages.sh
```

Validate packaging manifests on either OS:

```bash
./scripts/verify-linux-packaging.sh
./scripts/verify-macos-packaging.sh
```

The Flatpak manifest at `packaging/linux/flatpak/dev.khairn.App.yml` grants PipeWire (`xdg-run/pipewire-0`) and Secret Service (`org.freedesktop.secrets`) access while omitting network sharing.

## Quick start

You need Rust stable (`rustup`, 1.88+), Node.js 22+, and `pnpm` (enabled via Corepack).

- On macOS 14.2+, Xcode Command Line Tools provide `swiftc` for the CoreAudio Process Tap helper.
- On Linux, desktop builds need `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, and `pkg-config`.

All tests and offline CLI demos run without a microphone, GPU, or model weights.

### 1. Clone and check workspace invariants

```bash
git clone <your-repo-url>
cd khairn
./scripts/check-boundaries.sh
./scripts/verify-linux-packaging.sh
./scripts/verify-macos-packaging.sh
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

### 3. Build the macOS audio helper and try the CLI

```bash
# macOS only (builds target/khairn-audio-tap)
./scripts/build-macos-audio-tap.sh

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

### 5. Connect local speech-to-text and models (optional)

On macOS with Homebrew, install `whisper-cpp` and `ollama`, then place a `ggml-*.bin` model inside `~/Library/Application Support/dev.khairn.khairn/models/`:

```bash
brew install whisper-cpp ollama
ollama pull gemma4:e2b
ollama pull embeddinggemma
ollama serve
```

In Settings, enter `http://127.0.0.1:11434` under Local model endpoint. On Linux, put `ggml-*.bin`, `.litertlm`, or `.gguf` files in `$XDG_DATA_HOME/khairn/models/` and run `khairn models` to confirm detection.

## Local runtimes

| Runtime | Use case | Notes |
| --- | --- | --- |
| Built-in mock engines | Offline tests, CI, and UI preview | Deterministic replay, feature-hashed embeddings, no weights needed |
| Loopback Ollama | Fast local development | Socket-level loopback guard, 4 MiB response cap, zero DNS or TLS |
| `llama.cpp` | Local GGUF models | Explicit argv subprocess across Metal, CUDA, ROCm, Vulkan, or CPU |
| `LiteRT-LM` | Local `Gemma 4` and `EmbeddingGemma 2` bundles | Discovers `.litertlm` files in your Khairn `models/` directory |

Khairn probes CPUs, RAM, and GPU drivers (`metal`, `cuda`, `rocm`, `vulkan`, or `cpu`) to recommend a hardware profile:

| Profile | Typical machine | Default Ollama tag | Default LiteRT-LM file |
| --- | --- | --- | --- |
| Lite | 8 GB Apple Silicon Mac, or under 6 CPUs / 12 GB RAM | `gemma4:e2b` | `gemma-4-e2b-it.litertlm` |
| Balanced | 16 GB Apple Silicon Mac, or 6+ CPUs with 12 GB+ RAM | `gemma4:e4b` | `gemma-4-e4b-it.litertlm` |
| Pro | 12+ CPUs, or 24 GB+ RAM with GPU (`metal`, `cuda`, `rocm`, `vulkan`) | `gemma4:12b` | `gemma-4-12b-it.litertlm` |

## CLI

`khairn-cli` builds the `khairn` binary for headless testing and scripting:

- `khairn probe` prints host OS, architecture, CPU count, RAM, GPU backend, and recommended profile.
- `khairn probe-audio` inspects Linux PipeWire/PulseAudio sources or macOS CoreAudio Process Tap support.
- `khairn models [--dir <path>]` lists installed `.litertlm`, `.gguf`, and `whisper` model files with BLAKE3 prefixes.
- `khairn check-loopback <url>` verifies whether an inference endpoint passes the zero-cloud guard.
- `khairn rag-demo <path> <question>` indexes a local file or directory into an in-memory SQLite store and prints grounded citations.
- `khairn replay-demo [--endpoint <url>] [--model <tag>]` runs the synthetic audio to transcript to notes to Markdown flow.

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
| [`docs/adr/README.md`](docs/adr/README.md) | Architecture decision records (`0001` through `0007`) |
| [`AGENTS.md`](AGENTS.md) | Shared contributor rules read by AI coding tools |

## Contributing

Read [`docs/FILE_PLACEMENT.md`](docs/FILE_PLACEMENT.md) and [`docs/CODING_STYLE.md`](docs/CODING_STYLE.md) before opening a pull request. The workspace enforces `#![forbid(unsafe_code)]`, bans `.unwrap()` and `.expect()` in Rust, isolates `@tauri-apps/api` inside `apps/desktop/src/shared/api/`, and uses `pnpm` as its only JavaScript package manager.

Before pushing, run:

```bash
./scripts/check-boundaries.sh
./scripts/verify-linux-packaging.sh
./scripts/verify-macos-packaging.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Live hardware testing on Linux PipeWire and macOS 14.2+ CoreAudio Process Tap is welcome in Issues.

## License

MIT License. See [`LICENSE`](LICENSE) for details.

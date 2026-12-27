<div align="center">
  <img src="docs/assets/khairn-logo.png" width="124" alt="Khairn logo" />
  <h1>Khairn</h1>
  <p>A local meeting and knowledge companion for Linux and macOS.<br />Records dual-channel audio, transcribes speech, writes summaries, and searches your files on your own hardware.</p>

  <p>
    <img src="https://img.shields.io/badge/macOS-14.2%2B%20Apple%20Silicon-7C8CE8?style=flat-square&labelColor=5B5852" alt="macOS 14.2+ Apple Silicon" />
    <img src="https://img.shields.io/badge/Linux-PipeWire%20x86__64-78C7A8?style=flat-square&labelColor=5B5852" alt="Linux PipeWire x86_64" />
    <img src="https://img.shields.io/badge/Inference-100%25%20local-4E6E63?style=flat-square&labelColor=5B5852" alt="100% local inference" />
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-C4B5FD?style=flat-square&labelColor=5B5852" alt="MIT License" /></a>
  </p>

  <p>
    <a href="#install">Install</a> &middot;
    <a href="#what-it-does">What it does</a> &middot;
    <a href="#local-models">Local models</a> &middot;
    <a href="#roadmap">Roadmap</a> &middot;
    <a href="#development">Development</a>
  </p>
</div>

Khairn records directly from your microphone and system playback without joining calls as a bot or uploading audio to a server. The name combines `kh` (from Khadiev) and `cairn`, a stack of trail stones.

## Install

Download the latest release from GitHub Releases:

- **macOS 14.2+ (Apple Silicon)**: `Khairn_<version>_macos_arm64.dmg`
- **Linux (`x86_64`)**: `khairn_<version>_amd64.deb` or `khairn_<version>_amd64.AppImage`

Open **Settings** (bottom of the left menu, or `Cmd+,`), pick **Lite**, **Balanced**, or **Pro**, and click **Install**. Khairn downloads the matching speech and text models into your local app data folder and skips files you already have.

<details>
<summary>First launch on macOS (ad-hoc signed pre-release)</summary>

<br />

If Gatekeeper warns on first launch, right-click `Khairn.app` and pick **Open**, or run:

```bash
xattr -dr com.apple.quarantine /Applications/Khairn.app
```

When you start your first dual-channel recording, macOS asks for Microphone and System Audio Recording permissions. Khairn does not ask for Screen Recording.

</details>

## What it does

- **Dual-channel audio**: Separates your mic (`You`) from system playback (`Remote`) using PipeWire on Linux or CoreAudio Process Tap (`CATapDescription`) on macOS 14.2+. Recordings stay on disk under your OS data folder and can be deleted per meeting without losing transcripts or notes.
- **Live transcript and automatic summary**: Buffers speech locally with `whisper.cpp` (auto-detect, English, or Russian). Stopping a meeting generates a concise summary in the background with no manual click needed.
- **Layered notes**: Bullets you type stay untouched in their own layer. Local AI writes expanded drafts alongside them as separate revisions.
- **Full Markdown export**: Export saves Summary, Notes, Sources, and the timestamped Transcript to a `.md` file in `~/Downloads` (or your app exports folder).
- **Local file grounding**: Links Markdown, TXT, PDF, DOCX, HTML, `.ics`, PPTX/ODP slides, and images inside one SQLite WAL database (`FTS5` plus vector similarity).
- **Loopback only**: Remote inference endpoints are rejected by code. Only `127.0.0.1`, `::1`, or `unix:///` URLs are accepted.

## Local models

Each mode pairs a `whisper.cpp` speech model with a `Qwen3` or `Qwen3.5` GGUF model run through `llama-completion` (thinking disabled, `q4_0` KV cache). Custom loopback Ollama endpoints remain available under **Settings > Advanced**.

| Mode | Speech model | Text model | Download | Best for |
| --- | --- | --- | --- | --- |
| **Lite** | `ggml-base.bin` | `Qwen3-1.7B` (`Q4_K_M`) | ~1.3 GB | 8 GB RAM and fast downloads |
| **Balanced** | `ggml-large-v3-turbo-q5_0.bin` | `Qwen3.5-4B` (`Q4_K_M`) | ~3.1 GB | Everyday EN/RU accuracy |
| **Pro** | `ggml-large-v3-turbo-q8_0.bin` | `Qwen3-8B` (`Q4_K_M`) | ~5.5 GB | Highest local quality |

## Roadmap

<details>
<summary><img src="https://img.shields.io/badge/Roadmap-3%20tracks-7C8CE8?style=flat-square&labelColor=5B5852" alt="Roadmap" /> Click to expand upcoming milestones</summary>

<br />

<table>
  <tr>
    <th align="left">Stage</th>
    <th align="left">Milestone</th>
    <th align="left">Goal</th>
  </tr>
  <tr>
    <td><img src="https://img.shields.io/badge/NEXT-78C7A8?style=flat-square&labelColor=4E6E63" alt="Next" /></td>
    <td><strong>Native local embeddings</strong></td>
    <td>Add <code>llama-embedding</code> with <code>EmbeddingGemma</code> (<code>Q8_0</code>) so RAG Context Cards and Q&amp;A work natively without Ollama.</td>
  </tr>
  <tr>
    <td><img src="https://img.shields.io/badge/SPEED-C4B5FD?style=flat-square&labelColor=5B5852" alt="Speed" /></td>
    <td><strong>Parakeet TDT 0.6B v3 benchmark</strong></td>
    <td>Benchmark <code>Parakeet TDT 0.6B v3</code> (via <code>sherpa-onnx</code> or Core ML on Mac) as a fast EN/RU speech backend alongside Whisper.</td>
  </tr>
  <tr>
    <td><img src="https://img.shields.io/badge/LATER-7C8CE8?style=flat-square&labelColor=5B5852" alt="Later" /></td>
    <td><strong>Auto-detection and speakers</strong></td>
    <td>Prompt when a call starts, split multiple remote speakers, and add optional local calendar sync.</td>
  </tr>
</table>

</details>

## Development

<details>
<summary>Build from source, CLI, and architecture docs</summary>

<br />

Requires Rust stable (1.88+), Node.js 22+, and `pnpm`. macOS 14.2+ needs Xcode Command Line Tools (`swiftc`). Linux needs `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, and `pkg-config`.

```bash
./scripts/check-boundaries.sh
./scripts/verify-linux-packaging.sh
./scripts/verify-macos-packaging.sh
cargo test --workspace

cd apps/desktop
corepack enable
pnpm install --frozen-lockfile
pnpm typecheck && pnpm test && pnpm build
pnpm tauri dev
```

Build release packages locally:

```bash
./scripts/build-macos-packages.sh 0.1.0   # macOS .dmg, .app.tar.gz, khairn-cli
./scripts/build-linux-packages.sh         # Linux .deb, .AppImage
```

CLI commands (`cargo run -p khairn-cli -- <command>`):

- `probe`: OS, CPU, RAM, GPU backend, and recommended mode
- `probe-audio`: Linux PipeWire or macOS CoreAudio Process Tap check
- `models`: List installed local model files with BLAKE3 prefixes
- `check-loopback <url>`: Test an endpoint against the local-only guard
- `rag-demo <path> <question>`: Run local hybrid search and print citations
- `replay-demo`: Run synthetic audio through transcript, notes, and Markdown export

Docs:
- [`ARCHITECTURE.md`](ARCHITECTURE.md): crate graph and data model
- [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md): color tokens, spacing, motion
- [`docs/IPC_CONTRACTS.md`](docs/IPC_CONTRACTS.md): Tauri commands and `khairn://` events
- [`docs/FILE_PLACEMENT.md`](docs/FILE_PLACEMENT.md): where new files belong
- [`docs/CODING_STYLE.md`](docs/CODING_STYLE.md): Rust, TypeScript, and SQL conventions
- [`docs/STATUS.md`](docs/STATUS.md): roadmap and removed concepts
- [`docs/adr/README.md`](docs/adr/README.md): architecture decisions (`0001` to `0007`)

</details>

## License

MIT. See [`LICENSE`](LICENSE).

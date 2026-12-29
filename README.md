<div align="center">
  <img src="docs/assets/khairn-logo.png" width="124" alt="Khairn logo" />
  <h1>Khairn</h1>
  <p>A local meeting and knowledge companion for Linux and macOS.<br />Records dual-channel audio, transcribes speech, writes summaries, and searches your files on your own hardware.</p>

  <p>
    <img src="docs/assets/badges/macos.svg" alt="macOS 14.2+ Apple Silicon" />
    <img src="docs/assets/badges/linux.svg" alt="Linux PipeWire x86_64" />
    <img src="docs/assets/badges/local.svg" alt="100% local inference" />
    <a href="LICENSE"><img src="docs/assets/badges/license.svg" alt="MIT License" /></a>
  </p>

  <p>
    <a href="#install">Install</a> &middot;
    <a href="#what-it-does">What it does</a> &middot;
    <a href="#local-models">Local models</a> &middot;
    <a href="#roadmap">Roadmap</a> &middot;
    <a href="CHANGELOG.md">Changelog</a> &middot;
    <a href="#development">Development</a>
  </p>
</div>

Khairn records directly from your microphone and system playback without joining calls as a bot or uploading audio to a server. The name combines `kh` (from Khadiev) and `cairn`, a stack of trail stones.

## Install

Download the latest release from [GitHub Releases](https://github.com/eekhdv/khairn/releases/latest):

- **macOS 14.2+ (Apple Silicon)**: `Khairn_<version>_macos_arm64.dmg`
- **Linux (`x86_64`)**: `khairn_<version>_amd64.deb` or `khairn_<version>_amd64.AppImage`
- **Checksums**: `SHA256SUMS.txt` (verify with `shasum -a 256 -c SHA256SUMS.txt` on macOS or `sha256sum -c SHA256SUMS.txt` on Linux; pass `--ignore-missing` if you downloaded one file)

Open **Settings** (bottom of the left menu, or `Cmd+,`), pick **Lite**, **Balanced**, or **Pro**, and click **Install**. Khairn downloads the matching speech, text, and embedding models into your local app data folder and skips files you already have. Khairn works offline after setup: the internet is only used when you click **Install** in **Settings**. If you already have model files on disk, import them offline under **Settings > Advanced > Import local model…**.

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
- **Local file grounding**: Links Markdown, TXT, PDF, DOCX, HTML, `.ics`, PPTX/ODP slides, and images inside one SQLite WAL database (`FTS5` plus dense `EmbeddingGemma` cosine similarity).
- **Offline at runtime**: Khairn sends zero audio, transcripts, notes, or files to any server. The only outbound network request happens when you click **Install** in **Settings** to download local model files. Custom endpoints are checked at the socket layer and accept only `127.0.0.1`, `::1`, or `unix:///` URLs.

## Local models

Each mode pairs a `whisper.cpp` speech model, a `Qwen3` or `Qwen3.5` GGUF text model run through `llama-completion` (thinking disabled, `q4_0` KV cache), and `embeddinggemma-300M-Q8_0.gguf` (318 MiB) run through `llama-embedding`. All three modes share the same embedding file, so switching modes never downloads it twice. Custom loopback Ollama endpoints remain available under **Settings > Advanced**.

| Mode | Speech model | Text model | Embedding model | Download | Best for |
| --- | --- | --- | --- | --- | --- |
| **Lite** | `ggml-base.bin` | `Qwen3-1.7B` (`Q4_K_M`) | `EmbeddingGemma-300M` (`Q8_0`) | ~1.6 GB | 8 GB RAM and fast downloads |
| **Balanced** | `ggml-large-v3-turbo-q5_0.bin` | `Qwen3.5-4B` (`Q4_K_M`) | `EmbeddingGemma-300M` (`Q8_0`) | ~3.4 GB | Everyday EN/RU accuracy |
| **Pro** | `ggml-large-v3-turbo-q8_0.bin` | `Qwen3-8B` (`Q4_K_M`) | `EmbeddingGemma-300M` (`Q8_0`) | ~5.8 GB | Highest local quality |

When you upgrade from v0.3.0, opening **Settings** prompts only for the 318 MiB embedding file. After it lands on disk, Khairn rebuilds vector rows in the background while keyword search stays usable.

## Roadmap

<details>
<summary><img src="docs/assets/badges/roadmap.svg" alt="Roadmap" align="absmiddle" /> &nbsp;Upcoming milestones</summary>

<br />

<table>
  <tr>
    <th align="left">Release</th>
    <th align="left">Milestone</th>
    <th align="left">Goal</th>
  </tr>
  <tr>
    <td><img src="docs/assets/badges/next.svg" alt="Next" /> <strong>v0.5.0</strong></td>
    <td><strong>Fast EN/RU speech backend</strong> (<a href="https://github.com/eekhdv/khairn/issues/4">#4</a>, <a href="https://github.com/eekhdv/khairn/issues/5">#5</a>)</td>
    <td>Benchmark and integrate <code>Parakeet TDT 0.6B v3</code> (via <code>sherpa-onnx</code> or Core ML on Mac) alongside Whisper for lower latency on English and Russian calls.</td>
  </tr>
  <tr>
    <td><img src="docs/assets/badges/later.svg" alt="Later" /> <strong>v0.6.0</strong></td>
    <td><strong>Call detection, speakers, and calendar</strong> (<a href="https://github.com/eekhdv/khairn/issues/6">#6</a>, <a href="https://github.com/eekhdv/khairn/issues/7">#7</a>, <a href="https://github.com/eekhdv/khairn/issues/8">#8</a>)</td>
    <td>Add a Settings switch for call detection and auto-recording, split multiple remote speakers, and add optional local calendar (<code>.ics</code> / CalDAV) sync.</td>
  </tr>
</table>

Past release notes live in [`CHANGELOG.md`](CHANGELOG.md).

</details>

## Development

<details>
<summary>Build from source, CLI, and architecture docs</summary>

<br />

Requires Rust stable (1.88+), Node.js 22+, and `pnpm`. macOS 14.2+ needs Xcode Command Line Tools (`swiftc`). Linux needs `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, and `pkg-config`.

```bash
make dev         # Start Vite HMR + desktop app (builds macOS audio tap if needed)
make test        # Run fast Rust and frontend tests
make check       # Run boundary checks, packaging verification, clippy, tests, and UI build
```

Build release packages locally:

```bash
make dmg         # macOS .dmg, .app.tar.gz, khairn-cli (or ./scripts/build-macos-packages.sh 0.2.0)
make linux-pkg   # Linux .deb, .AppImage (or ./scripts/build-linux-packages.sh)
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

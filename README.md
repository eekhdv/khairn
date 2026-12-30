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
- **Linux (`x86_64`)**: `Khairn_<version>_amd64.deb` or `Khairn_<version>_amd64.AppImage`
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

- **Auto-record and 3-state tray**: Optional call detection watches OS audio stream metadata only (zero microphone capture and no orange mic dot while idle). Ask before recording is the default. Start automatically adds a 6s toast with `Open notes` and trace-free `Discard`. Closing the window hides Khairn to the tray while armed or recording.
- **Tactile split-screen UI**: Warm Chalk (light) and Matte Graphite (dark) borderless surfaces, a collapsible `56px` left icon rail, and a Floating Frosted Pebble Dock tuned to fit `440px` to `540px` beside a call window.
- **Live transcript and automatic summary**: Lite and Balanced stream partial and final captions directly in-process with `tinyasr` (`en-ru-uk.tzf`, `silero_vad.onnx`, `tinylid.bin`, zero external speech CLI). Pro uses `whisper.cpp` (`ggml-large-v3-turbo-q8_0.bin`) for heavy bilingual calls with unpredictable English terms. Stopping a meeting generates a concise summary in the background with no manual click needed.
- **Layered notes**: Bullets you type stay untouched in their own layer. Local AI writes expanded drafts alongside them as separate revisions.
- **Full Markdown export**: Export saves Summary, Notes, Sources, and the timestamped Transcript to a `.md` file in `~/Downloads` (or your app exports folder).
- **Local file grounding**: Links Markdown, TXT, PDF, DOCX, HTML, `.ics`, PPTX/ODP slides, and images inside one SQLite WAL database (`FTS5` plus dense `EmbeddingGemma` cosine similarity).
- **Offline at runtime**: Khairn sends zero audio, transcripts, notes, or files to any server. The only outbound network request happens when you click **Install** in **Settings** to download local model files. Custom endpoints are checked at the socket layer and accept only `127.0.0.1`, `::1`, or `unix:///` URLs.

## Local models

Lite and Balanced pair the built-in `tinyasr` speech bundle (38 MiB downloaded as `.gz`, unpacked locally, no `whisper-cli` install needed) with a `Qwen3` or `Qwen3.5` GGUF text model run through `llama-completion` (thinking disabled, `q4_0` KV cache) and `embeddinggemma-300M-Q8_0.gguf` (318 MiB) run through `llama-embedding`. Pro pairs `ggml-large-v3-turbo-q8_0.bin` (`whisper.cpp`) with `Qwen3-8B` and the same shared embedding file. Custom loopback Ollama endpoints remain available under **Settings > Advanced**.

| Mode | Speech model | Text model | Embedding model | Download | Best for |
| --- | --- | --- | --- | --- | --- |
| **Lite** | `tinyasr` (`en-ru-uk.tzf` + VAD/LID, 38 MiB) | `Qwen3-1.7B` (`Q4_K_M`) | `EmbeddingGemma-300M` (`Q8_0`) | ~1.5 GB | 8 GB RAM and fast streaming |
| **Balanced** | `tinyasr` (`en-ru-uk.tzf` + VAD/LID, 38 MiB) | `Qwen3.5-4B` (`Q4_K_M`) | `EmbeddingGemma-300M` (`Q8_0`) | ~2.9 GB | Fast everyday EN/RU calls |
| **Pro** | `ggml-large-v3-turbo-q8_0.bin` | `Qwen3-8B` (`Q4_K_M`) | `EmbeddingGemma-300M` (`Q8_0`) | ~5.8 GB | Unhinted EN/RU code-switching |

When you upgrade from v0.4.0 on Lite or Balanced, **Settings** prompts only for the 38 MiB `tinyasr` files. Already installed Whisper models keep working until you install them. `Parakeet TDT 0.6B v3` (`sherpa-onnx-offline`) is also supported when installed manually, though it is not bundled in default packs (see [`ADR-0009`](docs/adr/0009-fast-multilingual-local-stt-backends.md)).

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
    <td><img src="docs/assets/badges/next.svg" alt="Next" /> <strong>v0.7.0</strong></td>
    <td><strong>Speakers, calendar, and Pause</strong> (<a href="https://github.com/eekhdv/khairn/issues/7">#7</a>, <a href="https://github.com/eekhdv/khairn/issues/8">#8</a>)</td>
    <td>Split multiple remote speakers, add optional local calendar (<code>.ics</code> / CalDAV) sync, and add Pause/Resume during recordings.</td>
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
make dmg         # macOS .dmg, .app.tar.gz, khairn-cli (or ./scripts/build-macos-packages.sh 0.6.0)
make linux-pkg   # Linux .deb, .AppImage (or ./scripts/build-linux-packages.sh)
```

CLI commands (`cargo run -p khairn-cli -- <command>`):

- `probe`: OS, CPU, RAM, GPU backend, and recommended mode
- `probe-audio`: Linux PipeWire or macOS CoreAudio Process Tap check
- `models`: List installed local model files with BLAKE3 prefixes
- `check-loopback <url>`: Test an endpoint against the local-only guard
- `rag-demo <path> <question>`: Run local hybrid search and print citations
- `replay-demo`: Run synthetic audio through transcript, notes, and Markdown export
- `bench-stt <manifest.json>`: Benchmark `whisper.cpp`, `tinyasr`, and `Parakeet` on EN/RU WAV clips

Docs:
- [`ARCHITECTURE.md`](ARCHITECTURE.md): crate graph and data model
- [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md): color tokens, spacing, motion
- [`docs/IPC_CONTRACTS.md`](docs/IPC_CONTRACTS.md): Tauri commands and `khairn://` events
- [`docs/FILE_PLACEMENT.md`](docs/FILE_PLACEMENT.md): where new files belong
- [`docs/CODING_STYLE.md`](docs/CODING_STYLE.md): Rust, TypeScript, and SQL conventions
- [`docs/STATUS.md`](docs/STATUS.md): roadmap and removed concepts
- [`docs/adr/README.md`](docs/adr/README.md): architecture decisions (`0001` to `0011`)

</details>

## License

MIT. See [`LICENSE`](LICENSE).

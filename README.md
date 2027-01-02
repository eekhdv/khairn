<div align="center">
  <img src="docs/assets/khairn-logo.png" width="112" alt="Khairn logo" />
  <h1>Khairn</h1>
  <p>Private meeting notes for Mac and Linux.<br />Records your calls, writes live captions and summaries, and searches your notes locally. No meeting bots, no cloud.</p>

  <p>
    <img src="docs/assets/badges/macos.svg" alt="macOS 14.2+ Apple Silicon" />
    <img src="docs/assets/badges/linux.svg" alt="Linux x86_64" />
    <img src="docs/assets/badges/local.svg" alt="Runs locally" />
    <a href="LICENSE"><img src="docs/assets/badges/license.svg" alt="MIT License" /></a>
  </p>

  <p>
    <a href="#download-and-setup">Download</a> &middot;
    <a href="#what-khairn-does">What it does</a> &middot;
    <a href="#privacy">Privacy</a> &middot;
    <a href="#choosing-a-mode">Modes</a> &middot;
    <a href="#roadmap">Roadmap</a> &middot;
    <a href="CHANGELOG.md">Changelog</a> &middot;
    <a href="#development">Development</a>
  </p>
</div>

<p align="center">
  <img src="docs/assets/screenshots/meeting.png" width="840" alt="Khairn meeting workspace showing notes, Watching status, and the bottom recording bar" />
</p>

## Download and setup

1. Download the latest release from [GitHub Releases](https://github.com/eekhdv/khairn/releases/latest):
   - Mac (Apple Silicon, macOS 14.2 or newer): `Khairn_<version>_macos_arm64.dmg`
   - Linux (Ubuntu or Debian, 64-bit): `Khairn_<version>_amd64.deb`
   - Linux (other 64-bit distros): `Khairn_<version>_amd64.AppImage`
2. Open Khairn, go to **Settings** (bottom left, or `Cmd+,`), pick **Lite**, **Balanced**, or **Pro**, and click **Install**.
3. Start a call or press **Record** (`Cmd+R` on Mac, `Ctrl+R` on Linux).

Windows and Intel Macs are not supported yet.

<details>
<summary>First time opening Khairn on Mac?</summary>

<br />

Because pre-releases are not notarized by Apple yet, macOS may show a warning the first time you open the app. Right-click `Khairn.app` in Applications and choose **Open** (or allow it in **System Settings > Privacy & Security**).

If you prefer Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/Khairn.app
```

When you start your first recording, macOS asks for **Microphone** and **System Audio Recording** permissions. Khairn never asks for Screen Recording.

</details>

<details>
<summary>Verify downloads (SHA256) or import model files manually</summary>

<br />

Each release includes `SHA256SUMS.txt`. To verify your download:

- macOS: `shasum -a 256 -c SHA256SUMS.txt --ignore-missing`
- Linux: `sha256sum -c SHA256SUMS.txt --ignore-missing`

If you already have local model files on disk, you can import them offline under **Settings > Advanced > Import local model…**.

</details>

## What Khairn does

Khairn records both your microphone and the other people on a call straight from your computer. Nothing joins your Zoom, Teams, Slack, or browser call as a bot.

- Watches for calls in Zoom, Teams, Slack, or your browser when Auto-record is turned on (Discord is optional and starts off). It asks before recording by default. If you set it to start on its own, a small floating notice lets you jump to your notes or discard the recording right away, deleting the temporary audio and leaving nothing in History.
- Turns speech into live captions as you talk, separates other people on the call into Speaker 1, Speaker 2, and so on when the speaker model is installed, and lets you click any remote name to rename it. Your own microphone always stays labeled You.
- Lets you pause and resume a recording (`Cmd+Shift+R` on Mac, `Ctrl+Shift+R` on Linux, or from the menu bar/tray). Pausing releases your microphone so the Mac orange mic dot turns off and leaves paused silence out of the saved audio and duration.
- Reads upcoming events from a local `.ics` file, a local loopback calendar server, or macOS Calendar when you turn on Calendar sync in Settings. It shows a small `Next:` chip in the top bar right before a meeting, pre-fills titles, improves attendee name spelling, and suggests attendee names when renaming speakers.
- Writes a summary in the background as soon as the call ends, with renamed speakers carried into both the summary and exported Markdown.
- Keeps the rough bullets you type untouched in their own layer while AI writes expanded notes beside them.
- Searches past meetings alongside your own folders of Markdown, TXT, PDF, Word docs, slides, HTML, calendar files, and images, linking each answer back to the exact file or transcript line.
- Fits beside a video call when you collapse the slim sidebar (`Cmd+\` or `Ctrl+\`), and tucks into the Mac menu bar or Linux system tray when you close the window during a call or while watching.
- Exports any meeting (summary, notes, sources, and timestamped transcript) to a Markdown file in your Downloads folder.

<p align="center">
  <img src="docs/assets/screenshots/settings.png" width="840" alt="Khairn Settings screen showing Auto-record toggles, grace period slider, and watched call apps" />
</p>

## Privacy

Khairn works offline. Your recordings, transcripts, notes, and linked files stay on your computer, and no account is required.

The internet is only used when you click **Install** in Settings to download local models. While Auto-record is waiting for a call, Khairn checks which apps are using audio and never records your microphone (on Mac, the orange microphone light stays off until recording starts, and turns off again while paused). Calendar sync stays on your computer too: Khairn never signs into cloud calendar accounts or sends requests to remote calendar servers.

## Choosing a mode

Pick a mode in **Settings** based on your computer's memory and the languages you speak. You can switch later.

| Mode | Download size | Best for |
| --- | --- | --- |
| **Lite** | ~1.5 GB | Laptops with 8 GB RAM and fastest live captions |
| **Balanced** | ~2.9 GB | Everyday English and Russian calls |
| **Pro** | ~5.8 GB | Highest accuracy on mixed-language calls |

<details>
<summary>Technical details: exact models, local storage, and Ollama</summary>

<br />

| Mode | Speech model | Text model | Embedding model |
| --- | --- | --- | --- |
| **Lite** | `tinyasr` (`en-ru-uk.tzf`, `silero_vad.onnx`, `tinylid.bin`, 38 MiB) | `Qwen3-1.7B` (`Q4_K_M`) | `EmbeddingGemma-300M` (`Q8_0`) |
| **Balanced** | `tinyasr` (`en-ru-uk.tzf`, `silero_vad.onnx`, `tinylid.bin`, 38 MiB) | `Qwen3.5-4B` (`Q4_K_M`) | `EmbeddingGemma-300M` (`Q8_0`) |
| **Pro** | `whisper.cpp` (`ggml-large-v3-turbo-q8_0.bin`) | `Qwen3-8B` (`Q4_K_M`) | `EmbeddingGemma-300M` (`Q8_0`) |

- Lite and Balanced run `tinyasr` in-process (no separate speech CLI needed) alongside `llama-completion` (thinking disabled, `q4_0` KV cache) and `llama-embedding` (`embeddinggemma-300M-Q8_0.gguf`, 318 MiB).
- Pro uses `whisper.cpp` with `Qwen3-8B` and the same shared embedding file.
- All three modes also include `wespeaker_en_voxceleb_resnet34_LM.onnx` (25 MB, Apache-2.0) run in pure Rust via `tract-onnx` for remote speaker separation. If you skip downloading it, remote lines stay labeled `Remote`.
- Local knowledge search uses a single SQLite WAL database combining FTS5 keyword search with dense `EmbeddingGemma` cosine similarity.
- `Parakeet TDT 0.6B v3` (`sherpa-onnx-offline`) is also supported when installed manually (see [`ADR-0009`](docs/adr/0009-fast-multilingual-local-stt-backends.md)).
- Custom local Ollama endpoints are available under **Settings > Advanced**. Custom URLs are checked at the socket layer and allow only `127.0.0.1`, `::1`, or `unix:///` addresses.

</details>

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
    <td><img src="docs/assets/badges/next.svg" alt="Next" /> <strong>v0.8.0</strong></td>
    <td><strong>Post-call polish and exports</strong></td>
    <td>Custom summary templates, faster long-meeting review, and expanded recurring calendar support.</td>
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
make dmg         # macOS .dmg, .app.tar.gz, khairn-cli (or ./scripts/build-macos-packages.sh 0.7.0)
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
- [`docs/adr/README.md`](docs/adr/README.md): architecture decisions (`0001` to `0013`)

</details>

## About the name and license

The name combines `kh` (from Khadiev) and `cairn`, a stack of trail stones.

Licensed under the [MIT License](LICENSE).

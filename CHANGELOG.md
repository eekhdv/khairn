# Changelog

Release notes for Khairn. Every version is also published under GitHub Releases.

## [0.4.0] - 2026-12-29

Local semantic search now runs through `llama-embedding` and `EmbeddingGemma` (`Q8_0`) with no Ollama server needed. Existing knowledge chunks reindex in the background whenever the embedding model changes.

### Added

- `LlamaCppEmbeddingEngine` adapter in `khairn-inference` backed by `llama-embedding` (`#1`). Looks up `KHAIRN_LLAMA_EMBEDDING_BIN`, `/opt/homebrew/bin`, `/usr/local/bin`, `/usr/bin`, and `PATH`. Passes explicit argv flags with `LLAMA_ARG_OFFLINE=1`, `--no-warmup`, `--no-escape`, `-c/-b/-ub 2048`, and a custom `--embd-separator` so multi-line chunks produce one L2-normalized 768-dimension vector.
- `embeddinggemma-300M-Q8_0.gguf` (318 MiB) bundled into Lite (~1.6 GB), Balanced (~3.4 GB), and Pro (~5.8 GB) packs (`#2`). All three modes share this single file, so switching modes avoids downloading it again.
- Automatic background vector re-indexing when the active embedding model or dimension changes (`#3`). Stored `document_chunks` and `document_chunks_fts` rows stay untouched, `FTS5` keyword search answers queries during the rebuild, and the `P3Ambient` worker yields whenever `P1` or `P2` tasks run. Aborted rebuilds resume from remaining chunks and drop stale vector blobs after completion.
- Optional `--models-dir` flag on `khairn rag-demo`, plus `embeddingModelId`, `embeddingDim`, and `llmModelId` fields in its JSON output.
- Plain note in Settings and README explaining that Khairn runs offline at runtime and uses the internet only when you click **Install** in **Settings** to download local model files.

### Fixed

- Upgrading from v0.3.0 marks mode packs incomplete until `embeddinggemma-300M-Q8_0.gguf` and `llama-embedding` are present, asks only for the missing 318 MiB file, and hides the fallback-model warning when speech and notes models are already installed.
- `classify_model` now classifies `embeddinggemma`, `bge-`, `nomic-embed`, and `mxbai-embed` GGUF files as embeddings and Whisper GGUF files as speech.
- Deduplicated same-model background reindex triggers so calling search, Q&A, or meeting start does not restart an active rebuild.

## [0.3.0] - 2026-12-29

A calmer Meeting screen, a floating notes window that stays on top of your call, and a Stop button that responds right away.

### Added

- Floating Quick Notes window. When recording starts, a small window opens above your other apps with a green recording dot, the timer, and a notes field. Notes stay in sync with the main window, and closing the window doesn't stop the recording. Turn it off in Settings under "Open floating notes window on record". On Wayland compositors that block always-on-top, it opens as a regular window.
- Redesigned Meeting screen. The record button sits at the top. Click it or press `⌘R` (`Ctrl+R` on Linux), and pick the audio source from the chip underneath. The meeting title and agenda notes share one card. While recording, a line at the bottom of that card counts incoming transcript segments; click it or press `⌘T` to read the live transcript.
- Last meeting preview card below the notes card. Click it to open that meeting in History.
- Red recording dot next to Meeting in the sidebar while a recording runs. Switching to History or Knowledge during a call shows a compact Stop button in the top bar.
- Pure neutral light and dark themes, with lavender and sage accents matched to the app icon.

### Fixed

- Stop responds immediately. Audio capture ends in under 50 ms, transcription and the summary finish in the background, and Khairn opens the finished meeting in History.
- Export `.md` no longer freezes the app while the summary is still running. The export waits for the summary, saves itself, and shows a toast with Reveal in folder. Choose Export now to save without the summary, or Cancel to drop the export. Queued exports still finish if you close the window.
- Recordings shorter than 8 words skip summary generation, and Khairn filters out model replies like "The provided transcript contains only a greeting...". These meetings show "Short clip (9s) · No summary generated." instead.
- Notes typed before pressing record stay attached to the meeting.
- Accessibility fixes: higher text contrast in both themes, dialogs that trap keyboard focus and close with `Esc`, confirmation before deleting a meeting, Undo after removing a bullet, citations you can expand from the keyboard, and side panels that become overlays in narrow windows or at 200% zoom.

## [0.2.0] - 2026-12-27

Native macOS 14.2+ support alongside Linux, one-click local model packs, automatic meeting summaries, and full Markdown export.

### Added

- Native macOS 14.2+ CoreAudio Process Tap dual-channel capture, Metal acceleration, Keychain storage, and a styled `.dmg` installer.
- Time-aligned stereo WAV recording and a decoupled STT worker with `AVAudioConverter` resampling, 300ms pre-roll, 1s pause hangover, and rolling `--prompt` context.
- One-click Lite, Balanced, and Pro local model packs (`whisper.cpp` Turbo plus `Qwen3` or `Qwen3.5` via `llama-completion`, thinking disabled, `q4_0` KV cache) with progress bar, speed readout, resume, and cancel.
- Automatic background summary on Stop (shown in Meeting and History views) and full `.md` export containing Summary, Notes, Sources, and the timestamped Transcript.
- Floating Settings modal (`Cmd+,`), sidebar icons, dynamic sidebar toggle icon, language selector (Auto-detect, English, Russian), and inline meeting rename, delete, and audio folder actions.

### Fixed

- Per-mode `Installed` status now reflects the exact files required for that mode.

## [0.1.0] - 2026-12-26

First public source release of Khairn, a local meeting and knowledge companion for Linux.

### Added

- Dual-channel PipeWire capture with manual start and stop, local WAV files saved by default (deletable per meeting), and streaming partial-to-final transcription with a `whisper.cpp` adapter.
- Layered note editor that keeps your shorthand untouched while local AI writes expansions with word-level inline diffs into a separate layer.
- Loopback-only Ollama adapter (4 MiB cap, zero DNS or TLS), `llama.cpp` GGUF adapter, `LiteRT-LM` adapter for `Gemma 4` and `EmbeddingGemma 2`, and CPU/RAM/GPU hardware profile recommendations.
- Local SQLite WAL search (`FTS5` plus dense cosine vectors fused via RRF) across Markdown, TXT, PDF, DOCX, HTML, `.ics`, PPTX/ODP slides, and PNG/JPEG/WEBP/SVG images.
- Proactive Context Cards and grounded Live Q&A that respond with "Not found in the current transcript or linked sources." when local sources do not match.
- `khairn` CLI (`probe`, `probe-audio`, `models`, `check-loopback`, `rag-demo`, `replay-demo`), Linux Secret Service adapter, `.desktop`/AppStream metadata, and a zero-network Flatpak manifest.

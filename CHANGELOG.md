# Changelog

Release notes for Khairn. Every version is also published under GitHub Releases.

## [0.7.0] - 2026-12-31

Khairn can now pause and resume recordings without keeping your microphone open, label different people on the other side of a call, and read upcoming meetings from your local calendar.

### Added

- Recording Pause and Resume (`Cmd+Shift+R` on Mac, `Ctrl+Shift+R` on Linux, inside the Pebble Dock, Quick Notes, and the menu bar or system tray). Pausing closes the OS audio stream so the Mac orange mic indicator turns off, freezes the timer, keeps Auto-Record from ending the call while paused, and excludes paused time from saved WAV files and meeting durations.
- Remote speaker separation (`ADR-0012`, `#7`). Channel 0 stays pinned to `You`. When the optional 25 MB `wespeaker_en_voxceleb_resnet34_LM.onnx` model is installed, Khairn clusters remote call audio on your device in pure Rust (`tract-onnx`) into `Speaker 1`, `Speaker 2`, and up. Click any remote speaker label in live captions or History to rename it. Custom names carry into summaries, enhanced notes, and Markdown exports.
- Local calendar sync (`ADR-0013`, `#8`). Opt in under Settings to read local `.ics` files or folders (including daily and weekly recurring meetings, `EXDATE`, `VTIMEZONE`, and attendee names), a local loopback calendar URL (`127.0.0.1`, `::1`, or `unix:///`), or macOS Calendar's local cache via EventKit (permission is only requested when you click Connect macOS Calendar). Cloud calendar URLs are rejected.
- Quiet `Next:` header chip showing a meeting that is running or starts within 30 minutes, with a popover to start recording pre-titled for that event. Matching events also fill in untitled or auto-recorded meeting titles, help spell attendee names during transcription, and suggest attendees when renaming speakers.
- SQLite migration `0007_pause_speakers_calendar.sql` adding `is_paused`, `active_duration_ms`, `calendar_event_uid`, `calendar_attendees_json`, `transcript_segments.speaker_id`, `meeting_speakers`, and calendar/diarization settings columns.
- Cross-crate offline integration suite `tests/integration/v070_workflow_test.rs`.

### Changed

- Lite, Balanced, and Pro model packs now include the shared 25 MB speaker separation model (`wespeaker_en_voxceleb_resnet34_LM.onnx`). If you skip it, remote lines continue to show as `Remote`.
- System tray adds a periwinkle dot while paused and a `Pause` / `Resume` action above `Stop & Save`.

## [0.6.0] - 2026-12-30

Auto-Record detects calls from OS audio stream metadata with zero idle mic capture, pairs with a 3-state system tray and non-focus-stealing call toast, and introduces a tactile Warm Chalk and Matte Graphite redesign built for split-screen use.

### Added

- Metadata-only call detection (`CallDetectorPort` in `khairn-domain`, `SystemCallDetector` and `MockCallDetector` in `khairn-audio`) inspecting PipeWire `pw-dump` / `pactl list source-outputs` on Linux and CoreAudio HAL `kAudioHardwarePropertyProcessObjectList` (`--mode active-clients`) on macOS 14.2+. Zero raw audio capture and no macOS orange microphone indicator while watching (`#6`, `ADR-0011`).
- Pure 6-state `AutoRecordStateMachine` (`Idle`, `Armed`, `Prompting`, `Recording`, `EndingGrace`, `Cooldown`) with a 5s start debounce, configurable auto-stop grace period (`15s`, `20s`, `30s`, `Off`), 5m per-app cooldown after Ignore or Discard, and smart suppression after 3 discards for the same app.
- Trace-free `Discard` backed by staged WAV capture in `$XDG_CACHE_HOME/khairn/staging/<meeting_id>.wav.part` (swept on startup). Saving promotes the staged file into `recordings/`; discarding removes the file, meeting row, transcript, and FTS hits while preserving pre-call Layer 0 draft notes.
- Non-focus-stealing floating call toast window (`?window=call-toast`), mirrored in the main window, offering `Record` / `Ignore` (Ask first mode, default) or `Open notes` / `Discard` (Start automatically mode).
- Three-state system tray icon (`Idle` monochrome, `Armed` sage dot, `Recording` coral dot) with `Open notes`, `Stop & Save`, `Discard`, `Auto-record` toggle, `Quit Khairn`, and hide-to-tray when closing the window while armed or recording.
- Mid-call default-device following (`Follow device switches`) on both PipeWire and macOS CoreAudio Process Tap (`--follow-device-switches`).
- Live 14-tick microphone check in `Settings` (`--mode mic-meter` on macOS, `pw-record`/`parec` RMS on Linux) that activates only while `Settings` is open.
- Tactile instrument redesign (`ADR-0010`): Warm Chalk (light) and Matte Graphite (dark) zero-blue neutrals, semantic logo colors (periwinkle, sage, lavender, coral), collapsible `56px`/`196px` left icon rail, borderless `Meeting` canvas, Floating Frosted Pebble Dock with 3-stone cairn cadence meter and inline `Saving`/`Saved` button transition, quiet header `Last` strip popover, inline borderless `Settings`, carved pebble switches, click-to-snap notched grace slider, monochrome watched app icons with `+ Add process`, and split-screen `minWidth: 420`.
- SQLite migration `0006_auto_record_settings.sql` and cross-crate offline integration test `tests/integration/auto_record_test.rs`.

### Changed

- Stopping a recording now confirms inline inside the Pebble Dock and keeps you on the fresh `Meeting` canvas instead of opening `SaveMeetingModal` and jumping to `History`.
- Moved multi-speaker remote diarization (`#7`), optional local calendar sync (`#8`), and recording Pause/Resume to v0.7.0.

## [0.5.0] - 2026-12-30

Lite and Balanced now transcribe live meetings with vendored, in-process `tinyasr` (`en-ru-uk.tzf`, `silero_vad.onnx`, `tinylid.bin`) instead of requiring `whisper-cli`. Captions stream as live partials and commit cleanly per speaker with context biasing.

### Added

- Vendored pure-Rust `tinyasr` (`Apache-2.0`, commit `c2e03f26`, zero Cargo dependencies, zero model weights committed) under `vendor/tinyasr/` to avoid crates.io `0.1.0` (`GPL-3.0-or-later`) and upstream's 1.25 GB git history.
- `TinyAsrSttEngine`, `TinyAsrStreamingSession`, and `StreamingSegmentTracker` in `khairn-stt`, plus `StreamingSttSession` (no `Send` bound) in `khairn-domain` (`#5`). `SelfUser` and `RemoteParticipants` run separate streaming sessions with independent `tinylid` language detection, stable `SegmentId` updates, and `set_context` biasing seeded from the meeting title and recent lines.
- `ParakeetSttEngine` (`sherpa-onnx-offline`) discovery adapter in `khairn-stt` for users who install `sherpa-onnx-offline` manually.
- Pure-Rust WER, raw WER, and CER metrics (`crates/khairn-stt/src/metrics.rs`) and `khairn bench-stt` CLI command (`apps/cli/src/commands/bench_stt.rs`) with a chunk-walking PCM16 WAV reader (`#4`).
- `ADR-0009` recording the Apple M1 (8 GB) benchmark comparing `whisper.cpp`, `tinyasr`, and `Parakeet TDT 0.6B v3` across EN, RU, mixed EN/RU code-switching, auto-switch, and silence clips.
- Atomic gzip decompression (`flate2`) for the 38 MiB `tinyasr` bundle inside Lite (~1.5 GB) and Balanced (~2.9 GB) mode packs, plus `.tzf.gz`/`.onnx.gz`/`.bin.gz` support in offline local model import.

### Changed

- Lite and Balanced prefer `tinyasr` (183 ms load, ~118 MB RSS, 0.016x RTF, zero silence hallucinations, zero `whisper-cli` prerequisite). Pro stays on `ggml-large-v3-turbo-q8_0.bin` for unhinted bilingual code-switching (`3.3%` mixed WER). Existing installed Whisper models continue to work as fallbacks.
- `classify_model` and `discover_installed_models` now recognize `.tzf`, `silero_vad.onnx`, `tinylid.bin`, and `parakeet-tdt-*` directories.
- `Makefile` and CI run `cargo fmt` without `--all` so `rustfmt` skips excluded `vendor/tinyasr`.

### Fixed

- Replaced `--log-disable` with `--log-verbosity 0` in `LlamaCppEmbeddingEngine` so `llama.cpp 1.2.0` prints JSON embeddings to stdout while keeping stderr quiet.
- Linux download filename casing in `README.md` now matches Tauri bundler output (`Khairn_<version>_amd64.deb` and `Khairn_<version>_amd64.AppImage`).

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

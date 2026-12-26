# Google AI Edge Foresight — Deep Concept & Khairn Adaptation Analysis

> **Role of this document**: Product, UX, and systems teardown of **Google AI Edge Foresight** and the exact engineering translation into **Khairn** (`khairn` = `kh` *Khadiev* + `cairn`, a metaphor for calm and harmony). For concrete crate layout and diagrams, see [`../ARCHITECTURE.md`](../ARCHITECTURE.md). For UI philosophy and tokens, see [`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md).

---

## 1. Product Thesis: Why Foresight & Khairn Matter

Most AI meeting assistants (Otter, Fireflies, cloud bots) share three structural flaws:

1. **Social friction (meeting bots)**: Inviting a visible third-party bot into Zoom/Meet/Teams changes how people speak and frequently violates corporate policy.
2. **Data sovereignty loss**: Raw audio, live transcripts, private project docs, and executive notes are uploaded to remote cloud servers and held outside user control.
3. **Passive AI slop**: Fully automated summaries optimize for length and generic completeness rather than *what the human actually cared about*.

**Google AI Edge Foresight** flips all three assumptions — and **Khairn** adapts them cleanly to Linux with a calm, minimalist design philosophy:

| Dimension | Cloud Meeting Bots | Google AI Edge Foresight | Khairn (`khairn`) Target |
|---|---|---|---|
| **Capture model** | Bot joins the call | Botless local mic + system audio | Botless **PipeWire** mic + sink monitor (manual Start/Stop v1; auto-detect later) |
| **Trust boundary** | Remote SaaS servers | 100% on-device (Apple Silicon) | 100% on-device (loopback-only invariant enforced in code) |
| **Audio retention** | Stored on vendor cloud | Local-first | **Saved locally by default**, configurable globally & deletable per meeting |
| **Note authoring** | Autonomous transcript summary | **Hybrid human-anchored synthesis** (shorthand bullets expanded with live transcript) | Non-destructive layered AST (user shorthand layer + AI enhanced layer) |
| **Context awareness** | Isolated per meeting | Local RAG over user files + proactive **Context Cards** + Live Q&A | SQLite `FTS5` + `sqlite-vec` (RRF) + ambient card loop + image/slide roadmap |
| **Output auditability** | Often opaque | Inline **diff animation** + document/transcript citations | Gentle inline diff wash + byte/page/segment citation provenance |
| **Visual character** | Busy SaaS dashboards | Clean Apple-native desktop app | **Calm minimalist HIG + Foresight** ([`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md)) |

**Core insight**: A great local meeting companion is not a "cloud SaaS app shrunk onto a laptop." It is a calm **attention multiplier** anchored on human intent (short bullets typed in the moment), grounded in private local memory (files + past meetings), and disciplined about latency, hardware budgets, and visual quietness.

---

## 2. Lineage from Google AI Edge Labs

Google AI Edge Labs built **Foresight** on top of the modular foundation created for its sister desktop app **Eloquent** (local AI dictation):

- **Shared infrastructure (~60%)**: Local model lifecycle (chunked downloads, integrity verification, encryption at rest), streaming inference isolates, audio capture abstractions, and reusable UI primitives — notably the **custom diff animation component** that visually highlights AI edits relative to raw user text.
- **UI/Runtime stack on macOS**: Flutter/Dart presentation layer calling native C++ inference via FFI (`LiteRT-LM` + MediaPipe Audio Transcriber tasks).
- **Model pair**:
  - **Gemma 4** (`E2B`, `E4B`, larger tiers) — reasoning, shorthand expansion, summarization, and grounded Q&A.
  - **EmbeddingGemma 2** — compact multimodal embedding model mapping documents, Markdown notes, PDFs, images/slides, and past transcripts into a single local vector space.

**Architectural lesson we preserve**: Separate the **reusable headless engine** (`crates/khairn-*`) cleanly from the desktop shell (`apps/desktop`). That way Khairn's desktop UI, a future dictation companion, and our headless eval/CI CLI (`apps/cli`) all share 100% of the core engine.

---

## 3. Deep Dive: The 5 Core Loops

### Loop 1 — Pre-Meeting Local Knowledge Ingestion
- **User experience**: Before a call (or continuously in the background), the user links local project folders, PDFs, Office docs (`.docx`), Markdown vaults, plain text files, saved web bookmarks (HTML), and calendar entries (`.ics`). Image & slide deck indexing (scanned PDFs, PNG/JPEG slides via multimodal `EmbeddingGemma 2` / local VLM-OCR) is planned on the Phase 5 roadmap.
- **Systems design**:
  - Filesystem watcher (`notify` crate over Linux `inotify`) detects create/modify/rename/delete events with debouncing.
  - Content-addressed chunking (**BLAKE3** hash per file and per chunk): editing one paragraph in a 100-page manual re-embeds only the changed chunk(s).
  - Day-1 schema readiness: `document_chunks` carries `modality` (`'text' | 'image' | 'slide'`) and `embedding_index_meta` tracks active `embedding_model_id` and `embedding_dim`.
  - Dual index in local SQLite: `FTS5` (BM25 lexical search for exact acronyms, error codes, IDs, and names) + `sqlite-vec` (semantic similarity for paraphrased discussion), fused via **Reciprocal Rank Fusion (RRF)**.

### Loop 2 — Botless Dual-Channel Audio Capture & Live Transcription
- **User experience**: User clicks the single calm **`Start`** pill (manual Start/Stop in v1; active-call auto-detection planned post-v1). Audio is saved locally by default (`$XDG_DATA_HOME/khairn/recordings/`) and can be switched to transcribe-and-discard globally or deleted per meeting. No bot enters the meeting.
- **Why dual-channel is a superpower**:
  - Channel A (**Microphone**) = `Speaker::SelfUser`
  - Channel B (**System Audio / Sink Monitor**) = `Speaker::RemoteParticipants`
  - Zero-model-cost separation between *you* and *everyone else* (multi-speaker remote diarization is deferred post-v1).
- **Real-time invariants**: Zero heap allocations, zero mutexes, zero logging, zero disk I/O inside audio callbacks; lock-free ring buffers; monotonic session clock; `module-echo-cancel` awareness + subtle *"Headphones recommended"* badge when acoustic bleed is detected.

### Loop 3 — Hybrid Shorthand-to-Enhanced Notes
- **Layer 0 (`shorthand_blocks`)**: Exact text typed by the user, immutable to AI.
- **Layer 1 (`enhanced_blocks`)**: Structured AI expansion linked via `shorthand_block_id`, storing `source_segment_ids`, `model_id`, `revision`, and deterministic diff ops rendered with a soft warm wash (`DiffSpan`) that settles calmly into prose.
- Debounced (`1.5s–3.0s`), scheduled at priority **`P2`** so it never starves live transcription (`P0`) or user Q&A (`P1`).

### Loop 4 — Ambient Proactive Context Cards
- Rolling **45–90 second** window of finalized transcript segments.
- Topic-shift / entity gate triggers hybrid retrieval (`FTS5` + `sqlite-vec` RRF) over local files and past meetings.
- Novelty & cooldown filter prevents noise; Right Context Rail stays completely hidden when idle and slides open quietly only when a verified, citation-backed card arrives.

### Loop 5 — Grounded Live & Post-Meeting Q&A
- Scheduled at **`P1`** — pre-empts `P2` notes and `P3` cards immediately.
- Strict Grounding Law: returns structured `Citation` entities or explicitly states *"Not found in the current transcript or linked sources."*

---

## 4. macOS Foresight vs. Linux Realities (Adaptation Matrix)

| Subsystem | Google Foresight (macOS) | Linux Reality / Constraint | Khairn (`khairn`) Solution |
|---|---|---|---|
| **Audio capture** | CoreAudio + ScreenCaptureKit | Fragmented audio stack; Wayland vs X11 privacy restrictions | **PipeWire** primary (mic + sink monitor + `module-echo-cancel`), **PulseAudio** fallback, plus `WavReplayAudioAdapter` for CI/macOS dev |
| **Compute & memory** | Unified Apple Silicon RAM + ANE | Heterogeneous hardware: NVIDIA CUDA, AMD ROCm, Vulkan, CPU-only | Pluggable traits: **`Mock` -> loopback `Ollama` -> `llama.cpp` -> `LiteRT-LM`** (`Gemma 4` + `EmbeddingGemma 2`); `Lite`/`Balanced`/`Pro` profiles |
| **UI framework** | Flutter/Dart desktop | Memory footprint, Wayland scaling, WebKitGTK perf | **Tauri v2** (thin Rust IPC + React 19 / TS + **`pnpm`**), clean hairline elevation instead of heavy blur filters |
| **Filesystem & secrets** | macOS Sandbox + Keychain | Diverse distros, Flatpak portals, KDE/GNOME keyrings | **XDG Base Directory Spec** (`$XDG_*_HOME/khairn`), Secret Service (`libsecret` / KWallet), optional SQLCipher |
| **Calendar context** | Apple CalendarKit | No single OS calendar API | Local `.ics` watcher in v1; EDS / CalDAV cache post-v1 |
| **Privacy enforcement** | OS entitlements + local models | Apps can accidentally dial remote URLs | Hard **Zero-Cloud Network Law**: loopback-only validator (`127.0.0.1`, `::1`, Unix socket) enforced in code & tests |

---

## 5. Hardware Tier Profiles (Linux)

| Profile | Target Hardware | Speech-to-Text (`P0`) | LLM (`P1` / `P2` / `P3`) | Embeddings | Ambient Context Cards (`P3`) |
|---|---|---|---|---|---|
| **Lite** | CPU-only / 8–12 GB RAM laptop | `whisper.cpp` `tiny.en` / `base` (int8) | `Gemma 4 E2B` (LiteRT-LM CPU) or 2B–3B Q4 GGUF | `EmbeddingGemma 2` (quantized CPU) | Extractive snippet-only (skips LLM rewrite) |
| **Balanced** *(default)* | 16 GB RAM + iGPU/Vulkan or 6–8 GB VRAM | `whisper.cpp` `small` / `distil-medium` | `Gemma 4 E4B` (LiteRT-LM GPU) or 4B–8B Q4_K_M GGUF | `EmbeddingGemma 2` | Concise synthesis on topic shift |
| **Pro** | 24–64 GB RAM + 12 GB+ CUDA/ROCm GPU | `whisper.cpp` `large-v3-turbo` | `Gemma 4 12B+` or 14B Q5/Q8 GGUF | `EmbeddingGemma 2` (full precision) | Full synthesis + multi-source cross-reference |

---

## 6. v1 Scope vs. Post-v1 Roadmap & Non-Goals

### In Scope (v1)
- Intentional **manual Start / Stop** recording trigger.
- Dual-channel speaker attribution (`SelfUser` vs. `RemoteParticipants`) + echo-risk *"Headphones recommended"* badge.
- Local audio saved by default, globally configurable, and deletable per meeting.
- Dedicated **`meeting-history`** archive with instant cross-meeting hybrid search and Markdown export.
- Text RAG (`PDF`, `DOCX`, `MD`, `TXT`, `HTML`, `.ics`) with day-1 `modality` & `embedding_index_meta` schema readiness.
- Inference rollout: `Mock*Engine` -> loopback `Ollama` -> `llama.cpp` -> `LiteRT-LM`.

### Explicitly on Roadmap (Phase 5 / Post-v1)
- **Image & slide indexing**: multimodal retrieval over slide decks, screenshots, and scanned PDFs (`EmbeddingGemma 2` / local VLM-OCR).
- **Active-call auto-detection**: subtle, non-intrusive prompt when PipeWire detects a live Zoom/Meet/Teams stream.
- **Multi-speaker remote diarization**: separating multiple remote voices on the loopback channel (`Remote Speaker A/B`).
- **GNOME EDS / CalDAV local calendar sync** beyond `.ics` watching.

### Permanent Non-Goals
- **Cloud sync or SaaS accounts** (no hosted vector DB, no remote LLM fallback, no telemetry).
- **Meeting bots** (no headless browser joining calls).
- **Noisy AI dashboards** (always defer to [`DESIGN_SYSTEM.md`](DESIGN_SYSTEM.md)).

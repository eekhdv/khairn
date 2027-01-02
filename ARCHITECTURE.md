# Khairn (`khairn`) — System Architecture

> **Living Docs Role: MAP** — Single canonical source of truth for system structure, dependency boundaries, data flow, and where code lives.
>
> Related canonical docs:
> - Rules & Agent Constitution: [`AGENTS.md`](AGENTS.md)
> - Concept & Product Analysis: [`docs/CONCEPT_ANALYSIS.md`](docs/CONCEPT_ANALYSIS.md)
> - Calm Minimalist Design System: [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md)
> - File Placement Rules: [`docs/FILE_PLACEMENT.md`](docs/FILE_PLACEMENT.md)
> - Coding Style & Patterns: [`docs/CODING_STYLE.md`](docs/CODING_STYLE.md)
> - Tauri IPC Contracts: [`docs/IPC_CONTRACTS.md`](docs/IPC_CONTRACTS.md)
> - Current Status & Delete-Zone: [`docs/STATUS.md`](docs/STATUS.md)
> - Architecture Decision Records: [`docs/adr/README.md`](docs/adr/README.md)

---

## 1. System Context & Zero-Cloud Trust Boundary

Everything executes locally inside the user's Linux or macOS (14.2+) machine. External meeting apps (Zoom, Meet, Teams, Slack, Discord) are observed via OS audio stream metadata only (PipeWire on Linux, CoreAudio HAL on macOS 14.2+) with zero microphone capture while idle, never via bots or network interception. Manual Start/Stop always takes precedence. Runtime operation is 100% offline. The only outbound network request in the desktop app occurs when the user clicks **Install** in **Settings** to download local model files (users can also import local model files offline under **Settings > Advanced > Import local model…**).

```mermaid
flowchart TD
    subgraph UserMachine["User Linux Machine (Zero-Cloud Trust Boundary)"]
        Mic["Microphone Input (SelfUser)"]
        SysAudio["PipeWire Sink Monitor (RemoteParticipants)"]
        LocalFiles["Local Files (PDF, DOCX, MD, TXT, HTML, ICS; Image/Slide roadmap)"]

        subgraph Khairn["khairn Process"]
            Core["Rust Core Engine (crates/khairn-*)"]
            DB["SQLite WAL (FTS5 + sqlite-vec)"]
            Rec["Local Recordings ($XDG_DATA_HOME/khairn/recordings)"]
            UI["Tauri v2 Desktop Shell (React 19 + WebKitGTK)"]
        end

        subgraph LocalRuntimes["Local AI Runtimes (In-Process or Loopback Only)"]
            STT["tinyasr (in-process Rust) / whisper.cpp / Parakeet (optional)"]
            Ollama["Loopback Ollama (127.0.0.1 dev loop)"]
            Llama["llama.cpp (llama-completion + llama-embedding GGUF)"]
            LiteRT["LiteRT-LM (Gemma 4 + EmbeddingGemma 2)"]
        end
    end

    Internet(("External Cloud / Telemetry"))
    Mic --> Core
    SysAudio --> Core
    LocalFiles -->|"inotify watcher"| Core
    Core <--> DB
    Core -->|"Saved by default (configurable)"| Rec
    Core <--> STT
    Core <-->|"Loopback validator enforced"| Ollama
    Core <--> Llama
    Core <--> LiteRT
    Core <-->|"Typed Tauri IPC + khairn:// Events"| UI
    Khairn -. "FORBIDDEN (Hard Policy)" .-> Internet
```

---

## 2. Hexagonal Architecture & Strict Dependency DAG

The repository uses a **modular Rust Cargo workspace** (`crates/`) following **Hexagonal Architecture (Ports & Adapters)** paired with a **Feature-Sliced Design (FSD)** React frontend (`apps/desktop/src`, managed strictly with **`pnpm`**).

```mermaid
flowchart LR
    subgraph Apps["Entrypoint Applications"]
        Tauri["apps/desktop/src-tauri (Thin IPC Bridge)"]
        CLI["apps/cli (khairn-cli Headless Eval & Debug)"]
    end

    subgraph Adapters["Concrete Adapters & Orchestration Crates"]
        Audio["khairn-audio (PipeWire, Pulse, WAV Replay)"]
        STT["khairn-stt (VAD, tinyasr, whisper.cpp, Parakeet, Mock)"]
        Inf["khairn-inference (Scheduler, Ollama, llama.cpp, llama-embedding, LiteRT-LM)"]
        Rag["khairn-rag (inotify, Parsers, Chunker, RRF)"]
        Notes["khairn-notes (Layered AST, Diffs, Prompts)"]
        Storage["khairn-storage (SQLite WAL, FTS5, sqlite-vec, XDG)"]
    end

    subgraph Core["Pure Core"]
        Domain["khairn-domain (Entities, Value Objects, Port Traits, Errors)"]
    end

    Tauri --> Audio
    Tauri --> STT
    Tauri --> Inf
    Tauri --> Rag
    Tauri --> Notes
    Tauri --> Storage
    Tauri --> Domain

    CLI --> Audio
    CLI --> STT
    CLI --> Inf
    CLI --> Rag
    CLI --> Notes
    CLI --> Storage
    CLI --> Domain

    Audio --> Domain
    STT --> Domain
    Inf --> Domain
    Rag --> Domain
    Notes --> Domain
    Storage --> Domain

    Rag -. "depends on trait / optional crate" .-> Inf
    Notes -. "uses LlmEngine port trait" .-> Domain
```

### Hard Dependency Rules

1. **`khairn-domain`** MUST have **zero** dependencies on any sibling `khairn-*` crate, **zero** I/O, **zero** SQLite, **zero** PipeWire/HTTP, and **zero** Tauri types.
2. **Sibling adapter crates** (`audio`, `stt`, `inference`, `rag`, `notes`, `storage`) depend on `khairn-domain` traits — **never** directly on another adapter's concrete struct. Cross-crate orchestration happens in `apps/desktop/src-tauri` (composition root) and `apps/cli`.
3. **Frontend (`apps/desktop/src`)** enforces strict one-way Feature-Sliced Design across its **7 feature slices** (`meeting-live`, `meeting-history`, `hybrid-notes`, `context-cards`, `live-qa`, `knowledge-base`, `models-settings`):
   `styles` / `shared` -> `entities` -> `features/*` -> `app`.
   - Zero cross-feature imports (`features/hybrid-notes` MUST NOT import from `features/context-cards`).
   - Zero `@tauri-apps/api` imports outside `apps/desktop/src/shared/api/`.

---

## 3. End-to-End Real-Time Data Flow

```mermaid
sequenceDiagram
    participant PW as PipeWire (Mic + Sink)
    participant Audio as khairn-audio (RT Ring Buffer)
    participant STT as khairn-stt (P0)
    participant Store as khairn-storage (SQLite WAL)
    participant Sched as Inference Scheduler
    participant Notes as khairn-notes (P2)
    participant RAG as khairn-rag (P3)
    participant UI as Desktop UI (React)

    PW->>Audio: Dual-channel PCM frames (RT callback, zero alloc)
    Audio-->>Store: Save recording locally (default on, configurable)
    Audio->>STT: VAD-gated audio chunks (monotonic session ms)
    STT-->>Store: Finalized TranscriptSegment (SelfUser / Remote)
    STT-->>UI: Event khairn://transcript/segment
    UI->>Notes: User updates shorthand bullet (Layer 0 immutable)
    Notes->>Sched: Enqueue P2 enhancement job (debounced)
    Sched->>Notes: Execute on local LLM (yields if P1 arrives)
    Notes-->>Store: Persist EnhancedBlock (Layer 1 + diff ops + segment IDs)
    Notes-->>UI: Event khairn://notes/enhanced
    loop Ambient Window (45-90s, topic shift gated)
        RAG->>Store: Hybrid query (FTS5 + sqlite-vec -> RRF)
        RAG->>Sched: Enqueue P3 card synthesis (cancellable)
        Sched-->>UI: Event khairn://context/card
    end
    UI->>Sched: User asks Live Q&A (P1 — pre-empts P2 and P3)
    Sched-->>UI: Stream tokens + verified Citations
```

---

## 4. 4-Tier Pre-Emptive Inference Scheduler & Adapter Rollout

Local desktop hardware shares one GPU (or a few CPU cores) across transcription, interactive Q&A, note synthesis, and ambient retrieval. `khairn-inference` arbitrates all compute through a single priority scheduler:

```mermaid
flowchart TD
    P0["P0 — Real-Time Audio Capture, VAD, Streaming STT (NEVER starved or cancelled)"]
    P1["P1 — User Interactive Live Q&A / Manual Enhance (Pre-empts P2 & P3)"]
    P2["P2 — Debounced Shorthand-to-Enhanced Note Synthesis (Yields to P1)"]
    P3["P3 — Ambient Proactive Context Cards & Bulk Indexing (Best-effort, cancellable)"]

    P0 -->|"Reserved budget / dedicated thread"| GPU["Local Compute (GPU / CPU / YNNPACK)"]
    P1 -->|"CancellationToken interrupts lower tiers"| GPU
    P2 -->|"Runs when P1 queue empty"| GPU
    P3 -->|"Runs when P1 & P2 queues empty"| GPU
```

**Inference adapter rollout order**: `Mock*Engine` (offline CI/tests) -> loopback-only **`Ollama`** (`127.0.0.1`) -> **`llama.cpp`** (`llama-completion` + `llama-embedding` with `EmbeddingGemma` `Q8_0` GGUF) -> **`LiteRT-LM`** (`Gemma 4` + `EmbeddingGemma 2`).

When the active embedding model or vector dimension changes, `khairn-rag` and `khairn-storage` keep `document_chunks` and `document_chunks_fts` intact. Retrieval serves `FTS5` lexical hits while a deduplicated `P3Ambient` worker in `apps/desktop/src-tauri` runs `rebuild_embeddings_for_active_model` against missing chunks, purges stale vectors once complete, and updates `embedding_index_meta`.

---

## 5. Core Local Data Model (SQLite WAL + `FTS5` + `sqlite-vec`)

All timestamps are **UTC Unix epoch milliseconds (`INTEGER NOT NULL`)**. Primary keys are UUIDv7 strings (`TEXT PRIMARY KEY`) or BLAKE3 content hashes where content-addressed.

```mermaid
erDiagram
    MEETINGS ||--o{ TRANSCRIPT_SEGMENTS : contains
    MEETINGS ||--|| NOTE_DOCUMENTS : has
    NOTE_DOCUMENTS ||--o{ SHORTHAND_BLOCKS : layer0
    SHORTHAND_BLOCKS ||--o{ ENHANCED_BLOCKS : layer1_expands
    MEETINGS ||--o{ CONTEXT_CARDS : surfaces
    KNOWLEDGE_SOURCES ||--o{ DOCUMENT_CHUNKS : splits_into
    DOCUMENT_CHUNKS ||--|| CHUNK_EMBEDDINGS_VEC : indexed_in
    DOCUMENT_CHUNKS ||--|| DOCUMENT_CHUNKS_FTS : lexical_in
    CONTEXT_CARDS ||--o{ CITATIONS : cites
    ENHANCED_BLOCKS ||--o{ CITATIONS : grounded_by
```

| Table | Purpose | Key Invariants |
|---|---|---|
| `app_settings` | User preferences (`retain_audio_by_default`, `theme`, `active_profile`, `loopback_endpoint`, `stt_language`, `open_quick_notes_on_record`, `auto_record_enabled`, `auto_record_mode`, `auto_record_grace_secs`, `watched_apps_json`, `suppressed_apps_json`, `follow_device_switches`, `calendar_enabled`, `calendar_auto_title`, `calendar_sources_json`, `diarization_enabled`) | Auto-Record and Calendar default off; grace period normalizes to `0/15/20/30` s; loopback enforced on inference and calendar URLs |
| `meetings` | Meeting metadata, start/end epoch ms, `is_paused`, `active_duration_ms`, profile used, `audio_retained`, `audio_path`, `trigger_source`, `detected_app`, `calendar_event_uid`, `calendar_attendees_json` | Active WAVs stage in `$XDG_CACHE_HOME/khairn/staging/` and release OS streams on Pause |
| `transcript_segments` | Ordered transcript chunks with `speaker` (`self_user` / `remote_participants`), nullable `speaker_id`, `start_ms`, `end_ms`, `is_final` | Monotonic active clock; channel 0 stays pinned to `You` while `speaker_id` maps remote clusters |
| `meeting_speakers` | Per-meeting custom display labels (`meeting_id`, `speaker_id`, `label`) | Default labels `Speaker 1`, `Speaker 2`; `INSERT OR IGNORE` preserves user renames across live diarization |
| `note_documents` | Root note container per meeting | 1:1 with `meetings` |
| `shorthand_blocks` | Layer 0: exact user-typed shorthand text & ordering | **Immutable to AI** — only user IPC commands mutate rows |
| `enhanced_blocks` | Layer 1: AI expansion linked to `shorthand_block_id`, revision, `model_id`, serialized diff ops | Regeneratable without ever touching Layer 0 |
| `knowledge_sources` | Linked folder/file/bookmark/ICS roots, BLAKE3 hash, indexing status | Tracks `pending` / `indexed` / `error` explicitly |
| `document_chunks` | Extracted content spans with `modality` (`'text' \| 'image' \| 'slide'`), `page`, `line_start`, `line_end`, `blake3_hash` | Day-1 schema ready for future image/slide indexing; unchanged hashes skip re-embedding |
| `document_chunks_fts` | SQLite `FTS5` virtual table for BM25 keyword search | Synced transactionally with `document_chunks` |
| `embedding_index_meta` | Tracks active `embedding_model_id` and `embedding_dim` | Detects model switches cleanly before querying/rebuilding `chunk_embeddings_vec` |
| `chunk_embeddings_vec` | `sqlite-vec` virtual table for dense cosine similarity | Dimension strictly matches `embedding_index_meta.embedding_dim` |
| `context_cards` | Proactive cards surfaced during a meeting + novelty fingerprint | Deduplicated per meeting; dismissible |
| `citations` | Verifiable source pointers (`source_kind`, `source_id`, `span`, `quote_excerpt`) | Required for every Context Card & Q&A factual claim |

---

## 6. Cross-Platform Development & Verification Strategy

Because contributors and CI runners may operate on **macOS** or **headless Linux** without PipeWire or a dedicated GPU:

- **`khairn-audio`** ships `WavReplayAudioAdapter` (deterministic dual-channel WAV replay with controlled timing) behind the same `AudioCapturePort` trait as `PipeWireAudioAdapter` (`#[cfg(target_os = "linux")]`).
- **`khairn-stt`** and **`khairn-inference`** ship deterministic `MockSttEngine`, `MockLlmEngine`, and `MockEmbeddingEngine` adapters so `cargo test --workspace` and golden eval suites run fast, offline, and identically on every OS.
- **Linux-only system bindings** (`libpipewire`, `libsecret`, Wayland portals) are strictly gated behind `#[cfg(target_os = "linux")]` and Cargo feature flags (`pipewire`, `llama-cpp`, `litert`, `whisper-cpp`).

---

## 7. "Find X" Navigation Jump Table

| Task / Need | Go To | Verify With |
|---|---|---|
| Add or change a domain entity, ID, or trait | `crates/khairn-domain/src/` | `cargo test -p khairn-domain` |
| PipeWire, PulseAudio, VAD framing, echo-cancel, WAV replay | `crates/khairn-audio/src/` | `cargo test -p khairn-audio` |
| Streaming ASR, `whisper.cpp`, `tract-onnx` speaker diarizer, partial/final logic | `crates/khairn-stt/src/` | `cargo test -p khairn-stt` |
| Priority scheduler, loopback Ollama, `llama.cpp`, LiteRT-LM | `crates/khairn-inference/src/` | `cargo test -p khairn-inference` |
| `inotify` watcher, PDF/DOCX/MD parsers, `.ics`/CalDAV sync core, chunking, RRF RAG | `crates/khairn-rag/src/` | `cargo test -p khairn-rag` |
| Hybrid note AST, diff algorithm, prompt templates, citations | `crates/khairn-notes/src/` | `cargo test -p khairn-notes` |
| SQLite migrations, `FTS5`, `sqlite-vec`, XDG paths | `crates/khairn-storage/src/` | `cargo test -p khairn-storage` |
| Tauri commands, event emission, composition root | `apps/desktop/src-tauri/src/` | `cargo check` + [`docs/IPC_CONTRACTS.md`](docs/IPC_CONTRACTS.md) |
| Live meeting controls & transcript drawer UI | `apps/desktop/src/features/meeting-live/` | `pnpm test` / `pnpm typecheck` |
| Meeting archive, cross-meeting search & audio delete UI | `apps/desktop/src/features/meeting-history/` | `pnpm test` / `pnpm typecheck` |
| Hybrid notes, context cards, Q&A, KB, settings UI | `apps/desktop/src/features/<feature>/` | `pnpm test` + [`docs/DESIGN_SYSTEM.md`](docs/DESIGN_SYSTEM.md) |
| Shared typed IPC wrappers (`invoke` / `listen`) | `apps/desktop/src/shared/api/` | [`docs/IPC_CONTRACTS.md`](docs/IPC_CONTRACTS.md) |
| Headless eval CLI / meeting replay debugger | `apps/cli/src/` | `cargo test -p khairn-cli` |
| `.deb`, `AppImage`, Flatpak, `dev.khairn.App` manifests | `packaging/linux/` | Packaging scripts in `scripts/` |
| Cross-crate integration tests & golden fixtures | `tests/integration/`, `tests/fixtures/` | `cargo test --workspace` |
| Record or inspect architectural decisions | `docs/adr/` | [`docs/adr/README.md`](docs/adr/README.md) |

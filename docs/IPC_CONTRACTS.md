# Tauri IPC Contracts (`khairn`)

This document defines the single canonical contract between the Rust composition root (`apps/desktop/src-tauri/src/`) and the React frontend (`apps/desktop/src/shared/api/`).

> **Hard rule**: Components under `features/`, `entities/`, or `shared/ui/` MUST NEVER import `@tauri-apps/api` directly. All IPC calls go through typed wrappers in `apps/desktop/src/shared/api/<domain>.ts`.

---

## 1. Naming Conventions

| Surface | Format | Example |
|---|---|---|
| Rust Tauri command | `<domain>_<verb>` (`snake_case`) | `meeting_start`, `meeting_delete_audio`, `history_search` |
| TS wrapper function | `<verb><Domain>` (`camelCase`) | `startMeeting()`, `deleteMeetingAudio()`, `searchHistory()` |
| Tauri event channel | `khairn://<domain>/<event>` (`kebab-case`) | `khairn://transcript/segment`, `khairn://context/card` |
| JSON payload fields | `camelCase` on the wire (`#[serde(rename_all = "camelCase")]`) | `meetingId`, `startMs`, `audioRetained` |
| Timestamps | UTC Unix epoch milliseconds (`i64` / `number`) | `1766770800000` |
| Identifiers | UUIDv7 strings (`String` / `string`) | `"019404b8-..."` |

---

## 2. Canonical Error Envelope

Every Tauri command returns `Result<T, IpcError>` serialized identically to:

```json
{
  "code": "AUDIO_DEVICE_UNAVAILABLE",
  "message": "No PipeWire default sink monitor found.",
  "retryable": true,
  "details": {
    "backend": "pipewire"
  }
}
```

### Standard Error Codes

| Code | Meaning | Typical UI Handling |
|---|---|---|
| `AUDIO_DEVICE_UNAVAILABLE` | Mic or system loopback node missing | Calm inline audio setup prompt + retry |
| `AUDIO_PERMISSION_DENIED` | Portal / PipeWire access denied | Guide user to system permissions |
| `MODEL_NOT_INSTALLED` | Required local model file missing | Deep-link to Settings model section |
| `NON_LOOPBACK_ENDPOINT_REJECTED` | User configured non-local inference URL | Hard reject with zero-cloud explanation |
| `INFERENCE_BUSY` | Higher-priority task holds compute lock | Subtle queue indicator / retryable |
| `STORAGE_IO_ERROR` | SQLite or filesystem read/write failure | Show actionable path/disk message |
| `SOURCE_PARSE_FAILED` | Unsupported or corrupted local document | Mark source row as `error` in Knowledge |
| `NOT_FOUND` | Entity ID does not exist | Return safely to list view |
| `VALIDATION_ERROR` | Malformed input payload | Inline form error |

---

## 3. Command & Event Catalog (v1 Surface)

### Domain: `meeting` (manual Start/Pause/Resume/Stop and Auto-Record)
- Commands:
  - `meeting_start(input: { title?: string, captureMode: "dual" | "micOnly" | "replay", replayFixture?: string, resumeDraftMeetingId?: string, triggerSource?: "manual" | "auto", detectedApp?: string }) -> MeetingSummary` *(stages live WAV inside `cache_dir/staging/<id>.wav.part`; matches local calendar event when enabled for auto-title and STT hotword attendees; promotes stopped zero-segment draft meeting when `resumeDraftMeetingId` is supplied; opens floating `"quick-notes"` window if `openQuickNotesOnRecord` is `true`)*
  - `meeting_pause(input: { meetingId: string }) -> MeetingSummary` *(flushes open STT partials and WAV pause boundary, releases OS audio stream so macOS orange mic dot turns off, freezes active timer, suppresses Auto-Record ending grace)*
  - `meeting_resume(input: { meetingId: string }) -> MeetingSummary` *(re-opens OS audio capture, resumes monotonic active clock and WAV writing)*
  - `meeting_stop(input: { meetingId: string }) -> MeetingSummary` *(promotes staged WAV into `recordings_dir`; persists `activeDurationMs`; closes `"quick-notes"` and `"call-toast"` windows if open)*
  - `meeting_discard(input: { meetingId: string }) -> { discarded: boolean, suppressedApp: string | null, suppressionNotice: string | null }` *(stops capture without summary, deletes staged `.wav.part`, removes meeting/segments/FTS rows with zero trace, enters 5m cooldown, and suppresses app after 3 discards)*
  - `meeting_get_active() -> MeetingDetailPayload | null` *(returns currently recording or paused meeting with segments, shorthand, enhanced blocks, and `speakers`)*
  - `meeting_rename_speaker(input: { meetingId: string, speakerId: string, label: string }) -> MeetingSpeaker[]` *(updates custom display label in `meeting_speakers` and emits `khairn://meeting/speakers-changed`)*
  - `meeting_set_quick_notes_pin(input: { pinned: boolean }) -> { pinned: boolean }` *(toggles `alwaysOnTop` on `"quick-notes"` where supported by the OS/window manager)*
  - `meeting_focus_main() -> { focused: boolean }` *(shows and focuses `"main"` window)*
  - `meeting_create_draft(input: { title?: string }) -> MeetingSummary` *(creates a stopped notes-only meeting without starting demo replay)*
  - `meeting_rename(input: { meetingId: string, title: string, detectedApp?: string }) -> Meeting`
  - `meeting_list(input: { limit?: number, cursor?: string }) -> MeetingListPage`
  - `meeting_get(input: { meetingId: string }) -> { meeting: MeetingDetail, segments: TranscriptSegment[], shorthand: ShorthandBlock[], enhanced: EnhancedBlock[], speakers: MeetingSpeaker[] }`
  - `meeting_delete(input: { meetingId: string, deleteAudio: boolean }) -> { deleted: true }`
  - `meeting_delete_audio(input: { meetingId: string }) -> MeetingSummary` *(deletes saved local recording while keeping transcript & notes)*
  - `meeting_open_audio_folder(input: { meetingId: string }) -> { opened: true }` *(reveals recording in Finder or file manager)*
- Events:
  - `khairn://meeting/state-changed` — `{ meetingId, state: "recording" | "paused" | "stopped", elapsedMs }`
  - `khairn://meeting/summary` — `{ meetingId, summary, status: "generating" | "ready" | "error" }`
  - `khairn://meeting/speakers-changed` — `{ meetingId, speakers: MeetingSpeaker[] }`
  - `khairn://meeting/audio-levels` — `{ meetingId, micRms, systemRms, echoRisk }`

### Domain: `calendar` (zero-cloud local `.ics`, loopback, macOS EventKit)
- Commands:
  - `calendar_list_upcoming(input?: { windowHours?: number }) -> CalendarUpcomingResponse` *(never triggers macOS permission prompt)*
  - `calendar_request_macos_access() -> CalendarUpcomingResponse` *(explicit user-clicked EventKit full-access request)*
  - `calendar_validate_source(input: { kind: "icsPath" | "macosEventKit" | "loopbackUrl", pathOrUrl: string }) -> { valid: boolean, eventCount: number, message: string }` *(hard-rejects non-loopback URLs)*
  - `calendar_pick_ics_path() -> { path: string | null }`

### Domain: `history` (meeting archive & cross-meeting search)
- Commands:
  - `history_search(input: { query: string, limit?: number }) -> MeetingSearchHit[]`

### Domain: `transcript`
- Commands:
  - `transcript_list(input: { meetingId: string, afterSegmentId?: string }) -> TranscriptSegment[]`
- Events:
  - `khairn://transcript/segment` — `{ meetingId, segment: TranscriptSegment }` (`isFinal: false` streams in place from `tinyasr` without persisting to SQLite; `isFinal: true` commits to SQLite and triggers `ContextCardGate`)

### Domain: `notes`
- Commands:
  - `notes_upsert_shorthand(input: { meetingId: string, blockId?: string, text: string, orderIndex: number }) -> ShorthandBlock`
  - `notes_delete_shorthand(input: { meetingId: string, blockId: string }) -> { deleted: true }`
  - `notes_enhance_now(input: { meetingId: string, blockId?: string }) -> { queuedJobId: string }`
  - `notes_export_markdown(input: { meetingId: string }) -> { markdown: string, suggestedFilename: string }`
  - `notes_save_markdown_file(input: { meetingId: string, skipSummaryWait?: boolean }) -> { status: "saved" | "queued", savedPath: string | null, filename: string, markdown: string | null }` *(async non-blocking; queues onto background summary job when summarizing unless `skipSummaryWait` is `true`, never spawns duplicate LLM runs)*
  - `notes_cancel_queued_export(input: { meetingId: string }) -> { cancelled: boolean }` *(cancels a pending queued Markdown export)*
  - `notes_reveal_file(input: { path: string }) -> { opened: true }`
- Events:
  - `khairn://notes/enhanced` — `{ meetingId, enhancedBlock: EnhancedBlock, diffOps: DiffOp[] }`
  - `khairn://notes/shorthand-changed` — `{ meetingId, action: "upserted" | "deleted", block: ShorthandBlock | null, blockId: string }` *(keeps `"main"` and `"quick-notes"` windows synced in real time)*
  - `khairn://notes/markdown-exported` — `{ meetingId, savedPath, filename }` *(emitted automatically when a queued Markdown export finishes after summary synthesis)*

### Domain: `context` (Proactive Context Cards)
- Commands:
  - `context_list_cards(input: { meetingId: string }) -> ContextCard[]`
  - `context_dismiss_card(input: { cardId: string }) -> { dismissed: true }`
  - `context_pin_card(input: { cardId: string, pinned: boolean }) -> ContextCard`
- Events:
  - `khairn://context/card` — `{ meetingId, card: ContextCard }`

### Domain: `qa` (Live & Post-Meeting Q&A)
- Commands:
  - `qa_ask(input: { requestId: string, meetingId?: string, question: string, scope: "currentMeeting" | "knowledgeBase" | "all" }) -> { requestId: string }`
  - `qa_cancel(input: { requestId: string }) -> { cancelled: true }`
- Events:
  - `khairn://qa/token` — `{ requestId, delta: string }`
  - `khairn://qa/complete` — `{ requestId, answer: string, citations: Citation[], grounded: boolean }`
  - `khairn://qa/error` — `{ requestId, error: IpcError }`

### Domain: `kb` (Local Knowledge Base; text v1, image/slide roadmap)
- Commands:
  - `kb_add_source(input: { path: string, label?: string }) -> KnowledgeSource`
  - `kb_remove_source(input: { sourceId: string }) -> { removed: true }`
  - `kb_list_sources() -> KnowledgeSource[]`
  - `kb_reindex_source(input: { sourceId: string }) -> { queued: true }`
  - `kb_search(input: { query: string, limit?: number }) -> SearchHit[]`
  - `kb_pick_path() -> { path: string | null }`
- Events:
  - `khairn://kb/index-progress` — `{ sourceId, status, processedFiles, totalFiles, errorMessage? }`

### Domain: `models` (Local AI Runtime & Hardware Profiles)
- Commands:
  - `models_get_hardware_probe() -> HardwareProfileProbe`
  - `models_get_status() -> RuntimeStatus`
  - `models_list() -> InstalledModel[]`
  - `models_get_packs() -> ProfilePackStatus[]` *(includes `sttInstalled`, `llmInstalled`, `embeddingInstalled`, `diarizerInstalled`, `fullyInstalled`, `totalSizeMb`, and `missingSizeMb`)*
  - `models_select_profile(input: { profile: "lite" | "balanced" | "pro" }) -> UserSettings`
  - `models_set_loopback_endpoint(input: { url: string | null }) -> UserSettings` *(validates loopback only)*
  - `models_open_folder() -> { opened: true }`
  - `models_import_local_file() -> { imported: boolean, filename: string | null, models: InstalledModel[] }` *(also decompresses `.tzf.gz`, `.onnx.gz`, and `.bin.gz` files into the models folder)*
  - `models_install_profile(input: { profile: "lite" | "balanced" | "pro" }) -> { installed: boolean, target: string, message: string, installedPath: string | null }` *(Lite and Balanced download the 38 MiB `tinyasr` `.gz` bundle with zero `whisper-cli` requirement; Pro downloads `ggml-large-v3-turbo-q8_0.bin`; all modes download the matched `llama.cpp` GGUF and shared `embeddinggemma-300M-Q8_0.gguf`, skipping installed files, resuming `.part` downloads, and starting a background KB vector reindex when the embedding model changes)*
  - `models_cancel_install() -> { cancelled: boolean }` *(pauses active download and preserves `.part` file for resume)*
  - `models_install_local(input: { target: "whisperBase" | "whisperSmall" | "ollamaRecommended" }) -> { installed: boolean, target: string, message: string, installedPath: string | null }`
- Events:
  - `khairn://models/status` — `{ activeProfile, activeBackend, sttReady, llmReady, embedderReady, schedulerDepth, scheduler }`
  - `khairn://models/install-progress` — `{ target, stage, message, error?, downloadedBytes?, totalBytes?, percent?, speedMbps? }`

### Domain: `auto-record` & live mic check
- Commands:
  - `auto_record_get_status() -> AutoRecordStatus`
  - `auto_record_accept_prompt() -> MeetingSummary | null`
  - `auto_record_ignore_prompt() -> AutoRecordStatus` *(enters 5m cooldown for detected app)*
  - `auto_record_keep_recording() -> AutoRecordStatus` *(cancels ending-grace countdown and switches to manual hold)*
  - `auto_record_stop_now() -> MeetingSummary | null`
  - `auto_record_unsuppress_app(input: { appId: string }) -> AutoRecordStatus`
  - `audio_start_mic_meter() -> { active: boolean, reusedRecording: boolean }` *(runs strictly while Settings is open; reuses active recording levels if recording)*
  - `audio_stop_mic_meter() -> { ok: boolean }`
- Events:
  - `khairn://auto-record/state` — `AutoRecordStatus` (`phase`: `"idle" | "armed" | "prompting" | "recording" | "endingGrace" | "cooldown"`)
  - `khairn://auto-record/prompt` — `{ kind: "ask" | "autoStarted" | "discarded" | "hidden", appLabel, meetingId, message, autoHideMs }`
  - `khairn://audio/mic-meter` — `{ micRms: number }`
  - `khairn://app/navigate` — `{ section: "live" | "history" | "knowledge" | "settings" }`

### Domain: `settings`
- Commands:
  - `settings_get() -> UserSettings` *(includes `retainAudioByDefault`, `theme`, `sttLanguage`, `openQuickNotesOnRecord`, `autoRecordEnabled` defaulting to `false`, `autoRecordMode: "ask" | "auto"` defaulting to `"ask"`, `autoRecordGraceSecs: 0 | 15 | 20 | 30` defaulting to `20`, `watchedApps`, `suppressedApps`, `followDeviceSwitches` defaulting to `true`, `calendarEnabled` defaulting to `false`, `calendarAutoTitle` defaulting to `true`, `calendarSources`, `diarizationEnabled` defaulting to `true`)*
  - `settings_update(input: Partial<UserSettings>) -> UserSettings` *(syncs Auto-Record state machine, tray icon/menu, and `"quick-notes"` window immediately)*

---

## 4. Payload Discipline

1. Every Rust DTO mirrored in TypeScript lives in `apps/desktop/src/shared/api/types.ts` (later auto-generated via `ts-rs` or `specta` once Cargo workspace is bootstrapped).
2. Never emit raw PCM audio buffers, full PDF bytes, or unredacted secrets over IPC events.
3. All streaming events include `meetingId` or `requestId` so the frontend safely ignores stale events after meeting switches or cancellations.

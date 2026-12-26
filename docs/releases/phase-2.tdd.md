# Phase 2 TDD Evidence Report (`docs/releases/phase-2.tdd.md`)

**Date**: 2026-12-26
**Phase**: Phase 2 — Linux PipeWire Audio, Stereo WAV Writer, Streaming STT Stabilizer + `whisper.cpp`, Path-Safe Storage, Meeting History Review UI & GitHub Actions CI

## 1. User Journeys Covered

1. As a user, my local meeting recordings are saved safely under `$XDG_DATA_HOME/khairn/recordings/<meeting_id>.wav` and path traversal attempts are rejected.
2. As a user on Linux, Khairn detects my default PipeWire microphone, sink monitor loopback, and `echo-cancel` node without spawning shells.
3. As a user watching live captions, partial utterances update in place with the same `SegmentId` and finalize cleanly on silence hangover or manual Stop.
4. As a user deleting audio from a past meeting, external files outside `recordings_dir` can never be removed, and the meeting's transcript & shorthand notes stay intact.
5. As a user reviewing History, clicking a past meeting opens a calm `68ch` archive view showing audio status, notes, and transcript.

## 2. RED → GREEN Test Specification

| # | What is guaranteed | Test / File | RED Evidence | GREEN Evidence |
|---|---|---|---|---|
| 1 | `safe_recording_path` rejects `..`, `/`, `\`, spaces; accepts `[A-Za-z0-9_-]` | `crates/khairn-audio/src/wav_writer.rs` | `FAILED` (`InvalidFixture("not implemented")`) | `PASS` (`cargo test -p khairn-audio --offline`) |
| 2 | Stereo 16-bit PCM WAV round-trip splits `SelfUser` (L) and `RemoteParticipants` (R) | `crates/khairn-audio/src/wav_writer.rs` | `FAILED` (`create writer failed: not implemented`) | `PASS` |
| 3 | `parse_pactl_sources` detects mic, `*.monitor`, and `echo-cancel` | `crates/khairn-audio/src/pipewire_probe.rs` | `FAILED` (`left: None, right: Some(...)`) | `PASS` |
| 4 | `parse_wpctl_status` detects defaults, monitor, and `module-echo-cancel` | `crates/khairn-audio/src/pipewire_probe.rs` | `FAILED` (`left: None, right: Some(...)`) | `PASS` |
| 5 | `TranscriptStabilizer` emits `Partial` then `Final` with identical `SegmentId`, then rotates | `crates/khairn-stt/src/stabilizer.rs` | `FAILED` (`left: 0, right: 1`) | `PASS` |
| 6 | Interleaved speakers flush independently on manual Stop | `crates/khairn-stt/src/stabilizer.rs` | `FAILED` (`left: 0, right: 2`) | `PASS` |
| 7 | `parse_whisper_stdout` drops blank/silence markers & normalizes whitespace | `crates/khairn-stt/src/whisper_cpp_adapter.rs` | `FAILED` (`left: None, right: Some(...)`) | `PASS` |
| 8 | `delete_meeting_audio` rejects paths outside `recordings_dir` and preserves external file | `crates/khairn-storage/src/lib.rs` | Added alongside `open_in_memory_with_recordings_dir` | `PASS` |
| 9 | `delete_meeting` removes DB row and `transcript_segments_fts` entries | `crates/khairn-storage/src/lib.rs` | Unit test | `PASS` |
| 10 | `TranscriptBar` renders `data-partial="true"` on partials and hides echo hint when safe | `apps/desktop/src/features/meeting-live/components/TranscriptBar.test.tsx` | `FAILED` (`Received: null`) | `PASS` |
| 11 | `MeetingHistoryView` opens archive review & preserves transcript/notes after audio removal | `apps/desktop/src/features/meeting-history/components/MeetingHistoryView.test.tsx` | `FAILED` (missing review UI & button) | `PASS` |

## 3. ECC Review Audit Summary (`rust-reviewer`, `react-reviewer`, `security-reviewer`)

- **Fixed during Phase 2**:
  - Removed raw SQL call from `apps/desktop/src-tauri/src/commands/meeting.rs` by adding `StorageDb::set_meeting_audio_path`.
  - Replaced silenced `let _ = app.emit(...)` with `tracing::warn!` logging on IPC emit errors.
  - Added canonicalized prefix containment check in `remove_recording_safely` preventing path-traversal deletions.
  - Fixed async `useEffect` subscription cleanup race in `apps/desktop/src/app/App.tsx` with `let active = true;` guards.
  - Replaced array-index React keys with stable IDs/composite keys in `MeetingHistoryView.tsx` and `DiffSpan.tsx`.
  - Wired `tracing-subscriber` initialization in `apps/desktop/src-tauri/src/lib.rs` (zero unused-dependency warnings).
  - Used bounded `std::sync::mpsc::sync_channel(64)` inside Linux `PipeWireAudioAdapter`.
  - Kept partial hypotheses live-only over IPC (persisting only `is_final` segments in SQLite/`FTS5`).
- **Known gaps (scheduled for later phases)**:
  - Linux `pw-record` / `parec` and `whisper.cpp` live execution require testing on a Linux machine with PipeWire & local GGML weights.
  - No `eslint-plugin-react-hooks` or coverage tool (`cargo-llvm-cov` / `@vitest/coverage-v8`) installed yet; add when network dev-dep install is approved.

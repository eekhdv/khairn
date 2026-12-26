# ADR-0002: Use PipeWire Dual-Channel Botless Capture with WAV Replay Adapter

**Date**: 2026-12-26
**Status**: accepted
**Deciders**: Project owner, Lead Architect

## Context

Google Foresight avoids meeting bots by capturing both the user's microphone and system output audio locally. On Linux, modern distributions (Fedora, Ubuntu 22.10+, Arch, NixOS) standardize on **PipeWire**, though older setups still run PulseAudio. Contributors and CI runners may also develop on macOS or headless Linux without audio hardware.

## Decision

`khairn-audio` defines a platform-agnostic `AudioCapturePort` trait in `khairn-domain`, implements **PipeWire** dual-channel capture (microphone = `Speaker::SelfUser`, default sink monitor = `Speaker::RemoteParticipants`) with intentional **manual Start/Stop** in v1 (active-call auto-detection deferred post-v1), `module-echo-cancel` awareness, lock-free ring buffers, PulseAudio fallback, and a deterministic `WavReplayAudioAdapter` for cross-platform development and CI testing. Local audio recordings are **saved by default** under `$XDG_DATA_HOME/khairn/recordings/`, globally configurable, and deletable per meeting without losing notes or transcripts. Multi-speaker remote diarization is deferred post-v1.

## Alternatives Considered

### Alternative 1: Meeting Bot (Headless Chromium joining calls)
- **Pros**: Clean per-participant audio streams from call APIs.
- **Cons**: Breaks the core privacy/no-friction product thesis; blocked by many enterprise meetings.
- **Why not**: Explicitly out of scope as a product non-goal.

### Alternative 2: Single Mixed Audio Stream
- **Pros**: Simpler audio plumbing.
- **Cons**: Loses zero-cost separation between user (`SelfUser`) and remote participants, forcing expensive speaker diarization ML models in v1.
- **Why not**: Dual-channel capture gives reliable self-vs-others attribution at zero inference cost.

## Consequences

### Positive
- Works universally across Zoom, Google Meet, Teams, Slack Huddles, and in-person mic-only meetings.
- Zero allocations or locks in audio callbacks guarantee jitter-free capture under heavy LLM load.
- Full testability on macOS and headless CI via `WavReplayAudioAdapter`.

### Negative
- Acoustic bleed (speakers into mic without headphones) requires echo-cancel awareness and a calm *"Headphones recommended"* UI hint.
- Linux PipeWire/Portal packaging permissions must be tested across GNOME/KDE/Wayland environments.

### Risks
- Users switching Bluetooth headsets mid-meeting can drop a PipeWire node; mitigate with hot-plug stream reconnection logic inside `khairn-audio`.

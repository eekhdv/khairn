# ADR-0011: Metadata-only call detection, Auto-Record state machine, and 3-state tray

**Date**: 2026-12-30
**Status**: accepted
**Deciders**: Project owner

## Context

Users often forget to click Record when joining a meeting. Issue [#6](https://github.com/eekhdv/khairn/issues/6) asks for local call detection and a Settings switch for Auto-Record, while keeping Khairn private and calm:

- Watching for calls must never capture raw microphone audio while idle. On macOS, opening `AVAudioEngine` turns on the system orange microphone dot even if samples are discarded.
- Playback-only apps (Spotify, VLC, YouTube without an active mic stream) must not trigger recordings.
- Accidental auto-recordings must be removable with zero trace (no saved WAV file, no History row, no lingering transcript).
- Native OS notification action buttons (`Record` / `Ignore`) behave inconsistently across unsigned macOS `.dmg` builds and Linux notification daemons (`mako`, `dunst`, GNOME).

## Decision

1. **Privacy defaults**: Ship Auto-Record **off** by default (`auto_record_enabled = false`) and default trigger mode to **Ask before recording** (`auto_record_mode = "ask"`). Manual Start/Stop and `Cmd/Ctrl+R` always take precedence. Use calm wording (`Auto-record`, `Watching for meetings`), never `Always listening`.
2. **Metadata-only OS call detection**:
   - **Linux**: Inspect active `Stream/Input/Audio` nodes via `pw-dump` (with `pactl list source-outputs` fallback, checking `Corked: no`).
   - **macOS 14.2+**: Extend `khairn-audio-tap` with `--mode active-clients`, querying CoreAudio HAL `kAudioHardwarePropertyProcessObjectList`, `kAudioProcessPropertyPID`, `kAudioProcessPropertyBundleID`, and `kAudioProcessPropertyIsRunningInput`. This mode never instantiates `AVAudioEngine` or `CATapDescription`, so the macOS orange mic indicator stays off while `Armed`.
   - Ignore Khairn's own processes (`khairn`, `khairn-desktop`, `khairn-audio-tap`, `pw-record`, `parec`) and media-only apps without active mic input.
   - Default watched rules: `Zoom`, `Browser calls`, `Teams`, `Slack` ON; `Discord` OFF. Users can add or remove custom process rules and toggle `Follow device switches` for mid-call headphone reconnects.
   - Browser calls are titled from stream metadata when available (for example `Google Meet · 14:00`) or `Browser call · 14:00`, avoiding invasive Accessibility or AppleScript permissions.
3. **Six-state Auto-Record controller**: Implement `Idle -> Armed -> Prompting -> Recording -> EndingGrace -> Cooldown` as pure Rust logic:
   - `5s` start debounce before prompting or auto-starting.
   - Configurable auto-stop grace period (`15s`, `20s`, `30s`, or `Off`, default `20s`) so short reconnects cancel wrap-up and continue the same recording.
   - `5m` cooldown per app after `Ignore` or `Discard`.
   - After `3` discards for the same app, auto-suppress that app and let the user re-enable it from `Settings`.
4. **Trace-free Discard via staged WAV files**: Write active WAV recordings into `$XDG_CACHE_HOME/khairn/staging/<meeting_id>.wav.part` (cleaning orphaned `.wav.part` files on startup). On `Stop & Save`, promote the staged file into `recordings_dir` (atomic `rename`, with `copy + remove` fallback for cross-filesystem mounts). On `Discard`, stop audio capture, delete the staged file with canonicalized containment checks, remove the meeting and FTS rows from SQLite, and preserve any user-typed pre-call Layer 0 shorthand bullets in the editor.
5. **Custom non-focus-stealing floating toast (`?window=call-toast`)**: Use a compact borderless Tauri pill window (`focused(false)`, `always_on_top(true)`, `skip_taskbar(true)`) styled with Warm Chalk and Matte Graphite tokens, mirrored inside the main window when open. This works consistently on unsigned macOS `.dmg` builds and Linux compositors without extra notification plugins.
6. **Three-state system tray with hide-to-tray**: Enable Tauri's already-locked `tray-icon` feature to draw monochrome (`Idle`), sage-mint dot (`Armed`), and coral-rose dot (`Recording`) icons in memory. Menu actions for v0.6.0: `Open notes`, `Stop & Save`, `Discard`, `Auto-record: On/Off`, and `Quit Khairn`. Closing the main window hides Khairn to the tray while Auto-Record is enabled or a recording is active. `Pause` is deferred as a fast-follow.

## Alternatives considered

### Native OS notifications via `tauri-plugin-notification`
- **Pros**: Matches system notification banners.
- **Cons**: Requires a new dependency, drops or hides action buttons on unsigned macOS `.dmg` builds, and behaves unevenly on Linux `mako`/`dunst` setups.
- **Why not**: A lightweight Tauri floating pill guarantees identical `Record`/`Ignore` and `Open notes`/`Discard` actions everywhere.

### Write recordings straight into `recordings/` and delete on Discard
- **Pros**: No staging directory or promotion step.
- **Cons**: Crashes mid-call leave accidental recordings mixed with saved History audio.
- **Why not**: Staging in `cache_dir/staging/` keeps accidental or interrupted captures isolated and easy to sweep on startup.

## Consequences

### Positive
- Zero microphone capture and zero orange mic dot on macOS while watching for meetings.
- Consistent `Record` / `Ignore` / `Discard` prompt controls on macOS and Linux.
- Accidental recordings leave no audio file, no History entry, and no FTS hit.

### Negative
- Without Accessibility or AppleScript permissions, browser tabs that omit WebRTC meeting titles appear as `Browser call` rather than the specific site name.
- `Pause` during recording is deferred to a follow-up release.

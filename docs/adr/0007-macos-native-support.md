# ADR-0007: Support native macOS 14.2+ alongside Linux

**Date**: 2026-12-27
**Status**: accepted
**Deciders**: Project owner, Lead Architect

## Context

Khairn targets zero-cloud, botless meeting capture and local note-taking on Linux using PipeWire, Secret Service, and local runtimes. Contributors and users also run Apple Silicon MacBooks and need a native macOS build that records both microphone and system audio without third-party virtual audio drivers (such as BlackHole) and without triggering broad screen-recording prompts.

## Decision

Support **Linux** and **macOS 14.2+** as co-equal native desktop targets while keeping `#![forbid(unsafe_code)]` across all Rust crates:

1. **Audio capture**: On Linux, keep `PipeWireAudioAdapter` (`pw-record` / `parec`). On macOS 14.2+, ship a small Swift sidecar (`crates/khairn-audio/macos/khairn_audio_tap.swift`) compiled with `swiftc` that uses `AVAudioEngine` for microphone input and CoreAudio Process Tap (`CATapDescription` + private aggregate device) for global system playback, streaming tagged `16 kHz s16le` PCM frames over `stdout` into a bounded `mpsc::sync_channel(64)` inside safe `MacOsAudioAdapter`.
2. **No ScreenCaptureKit fallback**: Target `CATapDescription` (macOS 14.2+) only so macOS shows the narrower System Audio Recording permission prompt instead of asking for Screen Recording.
3. **Secrets**: Keep `LinuxSecretServiceStore` (`secret-tool` stdin) on Linux and add `MacOsKeychainStore` (`/usr/bin/security -i` via stdin so secret values never appear in process arguments) on macOS.
4. **Compute & STT**: Report Apple Silicon as `metal` acceleration in `hardware_probe.rs`, and auto-discover Homebrew `whisper-cli` + local `ggml-*.bin` models in `models_dir` with a calm setup hint in Settings when missing.
5. **CI & Release**: Run CI on `ubuntu-latest` and `macos-latest`, and publish release binaries (`.dmg`, `.app.tar.gz`, `.deb`, `.AppImage`, CLI tarballs, and `SHA256SUMS.txt`) from `.github/workflows/release.yml`.

## Alternatives Considered

### Alternative 1: Require BlackHole virtual audio driver on macOS
- **Pros**: No Swift sidecar needed.
- **Cons**: Requires manual driver installation and Multi-Output Device routing in Audio MIDI Setup.
- **Why not**: Poor user experience compared to Apple's built-in CoreAudio Process Tap API.

### Alternative 2: Unsafe Objective-C / CoreAudio FFI directly in Rust
- **Pros**: Single binary without a sidecar.
- **Cons**: Breaks `#![forbid(unsafe_code)]` and requires extra Apple binding crates that complicate offline builds and maintenance.
- **Why not**: A ~200-line Swift helper built with `/usr/bin/swiftc` keeps Rust 100% safe and mirrors how Linux wraps `pw-record`.

### Alternative 3: ScreenCaptureKit audio-only capture for macOS 13+
- **Pros**: Covers macOS 13 Ventura.
- **Cons**: Triggers the broader Screen & System Audio Recording permission prompt.
- **Why not**: Project owner chose `CATapDescription` only (macOS 14.2+) for cleaner privacy framing.

## Consequences

### Positive
- Native dual-channel capture works on both Linux and macOS 14.2+ with zero virtual drivers.
- All Rust crates keep `#![forbid(unsafe_code)]` and zero new external dependencies.
- Release builds ship downloadable artifacts for both Linux (`x86_64`) and macOS (`arm64`).

### Negative
- macOS builds require Xcode Command Line Tools (`swiftc`) and ship `khairn-audio-tap` alongside `khairn-desktop` inside `Khairn.app/Contents/MacOS/`.
- Older macOS 13 and Intel Macs are outside the supported desktop audio tap target.

### Risks
- Ad-hoc signed local `.app` / `.dmg` builds trigger Gatekeeper until notarized with an Apple Developer ID certificate; mitigate by documenting right-click Open / `xattr -dr com.apple.quarantine` clearly in `README.md`.

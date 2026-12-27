# `packaging/macos`

macOS 14.2+ bundle metadata and entitlements for **Khairn** (`dev.khairn.App`).

- `Info.plist`: Declares `LSMinimumSystemVersion` (`14.2`), microphone usage description (`NSMicrophoneUsageDescription`), and CoreAudio Process Tap usage description (`NSAudioCaptureUsageDescription`).
- `Entitlements.plist`: Grants `com.apple.security.device.audio-input` for local microphone capture.
- Scripts under `scripts/`: `build-macos-audio-tap.sh`, `verify-macos-packaging.sh`, and `build-macos-packages.sh`.

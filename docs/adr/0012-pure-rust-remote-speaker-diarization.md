# ADR-0012: Pure-Rust remote speaker diarization with tract-onnx

**Date**: 2026-12-31
**Status**: accepted
**Deciders**: Project owner

## Context

Khairn already separates the user's voice (channel 0, `SelfUser`) from remote call audio (channel 1, `RemoteParticipants`). On group calls, every remote participant shows up under the single label `Remote`, which makes transcripts and summaries harder to follow. Issue [#7](https://github.com/eekhdv/khairn/issues/7) asks for local multi-speaker separation on the remote track plus speaker renaming.

The workspace enforces `#![forbid(unsafe_code)]` and currently ships no ONNX or C++ runtime libraries, which keeps the macOS installer small (~6.6 MB). Any diarization backend also needs to run offline and fall back cleanly when its model file has not been downloaded yet.

## Decision

1. **Keep channel 0 pinned to `You`**: Never mix microphone audio with remote speaker clustering. Diarization runs only on finalized `RemoteParticipants` utterances.
2. **Use pure-Rust `tract-onnx` with `wespeaker_en_voxceleb_resnet34_LM.onnx`**: Run a compact WeSpeaker speaker-embedding model (`26,530,589` bytes, ~25 MB, Apache-2.0) in pure Rust via `tract-onnx` with zero `unsafe` FFI and zero bundled C++ shared libraries.
3. **Static window extraction with Kaldi 80-bin fbank**: Extract 80-dimensional log-Mel filterbanks (25 ms frame, 10 ms hop, pre-emphasis `0.97`, Povey window, per-utterance mean normalization) and run fixed `[1, 200, 80]` (2.0 s) windows with 50% overlap, averaging and L2-normalizing embeddings for longer utterances. Short backchannels under 0.6 s inherit the recent speaker within 6 s to avoid creating noisy clusters.
4. **Online cosine centroid clustering with default `Speaker 1`, `Speaker 2` labels**: Cluster remote embeddings on device (cosine similarity threshold `0.58`, cap `8` speakers) into IDs `remote_1`, `remote_2`, and so on, displayed as `Speaker 1`, `Speaker 2`, and up. When the speaker model is not installed or speaker separation is turned off, remote lines stay labeled `Remote`.
5. **One-row renaming via `meeting_speakers`**: Keep `transcript_segments.speaker` as the hardware channel (`selfUser` / `remoteParticipants`), add a nullable `speaker_id` column, and store custom display labels in `meeting_speakers (meeting_id, speaker_id, label)`. Renaming `Speaker 1` to `Alex` updates one row and flows into live rows, History, LLM summaries, and Markdown exports.
6. **Opt-in download through existing Settings installer**: Bundle `wespeaker_en_voxceleb_resnet34_LM.onnx` alongside the `Lite`, `Balanced`, and `Pro` packs using the existing resumable `/usr/bin/curl` download flow. Runtime inference never touches the network.

## Alternatives considered

### `ort` (ONNX Runtime C++ bindings)
- **Pros**: Broad ONNX operator support and fast SIMD/CoreML kernels on long batch runs.
- **Cons**: Requires `unsafe` FFI exceptions and adds 30+ MB of platform-specific `.dylib` or `.so` libraries to `.dmg`, `.deb`, and `.AppImage` packages.
- **Why not**: Pure-Rust `tract-onnx` keeps `#![forbid(unsafe_code)]` intact and preserves small release installers for a 25 MB speaker model that runs once per finalized utterance.

### Acoustic-only MFCC clustering without neural embeddings
- **Pros**: Zero model download and tiny CPU cost.
- **Cons**: Confuses speakers on compressed WebRTC audio, headsets, and background noise.
- **Why not**: Speaker-embedding models like WeSpeaker ResNet34 LM are far more reliable across varied microphones while staying compact.

### Cloud diarization APIs
- **Pros**: High accuracy with no local compute.
- **Cons**: Uploads raw call audio off device and violates the Zero-Cloud Network Law ([ADR-0003](0003-pluggable-local-ai-zero-cloud.md)).
- **Why not**: Rejected outright by Khairn's privacy invariant.

## Consequences

### Positive
- Zero `unsafe` code and no C++ runtime packaging burden across macOS and Linux.
- The user's own speech is guaranteed to stay labeled `You`.
- Custom speaker names persist cleanly and feed into summaries, enhanced notes, and Markdown export.
- Users who skip the 25 MB model download still get working transcription labeled `Remote`.

### Negative
- Extra ~25 MB download in Settings packs for users who want speaker separation.
- Overlapping speech from two remote people in the same utterance still maps to one dominant speaker cluster.
- Pure-Rust inference is slower than native GPU execution on very long batch reprocessing, though fast enough per finalized utterance.

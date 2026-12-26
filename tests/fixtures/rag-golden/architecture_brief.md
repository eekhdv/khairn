# Khairn Architecture Brief

Khairn stores every meeting transcript, shorthand note, and knowledge embedding locally inside SQLite WAL using FTS5 and safe dense vector blobs. Zero cloud APIs or external telemetry endpoints are permitted.

The audio subsystem captures dual-channel PipeWire input separating SelfUser microphone audio from RemoteParticipants sink monitor playback without meeting bots.

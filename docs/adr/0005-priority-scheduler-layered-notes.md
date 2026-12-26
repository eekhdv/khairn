# ADR-0005: Use 4-Tier Pre-Emptive Inference Scheduler & Non-Destructive Layered Notes

**Date**: 2026-12-26
**Status**: accepted
**Deciders**: Project owner, Lead Architect

## Context

On local consumer hardware, running real-time speech-to-text, interactive Q&A, live shorthand note expansion, and ambient proactive Context Cards simultaneously will saturate the GPU/CPU and cause dropped audio frames or sluggish UI if uncoordinated. Furthermore, overwriting a user's raw shorthand notes with LLM output destroys trust and loses human intent.

## Decision

1. Arbitrate all local compute through a **4-tier pre-emptive scheduler** (`P0` Audio/VAD/STT > `P1` User Q&A / Manual Enhance > `P2` Debounced Note Synthesis > `P3` Ambient Context Cards & Bulk Indexing), with cancellation tokens allowing `P1` to pre-empt `P2`/`P3`.
2. Persist hybrid notes as a **non-destructive two-layer AST**: Layer 0 (`shorthand_blocks`, user-owned and immutable to AI) and Layer 1 (`enhanced_blocks`, linked AI expansions with transcript `segment_id` provenance and deterministic diff ops).

## Alternatives Considered

### Alternative 1: Uncoordinated Concurrent `tokio::spawn` Calls
- **Pros**: Fewer lines of orchestration code.
- **Cons**: GPU OOM/thrashing, unpredictable latency spikes, dropped audio frames, and wasted compute generating stale Context Cards during active Q&A.
- **Why not**: Unacceptable UX on a resource-constrained local desktop machine.

### Alternative 2: Single Mutable Markdown Document Overwritten by LLM
- **Pros**: Simple text editor integration.
- **Cons**: Race conditions when user types while AI writes; silent loss of exact user phrasing; hard to render accurate diff animations.
- **Why not**: Breaks the core trust contract between human shorthand and AI expansion.

## Consequences

### Positive
- Live transcription stays responsive even during heavy Q&A or large folder indexing.
- User shorthand is guaranteed never to be corrupted or silently overwritten.
- Deterministic inline diff washes become straightforward to compute and verify in tests.

### Negative
- Slightly richer schema and UI state model (two linked layers instead of one textarea).
- Cancellation logic requires cooperative checkpoints inside inference loops.

### Risks
- Aggressive `P1` bursts could starve `P2` notes; mitigate by showing a subtle queued state and immediately draining `P2` once `P1` finishes.

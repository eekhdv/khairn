# ADR-0003: Enforce Pluggable Local-Only AI Runtimes & Zero-Cloud Loopback Invariant

**Date**: 2026-12-26
**Status**: accepted
**Deciders**: Project owner, Lead Architect

## Context

Google Foresight runs on Apple Silicon using LiteRT-LM with Gemma 4 and EmbeddingGemma 2. Linux desktops span vastly different compute backends (NVIDIA CUDA, AMD ROCm, Intel/AMD Vulkan, CPU-only x86_64/ARM64). At the same time, Khairn's core promise is absolute privacy: audio, transcripts, notes, and personal files must never leave the device.

## Decision

Define minimal runtime traits (`LlmEngine`, `EmbeddingEngine`, `SttEngine`) in `khairn-domain` with a pragmatic adapter rollout order: (1) **`Mock*Engine`** for fast offline CI/tests, (2) optional **Ollama / OpenAI-compatible local server** strictly enforced by a mandatory loopback validator (`127.0.0.1`, `::1`, or local Unix socket only), (3) **`llama.cpp` / `whisper.cpp`** (GGUF across Vulkan/CUDA/ROCm/CPU), and (4) **`LiteRT-LM`** (`Gemma 4` + `EmbeddingGemma 2`). Non-loopback endpoints are hard-rejected.

## Alternatives Considered

### Alternative 1: LiteRT-LM Only From Day One
- **Pros**: Exact parity with Google AI Edge Foresight.
- **Cons**: Newer Linux C/Rust FFI ergonomics slow early iteration and offer harder fallback paths on diverse GPU drivers.
- **Why not**: Starting with Mock -> loopback Ollama -> `llama.cpp` accelerates delivery while preserving a clean path to `LiteRT-LM` in Phase 5.

### Alternative 2: Optional Cloud API Fallback (Gemini / OpenAI / Anthropic)
- **Pros**: Higher quality on very weak laptops.
- **Cons**: Violates the zero-cloud trust boundary and creates accidental data-leakage risk via misconfiguration.
- **Why not**: Explicitly rejected to keep the privacy guarantee structural and verifiable rather than merely promised in copy.

## Consequences

### Positive
- Fast real-model local dev loop via loopback Ollama while keeping full native portability via `llama.cpp` and `LiteRT-LM`.
- Privacy guarantee is enforceable via automated unit tests on `loopback_guard.rs`.

### Negative
- Multiple inference adapters require contract conformance tests against a shared trait test suite.
- Prompt templates must work cleanly across Gemma 4 and common GGUF instruct models.

### Risks
- Model weights vary in structured JSON adherence; mitigate with strict schema validation, constrained decoding where available, and safe extractive fallback.

# `crates/khairn-inference`

Local AI runtime adapters, hardware profiles, loopback guard, and 4-tier priority scheduler.

- **Responsibility**: Implement `LlmEngine` and `EmbeddingEngine` in rollout order: `Mock*Engine` -> loopback-only **Ollama** (`127.0.0.1` / `::1` / Unix socket) -> **`llama.cpp`** (`llama-completion` GGUF and `llama-embedding` with `EmbeddingGemma` `Q8_0` via `llama_embedding_adapter.rs`, respecting `KHAIRN_LLAMA_EMBEDDING_BIN` and `LLAMA_ARG_OFFLINE=1`) -> **`LiteRT-LM`** (`Gemma 4`, `EmbeddingGemma 2`). Also owns `Lite`/`Balanced`/`Pro` hardware probe/profiles and the pre-emptive `P0`-`P3` scheduler.
- **Allowed Dependencies**: `khairn-domain`, `tokio` cancellation primitives, feature-gated `llama.cpp`/LiteRT-LM bindings, HTTP client gated strictly by `loopback_guard.rs`.
- **Forbidden Dependencies**: Zero non-loopback network calls (`127.0.0.1`, `::1`, or Unix socket only); no Tauri or UI imports; never log prompts or completions.
- **Files & Naming Convention**: `<runtime>_adapter.rs` (including `llama_embedding_adapter.rs`), `scheduler.rs`, `loopback_guard.rs`, `hardware_probe.rs` in `src/`.

# `crates/khairn-notes`

Hybrid shorthand-to-enhanced note synthesis, diff engine, and citation grounding crate.

- **Responsibility**: Manage the non-destructive two-layer note AST (Layer 0 immutable `shorthand_blocks`, Layer 1 AI `enhanced_blocks`), deterministic token/sentence diff ops for calm inline diff washes, versioned synthesis/Q&A prompt templates, grounded citation verification, and clean Markdown export.
- **Allowed Dependencies**: `khairn-domain`, diff/markdown helpers, `serde`, `thiserror`, `tracing` (skip user note text).
- **Forbidden Dependencies**: Never mutate Layer 0 shorthand text; no direct SQLite, PipeWire, HTTP, or Tauri imports.
- **Files & Naming Convention**: `note_ast.rs`, `diff_ops.rs`, `markdown_export.rs`, `citation_verifier.rs`, and versioned templates in `src/prompts/<task>_prompt.md`; `#![forbid(unsafe_code)]`.

# ADR-0006: Adopt Calm Minimalist HIG + Foresight Design System

**Date**: 2026-12-26
**Status**: accepted
**Deciders**: Project owner, Lead Architect

## Context

Most AI coding assistants default to cluttered SaaS layouts (neon purple "AI" gradients, dense multi-row toolbars, persistent empty sidebars, and chat-first chrome) when generating React components. **Khairn** (`kh` + `cairn`) is built specifically to evoke calm, clarity, and harmony during live human conversations — inspired by Apple's Human Interface Guidelines (HIG) and Google AI Edge Foresight.

## Decision

Codify a single canonical design system in [`docs/DESIGN_SYSTEM.md`](../DESIGN_SYSTEM.md) enforced via `AGENTS.md` and `apps/desktop/src/styles/tokens.css`: a **3-zone adaptive layout** (collapsible Left Rail, uncluttered `68ch` Center Notes Sanctuary with whisper-thin bottom audio/transcript bar, and on-demand Right Context Rail hidden when idle), warm stone/obsidian semantic CSS tokens with muted moss (`--accent-cairn`), `tabular-nums`, gentle `cubic-bezier(0.22, 1, 0.36, 1)` motion with `prefers-reduced-motion` support, and explicit UI anti-patterns forbidden across all AI agents.

## Alternatives Considered

### Alternative 1: Standard Multi-Pane Productivity Dashboard
- **Pros**: Exposes every control and metric simultaneously without shortcuts.
- **Cons**: Competes for visual attention during live meetings, feels noisy, and clashes with the Cairn philosophy.
- **Why not**: Meeting tools should defer completely to the conversation and the user's shorthand notes.

### Alternative 2: Unconstrained Per-Feature Styling
- **Pros**: Faster one-off component prototyping.
- **Cons**: Different LLM sessions invent inconsistent colors, spacing, blur filters, and button patterns, degrading Linux WebKitGTK performance and cohesion.
- **Why not**: A strict token spec and anti-pattern list ensure every contributor and AI agent ships one cohesive product.

## Consequences

### Positive
- Serene, focus-first UX aligned with the `khairn` identity.
- Strong visual consistency across AI agents (Claude, Codex, Antigravity, Cursor, Copilot).
- Smooth rendering on Linux WebKitGTK by avoiding heavy full-screen blur stacks.

### Negative
- Secondary controls live behind progressive disclosure (collapsible rail, bottom drawer, `Cmd/Ctrl + K`).

### Risks
- Discoverability of hidden shortcuts; mitigate with clean single-line shortcut hints on hover tooltips and in Settings.

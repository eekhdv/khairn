# ADR-0008: Adopt Pure Neutral Theme with Soft Lavender & Sage-Mint Hero Recording Stage

**Date**: 2026-12-29
**Status**: accepted
**Deciders**: Project owner

## Context

The initial Calm HIG system ([ADR-0006](0006-calm-minimalist-hig-design-system.md)) paired warm stone/obsidian surfaces with a muted moss accent and kept the `Start` / `Stop` recording pill in the top bar while separating the idle launchpad title, audio source `<select>`, and single-line notes input into disconnected blocks. In practice, warm olive/beige backgrounds clashed with the soft lavender and sage-mint Khairn app icon, the top bar duplicated controls, and verbose LLM meta-refusal prose leaked onto the `"Last meeting"` preview card for short clips.

## Decision

Supersede ADR-0006's color palette and `Meeting` recording-control placement while keeping the 3-zone calm progressive-disclosure layout, zero-neon-gradient discipline, and WebKitGTK-friendly flat elevation:

1. **Pure Neutral (Zero-Blue, Zero-Olive) Palette**: Light `#FAFAFA` / `#F3F3F4` / `#FFFFFF` and Dark graphite `#141415` / `#1A1A1B` / `#202022`, paired with solid soft lavender (`#6E61D6` / `#8B7CE8`) for the primary idle Record hero action, sage-mint (`#3F9E7E` / `#75C1A6`, with `#2B755C` Light text for WCAG AA `≥ 4.9:1`) for audio source status and links, and muted coral-rose (`#D96574` / `#DF6877`) for active recording states. Legacy token names alias to the new semantic tokens so all secondary screens and the floating Quick Notes window remain visually unified.
2. **Hero Recording Stage**: Center a `76px` circular Record/Stop button above the Unified Meeting Canvas with a `⌘R` (macOS) / `Ctrl+R` (Linux) shortcut keycap, a live 7-bar audio-reactive waveform driven by the existing `khairn://meeting/audio-levels` event (static under `prefers-reduced-motion: reduce`), and a custom borderless sage-mint audio source popover (`Mic + System`, `Mic only`, `Demo replay`). While recording, show a subtle coral-rose dot on the `"Meeting"` sidebar item and hide the duplicate top-bar `Stop` button on the `Meeting` tab (retaining it only when browsing `History` or `Knowledge`).
3. **Unified Meeting Canvas & Quiet Last Meeting Card**: Merge the borderless editable meeting title, a `1px` neutral divider, an auto-expanding multiline notes area (synced non-destructively to immutable Layer 0 `shorthand_blocks`), and an in-card `"Transcribing live · N segments"` footer (expandable inline via click or `⌘T`/`Ctrl+T`). Guard `synthesize_meeting_summary` against trivial `< 8`-word transcripts and LLM meta-refusal phrases, rendering calm `"Short clip (Xs) · No summary generated."` fallbacks in the quiet `"Last meeting"` card.

## Alternatives Considered

### Alternative 1: Keep Warm Stone & Top-Bar Recording Controls
- **Pros**: Zero migration effort.
- **Cons**: Visually disconnected from the Khairn app icon and leaves recording as a secondary corner button instead of the calm hero action.
- **Why not**: Recording is the primary intent on the `Meeting` tab; centering it with a unified notes card reduces visual friction.

### Alternative 2: Unconstrained Purple/Neon AI Gradients
- **Pros**: Familiar marketing aesthetic.
- **Cons**: Violates calm HIG restraint and creates visual noise during live calls.
- **Why not**: Solid, desaturated lavender and sage-mint accents match the icon calmly without gradients or glowing orbs.

## Consequences

### Positive
- Cohesive Pure Neutral aesthetic matched to the Khairn app icon across Light and Dark modes.
- Clearer visual hierarchy on `Meeting` (Hero Record/Stop -> Unified Title & Notes -> Quiet Last Meeting).
- Zero added audio-callback overhead (`onAudioLevels` already streams RMS values at `80ms`).
- WCAG 2.2 AA contrast verified across primary text, muted labels, sage links, and recording icons.

### Negative
- Secondary note actions (`Enhance`, `Export .md`) remain tucked out of the minimal `Meeting` canvas and live in post-meeting `History` review.

### Risks
- Intercepting `⌘R` / `Ctrl+R` suppresses WebView reload; keep the handler scoped to prevent accidental firing while modal dialogs are open.

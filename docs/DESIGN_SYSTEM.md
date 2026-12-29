# Khairn Design System (`docs/DESIGN_SYSTEM.md`)

> **Role**: Canonical UX, layout, typography, token, and anti-pattern specification for **Khairn** (`apps/desktop/src/`). Every AI coding agent and human contributor touching React components or CSS MUST read this file alongside [`../AGENTS.md`](../AGENTS.md).
>
> **Decision Record**: [`adr/0008-pure-neutral-lavender-sage-hero-stage.md`](adr/0008-pure-neutral-lavender-sage-hero-stage.md) (superseding palette & Meeting trigger layout from [`adr/0006`](adr/0006-calm-minimalist-hig-design-system.md))

---

## 1. The Cairn Philosophy

**Khairn** blends **`kh`** (*Khadiev*) with **`cairn`** — a balanced stack of stones that quietly marks the path without disturbing the landscape.

Our UI draws directly from two traditions:
- **Apple Human Interface Guidelines (HIG)**: clarity, deference, depth through subtle contrast rather than loud decoration, restrained typography, and effortless progressive disclosure.
- **Google AI Edge Foresight**: the note canvas is primary; AI works quietly in the background, surfaces expansions with gentle inline diff washes, and appears only when helpful.

**North Star**: When you open Khairn before a meeting, you should feel calm, focused, and in control — never like you are piloting a telemetry dashboard.

---

## 2. The 4 Core UX Rules

### Rule 1 — Deference to Writing & Calm Hero Capture
- On the **Meeting** tab, a single persistent layout anchors the **Hero Recording Stage** (`76px` circular Record/Stop button, `⌘R` / `Ctrl+R` shortcut keycap, live waveform when recording, and compact sage-mint `[ ● Mic + System ⌄ ]` audio source popover) above the **Unified Meeting Canvas** (borderless editable title, `1px` neutral divider, auto-expanding multiline notes synced non-destructively to Layer 0 `shorthand_blocks`, and in-card `"Transcribing live · N segments"` footer while recording) and a quiet **Last meeting** preview card below.
- While recording, a tiny muted coral-rose dot marks the active **Meeting** item in the left sidebar. The global top bar stays quiet (`khairn | Meeting ... Ask`) on the **Meeting** tab and reveals a compact **`● mm:ss Stop`** pill only when browsing **History** or **Knowledge** mid-call.
- Stopping a meeting responds immediately (< 50 ms audio stop), opens the quick `"Name this meeting"` prompt, resets the **Meeting** tab cleanly, and routes directly to the finished meeting's review in **History**.
- Clicking **`Export .md`** while a local summary is still generating never freezes the UI: it queues non-blockingly (*"Exporting once summary finishes…"*) with an inline **`Export now`** option to save immediately without waiting.
- Zero multi-row rich-text formatting ribbons — rely on natural Markdown shortcuts (`#`, `-`, `[]`, `**`, `Cmd/Ctrl + B/I`).

### Rule 2 — Progressive Disclosure (3-Zone Adaptive Layout)

```text
┌───────────────────┬────────────────────────────────────────────┬────────────────────┐
│  Left Rail        │  Center Sanctuary                          │  Right Rail        │
│  (Collapsible,    │                                            │  (On-Demand Only)  │
│   Cmd/Ctrl + \)   │   [Meeting Title]          [● 12:04 Stop]  │                    │
│                   │                                            │  Hidden when idle! │
│  • History        │   My shorthand bullets...                  │                    │
│  • Knowledge      │   └─ AI expansion settles calmly inline    │  Slides open only  │
│  • Settings       │                                            │  for high-signal   │
│                   │                                            │  Context Cards or  │
│                   ├────────────────────────────────────────────┤  Live Q&A          │
│                   │  (··) Mic  (··) Remote · Transcript  ^     │  (Cmd/Ctrl + K)    │
└───────────────────┴────────────────────────────────────────────┴────────────────────┘
```

- **Left Rail (Collapsible, `Cmd/Ctrl + \`)**: Quiet navigation between **History** (`meeting-history`), **Knowledge** (`knowledge-base`), and **Settings** (`models-settings`). Auto-collapses easily when writing in focus mode.
- **Center Sanctuary**:
  - Top bar: clean title + subtle recording dot/timer pill (`Start` / `Stop` manual control in v1).
  - Main canvas: centered, generous whitespace, max `68ch` reading measure. Layer 0 user shorthand stays untouched; Layer 1 AI expansions animate softly via warm inline diff washes (`DiffSpan`) and settle into calm prose.
  - **Whisper-thin bottom bar**: subtle dual-channel audio activity indicator (`Self` + `Remote`) plus a calm *"Headphones recommended"* badge when acoustic echo risk is detected. Clicking it or pressing `Cmd/Ctrl + T` smoothly expands the **Live Transcript drawer**.
- **Right Context Rail (On-Demand Only)**: Completely **hidden when idle** (never render empty *"No context cards yet"* boxes eating screen width). Slides open quietly only when a verified high-confidence Context Card arrives or the user opens **Live Q&A** (`Cmd/Ctrl + K`). Below `56.25rem` (`900px`) the right rail and below `42.5rem` (`680px`) the left rail become overlay drawers so the notes canvas and topbar never clip at 200% zoom or `320px`.
- **Floating Quick Notes Companion Window (`?window=quick-notes`)**: Enabled by default via **Settings → Open floating notes window on record**. Spawns a compact (`360×420`) always-on-top window (when supported by macOS / Linux X11/XWayland; degrades gracefully on restricted Wayland compositors) displaying a live green recording indicator dot + mic icon, elapsed timer, `Pin` toggle, and synced Layer 0 bullet entry. Closing it never stops recording.

### Rule 3 — Clarity & Typography
- **Font stack**: Clean humanist sans-serif (`Inter`, `"SF Pro Text"`, system-ui, sans-serif); monospace (`"JetBrains Mono"`, ui-monospace, monospace) only for code blocks/shortcuts.
- **Numeric alignment**: Always set `font-variant-numeric: tabular-nums` on recording timers, transcript timestamps, and audio metrics so text never jitters.
- **Reading comfort**: Note canvas body `15px`–`16px` with `line-height: 1.65`, constrained to `max-width: 68ch`.
- **Hierarchy cap**: At most **3 text levels** per view (`--ink-primary`, `--ink-secondary`, `--ink-muted`).

### Rule 4 — Calm Motion & Accessibility
- **Easing & timing**: Single serene deceleration curve `cubic-bezier(0.22, 1, 0.36, 1)`; `160ms` micro-transitions (hover/focus/toggle), `240ms` panel slides and diff washes.
- **Reduced motion**: Wrap all transitions and diff animations in `@media (prefers-reduced-motion: reduce)` fallbacks (instant state change, zero shimmer).
- **WebKitGTK friendliness**: Avoid heavy full-viewport `backdrop-filter: blur(...)` stacks on Linux WebKitGTK; prefer clean translucent/solid surface elevation and `1px` hairlines so scrolling stays locked at 60fps across GNOME/KDE/Wayland.
- **Accessibility**: Full keyboard navigation (`Tab`, `Esc`, `Cmd/Ctrl + \`, `Cmd/Ctrl + T`, `Cmd/Ctrl + K`), visible focus rings (`--accent-cairn`), and `aria-live="polite"` on ambient Context Cards and transcript updates.

---

## 3. Semantic CSS Token Specification (`apps/desktop/src/styles/tokens.css`)

All colors, spacing, radii, and motion tokens MUST live as CSS custom properties in `apps/desktop/src/styles/tokens.css`. Never hardcode hex values inside feature components.

### Color Palette (Pure Neutral Light & Graphite Dark — Zero Blue Tint)

| Token | Light Theme (Pure Neutral) | Dark Theme (Pure Neutral Graphite) | Usage |
|---|---|---|---|
| `--bg-canvas` | `#FAFAFA` | `#141415` | Main content background (zero blue/olive cast) |
| `--bg-sidebar` | `#F3F3F4` | `#1A1A1B` | Left navigation sidebar & top bar |
| `--bg-surface` | `#FFFFFF` | `#202022` | Unified meeting canvas, modals, & Last Meeting card |
| `--bg-active-pill` | `#E6E6E8` | `#2A2A2D` | Active sidebar nav pill & hover states |
| `--bg-keycap` | `#ECECEE` | `#2A2A2D` | Keyboard shortcut badge (`⌘R` / `Ctrl+R`) |
| `--border-hairline` | `#E6E6E8` | `#2E2E30` | Subtle `1px` card, sidebar & divider borders |
| `--accent-primary` | `#6E61D6` *(soft lavender)* | `#8B7CE8` | Hero Record button fill (idle), focus rings, waveform accent |
| `--accent-primary-halo` | `#ECE8FD` | `#2A2A2D` | Outer halo ring around idle hero Record button |
| `--accent-sage` | `#3F9E7E` *(sage-mint)* | `#75C1A6` | Audio-ready dot, live transcribing dot, waveform accent |
| `--accent-sage-soft` | `#E6F5EF` | `#1C2925` | `Mic + System` pill chip background |
| `--accent-sage-text` | `#2B755C` *(AA `≥ 4.9:1`)* | `#75C1A6` | `Mic + System` chip label & `View in History →` link |
| `--status-recording` | `#D96574` *(coral-rose)* | `#DF6877` *(AA 1.4.11)* | Active Stop button fill, timer dot, sidebar live dot |
| `--status-recording-halo` | `#FBECEF` | `#2D1E22` | Soft breathing halo ring around active Stop button |
| `--text-primary` | `#18181B` | `#F4F4F5` | Headings, active nav labels, primary copy, timer |
| `--text-muted` | `#686870` *(AA `≥ 4.68:1`)* | `#9A9AA0` | Metadata, placeholders, inactive nav items, secondary labels |
| `--signal-warning` | `#925806` | `#D99B38` | Calm echo-risk / headphone hint |
| `--signal-error` | `#C23B4A` | `#F07D8B` | Destructive actions & inline validation errors |

Legacy variable names (`--bg-elevated`, `--ink-primary`, `--ink-muted`, `--accent-cairn`, `--signal-recording`, `--signal-live`) remain aliased to these tokens inside `tokens.css`.

### Scale Tokens
- **Spacing**: `4px` base unit (`--space-1: 4px`, `--space-2: 8px`, `--space-3: 12px`, `--space-4: 16px`, `--space-6: 24px`, `--space-8: 32px`, `--space-12: 48px`).
- **Radii**: `--radius-sm: 6px` (pills/inputs), `--radius-md: 10px` (buttons/cards), `--radius-lg: 14px` (drawer/modal).
- **Elevation**: Subtle layered shadows only on `--bg-elevated` surfaces; prefer tonal separation + `1px` hairline borders elsewhere.

---

## 4. Hard UI Anti-Patterns (Forbidden for All AI Agents)

Do **not** introduce any of the following in Khairn:

1. **No "AI Slop" Visuals**: Zero purple/magenta/cyan neon gradients, glowing orbs, or sparkle-icon clutter on every button.
2. **No Dashboard Clutter**: Zero multi-row toolbars, dense KPI cards, token-count readouts, or raw inference telemetry inside the primary meeting screen. (Hardware diagnostics live strictly inside **Settings**.)
3. **No Persistent Empty-State Boxes**: Never leave a blank right sidebar saying *"No context cards yet"* or *"Start asking questions!"* during a live meeting. Hide it until content or user intent exists.
4. **No Interruptive Toasts During Calls**: Never stack popup toast notifications while the user is speaking or taking notes; surface non-critical indexing or model updates quietly inside the relevant left-rail section.
5. **No Confusing Technical Jargon in User Copy**: Say *"Saving locally"* / *"Local model ready"* — not *"SQLite WAL flushed"* or *"RRF k=60 top-k=8"*.

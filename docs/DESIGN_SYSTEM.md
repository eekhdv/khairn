# Khairn Design System (`docs/DESIGN_SYSTEM.md`)

> **Role**: Canonical UX, layout, typography, token, and anti-pattern specification for **Khairn** (`apps/desktop/src/`). Every AI coding agent and human contributor touching React components or CSS MUST read this file alongside [`../AGENTS.md`](../AGENTS.md).
>
> **Decision Record**: [`adr/0006-calm-minimalist-hig-design-system.md`](adr/0006-calm-minimalist-hig-design-system.md)

---

## 1. The Cairn Philosophy

**Khairn** blends **`kh`** (*Khadiev*) with **`cairn`** — a balanced stack of stones that quietly marks the path without disturbing the landscape.

Our UI draws directly from two traditions:
- **Apple Human Interface Guidelines (HIG)**: clarity, deference, depth through subtle contrast rather than loud decoration, restrained typography, and effortless progressive disclosure.
- **Google AI Edge Foresight**: the note canvas is primary; AI works quietly in the background, surfaces expansions with gentle inline diff washes, and appears only when helpful.

**North Star**: When you open Khairn before a meeting, you should feel calm, focused, and in control — never like you are piloting a telemetry dashboard.

---

## 2. The 4 Core UX Rules

### Rule 1 — Deference to Writing
- The **Hybrid Notes canvas** owns the screen by default.
- The top bar contains at most **one primary action**: the calm **`Start` / `Stop`** pill (plus the editable meeting title and a single subtle sidebar toggle).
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

### Color Palette (Warm Stone Light & Obsidian Slate Dark)

| Token | Light Theme (Alabaster / Stone) | Dark Theme (Warm Obsidian) | Usage |
|---|---|---|---|
| `--bg-canvas` | `#FAF9F7` | `#121211` | Primary note canvas & sanctuary |
| `--bg-sidebar` | `#F3F1ED` | `#181816` | Collapsible left rail & quiet bottom bar |
| `--bg-elevated` | `#FFFFFF` | `#1F1E1C` | Context Cards, popovers, transcript drawer |
| `--ink-primary` | `#1C1B18` | `#F2F0EC` | Titles, notes, primary labels |
| `--ink-secondary` | `#5B5852` | `#B5B1A8` | Transcript metadata, card excerpts |
| `--ink-muted` | `#6E6A62` | `#938F86` | Hints, timestamps, subtle icons (`≥ 4.77:1` AA) |
| `--ink-on-accent` | `#FAF9F7` | `#121211` | Foreground text on solid accent/danger fills (`≥ 5.34:1` AA) |
| `--border-hairline` | `rgba(28, 27, 24, 0.08)` | `rgba(242, 240, 236, 0.09)` | Crisp `1px` structural dividers |
| `--border-control` | `rgba(28, 27, 24, 0.48)` | `rgba(242, 240, 236, 0.42)` | Accessible `3:1+` input, button & switch boundaries |
| `--accent-cairn` | `#4E6E63` *(muted moss/sage)* | `#7FA395` | Primary focus rings, active nav, primary CTA fill |
| `--diff-added-wash` | `rgba(78, 110, 99, 0.12)` | `rgba(127, 163, 149, 0.16)` | Soft settling highlight for AI note expansions |
| `--signal-recording` | `#B83731` *(warm vermilion)* | `#F07D77` | Live recording dot inside `Stop` pill |
| `--signal-live` | `#26734D` *(calm moss-green)* | `#63C795` | Active recording indicator dot & status in floating Quick Notes |
| `--signal-error` | `#B83731` | `#F07D77` | Destructive actions & inline validation errors |
| `--signal-warning` | `#925806` | `#D99B38` | Calm echo-risk / headphone hint (`≥ 5.14:1` AA) |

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

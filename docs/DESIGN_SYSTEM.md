# Khairn Design System (`docs/DESIGN_SYSTEM.md`)

> **Role**: Canonical UX, layout, typography, token, and anti-pattern specification for **Khairn** (`apps/desktop/src/`). Every AI coding agent and human contributor touching React components or CSS MUST read this file alongside [`../AGENTS.md`](../AGENTS.md).
>
> **Decision Records**: [`adr/0010-tactile-instrument-redesign-pebble-dock.md`](adr/0010-tactile-instrument-redesign-pebble-dock.md) (supersedes palette, Hero Recording Stage, and Settings modal from [`adr/0008`](adr/0008-pure-neutral-lavender-sage-hero-stage.md) and [`adr/0006`](adr/0006-calm-minimalist-hig-design-system.md))

---

## 1. The cairn philosophy

**Khairn** blends **`kh`** (*Khadiev*) with **`cairn`**: a balanced stack of stones that quietly marks the path without disturbing the landscape.

The interface follows a tactile desktop instrument direction inspired by Apple HIG, Google AI Edge Foresight, and calm physical audio tools. Flat matte writing surfaces stay free of card chrome, while interactive hardware controls receive subtle top catchlights, recessed grooves, and crisp press travel.

**North Star**: When you open Khairn beside a call, it feels calm, focused, and predictable.

---

## 2. Core UX rules

### Rule 1: Borderless writing canvas and Floating Frosted Pebble Dock
- **No SaaS card chrome**: Remove bordered boxes around `Meeting`, `Last meeting`, `Settings`, and `History` summary blocks. Divide content on one continuous matte canvas using ultra-faint `1px` horizontal hairlines (`8%` ink opacity).
- **Meeting canvas**: Open writing sheet (`max-width: 640px`) directly on `--bg-canvas` with mono date/status metadata, borderless editable title, `1px` hairline divider, and auto-expanding multiline notes synced non-destructively to immutable Layer 0 `shorthand_blocks`.
- **Floating Frosted Pebble Dock**: Anchored bottom-center on `Meeting`, morphing cleanly between states:
  - **Idle**: `[ Record ] [ Mic + System ] [ Auto ]` (shortcut keycap shown above `560px`).
  - **Armed**: Subtle lavender-sage under-dock wash, `Watching` sage chip, manual `Record` stays clickable.
  - **Recording**: `[ Stop ]  [ Pause ]  04:23  [3-stone cairn meter]  [ N seg ]  [ Discard ]`, with clickable segment pill toggling inline live transcript.
  - **Paused**: `[ Resume ]  [ Stop ]  04:23  Paused  [resting cairn meter]  [ N seg ]  [ Discard ]`, with periwinkle under-dock wash and rail LED.
  - **Saving**: Inline spinner (`Saving`) then checkmark (`Saved`) inside the primary button before returning calmly to the fresh `Meeting` sheet.
- **Ending grace banner**: When an auto-recorded call disconnects, float a quiet pill above the dock: `Call ended · Wrapping up in 20s` with `Keep recording` and `Stop now`.
- **Quiet `Last` and `Next` header strips**: Show `Last: Dec 29 · 0:09 ->` in the top bar with a frosted popover (`Open in History ->`), using short-clip and refusal guards so verbose LLM refusal prose never leaks into the preview. When local calendar sync is enabled and a timed event is active or starts within 30 minutes, show a quiet `Next: <Title> · 14:00` chip beside `Last:` with attendee pills and a `Start recording` action.
- **Inline speaker rename popover**: Clicking a remote speaker label (`Speaker 1`, `Speaker 2`) in live captions or History opens a frosted rename popover with one-click attendee suggestions from the linked calendar event. `You` always stays fixed.

### Rule 2: Collapsible `56px` icon rail and split-screen layout
```text
┌────┬─────────────────────────────────────────────────────┬────────────────────┐
│ 56 │  khairn | Meeting            [Last: Dec 29 ->] [Ask] │  Right Rail        │
│ px │─────────────────────────────────────────────────────│  (On-Demand Only)  │
│    │                                                     │                    │
│ •  │   Dec 30 · 13:28 · Ready                            │  Hidden when idle! │
│ ○  │   Untitled Meeting                                  │                    │
│ □  │   ──────────────────────────────────────────────    │  Slides open for   │
│    │   Jot agenda bullets before starting...             │  Context Cards or  │
│    │                                                     │  Live Q&A          │
│    │                                                     │  (Cmd/Ctrl + K)    │
│ ⚙  │         [ (mic) Record | Mic+Sys | Auto ]           │                    │
└────┴─────────────────────────────────────────────────────┴────────────────────┘
```
- **Collapsible `56px` left icon rail** (`Cmd/Ctrl+\` toggles `56px` icons-only and `196px` expanded). A `6px` status LED sits on the `Meeting` icon (`sage` when armed, `coral` when recording). `Settings` pins to the bottom.
- **Split-screen first**: Minimum desktop window width is `420px`, tuned for `440px` to `540px` tiled width beside Zoom or Meet. Below `560px`, hide shortcut keycaps and secondary `Last:` label text.
- **Right context rail (on-demand only)**: Hidden completely when idle. Slides open only when a verified Context Card arrives or the user opens **Ask** (`Cmd/Ctrl+K`).
- **Floating Quick Notes (`?window=quick-notes`)** and **Floating Call Toast (`?window=call-toast`)**: Compact always-on-top windows styled with the same Warm Chalk and Matte Graphite tokens. The Call Toast never steals focus (`focused(false)`).

### Rule 3: Two-voice local typography and copy diet
- **Sans voice**: `"Plus Jakarta Sans", "Inter", "SF Pro Text", -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif` for titles, labels, and notes.
- **Mono voice**: `"IBM Plex Mono", "JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, monospace` with `font-variant-numeric: tabular-nums` strictly for timers, shortcuts, segment counts, dates, and grace ticks.
- **Zero external font fetches**: Never link Google Fonts or any remote stylesheet (Zero-Cloud Network Law).
- **Sentence case only**: Use sentence-case headings without uppercase tracked eyebrows. Keep helper copy short and direct. Say `Auto-record` and `Watching for meetings` (never `Always listening`).

### Rule 4: Optical elevation, calm motion, and accessibility
- **Optical elevation only on touchable controls**: Containers stay flat. Interactive hardware gets a `1px` specular top highlight (`--specular-top`), subtle micro-elevation, and `translateY(1.5px)` press travel.
- **Monochrome third-party icons**: App icons in `Settings` (`Zoom`, `Browser calls`, `Teams`, `Slack`, `Discord`) render monochrome at rest.
- **Calm motion**: Spring easing `cubic-bezier(0.22, 1, 0.36, 1)` with `@media (prefers-reduced-motion: reduce)` disabling animations and instant transitions.
- **WebKitGTK friendliness**: Limit `backdrop-filter: blur(20px)` to compact floating chrome (Pebble Dock, popovers, toast), never full-viewport surfaces.
- **Accessibility**: Full keyboard navigation (`Tab`, `Esc`, `Cmd/Ctrl+\`, `Cmd/Ctrl+,`, `Cmd/Ctrl+T`, `Cmd/Ctrl+K`, `Cmd/Ctrl+R`), visible focus rings (`--lavender`), `role="switch"` on carved switches, arrow-key support on the notched grace slider, and `aria-live="polite"` on status updates. Never hijack bare `Space` globally.

---

## 3. Semantic CSS tokens (`apps/desktop/src/styles/tokens.css`)

All colors, spacing, radii, shadows, and motion tokens live in `apps/desktop/src/styles/tokens.css`. Never hardcode hex values inside feature components.

| Token | Light (Warm Chalk) | Dark (Matte Graphite) | Usage |
|---|---|---|---|
| `--bg-canvas` | `#F7F6F3` | `#141415` | Continuous borderless writing and Settings surface |
| `--bg-rail` | `#EFEEE9` | `#19191B` | Collapsible `56px` left icon rail |
| `--bg-surface` | `#FFFFFF` | `#202022` | Modals, elevated controls, solid fallback surface |
| `--bg-dock` | `rgba(255, 255, 255, 0.82)` | `rgba(32, 32, 35, 0.84)` | Frosted floating Pebble Dock |
| `--bg-popover` | `rgba(255, 255, 255, 0.90)` | `rgba(30, 30, 33, 0.94)` | Frosted popovers and floating call toast |
| `--groove-bg` | `#E5E4DE` | `#0F0F10` | Recessed switch tracks (OFF), slider groove, mic meter slot |
| `--hairline` | `rgba(24, 24, 27, 0.08)` | `rgba(244, 244, 245, 0.08)` | Subtle `1px` dividers |
| `--ink-primary` | `#18181B` | `#F4F4F5` | Titles, notes, active labels, timers |
| `--ink-muted` | `#6E6E6A` | `#9A9AA0` | Metadata, placeholders, inactive nav, hints |
| `--periwinkle` | `#6B7CE0` | `#7D8CF5` | Human primary actions (Record, core switches) |
| `--sage` | `#3F9E7E` | `#75C1A6` | Live audio LEDs, armed chip, live ticks |
| `--sage-text` | `#2C7A60` | `#8AD0B7` | Small AA-contrast sage labels |
| `--lavender` | `#9D8CF2` | `#B5A6FA` | Foresight AI accent, focus rings, top cairn stone |
| `--lavender-text` | `#6B57D6` | `#C5B9FC` | Small AA-contrast lavender labels (`Ask`) |
| `--coral` | `#D96574` | `#E87A88` | Active recording, Stop, Discard hover |

Legacy aliases (`--bg-sidebar`, `--border-hairline`, `--accent-primary`, `--accent-sage`, `--status-recording`, `--text-primary`, `--text-muted`) remain mapped inside `tokens.css` so secondary screens stay consistent.

---

## 4. UI anti-patterns

1. No purple/cyan neon gradients, glowing orbs, or sparkle icons on every control.
2. No SaaS card grids, multi-row formatting toolbars, or telemetry readouts on `Meeting`.
3. No persistent empty-state boxes in the right rail when idle.
4. No external Google Fonts or CDN stylesheet links.
5. No confusing technical jargon in user copy (say `Local model ready` or `Watching for meetings`, not `SQLite WAL flushed` or `kAudioProcessPropertyIsRunningInput`).

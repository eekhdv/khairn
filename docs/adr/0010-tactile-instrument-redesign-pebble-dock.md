# ADR-0010: Tactile instrument redesign with Warm Chalk, Matte Graphite, and Pebble Dock

**Date**: 2026-12-30
**Status**: accepted
**Deciders**: Project owner

## Context

The v0.3.0 design ([ADR-0008](0008-pure-neutral-lavender-sage-hero-stage.md)) introduced a pure neutral palette and a centered Hero Recording Stage. That layout worked well on wide windows, but three problems showed up as we planned Auto-Record and split-screen use next to Zoom or Google Meet:

1. Bordered card boxes around `Meeting`, `Last meeting`, and `Settings` added visual chrome and wasted width when tiling Khairn at `440px` to `540px`.
2. The `220px` labeled sidebar and the `minWidth: 780` window limit prevented comfortable side-by-side tiling next to a video call.
3. The blocking `SaveMeetingModal` popup interrupted users when stopping a recording and pulled focus away from the meeting sheet to `History`.

## Decision

Supersede ADR-0008's color palette, Hero Recording Stage placement, and modal `Settings` layout with a tactile desktop instrument design:

1. **Warm Chalk and Matte Graphite neutrals**: Use Warm Chalk in light mode (`#F7F6F3` canvas, `#EFEEE9` rail, `#E5E4DE` recessed groove, `#18181B` primary ink, `#6E6E6A` muted ink) and Matte Graphite in dark mode (`#141415` canvas, `#19191B` rail, `#0F0F10` recessed groove, `#F4F4F5` primary ink, `#9A9AA0` muted ink). Keep neutrals free of blue tint so the Khairn logo colors stay balanced.
2. **Semantic logo color roles**:
   - Periwinkle (`#6B7CE0` light, `#7D8CF5` dark) for human primary actions such as Record, core toggles, and active commits.
   - Sage (`#3F9E7E` light, `#75C1A6` dark, `#2C7A60` light text, `#8AD0B7` dark text) for live audio readiness, `Mic + System`, `Watching` LEDs, segment counters, and mic meter ticks.
   - Soft Lavender (`#9D8CF2` light, `#B5A6FA` dark, `#6B57D6` light text, `#C5B9FC` dark text) for Foresight AI actions (`Ask`), focus rings, ambient armed under-dock wash, and the top stone of the cadence meter.
   - Muted Coral-Rose (`#D96574` light, `#E87A88` dark) for active recording, Stop, and Discard hover states.
3. **Flat containers with optical hardware**: Remove bordered SaaS boxes around `Meeting`, `Last meeting`, `Settings`, and `History` summary rows, separating content with `1px` hairlines (`8%` ink opacity). Reserve subtle top catchlights, recessed grooves, and `translateY(1.5px)` press travel strictly for touchable controls (Pebble Dock, primary Record/Stop button, carved switches, notched slider, and popovers).
4. **Two-voice local typography**: Pair a humanist sans font stack (`"Plus Jakarta Sans", "Inter", "SF Pro Text", -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif`) for prose and headings with a `tabular-nums` monospace stack (`"IBM Plex Mono", "JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, monospace`) for timers, shortcuts, segment counts, and grace ticks. Keep zero external font downloads (Zero-Cloud Network Law). Use sentence-case headings only.
5. **Collapsible `56px` icon rail and split-screen `minWidth: 420`**: Replace the `220px` sidebar with a `56px` icon rail that expands to `196px` (`Cmd/Ctrl+\`). Lower Tauri `minWidth` from `780` to `420` so Khairn fits neatly at `440px` to `540px` beside a call window. Hide shortcut keycaps and secondary labels below `560px`.
6. **Borderless `Meeting` canvas and Floating Frosted Pebble Dock**: Anchor a frosted bottom-center dock (`backdrop-filter: blur(20px)` on the compact dock only, with solid translucent fallback for WebKitGTK performance) that morphs between Idle (`Record`, `Mic + System`, `Auto`), Armed (ambient lavender-sage wash, `Watching` chip, manual `Record` still active), and Recording (`Stop`, `tabular-nums` timer, 3-Stone Cairn cadence meter, segment count toggle, `Discard`). Show inline `Saving` spinner then `Saved` checkmark inside the dock button instead of opening `SaveMeetingModal` or jumping to `History`. Move `Last meeting` to a quiet header strip with a frosted detail popover.
7. **Inline architectural `Settings`**: Render `Settings` directly on the main canvas (`max-width: 600px`, hairline-divided sections) with carved-channel pebble switches, a click-to-snap 4-detent notched slider (`15s`, `20s`, `30s`, `Off`), monochrome third-party app icons, and a 14-tick live microphone meter active only while `Settings` is open.

## Alternatives considered

### Keep the v0.3.0 Hero Recording Stage and Settings modal
- **Pros**: No CSS or layout migration.
- **Cons**: Card chrome crowds split-screen windows, the modal hides audio settings during calls, and the centered 76px circle leaves no natural home for `Auto`, `Watching`, `Discard`, or ending-grace controls.
- **Why not**: Auto-Record needs calm, continuous status visibility without adding dashboard clutter.

### Fetch Plus Jakarta Sans and IBM Plex Mono from Google Fonts
- **Pros**: Guaranteed exact font rendering on fresh Linux installs.
- **Cons**: Sends outbound HTTPS requests on app launch, violating the Zero-Cloud Network Law ([ADR-0003](0003-pluggable-local-ai-zero-cloud.md)).
- **Why not**: Local system fallback stacks keep runtime 100% offline with zero external requests.

## Consequences

### Positive
- Khairn tiles cleanly at `440px` to `540px` next to Zoom or Google Meet.
- Stopping a call gives calm inline confirmation and keeps the user on a fresh writing sheet.
- Optical contrast separates clickable controls from flat reading surfaces.

### Negative
- Removing `SaveMeetingModal` means untitled meetings receive an automatic timestamp or detected-app title until edited inline on the canvas or in `History`.
- Frosted `backdrop-filter` is limited strictly to small floating chrome (dock, popovers, toast) to avoid WebKitGTK scrolling regressions.

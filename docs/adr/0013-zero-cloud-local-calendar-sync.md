# ADR-0013: Zero-cloud local calendar sync

**Date**: 2026-12-31
**Status**: accepted
**Deciders**: Project owner

## Context

Users often join back-to-back calls and want Khairn to suggest the meeting title, surface what is coming up next, and spell attendee names correctly in transcripts. Issue [#8](https://github.com/eekhdv/khairn/issues/8) asks for optional calendar sync using local `.ics` or CalDAV sources.

Hard Invariant #1 ([ADR-0003](0003-pluggable-local-ai-zero-cloud.md)) forbids outbound runtime network requests and keeps the Linux Flatpak sandbox offline. Adding direct HTTPS CalDAV calls to iCloud, Google, or remote servers would introduce credential storage, remote HTTP egress, and a conflict with Khairn's zero-cloud guarantee.

## Decision

1. **Keep Khairn strictly offline at runtime**: Do not add remote HTTPS CalDAV clients or store calendar passwords inside Khairn.
2. **Support three local-only calendar sources** (off by default, opt-in in Settings):
   - **Local `.ics` files and folders**: Read watched `.ics` files or directories exported or synced by desktop tools such as Evolution, Thunderbird, `vdirsyncer`, Nextcloud desktop, or Proton Bridge exports.
   - **macOS native Calendar cache (`EventKit`)**: Extend `khairn-audio-tap` with `--mode calendar-events` using Apple's `EventKit` framework. This reads events already synced to the Mac by the operating system (including iCloud, Google, or Exchange accounts configured in macOS) without Khairn opening any network socket. Only request permission when the user explicitly clicks to connect macOS Calendar (`--prompt`); background polling never pops a permission dialog.
   - **Loopback CalDAV or `.ics` URLs**: Allow local bridges (`http://127.0.0.1:<port>`, `http://[::1]:<port>`, or `unix:///...`) such as Radicale or DavMail, strictly checked by `validate_loopback_endpoint`. Non-loopback URLs are hard-rejected.
3. **Structured RFC 5545 parsing with safe guards**: Parse `UID`, `SUMMARY`, `LOCATION`, `STATUS:CANCELLED`, `ATTENDEE` / `ORGANIZER` names (skipping room and resource entries), `VTIMEZONE` offsets, `EXDATE`, and daily or weekly `RRULE` recurrences. Skip all-day events so holidays never hijack meeting titles.
4. **Quiet UX and cross-feature reuse**: Show a small `Next:` chip beside `Last:` in the header only when a timed event is in progress or starts within 30 minutes. Match active events in `[-10 min, +30 min]` to auto-title new untitled or auto-recorded meetings, pass event titles and attendee names into STT hotword context, and offer attendees as one-click suggestions when renaming diarized speakers.

## Alternatives considered

### Direct HTTPS CalDAV inside Khairn
- **Pros**: Works with remote CalDAV servers without a local sync daemon like `vdirsyncer`.
- **Cons**: Requires remote HTTPS egress, credential management, and breaking the Zero-Cloud Network Law ([ADR-0003](0003-pluggable-local-ai-zero-cloud.md)) and zero-network Flatpak sandbox.
- **Why not**: Users who want server sync already have OS Calendar on macOS or local `.ics`/loopback tools (`vdirsyncer`, Radicale, Evolution, Thunderbird) on Linux.

### Full OAuth integrations with Google Calendar and Microsoft Graph
- **Pros**: Native cloud account sign-in.
- **Cons**: Requires cloud OAuth client IDs, token refresh, remote network traffic, and violates Khairn's local-only privacy promise.
- **Why not**: Out of scope for a zero-cloud desktop app.

## Consequences

### Positive
- Preserves the Zero-Cloud Network Law and offline Flatpak sandbox with zero calendar credentials in Khairn.
- Gives macOS users instant support for existing system calendars with read-only `EventKit` access.
- Improves transcript spelling and speaker renaming by reusing local attendee lists.

### Negative
- Linux users who keep calendars only in cloud services must sync them locally with Evolution, Thunderbird, `vdirsyncer`, or a loopback CalDAV server.
- Monthly or yearly `RRULE` rules are not expanded in `v0.7.0` (only daily and weekly recurrences are expanded locally).

import { callIpc } from "./client";
import type { CalendarSourceKind, CalendarUpcomingResponse } from "./types";

export interface CalendarSourceValidation {
  valid: boolean;
  eventCount: number;
  message: string;
}

export async function listUpcomingCalendarEvents(
  windowHours = 24,
): Promise<CalendarUpcomingResponse> {
  return callIpc<CalendarUpcomingResponse>(
    "calendar_list_upcoming",
    { input: { windowHours } },
    () => ({
      events: [],
      nextEvent: null,
      macosPermission: "unsupported",
      warnings: [],
    }),
  );
}

export async function requestMacosCalendarAccess(): Promise<CalendarUpcomingResponse> {
  return callIpc<CalendarUpcomingResponse>(
    "calendar_request_macos_access",
    undefined,
    () => ({
      events: [],
      nextEvent: null,
      macosPermission: "unsupported",
      warnings: [],
    }),
  );
}

export async function validateCalendarSource(
  kind: CalendarSourceKind,
  pathOrUrl: string,
): Promise<CalendarSourceValidation> {
  return callIpc<CalendarSourceValidation>(
    "calendar_validate_source",
    { input: { kind, pathOrUrl } },
    () => {
      const trimmed = pathOrUrl.trim();
      if (!trimmed) {
        return { valid: false, eventCount: 0, message: "Path or URL must not be empty." };
      }
      if (
        kind === "loopbackUrl" &&
        !trimmed.startsWith("http://127.0.0.1") &&
        !trimmed.startsWith("http://[::1]") &&
        !trimmed.startsWith("unix://")
      ) {
        return {
          valid: false,
          eventCount: 0,
          message: "Local-only address required (127.0.0.1, ::1, or unix:///).",
        };
      }
      return { valid: true, eventCount: 0, message: "Ready to read locally." };
    },
  );
}

export async function pickCalendarIcsPath(): Promise<{ path: string | null }> {
  return callIpc<{ path: string | null }>(
    "calendar_pick_ics_path",
    undefined,
    () => ({ path: null }),
  );
}

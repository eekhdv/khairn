import { describe, expect, it } from "vitest";
import {
  formatDefaultMeetingTitle,
  formatDuration,
  formatElapsed,
  formatMeetingDateTime,
  pluralize,
} from "./format-timestamp";

describe("formatElapsed", () => {
  it("formats sub-hour elapsed durations as mm:ss", () => {
    expect(formatElapsed(0)).toBe("00:00");
    expect(formatElapsed(75_000)).toBe("01:15");
  });

  it("formats multi-hour elapsed durations as h:mm:ss", () => {
    expect(formatElapsed(3_661_000)).toBe("1:01:01");
  });
});

describe("formatMeetingDateTime and helpers", () => {
  it("formats meeting date/time and default title with optional app suffix", () => {
    const sample = new Date(2026, 11, 27, 14, 5).getTime();
    expect(formatMeetingDateTime(sample, "en-US")).toBe("Dec 27, 14:05");
    expect(formatDefaultMeetingTitle(sample, undefined, "en-US")).toBe("Meeting · Dec 27, 14:05");
    expect(formatDefaultMeetingTitle(sample, "Zoom", "en-US")).toBe(
      "Meeting · Dec 27, 14:05 · Zoom",
    );
  });

  it("formats duration cleanly", () => {
    expect(formatDuration(1000, null)).toBeNull();
    expect(formatDuration(1000, 1000)).toBeNull();
    expect(formatDuration(0, 42_000)).toBe("42s");
    expect(formatDuration(0, 27 * 60_000)).toBe("27m");
    expect(formatDuration(0, 75 * 60_000)).toBe("1h 15m");
    expect(formatDuration(0, 75 * 60_000, 12 * 60_000)).toBe("12m");
  });

  it("pluralizes counts properly using Intl.PluralRules", () => {
    expect(pluralize(0, "segment", "segments", "en-US")).toBe("0 segments");
    expect(pluralize(1, "segment", "segments", "en-US")).toBe("1 segment");
    expect(pluralize(2, "segment", "segments", "en-US")).toBe("2 segments");
  });
});

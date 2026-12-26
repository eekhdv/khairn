import { describe, expect, it } from "vitest";
import { formatElapsed } from "./format-timestamp";

describe("formatElapsed", () => {
  it("formats sub-hour elapsed durations as mm:ss", () => {
    expect(formatElapsed(0)).toBe("00:00");
    expect(formatElapsed(75_000)).toBe("01:15");
  });

  it("formats multi-hour elapsed durations as h:mm:ss", () => {
    expect(formatElapsed(3_661_000)).toBe("1:01:01");
  });
});

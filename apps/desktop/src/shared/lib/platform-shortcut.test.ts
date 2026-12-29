import { describe, expect, it } from "vitest";
import { formatShortcutBadge, isMacPlatform } from "./platform-shortcut";

describe("platform-shortcut", () => {
  it("detects macOS from probe OS string", () => {
    expect(isMacPlatform("macos")).toBe(true);
    expect(isMacPlatform("darwin")).toBe(true);
    expect(isMacPlatform("linux")).toBe(false);
    expect(isMacPlatform("windows")).toBe(false);
  });

  it("formats shortcut badges per platform", () => {
    expect(formatShortcutBadge("r", true)).toBe("⌘R");
    expect(formatShortcutBadge("r", false)).toBe("Ctrl+R");
    expect(formatShortcutBadge(",", true)).toBe("⌘,");
    expect(formatShortcutBadge(",", false)).toBe("Ctrl+,");
  });
});

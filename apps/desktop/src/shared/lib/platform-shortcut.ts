export function isMacPlatform(probeOs?: string | null): boolean {
  const normalizedProbe = probeOs?.trim().toLowerCase();
  if (normalizedProbe) {
    return normalizedProbe.includes("mac") || normalizedProbe.includes("darwin");
  }
  if (typeof navigator === "undefined") return false;
  const platform = navigator.platform?.toLowerCase() ?? "";
  if (platform.includes("mac")) return true;
  const ua = navigator.userAgent?.toLowerCase() ?? "";
  return ua.includes("mac os");
}

export function formatShortcutBadge(key: string, isMac: boolean): string {
  const label = key.toUpperCase();
  return isMac ? `⌘${label}` : `Ctrl+${label}`;
}

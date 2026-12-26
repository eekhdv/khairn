export function isLoopbackEndpoint(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed) return false;
  if (trimmed.startsWith("unix:///") && trimmed.length > "unix:///".length) {
    return true;
  }
  try {
    const parsed = new URL(trimmed);
    if (parsed.protocol !== "http:") return false;
    return parsed.hostname === "127.0.0.1" || parsed.hostname === "[::1]" || parsed.hostname === "::1";
  } catch {
    return false;
  }
}

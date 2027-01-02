export function formatElapsed(elapsedMs: number): string {
  const totalSeconds = Math.max(0, Math.floor(elapsedMs / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return hours > 0 ? `${hours}:${pad(minutes)}:${pad(seconds)}` : `${pad(minutes)}:${pad(seconds)}`;
}

export function formatMeetingDateTime(timestampMs: number, locale?: string): string {
  const d = new Date(timestampMs);
  return new Intl.DateTimeFormat(locale, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  }).format(d);
}

export function formatDuration(
  startedAtMs: number,
  endedAtMs: number | null,
  activeDurationMs?: number | null,
): string | null {
  const spanMs =
    typeof activeDurationMs === "number" && activeDurationMs > 0
      ? activeDurationMs
      : endedAtMs !== null && endedAtMs > startedAtMs
        ? endedAtMs - startedAtMs
        : null;
  if (spanMs === null) return null;
  const totalSeconds = Math.round(spanMs / 1000);
  if (totalSeconds < 60) return `${totalSeconds}s`;
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  if (hours > 0) return `${hours}h ${minutes}m`;
  return `${minutes}m`;
}

export function formatDefaultMeetingTitle(
  startedAtMs: number,
  detectedApp?: string,
  locale?: string,
): string {
  const base = `Meeting · ${formatMeetingDateTime(startedAtMs, locale)}`;
  const cleanApp = detectedApp?.trim();
  return cleanApp ? `${base} · ${cleanApp}` : base;
}

export function pluralize(
  count: number,
  singular: string,
  plural = `${singular}s`,
  locale?: string,
): string {
  const rule = new Intl.PluralRules(locale).select(count);
  return `${count} ${rule === "one" ? singular : plural}`;
}

import type { MeetingSummary } from "@/shared/api/types";
import {
  formatDuration,
  formatMeetingDateTime,
  pluralize,
} from "@/shared/lib/format-timestamp";

interface LastMeetingPreviewCardProps {
  meeting: MeetingSummary;
  isSummarizing?: boolean;
  onOpen: (meetingId: string) => void;
}

const REFUSAL_PATTERNS = [
  "the provided transcript",
  "there is not enough information",
  "does not contain enough",
  "insufficient information",
  "only a greeting",
  "cannot generate a summary",
  "no substantive content",
  "nothing to summarize",
];

export function isRefusalSummary(text: string): boolean {
  const lower = text.trim().toLowerCase();
  return REFUSAL_PATTERNS.some((pattern) => lower.includes(pattern));
}

export function LastMeetingPreviewCard({
  meeting,
  isSummarizing = false,
  onOpen,
}: LastMeetingPreviewCardProps) {
  const duration = formatDuration(meeting.startedAtMs, meeting.endedAtMs);
  const durationSeconds =
    meeting.endedAtMs !== null && meeting.endedAtMs > meeting.startedAtMs
      ? Math.round((meeting.endedAtMs - meeting.startedAtMs) / 1000)
      : null;
  const rawSnippet = meeting.summary?.trim() ?? "";
  const hasUsableSummary = rawSnippet.length > 0 && !isRefusalSummary(rawSnippet);
  const isShortClip =
    meeting.segmentCount === 0 || (durationSeconds !== null && durationSeconds < 30);

  const fallbackCopy = isSummarizing
    ? "Finishing transcript and generating summary…"
    : isShortClip
      ? duration
        ? `Short clip (${duration}) · No summary generated.`
        : "Short clip · No summary generated."
      : meeting.shorthandCount > 0
        ? `${pluralize(meeting.shorthandCount, "note")} saved locally.`
        : "No summary generated.";

  return (
    <section aria-label="Last meeting preview" style={{ marginTop: "var(--space-8)" }}>
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          marginBottom: "var(--space-2)",
        }}
      >
        <span style={{ fontSize: "var(--text-xs)", fontWeight: 500, color: "var(--text-muted)" }}>
          Last meeting
        </span>
        {isSummarizing && (
          <span
            role="status"
            style={{ fontSize: "var(--text-xs)", color: "var(--accent-sage-text)" }}
          >
            Writing summary…
          </span>
        )}
      </div>

      <button
        type="button"
        className="khairn-last-meeting-card"
        onClick={() => onOpen(meeting.id)}
      >
        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "baseline",
            gap: "var(--space-3)",
            width: "100%",
            flexWrap: "wrap",
          }}
        >
          <span
            style={{
              fontWeight: 600,
              fontSize: "var(--text-base)",
              color: "var(--text-primary)",
              minWidth: 0,
              overflowWrap: "break-word",
            }}
          >
            {meeting.title}
          </span>
          <span
            style={{
              fontSize: "var(--text-xs)",
              color: "var(--accent-sage-text)",
              fontWeight: 500,
              flexShrink: 0,
            }}
          >
            View in History →
          </span>
        </div>

        <div
          className="tabular-nums"
          style={{ fontSize: "var(--text-xs)", color: "var(--text-muted)" }}
        >
          {formatMeetingDateTime(meeting.startedAtMs)}
          {duration ? ` · ${duration}` : ""} · {pluralize(meeting.segmentCount, "segment")} ·{" "}
          {meeting.audioRetained ? "Audio saved" : "Audio removed"}
        </div>

        <p
          className="khairn-last-meeting-snippet"
          style={{ color: hasUsableSummary ? "var(--ink-secondary)" : "var(--text-muted)" }}
        >
          {hasUsableSummary ? rawSnippet : fallbackCopy}
        </p>
      </button>
    </section>
  );
}

import { useState } from "react";
import type { MeetingSearchHit, MeetingSummary } from "@/entities/meeting";
import { Button } from "@/shared/ui/Button";

interface MeetingHistoryViewProps {
  meetings: MeetingSummary[];
  searchHits: MeetingSearchHit[];
  onSearch: (query: string) => void;
  onDeleteAudio: (meetingId: string) => void;
  onExportMarkdown: (meetingId: string) => void;
}

export function MeetingHistoryView({
  meetings,
  searchHits,
  onSearch,
  onDeleteAudio,
  onExportMarkdown,
}: MeetingHistoryViewProps) {
  const [query, setQuery] = useState("");

  return (
    <section className="khairn-sanctuary-inner" aria-label="Meeting history">
      <h1 style={{ fontSize: 20, fontWeight: 600, marginTop: 0 }}>History</h1>
      <input
        className="khairn-input"
        aria-label="Search past meetings"
        placeholder="Search transcripts and notes..."
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          onSearch(e.target.value);
        }}
      />

      {query.trim().length > 0 && (
        <div style={{ marginTop: "var(--space-6)" }}>
          <h2 style={{ fontSize: 13, color: "var(--ink-muted)", fontWeight: 500 }}>Matches</h2>
          {searchHits.length === 0 ? (
            <p style={{ color: "var(--ink-muted)", fontSize: 14 }}>No matches found locally.</p>
          ) : (
            <ul style={{ listStyle: "none", padding: 0, display: "grid", gap: "var(--space-3)" }}>
              {searchHits.map((hit, idx) => (
                <li
                  key={`${hit.meetingId}-${idx}`}
                  style={{ paddingBottom: "var(--space-3)", borderBottom: "1px solid var(--border-hairline)" }}
                >
                  <div style={{ fontWeight: 500 }}>{hit.title}</div>
                  <div style={{ color: "var(--ink-secondary)", fontSize: 13 }}>{hit.snippet}</div>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}

      <ul
        style={{
          listStyle: "none",
          padding: 0,
          marginTop: "var(--space-6)",
          display: "grid",
          gap: "var(--space-3)",
        }}
      >
        {meetings.length === 0 ? (
          <li style={{ color: "var(--ink-muted)", fontSize: 14 }}>No meetings recorded yet.</li>
        ) : (
          meetings.map((meeting) => (
            <li
              key={meeting.id}
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "var(--space-4)",
                paddingBottom: "var(--space-3)",
                borderBottom: "1px solid var(--border-hairline)",
              }}
            >
              <div>
                <div style={{ fontWeight: 500 }}>{meeting.title}</div>
                <div style={{ fontSize: 12, color: "var(--ink-muted)" }} className="tabular-nums">
                  {meeting.segmentCount} segments · {meeting.audioRetained ? "Audio saved" : "Audio removed"}
                </div>
              </div>
              <div style={{ display: "flex", gap: "var(--space-2)" }}>
                <Button variant="quiet" onClick={() => onExportMarkdown(meeting.id)}>
                  Export
                </Button>
                {meeting.audioRetained && (
                  <Button variant="quiet" onClick={() => onDeleteAudio(meeting.id)}>
                    Delete audio
                  </Button>
                )}
              </div>
            </li>
          ))
        )}
      </ul>
    </section>
  );
}

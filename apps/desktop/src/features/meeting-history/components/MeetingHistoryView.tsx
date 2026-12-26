import { useState } from "react";
import type {
  MeetingDetailPayload,
  MeetingSearchHit,
  MeetingSummary,
} from "@/entities/meeting";
import { formatElapsed } from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";
import { DiffSpan } from "@/shared/ui/DiffSpan";

interface MeetingHistoryViewProps {
  meetings: MeetingSummary[];
  searchHits: MeetingSearchHit[];
  selectedDetail: MeetingDetailPayload | null;
  onSearch: (query: string) => void;
  onSelectMeeting: (meetingId: string) => void;
  onCloseDetail: () => void;
  onDeleteAudio: (meetingId: string) => void;
  onExportMarkdown: (meetingId: string) => void;
}

export function MeetingHistoryView({
  meetings,
  searchHits,
  selectedDetail,
  onSearch,
  onSelectMeeting,
  onCloseDetail,
  onDeleteAudio,
  onExportMarkdown,
}: MeetingHistoryViewProps) {
  const [query, setQuery] = useState("");

  if (selectedDetail) {
    const latestByAnchor = new Map(
      selectedDetail.enhanced.map((block) => [block.shorthandBlockId, block]),
    );

    return (
      <section className="khairn-sanctuary-inner" aria-label="Archived meeting review">
        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            gap: "var(--space-3)",
            marginBottom: "var(--space-6)",
          }}
        >
          <Button variant="quiet" onClick={onCloseDetail}>
            ← Back to History
          </Button>
          <div style={{ display: "flex", gap: "var(--space-2)" }}>
            <Button variant="quiet" onClick={() => onExportMarkdown(selectedDetail.meeting.id)}>
              Export .md
            </Button>
            {selectedDetail.meeting.audioRetained && (
              <Button variant="quiet" onClick={() => onDeleteAudio(selectedDetail.meeting.id)}>
                Delete audio
              </Button>
            )}
          </div>
        </div>

        <h1 style={{ fontSize: 22, fontWeight: 600, margin: "0 0 var(--space-1)" }}>
          {selectedDetail.meeting.title}
        </h1>
        <p style={{ fontSize: 13, color: "var(--ink-muted)", margin: "0 0 var(--space-6)" }}>
          <span>{selectedDetail.meeting.audioRetained ? "Audio saved" : "Audio removed"}</span> ·{" "}
          <span className="tabular-nums">{selectedDetail.segments.length}</span> segments
        </p>

        <h2 style={{ fontSize: 13, color: "var(--ink-muted)", fontWeight: 500 }}>Notes</h2>
        {selectedDetail.shorthand.length === 0 ? (
          <p style={{ color: "var(--ink-muted)", fontSize: 14 }}>No shorthand notes saved.</p>
        ) : (
          <ul style={{ listStyle: "none", padding: 0, display: "grid", gap: "var(--space-3)" }}>
            {selectedDetail.shorthand.map((block) => {
              const exp = latestByAnchor.get(block.id);
              return (
                <li key={block.id}>
                  <div style={{ fontWeight: 500 }}>{block.text}</div>
                  {exp && (
                    <div style={{ color: "var(--ink-secondary)", fontSize: 14, marginTop: 4 }}>
                      <DiffSpan ops={exp.diffOps} />
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
        )}

        <h2
          style={{
            fontSize: 13,
            color: "var(--ink-muted)",
            fontWeight: 500,
            marginTop: "var(--space-8)",
          }}
        >
          Transcript
        </h2>
        {selectedDetail.segments.length === 0 ? (
          <p style={{ color: "var(--ink-muted)", fontSize: 14 }}>No transcript segments saved.</p>
        ) : (
          <ul style={{ listStyle: "none", padding: 0, display: "grid", gap: "var(--space-2)" }}>
            {selectedDetail.segments.map((seg) => (
              <li key={seg.id} style={{ display: "flex", gap: "12px", fontSize: 14 }}>
                <span
                  className="tabular-nums"
                  style={{ color: "var(--ink-muted)", minWidth: "44px", fontSize: 12 }}
                >
                  {formatElapsed(seg.startMs)}
                </span>
                <span style={{ color: "var(--ink-secondary)", fontWeight: 500, minWidth: "56px" }}>
                  {seg.speaker === "selfUser" ? "You" : "Remote"}
                </span>
                <span>{seg.text}</span>
              </li>
            ))}
          </ul>
        )}
      </section>
    );
  }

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
              {searchHits.map((hit) => (
                <li
                  key={`${hit.meetingId}-${hit.matchedAtMs}-${hit.source}`}
                  style={{
                    paddingBottom: "var(--space-3)",
                    borderBottom: "1px solid var(--border-hairline)",
                  }}
                >
                  <button
                    type="button"
                    className="khairn-btn khairn-btn-quiet"
                    style={{ padding: 0, fontWeight: 500 }}
                    onClick={() => onSelectMeeting(hit.meetingId)}
                  >
                    {hit.title}
                  </button>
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
                <button
                  type="button"
                  className="khairn-btn khairn-btn-quiet"
                  style={{ padding: 0, fontWeight: 500, fontSize: 15 }}
                  onClick={() => onSelectMeeting(meeting.id)}
                >
                  {meeting.title}
                </button>
                <div style={{ fontSize: 12, color: "var(--ink-muted)" }} className="tabular-nums">
                  {meeting.segmentCount} segments ·{" "}
                  {meeting.audioRetained ? "Audio saved" : "Audio removed"}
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

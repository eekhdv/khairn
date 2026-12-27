import { useEffect, useState } from "react";
import type {
  MeetingDetailPayload,
  MeetingSearchHit,
  MeetingSummary,
} from "@/entities/meeting";
import type { EnhancedBlock } from "@/shared/api/types";
import {
  formatDuration,
  formatElapsed,
  formatMeetingDateTime,
  pluralize,
} from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";
import { DiffSpan } from "@/shared/ui/DiffSpan";

interface MeetingHistoryViewProps {
  meetings: MeetingSummary[];
  searchHits: MeetingSearchHit[];
  selectedDetail: MeetingDetailPayload | null;
  summarizingMeetingId?: string | null;
  onSearch: (query: string) => void;
  onSelectMeeting: (meetingId: string) => void;
  onCloseDetail: () => void;
  onRenameMeeting?: (meetingId: string, title: string) => void;
  onDeleteMeeting?: (meetingId: string) => void;
  onDeleteAudio: (meetingId: string) => void;
  onOpenAudioFolder?: (meetingId: string) => void;
  onExportMarkdown: (meetingId: string) => void;
}

function PencilIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M11.6 2.4L13.6 4.4L5.2 12.8L2.4 13.6L3.2 10.8L11.6 2.4Z"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinejoin="round"
      />
    </svg>
  );
}

function latestEnhancedByAnchor(enhanced: EnhancedBlock[]): Map<string, EnhancedBlock> {
  const map = new Map<string, EnhancedBlock>();
  for (const block of enhanced) {
    const prev = map.get(block.shorthandBlockId);
    if (!prev || block.revision >= prev.revision) {
      map.set(block.shorthandBlockId, block);
    }
  }
  return map;
}

export function MeetingHistoryView({
  meetings,
  searchHits,
  selectedDetail,
  summarizingMeetingId = null,
  onSearch,
  onSelectMeeting,
  onCloseDetail,
  onRenameMeeting,
  onDeleteMeeting,
  onDeleteAudio,
  onOpenAudioFolder,
  onExportMarkdown,
}: MeetingHistoryViewProps) {
  const [query, setQuery] = useState("");
  const [editingRowId, setEditingRowId] = useState<string | null>(null);
  const [rowTitleDraft, setRowTitleDraft] = useState("");
  const [editingDetailTitle, setEditingDetailTitle] = useState(false);
  const [detailTitleDraft, setDetailTitleDraft] = useState("");

  useEffect(() => {
    setEditingDetailTitle(false);
    setDetailTitleDraft(selectedDetail?.meeting.title ?? "");
  }, [selectedDetail?.meeting.id, selectedDetail?.meeting.title]);

  const commitRowRename = (meetingId: string, originalTitle: string) => {
    const trimmed = rowTitleDraft.trim();
    setEditingRowId(null);
    if (trimmed && trimmed !== originalTitle) {
      onRenameMeeting?.(meetingId, trimmed);
    }
  };

  const commitDetailRename = (meetingId: string, originalTitle: string) => {
    const trimmed = detailTitleDraft.trim();
    setEditingDetailTitle(false);
    if (trimmed && trimmed !== originalTitle) {
      onRenameMeeting?.(meetingId, trimmed);
    }
  };

  if (selectedDetail) {
    const latestByAnchor = latestEnhancedByAnchor(selectedDetail.enhanced);
    const duration = formatDuration(
      selectedDetail.meeting.startedAtMs,
      selectedDetail.meeting.endedAtMs,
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
            flexWrap: "wrap",
          }}
        >
          <Button variant="quiet" onClick={onCloseDetail}>
            ← Back to History
          </Button>
          <div style={{ display: "flex", gap: "var(--space-2)", flexWrap: "wrap" }}>
            <Button variant="quiet" onClick={() => onExportMarkdown(selectedDetail.meeting.id)}>
              Export .md
            </Button>
            {selectedDetail.meeting.audioRetained && onOpenAudioFolder && (
              <Button variant="quiet" onClick={() => onOpenAudioFolder(selectedDetail.meeting.id)}>
                Open audio folder
              </Button>
            )}
            {selectedDetail.meeting.audioRetained && (
              <Button variant="quiet" onClick={() => onDeleteAudio(selectedDetail.meeting.id)}>
                Delete audio
              </Button>
            )}
            {onDeleteMeeting && (
              <Button variant="quiet" onClick={() => onDeleteMeeting(selectedDetail.meeting.id)}>
                Delete meeting
              </Button>
            )}
          </div>
        </div>

        {editingDetailTitle ? (
          <input
            className="khairn-input"
            aria-label="Edit meeting title"
            autoFocus
            value={detailTitleDraft}
            onChange={(e) => setDetailTitleDraft(e.target.value)}
            onBlur={() =>
              commitDetailRename(selectedDetail.meeting.id, selectedDetail.meeting.title)
            }
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                commitDetailRename(selectedDetail.meeting.id, selectedDetail.meeting.title);
              } else if (e.key === "Escape") {
                setDetailTitleDraft(selectedDetail.meeting.title);
                setEditingDetailTitle(false);
              }
            }}
            style={{ fontSize: 22, fontWeight: 600, marginBottom: "var(--space-2)" }}
          />
        ) : (
          <h1 style={{ margin: "0 0 var(--space-1)" }}>
            <button
              type="button"
              className="khairn-title-inline-btn"
              title="Click to rename meeting"
              onClick={() => {
                setDetailTitleDraft(selectedDetail.meeting.title);
                setEditingDetailTitle(true);
              }}
            >
              <span>{selectedDetail.meeting.title}</span>
              <PencilIcon />
            </button>
          </h1>
        )}

        <p style={{ fontSize: 13, color: "var(--ink-muted)", margin: "0 0 var(--space-6)" }}>
          <span>{formatMeetingDateTime(selectedDetail.meeting.startedAtMs)}</span>
          {duration ? (
            <>
              {" "}
              · <span className="tabular-nums">{duration}</span>
            </>
          ) : null}{" "}
          · <span>{selectedDetail.meeting.audioRetained ? "Audio saved" : "Audio removed"}</span> ·{" "}
          <span className="tabular-nums">
            {pluralize(selectedDetail.segments.length, "segment")}
          </span>
        </p>

        {(summarizingMeetingId === selectedDetail.meeting.id ||
          (selectedDetail.meeting.summary && selectedDetail.meeting.summary.trim().length > 0)) && (
          <section
            aria-label="Meeting summary"
            style={{
              padding: "var(--space-4)",
              marginBottom: "var(--space-6)",
              borderRadius: "var(--radius-md)",
              border: "1px solid var(--border-hairline)",
              background: "var(--bg-elevated)",
            }}
          >
            <h2
              style={{
                fontSize: 12,
                color: "var(--ink-muted)",
                fontWeight: 500,
                margin: "0 0 var(--space-2)",
              }}
            >
              Summary
            </h2>
            {summarizingMeetingId === selectedDetail.meeting.id ? (
              <p style={{ margin: 0, fontSize: 14, color: "var(--ink-secondary)" }}>
                Writing summary...
              </p>
            ) : (
              <div
                style={{
                  margin: 0,
                  fontSize: 14,
                  color: "var(--ink-primary)",
                  whiteSpace: "pre-wrap",
                  lineHeight: 1.6,
                }}
              >
                {selectedDetail.meeting.summary}
              </div>
            )}
          </section>
        )}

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
          meetings.map((meeting) => {
            const duration = formatDuration(meeting.startedAtMs, meeting.endedAtMs);
            const isEditing = editingRowId === meeting.id;
            return (
              <li
                key={meeting.id}
                className="khairn-history-row"
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "var(--space-4)",
                  paddingBottom: "var(--space-3)",
                  borderBottom: "1px solid var(--border-hairline)",
                }}
              >
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div style={{ display: "flex", alignItems: "center", gap: "var(--space-1)" }}>
                    {isEditing ? (
                      <input
                        className="khairn-input"
                        aria-label="Rename meeting title"
                        autoFocus
                        value={rowTitleDraft}
                        onChange={(e) => setRowTitleDraft(e.target.value)}
                        onBlur={() => commitRowRename(meeting.id, meeting.title)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") {
                            e.preventDefault();
                            commitRowRename(meeting.id, meeting.title);
                          } else if (e.key === "Escape") {
                            setEditingRowId(null);
                          }
                        }}
                        style={{ maxWidth: 320, fontSize: 14 }}
                      />
                    ) : (
                      <>
                        <button
                          type="button"
                          className="khairn-btn khairn-btn-quiet"
                          style={{ padding: 0, minHeight: "auto", fontWeight: 500, fontSize: 15 }}
                          onClick={() => onSelectMeeting(meeting.id)}
                        >
                          {meeting.title}
                        </button>
                        {onRenameMeeting && (
                          <button
                            type="button"
                            className="khairn-icon-btn khairn-row-action-hover"
                            aria-label={`Rename ${meeting.title}`}
                            title="Rename meeting"
                            onClick={() => {
                              setRowTitleDraft(meeting.title);
                              setEditingRowId(meeting.id);
                            }}
                          >
                            <PencilIcon />
                          </button>
                        )}
                      </>
                    )}
                  </div>
                  <div style={{ fontSize: 12, color: "var(--ink-muted)" }} className="tabular-nums">
                    {formatMeetingDateTime(meeting.startedAtMs)}
                    {duration ? ` · ${duration}` : ""} ·{" "}
                    {pluralize(meeting.segmentCount, "segment")} ·{" "}
                    {meeting.audioRetained ? "Audio saved" : "Audio removed"}
                  </div>
                </div>
                <div style={{ display: "flex", gap: "var(--space-2)", flexShrink: 0 }}>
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
            );
          })
        )}
      </ul>
    </section>
  );
}

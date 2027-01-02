import { useEffect, useRef, useState } from "react";
import {
  SpeakerLabelChip,
  type MeetingDetailPayload,
  type MeetingSearchHit,
  type MeetingSummary,
} from "@/entities/meeting";
import type { EnhancedBlock } from "@/shared/api/types";
import {
  formatDuration,
  formatElapsed,
  formatMeetingDateTime,
  pluralize,
} from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";
import { ConfirmDialog } from "@/shared/ui/ConfirmDialog";
import { DiffSpan } from "@/shared/ui/DiffSpan";

interface MeetingHistoryViewProps {
  meetings: MeetingSummary[];
  searchHits: MeetingSearchHit[];
  selectedDetail: MeetingDetailPayload | null;
  summarizingMeetingId?: string | null;
  queuedExportMeetingId?: string | null;
  onSearch: (query: string) => void;
  onSelectMeeting: (meetingId: string) => void;
  onCloseDetail: () => void;
  onRenameMeeting?: (meetingId: string, title: string) => void;
  onRenameSpeaker?: (meetingId: string, speakerId: string, label: string) => void;
  onDeleteMeeting?: (meetingId: string) => void;
  onDeleteAudio: (meetingId: string) => void;
  onOpenAudioFolder?: (meetingId: string) => void;
  onExportMarkdown: (meetingId: string) => void;
  onExportWithoutSummary?: (meetingId: string) => void;
}

type PendingConfirm =
  | { kind: "deleteMeeting"; meetingId: string; title: string }
  | { kind: "deleteAudio"; meetingId: string; title: string };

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
  queuedExportMeetingId = null,
  onSearch,
  onSelectMeeting,
  onCloseDetail,
  onRenameMeeting,
  onRenameSpeaker,
  onDeleteMeeting,
  onDeleteAudio,
  onOpenAudioFolder,
  onExportMarkdown,
  onExportWithoutSummary,
}: MeetingHistoryViewProps) {
  const [query, setQuery] = useState("");
  const [editingRowId, setEditingRowId] = useState<string | null>(null);
  const [rowTitleDraft, setRowTitleDraft] = useState("");
  const [editingDetailTitle, setEditingDetailTitle] = useState(false);
  const [detailTitleDraft, setDetailTitleDraft] = useState("");
  const [moreMenuOpen, setMoreMenuOpen] = useState(false);
  const [pendingConfirm, setPendingConfirm] = useState<PendingConfirm | null>(null);
  const menuWrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    setEditingDetailTitle(false);
    setMoreMenuOpen(false);
    setDetailTitleDraft(selectedDetail?.meeting.title ?? "");
  }, [selectedDetail?.meeting.id, selectedDetail?.meeting.title]);

  useEffect(() => {
    if (!moreMenuOpen) return;
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setMoreMenuOpen(false);
      }
    };
    const handlePointer = (event: MouseEvent) => {
      if (menuWrapRef.current && !menuWrapRef.current.contains(event.target as Node)) {
        setMoreMenuOpen(false);
      }
    };
    window.addEventListener("keydown", handleKey);
    window.addEventListener("mousedown", handlePointer);
    return () => {
      window.removeEventListener("keydown", handleKey);
      window.removeEventListener("mousedown", handlePointer);
    };
  }, [moreMenuOpen]);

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

  const confirmDialog = pendingConfirm ? (
    pendingConfirm.kind === "deleteMeeting" ? (
      <ConfirmDialog
        title={`Delete "${pendingConfirm.title}"?`}
        body="This permanently removes the meeting, its notes, transcript, and saved audio recording. This cannot be undone."
        confirmLabel="Delete meeting"
        destructive={true}
        onCancel={() => setPendingConfirm(null)}
        onConfirm={() => {
          const targetId = pendingConfirm.meetingId;
          setPendingConfirm(null);
          onDeleteMeeting?.(targetId);
        }}
      />
    ) : (
      <ConfirmDialog
        title={`Delete recording for "${pendingConfirm.title}"?`}
        body="The saved local audio file will be permanently removed. Your notes and transcript will stay intact."
        confirmLabel="Delete audio"
        destructive={true}
        onCancel={() => setPendingConfirm(null)}
        onConfirm={() => {
          const targetId = pendingConfirm.meetingId;
          setPendingConfirm(null);
          onDeleteAudio(targetId);
        }}
      />
    )
  ) : null;

  if (selectedDetail) {
    const latestByAnchor = latestEnhancedByAnchor(selectedDetail.enhanced);
    const duration = formatDuration(
      selectedDetail.meeting.startedAtMs,
      selectedDetail.meeting.endedAtMs,
      selectedDetail.meeting.activeDurationMs,
    );
    const hasMoreActions = Boolean(
      (selectedDetail.meeting.audioRetained && onOpenAudioFolder) ||
        selectedDetail.meeting.audioRetained ||
        onDeleteMeeting,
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
          <div style={{ display: "flex", alignItems: "center", gap: "var(--space-2)", flexWrap: "wrap" }}>
            {queuedExportMeetingId === selectedDetail.meeting.id ? (
              <>
                <span
                  role="status"
                  style={{ fontSize: "var(--text-xs)", color: "var(--accent-cairn)" }}
                >
                  Exporting after summary…
                </span>
                {onExportWithoutSummary && (
                  <Button
                    variant="quiet"
                    onClick={() => onExportWithoutSummary(selectedDetail.meeting.id)}
                  >
                    Export now
                  </Button>
                )}
              </>
            ) : (
              <Button variant="quiet" onClick={() => onExportMarkdown(selectedDetail.meeting.id)}>
                Export .md
              </Button>
            )}
            {hasMoreActions && (
              <div className="khairn-menu-wrap" ref={menuWrapRef}>
                <Button
                  variant="default"
                  aria-haspopup="menu"
                  aria-expanded={moreMenuOpen}
                  onClick={() => setMoreMenuOpen((v) => !v)}
                >
                  More ▾
                </Button>
                {moreMenuOpen && (
                  <div className="khairn-menu-popover" role="menu" aria-label="Meeting actions">
                    {selectedDetail.meeting.audioRetained && onOpenAudioFolder && (
                      <button
                        type="button"
                        role="menuitem"
                        className="khairn-menu-item"
                        onClick={() => {
                          setMoreMenuOpen(false);
                          onOpenAudioFolder(selectedDetail.meeting.id);
                        }}
                      >
                        Open audio folder
                      </button>
                    )}
                    {selectedDetail.meeting.audioRetained && (
                      <button
                        type="button"
                        role="menuitem"
                        className="khairn-menu-item khairn-menu-item-danger"
                        onClick={() => {
                          setMoreMenuOpen(false);
                          setPendingConfirm({
                            kind: "deleteAudio",
                            meetingId: selectedDetail.meeting.id,
                            title: selectedDetail.meeting.title,
                          });
                        }}
                      >
                        Delete audio…
                      </button>
                    )}
                    {onDeleteMeeting && (
                      <button
                        type="button"
                        role="menuitem"
                        className="khairn-menu-item khairn-menu-item-danger"
                        onClick={() => {
                          setMoreMenuOpen(false);
                          setPendingConfirm({
                            kind: "deleteMeeting",
                            meetingId: selectedDetail.meeting.id,
                            title: selectedDetail.meeting.title,
                          });
                        }}
                      >
                        Delete meeting…
                      </button>
                    )}
                  </div>
                )}
              </div>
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
            style={{ fontSize: "var(--text-xl)", fontWeight: 600, marginBottom: "var(--space-2)" }}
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

        <p style={{ fontSize: "var(--text-sm)", color: "var(--ink-muted)", margin: "0 0 var(--space-6)" }}>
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
              padding: "var(--space-3) 0 var(--space-4)",
              marginBottom: "var(--space-5)",
              borderBottom: "1px solid var(--hairline)",
            }}
          >
            <h2
              style={{
                fontSize: "var(--text-xs)",
                color: "var(--ink-muted)",
                fontWeight: 500,
                margin: "0 0 var(--space-2)",
              }}
            >
              Summary
            </h2>
            {summarizingMeetingId === selectedDetail.meeting.id ? (
              <p
                role="status"
                style={{ margin: 0, fontSize: "var(--text-md)", color: "var(--ink-secondary)" }}
              >
                Finishing transcript and writing summary…
              </p>
            ) : (
              <div
                style={{
                  margin: 0,
                  fontSize: "var(--text-md)",
                  color: "var(--ink-primary)",
                  whiteSpace: "pre-wrap",
                  overflowWrap: "break-word",
                  lineHeight: 1.6,
                }}
              >
                {selectedDetail.meeting.summary}
              </div>
            )}
          </section>
        )}

        <h2 style={{ fontSize: "var(--text-sm)", color: "var(--ink-muted)", fontWeight: 500 }}>
          Notes
        </h2>
        {selectedDetail.shorthand.length === 0 ? (
          <p style={{ color: "var(--ink-muted)", fontSize: "var(--text-md)" }}>
            No shorthand notes saved.
          </p>
        ) : (
          <ul style={{ listStyle: "none", padding: 0, display: "grid", gap: "var(--space-3)" }}>
            {selectedDetail.shorthand.map((block) => {
              const exp = latestByAnchor.get(block.id);
              return (
                <li key={block.id}>
                  <div style={{ fontWeight: 500, overflowWrap: "break-word" }}>{block.text}</div>
                  {exp && (
                    <div
                      style={{
                        color: "var(--ink-secondary)",
                        fontSize: "var(--text-md)",
                        marginTop: 4,
                        overflowWrap: "break-word",
                      }}
                    >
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
            fontSize: "var(--text-sm)",
            color: "var(--ink-muted)",
            fontWeight: 500,
            marginTop: "var(--space-8)",
          }}
        >
          Transcript
        </h2>
        {selectedDetail.segments.length === 0 ? (
          <p style={{ color: "var(--ink-muted)", fontSize: "var(--text-md)" }}>
            No transcript segments saved.
          </p>
        ) : (
          <ul style={{ listStyle: "none", padding: 0, display: "grid", gap: "var(--space-2)" }}>
            {selectedDetail.segments.map((seg) => (
              <li key={seg.id} style={{ display: "flex", gap: "12px", fontSize: "var(--text-md)" }}>
                <span
                  className="tabular-nums"
                  style={{ color: "var(--ink-muted)", minWidth: "44px", fontSize: "var(--text-xs)", flexShrink: 0 }}
                >
                  {formatElapsed(seg.startMs)}
                </span>
                <SpeakerLabelChip
                  speaker={seg.speaker}
                  speakerId={seg.speakerId}
                  speakerLabel={seg.speakerLabel}
                  calendarAttendees={selectedDetail.meeting.calendarAttendees ?? []}
                  existingLabels={(selectedDetail.speakers ?? []).map((s) => s.label)}
                  minWidth="62px"
                  onRename={
                    onRenameSpeaker
                      ? (speakerId, label) => onRenameSpeaker(selectedDetail.meeting.id, speakerId, label)
                      : undefined
                  }
                />
                <span style={{ minWidth: 0, overflowWrap: "break-word" }}>{seg.text}</span>
              </li>
            ))}
          </ul>
        )}

        {confirmDialog}
      </section>
    );
  }

  return (
    <section className="khairn-sanctuary-inner" aria-label="Meeting history">
      <h1 style={{ fontSize: "var(--text-xl)", fontWeight: 600, marginTop: 0 }}>History</h1>
      <input
        className="khairn-input"
        aria-label="Search past meetings"
        placeholder="Search transcripts and notes…"
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          onSearch(e.target.value);
        }}
      />

      {query.trim().length > 0 && (
        <div style={{ marginTop: "var(--space-6)" }}>
          <h2 style={{ fontSize: "var(--text-sm)", color: "var(--ink-muted)", fontWeight: 500 }}>
            Matches
          </h2>
          {searchHits.length === 0 ? (
            <p style={{ color: "var(--ink-muted)", fontSize: "var(--text-md)" }}>
              No matches found for “{query.trim()}”.
            </p>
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
                  <div style={{ color: "var(--ink-secondary)", fontSize: "var(--text-sm)", overflowWrap: "break-word" }}>
                    {hit.snippet}
                  </div>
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
          <li style={{ color: "var(--ink-muted)", fontSize: "var(--text-md)" }}>
            No meetings recorded yet. Start a recording in Meeting to build your local archive.
          </li>
        ) : (
          meetings.map((meeting) => {
            const duration = formatDuration(
              meeting.startedAtMs,
              meeting.endedAtMs,
              meeting.activeDurationMs,
            );
            const isEditing = editingRowId === meeting.id;
            return (
              <li
                key={meeting.id}
                className="khairn-history-row"
                style={{
                  display: "flex",
                  flexWrap: "wrap",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: "var(--space-3)",
                  paddingBottom: "var(--space-3)",
                  borderBottom: "1px solid var(--border-hairline)",
                }}
              >
                <div style={{ minWidth: 0, flex: "1 1 14rem" }}>
                  <div style={{ display: "flex", alignItems: "center", gap: "var(--space-1)", minWidth: 0 }}>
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
                        style={{ maxWidth: 320, fontSize: "var(--text-md)" }}
                      />
                    ) : (
                      <>
                        <button
                          type="button"
                          className="khairn-btn khairn-btn-quiet"
                          style={{
                            padding: 0,
                            minHeight: "auto",
                            fontWeight: 500,
                            fontSize: "var(--text-base)",
                            textAlign: "start",
                            whiteSpace: "normal",
                            overflowWrap: "break-word",
                          }}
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
                  <div style={{ fontSize: "var(--text-xs)", color: "var(--ink-muted)" }} className="tabular-nums">
                    {formatMeetingDateTime(meeting.startedAtMs)}
                    {duration ? ` · ${duration}` : ""} ·{" "}
                    {pluralize(meeting.segmentCount, "segment")} ·{" "}
                    {meeting.audioRetained ? "Audio saved" : "Audio removed"}
                  </div>
                </div>
                <div style={{ display: "flex", gap: "var(--space-2)", flexShrink: 0, flexWrap: "wrap" }}>
                  <Button variant="quiet" onClick={() => onExportMarkdown(meeting.id)}>
                    Export
                  </Button>
                  {meeting.audioRetained && (
                    <Button
                      variant="danger-quiet"
                      onClick={() =>
                        setPendingConfirm({
                          kind: "deleteAudio",
                          meetingId: meeting.id,
                          title: meeting.title,
                        })
                      }
                    >
                      Delete audio
                    </Button>
                  )}
                </div>
              </li>
            );
          })
        )}
      </ul>

      {confirmDialog}
    </section>
  );
}

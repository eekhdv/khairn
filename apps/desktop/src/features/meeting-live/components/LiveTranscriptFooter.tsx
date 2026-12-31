import type { AudioLevels, TranscriptSegment } from "@/entities/meeting";
import { SpeakerLabelChip } from "@/entities/meeting";
import { formatElapsed, pluralize } from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";

interface LiveTranscriptFooterProps {
  segments: TranscriptSegment[];
  levels: AudioLevels;
  isOpen: boolean;
  sttReady?: boolean;
  calendarAttendees?: string[];
  existingSpeakerLabels?: string[];
  onRenameSpeaker?: (speakerId: string, label: string) => void;
  onToggle: () => void;
  onOpenSettings?: () => void;
}

function EchoWarningIcon() {
  return (
    <svg width="13" height="13" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M8 2.2L14 13H2L8 2.2Z"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinejoin="round"
      />
      <line x1="8" y1="6.3" x2="8" y2="9.4" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
      <circle cx="8" cy="11.2" r="0.75" fill="currentColor" />
    </svg>
  );
}

export function LiveTranscriptFooter({
  segments,
  levels,
  isOpen,
  sttReady = true,
  calendarAttendees = [],
  existingSpeakerLabels = [],
  onRenameSpeaker,
  onToggle,
  onOpenSettings,
}: LiveTranscriptFooterProps) {
  const statusLabel =
    !sttReady && segments.length === 0
      ? "Recording locally · Install Whisper in Settings for live transcript"
      : segments.length > 0
        ? `Transcribing live · ${pluralize(segments.length, "segment")}`
        : "Transcribing live · Listening…";

  return (
    <div>
      <div className="khairn-meeting-card-footer">
        <div style={{ display: "flex", alignItems: "center", gap: "var(--space-2)", flexWrap: "wrap", minWidth: 0 }}>
          <button
            type="button"
            className="khairn-live-status-btn"
            aria-expanded={isOpen}
            onClick={onToggle}
          >
            <span className="khairn-sage-dot" aria-hidden="true" />
            <span className="tabular-nums">{statusLabel}</span>
          </button>

          {!sttReady && segments.length === 0 && onOpenSettings && (
            <Button
              variant="quiet"
              style={{ minHeight: 24, padding: "2px 8px", fontSize: "var(--text-xs)" }}
              onClick={onOpenSettings}
            >
              Open Settings
            </Button>
          )}
        </div>

        {levels.echoRisk && (
          <span
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: "4px",
              color: "var(--signal-warning)",
              fontSize: "var(--text-xs)",
              fontWeight: 500,
            }}
          >
            <EchoWarningIcon />
            <span>Headphones recommended</span>
          </span>
        )}
      </div>

      {isOpen && (
        <div
          role="region"
          className="khairn-inline-transcript"
          aria-label="Live transcript"
          aria-live="polite"
          tabIndex={0}
        >
          {segments.length === 0 ? (
            <p style={{ color: "var(--text-muted)", fontSize: "var(--text-xs)", margin: 0 }}>
              {!sttReady
                ? "Recording locally. Install a local Whisper model in Settings to enable live transcription."
                : "Transcript appears here as you speak or replay a session."}
            </p>
          ) : (
            <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: "8px" }}>
              {segments.map((seg) => (
                <li key={seg.id} style={{ display: "flex", gap: "12px", fontSize: "var(--text-sm)" }}>
                  <span
                    className="tabular-nums"
                    style={{ color: "var(--text-muted)", minWidth: "42px", fontSize: "var(--text-xs)", flexShrink: 0 }}
                  >
                    {formatElapsed(seg.startMs)}
                  </span>
                  <SpeakerLabelChip
                    speaker={seg.speaker}
                    speakerId={seg.speakerId}
                    speakerLabel={seg.speakerLabel}
                    calendarAttendees={calendarAttendees}
                    existingLabels={existingSpeakerLabels}
                    minWidth="62px"
                    onRename={onRenameSpeaker}
                  />
                  <span
                    data-partial={seg.isFinal ? undefined : "true"}
                    style={{
                      color: seg.isFinal ? "var(--text-primary)" : "var(--text-muted)",
                      fontStyle: seg.isFinal ? "normal" : "italic",
                      minWidth: 0,
                      overflowWrap: "break-word",
                    }}
                  >
                    {seg.text}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}

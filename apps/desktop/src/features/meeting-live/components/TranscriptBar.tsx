import type { AudioLevels, TranscriptSegment } from "@/entities/meeting";
import { SpeakerLabelChip } from "@/entities/meeting";
import { formatElapsed } from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";

interface TranscriptBarProps {
  segments: TranscriptSegment[];
  levels: AudioLevels;
  isOpen: boolean;
  sttReady?: boolean;
  isRecording?: boolean;
  calendarAttendees?: string[];
  existingSpeakerLabels?: string[];
  onRenameSpeaker?: (speakerId: string, label: string) => void;
  onToggle: () => void;
  onOpenSettings?: () => void;
}

function EchoWarningIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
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

export function TranscriptBar({
  segments,
  levels,
  isOpen,
  sttReady = true,
  isRecording = false,
  calendarAttendees = [],
  existingSpeakerLabels = [],
  onRenameSpeaker,
  onToggle,
  onOpenSettings,
}: TranscriptBarProps) {
  const micActive = levels.micRms > 0.03;
  const remoteActive = levels.systemRms > 0.03;

  return (
    <>
      {isOpen && (
        <section
          className="khairn-transcript-drawer"
          aria-label="Live transcript"
          aria-live="polite"
          tabIndex={0}
        >
          {segments.length === 0 ? (
            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                gap: "var(--space-3)",
                flexWrap: "wrap",
              }}
            >
              <p style={{ color: "var(--ink-muted)", fontSize: "var(--text-sm)", margin: 0 }}>
                {isRecording && !sttReady
                  ? "Recording locally. Install a local Whisper model in Settings to enable live transcription."
                  : "Transcript appears here as you speak or replay a session."}
              </p>
              {isRecording && !sttReady && onOpenSettings && (
                <Button variant="quiet" onClick={onOpenSettings}>
                  Open Settings
                </Button>
              )}
            </div>
          ) : (
            <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: "8px" }}>
              {segments.map((seg) => (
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
                    calendarAttendees={calendarAttendees}
                    existingLabels={existingSpeakerLabels}
                    minWidth="62px"
                    onRename={onRenameSpeaker}
                  />
                  <span
                    data-partial={seg.isFinal ? undefined : "true"}
                    style={{
                      color: seg.isFinal ? "var(--ink-primary)" : "var(--ink-muted)",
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
        </section>
      )}
      <div className="khairn-bottom-bar">
        <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: "var(--space-4)" }}>
          <span
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: "4px",
              color: micActive ? "var(--accent-cairn)" : "var(--ink-muted)",
            }}
          >
            <span aria-hidden="true">{micActive ? "●" : "○"}</span>
            <span>Self</span>
            <span className="sr-only">{micActive ? " (audio detected)" : " (silent)"}</span>
          </span>
          <span
            style={{
              display: "inline-flex",
              alignItems: "center",
              gap: "4px",
              color: remoteActive ? "var(--accent-cairn)" : "var(--ink-muted)",
            }}
          >
            <span aria-hidden="true">{remoteActive ? "●" : "○"}</span>
            <span>Remote</span>
            <span className="sr-only">{remoteActive ? " (audio detected)" : " (silent)"}</span>
          </span>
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
        <Button variant="quiet" onClick={onToggle} aria-expanded={isOpen}>
          Transcript {isOpen ? "▾" : "▴"}
        </Button>
      </div>
    </>
  );
}

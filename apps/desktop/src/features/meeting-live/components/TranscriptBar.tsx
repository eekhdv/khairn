import type { AudioLevels, TranscriptSegment } from "@/entities/meeting";
import { formatElapsed } from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";

interface TranscriptBarProps {
  segments: TranscriptSegment[];
  levels: AudioLevels;
  isOpen: boolean;
  sttReady?: boolean;
  isRecording?: boolean;
  onToggle: () => void;
  onOpenSettings?: () => void;
}

export function TranscriptBar({
  segments,
  levels,
  isOpen,
  sttReady = true,
  isRecording = false,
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
              <p style={{ color: "var(--ink-muted)", fontSize: 13, margin: 0 }}>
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
                  <span
                    data-partial={seg.isFinal ? undefined : "true"}
                    style={{
                      color: seg.isFinal ? "var(--ink-primary)" : "var(--ink-muted)",
                      fontStyle: seg.isFinal ? "normal" : "italic",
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
        <div style={{ display: "flex", alignItems: "center", gap: "var(--space-4)" }}>
          <span style={{ color: micActive ? "var(--accent-cairn)" : "var(--ink-muted)" }}>
            ● Self
          </span>
          <span style={{ color: remoteActive ? "var(--accent-cairn)" : "var(--ink-muted)" }}>
            ● Remote
          </span>
          {levels.echoRisk && (
            <span style={{ color: "var(--signal-warning)", fontSize: 12 }}>
              Headphones recommended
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

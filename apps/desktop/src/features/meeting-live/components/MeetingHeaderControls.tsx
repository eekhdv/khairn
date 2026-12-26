import { formatElapsed } from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";

interface MeetingHeaderControlsProps {
  title: string;
  isRecording: boolean;
  elapsedMs: number;
  onTitleChange: (title: string) => void;
  onStart: () => void;
  onStop: () => void;
  onToggleSidebar: () => void;
}

export function MeetingHeaderControls({
  title,
  isRecording,
  elapsedMs,
  onTitleChange,
  onStart,
  onStop,
  onToggleSidebar,
}: MeetingHeaderControlsProps) {
  return (
    <header className="khairn-topbar">
      <div style={{ display: "flex", alignItems: "center", gap: "var(--space-3)" }}>
        <Button variant="quiet" aria-label="Toggle sidebar" onClick={onToggleSidebar}>
          ☰
        </Button>
        <input
          className="khairn-title-input"
          aria-label="Meeting title"
          value={title}
          onChange={(e) => onTitleChange(e.target.value)}
          placeholder="Untitled Meeting"
        />
      </div>
      <div style={{ display: "flex", alignItems: "center", gap: "var(--space-3)" }}>
        {isRecording ? (
          <Button variant="primary" onClick={onStop}>
            <span className="khairn-rec-dot" aria-hidden="true" />
            <span className="tabular-nums">{formatElapsed(elapsedMs)}</span>
            <span>Stop</span>
          </Button>
        ) : (
          <Button variant="primary" onClick={onStart}>
            Start
          </Button>
        )}
      </div>
    </header>
  );
}

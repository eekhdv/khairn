import type { CaptureMode } from "@/shared/api/types";
import { formatElapsed } from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";

interface MeetingHeaderControlsProps {
  title: string;
  isRecording: boolean;
  elapsedMs: number;
  captureMode?: CaptureMode;
  onCaptureModeChange?: (mode: CaptureMode) => void;
  onTitleChange: (title: string) => void;
  onStart: () => void;
  onStop: () => void;
  onToggleSidebar: () => void;
}

export function MeetingHeaderControls({
  title,
  isRecording,
  elapsedMs,
  captureMode = "dual",
  onCaptureModeChange,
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
        {onCaptureModeChange && (
          <select
            className="khairn-input"
            aria-label="Capture mode"
            value={captureMode}
            disabled={isRecording}
            onChange={(e) => onCaptureModeChange(e.target.value as CaptureMode)}
            style={{ width: 140, fontSize: 12, padding: "4px 8px" }}
          >
            <option value="dual">Mic + System</option>
            <option value="micOnly">Mic only</option>
            <option value="replay">Demo replay</option>
          </select>
        )}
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

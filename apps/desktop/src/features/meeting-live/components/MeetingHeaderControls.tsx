import type { CaptureMode } from "@/shared/api/types";
import { formatElapsed } from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";

type SectionKey = "live" | "history" | "knowledge";

interface MeetingHeaderControlsProps {
  title: string;
  activeSection?: SectionKey;
  sidebarOpen?: boolean;
  isRecording: boolean;
  elapsedMs: number;
  captureMode?: CaptureMode;
  showModelWarning?: boolean;
  onCaptureModeChange?: (mode: CaptureMode) => void;
  onTitleChange: (title: string) => void;
  onStart: () => void;
  onStop: () => void;
  onToggleSidebar: () => void;
  onOpenModelsSettings?: () => void;
  onToggleQa?: () => void;
}

const SECTION_LABELS: Record<Exclude<SectionKey, "live">, string> = {
  history: "History",
  knowledge: "Knowledge",
};

function CairnMark() {
  return (
    <svg width="20" height="20" viewBox="0 0 24 24" aria-hidden="true">
      <ellipse cx="12" cy="17.5" rx="7.5" ry="3.4" fill="#7C8CE8" />
      <ellipse cx="12" cy="11.8" rx="9" ry="2.2" fill="#78C7A8" />
      <ellipse cx="12.5" cy="6.8" rx="5.2" ry="2.5" fill="#C4B5FD" />
    </svg>
  );
}

function SidebarToggleIcon({ sidebarOpen }: { sidebarOpen: boolean }) {
  return (
    <svg
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
      data-sidebar-state={sidebarOpen ? "open" : "closed"}
    >
      <rect
        x="1.75"
        y="2.5"
        width="12.5"
        height="11"
        rx="2"
        stroke="currentColor"
        strokeWidth="1.4"
      />
      {!sidebarOpen && (
        <line
          data-testid="sidebar-toggle-divider"
          x1="6"
          y1="2.5"
          x2="6"
          y2="13.5"
          stroke="currentColor"
          strokeWidth="1.4"
        />
      )}
    </svg>
  );
}

function WarningIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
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

function SettingsIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <circle cx="8" cy="8" r="2.2" stroke="currentColor" strokeWidth="1.35" />
      <path
        d="M8 2.1V3.5M8 12.5V13.9M2.1 8H3.5M12.5 8H13.9M3.8 3.8L4.8 4.8M11.2 11.2L12.2 12.2M12.2 3.8L11.2 4.8M4.8 11.2L3.8 12.2"
        stroke="currentColor"
        strokeWidth="1.35"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function MeetingHeaderControls({
  title,
  activeSection = "live",
  sidebarOpen = true,
  isRecording,
  elapsedMs,
  captureMode = "dual",
  showModelWarning = false,
  onCaptureModeChange,
  onTitleChange,
  onStart,
  onStop,
  onToggleSidebar,
  onOpenModelsSettings,
  onToggleQa,
}: MeetingHeaderControlsProps) {
  const showMeetingControls = activeSection === "live" || isRecording;

  return (
    <header className="khairn-topbar">
      <div style={{ display: "flex", alignItems: "center", gap: "var(--space-2)", minWidth: 0 }}>
        <button
          type="button"
          className="khairn-icon-btn"
          aria-label={sidebarOpen ? "Collapse sidebar" : "Expand sidebar"}
          title={sidebarOpen ? "Collapse sidebar (⌘\\)" : "Expand sidebar (⌘\\)"}
          onClick={onToggleSidebar}
        >
          <SidebarToggleIcon sidebarOpen={sidebarOpen} />
        </button>

        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: "var(--space-2)",
            paddingRight: "var(--space-3)",
            borderRight: "1px solid var(--border-hairline)",
            marginRight: "var(--space-2)",
            flexShrink: 0,
          }}
        >
          <CairnMark />
          <span style={{ fontWeight: 600, fontSize: 14, letterSpacing: "-0.01em" }}>khairn</span>
        </div>

        {activeSection === "live" ? (
          <input
            className="khairn-title-input"
            aria-label="Meeting title"
            value={title}
            onChange={(e) => onTitleChange(e.target.value)}
            placeholder="Untitled Meeting"
          />
        ) : (
          <span style={{ fontSize: 15, fontWeight: 600, color: "var(--ink-primary)" }}>
            {SECTION_LABELS[activeSection]}
          </span>
        )}
      </div>

      <div style={{ display: "flex", alignItems: "center", gap: "var(--space-2)", flexShrink: 0 }}>
        {showModelWarning && onOpenModelsSettings && (
          <button
            type="button"
            className="khairn-icon-btn khairn-warning-btn"
            aria-label="Local model setup needed"
            title="Local model setup needed — open Settings"
            onClick={onOpenModelsSettings}
          >
            <WarningIcon />
          </button>
        )}

        {!sidebarOpen && onOpenModelsSettings && (
          <button
            type="button"
            className="khairn-icon-btn"
            aria-label="Open Settings"
            title="Settings (⌘,)"
            onClick={onOpenModelsSettings}
          >
            <SettingsIcon />
          </button>
        )}

        {onToggleQa && (
          <Button variant="quiet" title="Ask (⌘K)" onClick={onToggleQa}>
            Ask
          </Button>
        )}

        {showMeetingControls && (
          <>
            {onCaptureModeChange && (
              <select
                className="khairn-input"
                aria-label="Capture mode"
                value={captureMode}
                disabled={isRecording}
                onChange={(e) => onCaptureModeChange(e.target.value as CaptureMode)}
                style={{ width: 142, fontSize: 13, minHeight: 36, padding: "4px 10px" }}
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
          </>
        )}
      </div>
    </header>
  );
}

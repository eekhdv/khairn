import { useEffect, useRef, useState } from "react";
import type { CalendarEvent, MeetingSummary } from "@/shared/api/types";
import {
  formatDuration,
  formatElapsed,
  formatMeetingDateTime,
  pluralize,
} from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";
import { isRefusalSummary } from "./meetingSummaryGuard";

type SectionKey = "live" | "history" | "knowledge" | "settings";

interface MeetingHeaderControlsProps {
  title: string;
  activeSection?: SectionKey;
  sidebarOpen?: boolean;
  isRecording: boolean;
  isPaused?: boolean;
  isMac?: boolean;
  elapsedMs: number;
  showModelWarning?: boolean;
  lastMeeting?: MeetingSummary | null;
  nextEvent?: CalendarEvent | null;
  onStop: () => void;
  onToggleSidebar: () => void;
  onOpenModelsSettings?: () => void;
  onOpenLastMeeting?: (meetingId: string) => void;
  onStartCalendarEvent?: (event: CalendarEvent) => void;
  onToggleQa?: () => void;
}

const SECTION_LABELS: Record<SectionKey, string> = {
  live: "Meeting",
  history: "History",
  knowledge: "Knowledge",
  settings: "Settings",
};

function CairnMark() {
  return (
    <svg width="20" height="20" viewBox="0 0 32 32" fill="none" aria-hidden="true">
      <path d="M5.5 23.5C5.5 19.8 10.2 17.8 16.2 17.8C22.2 17.8 26.5 20.1 26.5 23.6C26.5 26.9 21.8 29 15.8 29C9.8 29 5.5 27.1 5.5 23.5Z" fill="#6B7CE0" />
      <path d="M6.3 22.1C8.8 20.7 13.4 20.8 17.1 22.4C20.5 23.8 23.8 23.7 26.1 22.3C25.2 19.5 21.2 17.8 16.2 17.8C11.1 17.8 7.3 19.4 6.3 22.1Z" fill="#909EF0" />
      <path d="M3.2 15.3C3.2 13.6 9.1 12.8 16 12.8C22.9 12.8 28.8 13.7 28.8 15.3C28.8 16.9 22.9 17.6 16 17.6C9.1 17.6 3.2 16.9 3.2 15.3Z" fill="#3F9E7E" />
      <path d="M4.2 14.8C8.6 14 14.5 14.2 19.5 15.1C23.5 15.8 26.5 15.7 28.4 15C27.5 13.6 22.2 12.8 16 12.8C9.8 12.8 5.2 13.6 4.2 14.8Z" fill="#75C1A6" />
      <path d="M9.6 8.8C9.6 6.2 13.8 4.2 18.8 4.2C22.3 4.2 23.6 5.6 23.2 7.7C22.7 10.4 19.1 12.4 14.6 12.4C11.1 12.4 9.6 11.1 9.6 8.8Z" fill="#9D8CF2" />
      <path d="M10.4 7.7C13.2 6.8 16.2 7.5 18.8 8.3C20.9 9 22.4 8.5 23.2 7.3C23.5 5.4 22.1 4.2 18.8 4.2C14.7 4.2 11.4 5.7 10.4 7.7Z" fill="#C4B8FA" />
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
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinecap="round"
      aria-hidden="true"
      data-sidebar-state={sidebarOpen ? "open" : "closed"}
    >
      <rect x="2" y="2.5" width="12" height="11" rx="2.5" />
      {!sidebarOpen && (
        <line data-testid="sidebar-toggle-divider" x1="6" y1="2.5" x2="6" y2="13.5" />
      )}
    </svg>
  );
}

function WarningIcon() {
  return (
    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
      <path d="M8 2.2L14 13H2L8 2.2Z" strokeLinejoin="round" />
      <line x1="8" y1="6.3" x2="8" y2="9.4" strokeLinecap="round" />
      <circle cx="8" cy="11.2" r="0.75" fill="currentColor" />
    </svg>
  );
}

function SparkIcon() {
  return (
    <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
      <path d="M8 1.5L9.5 6.5L14.5 8L9.5 9.5L8 14.5L6.5 9.5L1.5 8L6.5 6.5L8 1.5Z" />
    </svg>
  );
}

function shortDate(timestampMs: number): string {
  return new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric" }).format(
    new Date(timestampMs),
  );
}

function shortTime(timestampMs: number): string {
  return new Intl.DateTimeFormat(undefined, {
    hour: "2-digit",
    minute: "2-digit",
    hourCycle: "h23",
  }).format(new Date(timestampMs));
}

export function MeetingHeaderControls({
  activeSection = "live",
  sidebarOpen = false,
  isRecording,
  isPaused = false,
  isMac = true,
  elapsedMs,
  showModelWarning = false,
  lastMeeting = null,
  nextEvent = null,
  onStop,
  onToggleSidebar,
  onOpenModelsSettings,
  onOpenLastMeeting,
  onStartCalendarEvent,
  onToggleQa,
}: MeetingHeaderControlsProps) {
  const [lastOpen, setLastOpen] = useState(false);
  const [nextOpen, setNextOpen] = useState(false);
  const actionsRef = useRef<HTMLDivElement | null>(null);

  const sidebarShortcut = isMac ? "⌘\\" : "Ctrl+\\";
  const askShortcut = isMac ? "⌘K" : "Ctrl+K";

  useEffect(() => {
    if (!lastOpen && !nextOpen) return;
    const onPointerDown = (event: MouseEvent) => {
      if (actionsRef.current && !actionsRef.current.contains(event.target as Node)) {
        setLastOpen(false);
        setNextOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setLastOpen(false);
        setNextOpen(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [lastOpen, nextOpen]);

  const lastDuration = lastMeeting
    ? formatDuration(
        lastMeeting.startedAtMs,
        lastMeeting.endedAtMs,
        lastMeeting.activeDurationMs,
      )
    : null;
  const lastSummaryClean = lastMeeting?.summary?.trim() ?? "";
  const showLastSummary = lastSummaryClean.length > 0 && !isRefusalSummary(lastSummaryClean);
  const lastStripMeta = lastMeeting
    ? lastDuration
      ? `${shortDate(lastMeeting.startedAtMs)} · ${lastDuration}`
      : shortDate(lastMeeting.startedAtMs)
    : null;
  const lastPopoverMeta = lastMeeting
    ? [
        lastDuration ?? null,
        lastMeeting.segmentCount > 0
          ? pluralize(lastMeeting.segmentCount, "segment")
          : "Audio only",
      ]
        .filter(Boolean)
        .join(" · ")
    : "";

  return (
    <header className="khairn-topbar">
      <div className="khairn-topbar-leading">
        <button
          type="button"
          className="khairn-icon-btn"
          aria-label={sidebarOpen ? "Collapse sidebar" : "Expand sidebar"}
          title={
            sidebarOpen
              ? `Collapse sidebar (${sidebarShortcut})`
              : `Expand sidebar (${sidebarShortcut})`
          }
          onClick={onToggleSidebar}
        >
          <SidebarToggleIcon sidebarOpen={sidebarOpen} />
        </button>

        <div className="khairn-topbar-brand">
          <CairnMark />
          <span>khairn</span>
        </div>

        <span className="khairn-header-sep" aria-hidden="true" />
        <span className="khairn-view-crumb">{SECTION_LABELS[activeSection]}</span>
      </div>

      <div className="khairn-topbar-actions" ref={actionsRef}>
        {nextEvent && !isRecording && !isPaused && (
          <>
            <button
              type="button"
              className="khairn-last-strip khairn-next-strip"
              aria-expanded={nextOpen}
              aria-label={`Next meeting: ${nextEvent.title} at ${shortTime(nextEvent.startMs)}`}
              onClick={() => {
                setLastOpen(false);
                setNextOpen((v) => !v);
              }}
            >
              <span className="khairn-led-dot" aria-hidden="true" />
              <span className="khairn-last-strip-label">Next:</span>
              <span className="khairn-next-title">{nextEvent.title}</span>
              <span className="mono">{shortTime(nextEvent.startMs)}</span>
            </button>

            {nextOpen && (
              <div
                className="khairn-popover khairn-popover-down-right"
                role="dialog"
                aria-label="Upcoming calendar event"
              >
                <div className="khairn-popover-header">
                  <span>{nextEvent.sourceLabel}</span>
                  <span className="mono">
                    {shortTime(nextEvent.startMs)}–{shortTime(nextEvent.endMs)}
                  </span>
                </div>
                <div style={{ padding: "8px 10px 10px", display: "grid", gap: "6px" }}>
                  <div style={{ fontSize: "13.5px", fontWeight: 600, color: "var(--ink-primary)" }}>
                    {nextEvent.title}
                  </div>
                  {nextEvent.attendees.length > 0 && (
                    <div style={{ display: "flex", flexWrap: "wrap", gap: "4px" }}>
                      {nextEvent.attendees.slice(0, 6).map((person) => (
                        <span
                          key={person}
                          style={{
                            fontSize: "11px",
                            padding: "2px 7px",
                            borderRadius: "var(--radius-pill)",
                            background: "var(--hover-tint)",
                            color: "var(--ink-secondary)",
                          }}
                        >
                          {person}
                        </span>
                      ))}
                    </div>
                  )}
                </div>
                {onStartCalendarEvent && (
                  <button
                    type="button"
                    className="khairn-source-option"
                    onClick={() => {
                      setNextOpen(false);
                      onStartCalendarEvent(nextEvent);
                    }}
                  >
                    <span>Start recording</span>
                    <span style={{ color: "var(--sage-text)" }} aria-hidden="true">→</span>
                  </button>
                )}
              </div>
            )}
          </>
        )}

        {lastMeeting && lastStripMeta && onOpenLastMeeting && (
          <>
            <button
              type="button"
              className="khairn-last-strip"
              aria-expanded={lastOpen}
              aria-label={`Last meeting: ${lastStripMeta}`}
              onClick={() => {
                setNextOpen(false);
                setLastOpen((v) => !v);
              }}
            >
              <span className="khairn-last-strip-label">Last:</span>
              <span className="mono">{lastStripMeta}</span>
              <span aria-hidden="true">→</span>
            </button>

            {lastOpen && (
              <div className="khairn-popover khairn-popover-down-right" role="dialog" aria-label="Last meeting details">
                <div className="khairn-popover-header">
                  <span>Last recording</span>
                  <span className="mono">{formatMeetingDateTime(lastMeeting.startedAtMs)}</span>
                </div>
                <div style={{ padding: "8px 10px 10px", display: "grid", gap: "4px" }}>
                  <div style={{ fontSize: "13.5px", fontWeight: 600, color: "var(--ink-primary)" }}>
                    {lastMeeting.title}
                  </div>
                  <div className="mono" style={{ fontSize: "11.5px", color: "var(--ink-muted)" }}>
                    {lastPopoverMeta}
                  </div>
                  {showLastSummary && (
                    <div
                      style={{
                        fontSize: "12px",
                        color: "var(--ink-secondary)",
                        lineHeight: 1.45,
                        marginTop: "2px",
                      }}
                    >
                      {lastSummaryClean}
                    </div>
                  )}
                </div>
                <button
                  type="button"
                  className="khairn-source-option"
                  onClick={() => {
                    setLastOpen(false);
                    onOpenLastMeeting(lastMeeting.id);
                  }}
                >
                  <span>Open in History</span>
                  <span style={{ color: "var(--sage-text)" }} aria-hidden="true">→</span>
                </button>
              </div>
            )}
          </>
        )}

        {showModelWarning && onOpenModelsSettings && (
          <button
            type="button"
            className="khairn-icon-btn khairn-warning-btn"
            aria-label="Local model setup needed"
            title="Local model setup needed. Open Settings"
            onClick={onOpenModelsSettings}
          >
            <WarningIcon />
          </button>
        )}

        {onToggleQa && (
          <button
            type="button"
            className="khairn-ask-btn"
            title={`Ask (${askShortcut})`}
            onClick={onToggleQa}
          >
            <SparkIcon />
            <span>Ask</span>
          </button>
        )}

        {(isRecording || isPaused) && activeSection !== "live" && (
          <Button variant={isPaused ? "default" : "recording"} onClick={onStop}>
            <span
              className="khairn-rec-dot"
              style={isPaused ? { background: "var(--periwinkle)" } : undefined}
              aria-hidden="true"
            />
            <span className="mono">{formatElapsed(elapsedMs)}</span>
            <span>{isPaused ? "Paused · Stop" : "Stop"}</span>
          </Button>
        )}
      </div>
    </header>
  );
}

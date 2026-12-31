import { useEffect, useRef, useState } from "react";
import {
  deleteShorthandBlock,
  focusMainWindow,
  getActiveMeeting,
  getSettings,
  onAudioLevels,
  onMeetingStateChanged,
  onShorthandChanged,
  pauseMeeting,
  resumeMeeting,
  setQuickNotesPinned,
  upsertShorthandBlock,
} from "@/shared/api";
import type { AudioLevels, MeetingDetail, ShorthandBlock } from "@/shared/api/types";
import { formatElapsed } from "@/shared/lib/format-timestamp";
import { Button } from "@/shared/ui/Button";

function MicIcon() {
  return (
    <svg width="13" height="13" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <rect x="5.5" y="1.75" width="5" height="8" rx="2.5" stroke="currentColor" strokeWidth="1.4" />
      <path
        d="M3.25 7.5C3.25 10.12 5.38 12.25 8 12.25C10.62 12.25 12.75 10.12 12.75 7.5M8 12.25V14.25M5.75 14.25H10.25"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
      />
    </svg>
  );
}

export function QuickNotesWindow() {
  const [meeting, setMeeting] = useState<MeetingDetail | null>(null);
  const [shorthand, setShorthand] = useState<ShorthandBlock[]>([]);
  const [draft, setDraft] = useState("");
  const [elapsedMs, setElapsedMs] = useState(0);
  const [levels, setLevels] = useState<AudioLevels>({
    micRms: 0,
    systemRms: 0,
    echoRisk: false,
  });
  const [pinned, setPinned] = useState(true);
  const [undoBlock, setUndoBlock] = useState<ShorthandBlock | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const meetingIdRef = useRef<string | null>(null);
  const clockRef = useRef<{ baseElapsedMs: number; startedWallMs: number }>({
    baseElapsedMs: 0,
    startedWallMs: Date.now(),
  });
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    meetingIdRef.current = meeting?.id ?? null;
  }, [meeting?.id]);

  useEffect(() => {
    let active = true;
    void getSettings().then((s) => {
      if (active) {
        document.documentElement.dataset.theme = s.theme;
      }
    });
    void getActiveMeeting().then((payload) => {
      if (!active || !payload) return;
      setMeeting(payload.meeting);
      setShorthand(payload.shorthand);
      const base =
        typeof payload.meeting.activeDurationMs === "number"
          ? payload.meeting.activeDurationMs
          : Math.max(0, Date.now() - payload.meeting.startedAtMs);
      clockRef.current = { baseElapsedMs: base, startedWallMs: Date.now() };
      setElapsedMs(base);
    });
    inputRef.current?.focus();
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!meeting || meeting.state !== "recording") return;
    const timer = window.setInterval(() => {
      setElapsedMs(
        Math.max(0, clockRef.current.baseElapsedMs + (Date.now() - clockRef.current.startedWallMs)),
      );
    }, 1000);
    return () => window.clearInterval(timer);
  }, [meeting]);

  useEffect(() => {
    let active = true;
    const unlisteners: (() => void)[] = [];
    const track = (promise: Promise<() => void>) => {
      void promise.then((fn) => {
        if (active) unlisteners.push(fn);
        else fn();
      });
    };

    track(
      onMeetingStateChanged((payload) => {
        if (!active) return;
        if (payload.state === "recording") {
          clockRef.current = {
            baseElapsedMs: Math.max(0, payload.elapsedMs),
            startedWallMs: Date.now(),
          };
          setElapsedMs(Math.max(0, payload.elapsedMs));
          if (meetingIdRef.current === payload.meetingId) {
            setMeeting((prev) =>
              prev ? { ...prev, state: "recording", activeDurationMs: payload.elapsedMs } : prev,
            );
          } else {
            void getActiveMeeting().then((detail) => {
              if (!active || !detail) return;
              setMeeting(detail.meeting);
              setShorthand(detail.shorthand);
              const base =
                typeof detail.meeting.activeDurationMs === "number"
                  ? detail.meeting.activeDurationMs
                  : Math.max(0, Date.now() - detail.meeting.startedAtMs);
              clockRef.current = { baseElapsedMs: base, startedWallMs: Date.now() };
              setElapsedMs(base);
            });
          }
        } else if (payload.state === "paused" && meetingIdRef.current === payload.meetingId) {
          clockRef.current = {
            baseElapsedMs: Math.max(0, payload.elapsedMs),
            startedWallMs: Date.now(),
          };
          setElapsedMs(Math.max(0, payload.elapsedMs));
          setMeeting((prev) =>
            prev ? { ...prev, state: "paused", activeDurationMs: payload.elapsedMs } : prev,
          );
        } else if (meetingIdRef.current === payload.meetingId) {
          setMeeting((prev) => (prev ? { ...prev, state: "stopped" } : prev));
        }
      }),
    );

    track(
      onAudioLevels((payload) => {
        if (!active || meetingIdRef.current !== payload.meetingId) return;
        setLevels({
          micRms: payload.micRms,
          systemRms: payload.systemRms,
          echoRisk: payload.echoRisk,
        });
      }),
    );

    track(
      onShorthandChanged((payload) => {
        if (!active || meetingIdRef.current !== payload.meetingId) return;
        if (payload.action === "upserted" && payload.block) {
          const next = payload.block;
          setShorthand((prev) => {
            const exists = prev.some((b) => b.id === next.id);
            const updated = exists
              ? prev.map((b) => (b.id === next.id ? next : b))
              : [...prev, next];
            return [...updated].sort((a, b) => a.orderIndex - b.orderIndex || a.createdAtMs - b.createdAtMs);
          });
        } else if (payload.action === "deleted") {
          setShorthand((prev) => prev.filter((b) => b.id !== payload.blockId));
        }
      }),
    );

    return () => {
      active = false;
      for (const fn of unlisteners) fn();
    };
  }, []);

  const handleTogglePin = async () => {
    const nextPinned = !pinned;
    const res = await setQuickNotesPinned(nextPinned);
    setPinned(res.pinned);
  };

  const handleAdd = async () => {
    const trimmed = draft.trim();
    if (!trimmed) return;
    if (!meeting) {
      setErrorMsg("Start a recording in the main window to save notes.");
      return;
    }
    setErrorMsg(null);
    setDraft("");
    const saved = await upsertShorthandBlock({
      meetingId: meeting.id,
      text: trimmed,
      orderIndex: shorthand.length,
    });
    setShorthand((prev) => (prev.some((b) => b.id === saved.id) ? prev : [...prev, saved]));
  };

  const handleDelete = async (block: ShorthandBlock) => {
    if (!meeting) return;
    await deleteShorthandBlock(meeting.id, block.id);
    setShorthand((prev) => prev.filter((b) => b.id !== block.id));
    setUndoBlock(block);
  };

  const handleUndo = async () => {
    if (!undoBlock) return;
    const restore = undoBlock;
    setUndoBlock(null);
    const saved = await upsertShorthandBlock({
      meetingId: restore.meetingId,
      blockId: restore.id,
      text: restore.text,
      orderIndex: restore.orderIndex,
    });
    setShorthand((prev) => {
      const next = prev.some((b) => b.id === saved.id) ? prev : [...prev, saved];
      return [...next].sort((a, b) => a.orderIndex - b.orderIndex || a.createdAtMs - b.createdAtMs);
    });
  };

  const isRecording = meeting?.state === "recording";
  const isPaused = meeting?.state === "paused";
  const isActive = isRecording || isPaused;
  const audioDetected = levels.micRms > 0.03 || levels.systemRms > 0.03;

  const handleTogglePause = async () => {
    if (!meeting) return;
    if (meeting.state === "paused") {
      const updated = await resumeMeeting(meeting.id);
      const base = updated.activeDurationMs ?? elapsedMs;
      clockRef.current = { baseElapsedMs: base, startedWallMs: Date.now() };
      setElapsedMs(base);
      setMeeting((prev) =>
        prev ? { ...prev, state: "recording", activeDurationMs: base } : prev,
      );
    } else if (meeting.state === "recording") {
      const updated = await pauseMeeting(meeting.id);
      const base = updated.activeDurationMs ?? elapsedMs;
      clockRef.current = { baseElapsedMs: base, startedWallMs: Date.now() };
      setElapsedMs(base);
      setMeeting((prev) =>
        prev ? { ...prev, state: "paused", activeDurationMs: base } : prev,
      );
    }
  };

  return (
    <div className="khairn-quick-notes">
      <header className="khairn-quick-notes-header">
        <div
          className="khairn-quick-notes-status"
          style={{
            color: isPaused
              ? "var(--periwinkle)"
              : isRecording
                ? "var(--signal-live)"
                : "var(--ink-muted)",
          }}
        >
          <span
            className="khairn-live-dot"
            aria-hidden="true"
            style={{
              background: isPaused
                ? "var(--periwinkle)"
                : isRecording
                  ? "var(--signal-live)"
                  : "var(--ink-muted)",
            }}
          />
          <MicIcon />
          <span>{isPaused ? "Paused" : isRecording ? "Recording" : "Idle"}</span>
          {isActive && (
            <>
              <span className="tabular-nums">{formatElapsed(elapsedMs)}</span>
              {isRecording && (
                <>
                  <span aria-hidden="true" style={{ fontSize: "10px" }}>
                    {audioDetected ? "●" : "○"}
                  </span>
                  <span className="sr-only">
                    {audioDetected ? "audio detected" : "waiting for audio"}
                  </span>
                </>
              )}
            </>
          )}
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: "var(--space-1)", flexShrink: 0 }}>
          {isActive && (
            <Button
              variant="quiet"
              onClick={() => void handleTogglePause()}
              style={{ minHeight: 28, padding: "2px 8px", fontSize: "var(--text-xs)" }}
            >
              {isPaused ? "Resume" : "Pause"}
            </Button>
          )}
          <Button
            variant="quiet"
            aria-pressed={pinned}
            onClick={() => void handleTogglePin()}
            style={{ minHeight: 28, padding: "2px 8px", fontSize: "var(--text-xs)" }}
          >
            {pinned ? "Pinned" : "Pin"}
          </Button>
          <Button
            variant="quiet"
            onClick={() => void focusMainWindow()}
            style={{ minHeight: 28, padding: "2px 8px", fontSize: "var(--text-xs)" }}
          >
            Main
          </Button>
        </div>
      </header>

      <div className="khairn-quick-notes-title-bar">
        {meeting?.title ?? "Quick Notes"}
      </div>

      <main className="khairn-quick-notes-list" aria-label="Quick recording notes" tabIndex={0}>
        {shorthand.length === 0 ? (
          <p style={{ margin: 0, fontSize: "var(--text-sm)", color: "var(--ink-muted)" }}>
            {isRecording
              ? "Jot quick bullets below while your meeting records."
              : "No active recording. Start a meeting in the main window to link notes."}
          </p>
        ) : (
          <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: "var(--space-2)" }}>
            {shorthand.map((block) => (
              <li
                key={block.id}
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "baseline",
                  gap: "var(--space-2)",
                  fontSize: "var(--text-sm)",
                  paddingBottom: "var(--space-2)",
                  borderBottom: "1px solid var(--border-hairline)",
                }}
              >
                <span style={{ minWidth: 0, overflowWrap: "break-word" }}>{block.text}</span>
                <Button
                  variant="quiet"
                  aria-label="Remove bullet"
                  style={{ minHeight: 24, padding: "2px 6px", fontSize: "var(--text-xs)", color: "var(--ink-muted)", flexShrink: 0 }}
                  onClick={() => void handleDelete(block)}
                >
                  ×
                </Button>
              </li>
            ))}
          </ul>
        )}
      </main>

      <footer className="khairn-quick-notes-footer">
        <div role="status" aria-live="polite" style={{ fontSize: "var(--text-xs)", color: "var(--ink-secondary)" }}>
          {undoBlock ? (
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: "var(--space-2)" }}>
              <span>Bullet removed</span>
              <Button
                variant="quiet"
                style={{ minHeight: 24, padding: "2px 8px", fontSize: "var(--text-xs)" }}
                onClick={() => void handleUndo()}
              >
                Undo
              </Button>
            </div>
          ) : null}
        </div>
        {errorMsg && (
          <div role="alert" style={{ fontSize: "var(--text-xs)", color: "var(--signal-error)" }}>
            {errorMsg}
          </div>
        )}
        <input
          ref={inputRef}
          className="khairn-input"
          aria-label="Add quick note"
          placeholder="Jot a quick bullet and press Enter…"
          value={draft}
          onChange={(e) => {
            setDraft(e.target.value);
            if (errorMsg) setErrorMsg(null);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              void handleAdd();
            }
          }}
        />
      </footer>
    </div>
  );
}

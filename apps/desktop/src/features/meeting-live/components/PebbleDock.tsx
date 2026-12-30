import type { AudioLevels, CaptureMode } from "@/shared/api/types";
import { formatElapsed } from "@/shared/lib/format-timestamp";
import { AudioSourcePopover } from "./AudioSourcePopover";

export type DockSaveFeedback = "idle" | "saving" | "saved";

interface PebbleDockProps {
  isRecording: boolean;
  isArmed: boolean;
  saveFeedback: DockSaveFeedback;
  elapsedMs: number;
  segmentCount: number;
  transcriptOpen: boolean;
  levels: AudioLevels;
  captureMode: CaptureMode;
  shortcutLabel: string;
  graceRemainingSecs?: number | null;
  onStart: () => void;
  onStop: () => void;
  onDiscard: () => void;
  onToggleAuto: () => void;
  onToggleTranscript: () => void;
  onCaptureModeChange: (mode: CaptureMode) => void;
  onKeepRecording?: () => void;
  onStopNow?: () => void;
}

function MicIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" aria-hidden="true">
      <rect x="5.5" y="2" width="5" height="8" rx="2.5" />
      <path d="M3.5 7.5C3.5 10 5.5 12 8 12C10.5 12 12.5 10 12.5 7.5" />
      <line x1="8" y1="12" x2="8" y2="14.5" />
    </svg>
  );
}

function StopIcon() {
  return (
    <svg width="12" height="12" viewBox="0 0 12 12" fill="currentColor" aria-hidden="true">
      <rect x="1.5" y="1.5" width="9" height="9" rx="2.2" />
    </svg>
  );
}

function CheckIcon() {
  return (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3 8.5L6.5 12L13 4.5" />
    </svg>
  );
}

function TrashIcon() {
  return (
    <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.45" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M2.5 4.5H13.5M6 4.5V3C6 2.45 6.45 2 7 2H9C9.55 2 10 2.45 10 3V4.5M4 4.5L4.7 13C4.75 13.55 5.2 14 5.75 14H10.25C10.8 14 11.25 13.55 11.3 13L12 4.5" />
    </svg>
  );
}

export function PebbleDock({
  isRecording,
  isArmed,
  saveFeedback,
  elapsedMs,
  segmentCount,
  transcriptOpen,
  levels,
  captureMode,
  shortcutLabel,
  graceRemainingSecs = null,
  onStart,
  onStop,
  onDiscard,
  onToggleAuto,
  onToggleTranscript,
  onCaptureModeChange,
  onKeepRecording,
  onStopNow,
}: PebbleDockProps) {
  const dockState = isRecording ? "recording" : isArmed ? "armed" : "idle";
  const amp = Math.min(1, Math.max(0, Math.max(levels.micRms, levels.systemRms) * 4.2));
  const micAmp = Math.min(1, Math.max(0, levels.micRms * 4.5));
  const sysAmp = Math.min(1, Math.max(0, levels.systemRms * 4.5));

  const topWidth = isRecording ? Math.round(8 + amp * 9) : 11;
  const midWidth = isRecording ? Math.round(14 + Math.max(micAmp, sysAmp) * 14) : 20;
  const botWidth = isRecording ? Math.round(11 + micAmp * 13) : 15;

  const isBusy = saveFeedback !== "idle";
  const primaryLabel =
    saveFeedback === "saving"
      ? "Saving"
      : saveFeedback === "saved"
        ? "Saved"
        : isRecording
          ? "Stop"
          : "Record";

  return (
    <div className="khairn-dock-stage" data-dock-state={dockState} aria-label="Recording dock">
      <div className="khairn-dock-wash" aria-hidden="true" />

      {isRecording && graceRemainingSecs !== null && graceRemainingSecs > 0 && (
        <div className="khairn-grace-banner" role="status" aria-live="polite">
          <span>
            Call ended · Wrapping up in{" "}
            <strong className="mono">{graceRemainingSecs}s</strong>
          </span>
          <div className="khairn-grace-actions">
            {onKeepRecording && (
              <button type="button" className="khairn-grace-btn" onClick={onKeepRecording}>
                Keep recording
              </button>
            )}
            {onStopNow && (
              <button type="button" className="khairn-grace-btn primary" onClick={onStopNow}>
                Stop now
              </button>
            )}
          </div>
        </div>
      )}

      <div className="khairn-pebble-dock">
        <button
          type="button"
          className="khairn-dock-primary-btn"
          data-recording={isRecording ? "true" : "false"}
          disabled={isBusy}
          aria-label={
            isBusy
              ? primaryLabel
              : isRecording
                ? "Stop recording"
                : "Start recording"
          }
          onClick={isRecording ? onStop : onStart}
        >
          {saveFeedback === "saving" ? (
            <span className="khairn-btn-spinner" aria-hidden="true" />
          ) : saveFeedback === "saved" ? (
            <CheckIcon />
          ) : isRecording ? (
            <StopIcon />
          ) : (
            <MicIcon />
          )}
          <span>{primaryLabel}</span>
          {!isRecording && saveFeedback === "idle" && (
            <kbd className="khairn-dock-keycap mono">{shortcutLabel}</kbd>
          )}
        </button>

        {!isRecording ? (
          <>
            <div className="khairn-dock-sep" aria-hidden="true" />
            <AudioSourcePopover
              captureMode={captureMode}
              isRecording={false}
              levels={levels}
              openUp={true}
              onCaptureModeChange={onCaptureModeChange}
            />
            <button
              type="button"
              className={`khairn-dock-chip${isArmed ? " armed-active" : ""}`}
              aria-pressed={isArmed}
              onClick={onToggleAuto}
            >
              <span>{isArmed ? "✦ Watching" : "Auto"}</span>
            </button>
          </>
        ) : (
          <div className="khairn-rec-readout">
            <span className="khairn-rec-timer mono" data-testid="dock-timer">
              {formatElapsed(elapsedMs)}
            </span>

            <div className="khairn-cairn-meter" aria-label="Voice cadence meter" data-testid="cairn-meter">
              <span className="khairn-cairn-stone top" style={{ width: `${topWidth}px` }} />
              <span className="khairn-cairn-stone mid" style={{ width: `${midWidth}px` }} />
              <span className="khairn-cairn-stone bot" style={{ width: `${botWidth}px` }} />
            </div>

            <button
              type="button"
              className="khairn-seg-counter mono"
              aria-expanded={transcriptOpen}
              aria-label={`Live transcript, ${segmentCount} segments`}
              onClick={onToggleTranscript}
            >
              <span className="khairn-led-dot" aria-hidden="true" />
              <span className="khairn-seg-counter-text">{segmentCount} seg</span>
            </button>

            <div className="khairn-dock-sep" aria-hidden="true" />

            <button
              type="button"
              className="khairn-discard-btn"
              aria-label="Discard recording"
              title="Discard recording (zero trace)"
              onClick={onDiscard}
            >
              <TrashIcon />
            </button>
          </div>
        )}
      </div>
    </div>
  );
}

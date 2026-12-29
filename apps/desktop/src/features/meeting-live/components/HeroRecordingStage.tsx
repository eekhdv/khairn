import { useEffect, useId, useState } from "react";
import type { AudioLevels, CaptureMode } from "@/shared/api/types";
import { formatElapsed } from "@/shared/lib/format-timestamp";
import { AudioSourcePopover } from "./AudioSourcePopover";

interface HeroRecordingStageProps {
  isRecording: boolean;
  elapsedMs: number;
  levels: AudioLevels;
  captureMode: CaptureMode;
  shortcutLabel: string;
  onStart: () => void;
  onStop: () => void;
  onCaptureModeChange: (mode: CaptureMode) => void;
}

const BAR_WEIGHTS = [0.55, 0.85, 1.0, 0.72, 0.92, 0.65, 0.45];
const IDLE_BAR_HEIGHTS = [6, 10, 14, 9, 13, 8, 6];

function MicrophoneIcon() {
  return (
    <svg width="30" height="30" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <rect x="8.5" y="3" width="7" height="11" rx="3.5" stroke="currentColor" strokeWidth="2" />
      <path
        d="M5 11.5C5 15.37 8.13 18.5 12 18.5C15.87 18.5 19 15.37 19 11.5M12 18.5V21M8.5 21H15.5"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinecap="round"
      />
    </svg>
  );
}

function StopSquareIcon() {
  return (
    <svg width="24" height="24" viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <rect x="4" y="4" width="16" height="16" rx="3.5" fill="currentColor" />
    </svg>
  );
}

function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export function HeroRecordingStage({
  isRecording,
  elapsedMs,
  levels,
  captureMode,
  shortcutLabel,
  onStart,
  onStop,
  onCaptureModeChange,
}: HeroRecordingStageProps) {
  const captionId = useId();
  const [samples, setSamples] = useState<number[]>(() => Array(BAR_WEIGHTS.length).fill(0));
  const [reducedMotion] = useState<boolean>(prefersReducedMotion);

  useEffect(() => {
    if (!isRecording) {
      setSamples(Array(BAR_WEIGHTS.length).fill(0));
      return;
    }
    const amp = Math.min(1, Math.max(0, Math.max(levels.micRms, levels.systemRms) * 3.8));
    setSamples((prev) => [...prev.slice(1), amp]);
  }, [isRecording, levels.micRms, levels.systemRms]);

  const barHeights = BAR_WEIGHTS.map((weight, index) => {
    if (reducedMotion) {
      return IDLE_BAR_HEIGHTS[index] ?? 8;
    }
    const sample = samples[index] ?? 0;
    const base = IDLE_BAR_HEIGHTS[index] ?? 8;
    const scaled = Math.round(4 + sample * weight * 16);
    return Math.min(20, Math.max(4, sample > 0.04 ? scaled : Math.round(base * 0.65)));
  });

  return (
    <section className="khairn-hero-stage" aria-label="Recording controls">
      <button
        type="button"
        className="khairn-hero-btn"
        data-recording={isRecording ? "true" : "false"}
        aria-label={isRecording ? "Stop recording" : "Start recording"}
        aria-describedby={captionId}
        onClick={isRecording ? onStop : onStart}
      >
        {isRecording ? <StopSquareIcon /> : <MicrophoneIcon />}
      </button>

      <div id={captionId} className="khairn-hero-readout">
        {isRecording ? (
          <>
            <span
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: "8px",
                color: "var(--text-primary)",
                fontSize: "var(--text-md)",
                fontWeight: 500,
              }}
            >
              <span
                className="khairn-rec-dot"
                aria-hidden="true"
                style={{ background: "var(--status-recording)" }}
              />
              <span className="tabular-nums">{formatElapsed(elapsedMs)}</span>
            </span>

            <span
              className="khairn-hero-waveform"
              data-testid="hero-waveform"
              aria-hidden="true"
            >
              {barHeights.map((height, idx) => (
                <span
                  key={idx}
                  className="khairn-waveform-bar"
                  style={{
                    height: `${height}px`,
                    background: idx % 2 === 0 ? "var(--accent-primary)" : "var(--accent-sage)",
                  }}
                />
              ))}
            </span>

            <span className="khairn-hero-caption">Stop</span>
            <kbd className="khairn-keycap">{shortcutLabel}</kbd>
          </>
        ) : (
          <>
            <span className="khairn-hero-caption">Start recording</span>
            <kbd className="khairn-keycap">{shortcutLabel}</kbd>
          </>
        )}
      </div>

      <AudioSourcePopover
        captureMode={captureMode}
        isRecording={isRecording}
        levels={levels}
        onCaptureModeChange={onCaptureModeChange}
      />
    </section>
  );
}

import { useEffect, useId, useRef, useState } from "react";
import type { AudioLevels, CaptureMode } from "@/shared/api/types";

interface AudioSourcePopoverProps {
  captureMode: CaptureMode;
  isRecording: boolean;
  levels: AudioLevels;
  onCaptureModeChange: (mode: CaptureMode) => void;
}

const SOURCE_OPTIONS: Array<{ value: CaptureMode; label: string; description: string }> = [
  { value: "dual", label: "Mic + System", description: "You and remote participants" },
  { value: "micOnly", label: "Mic only", description: "Your microphone only" },
  { value: "replay", label: "Demo replay", description: "Offline synthetic call" },
];

function ChevronDownIcon() {
  return (
    <svg width="12" height="12" viewBox="0 0 12 12" fill="none" aria-hidden="true">
      <path
        d="M3 4.5L6 7.5L9 4.5"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

function CheckIcon() {
  return (
    <svg width="13" height="13" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M3.5 8.5L6.5 11.5L12.5 4.5"
        stroke="currentColor"
        strokeWidth="1.8"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function AudioSourcePopover({
  captureMode,
  isRecording,
  levels,
  onCaptureModeChange,
}: AudioSourcePopoverProps) {
  const [open, setOpen] = useState(false);
  const [focusedIndex, setFocusedIndex] = useState(() =>
    Math.max(
      0,
      SOURCE_OPTIONS.findIndex((o) => o.value === captureMode),
    ),
  );
  const wrapRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const listboxId = useId();

  const currentOption =
    SOURCE_OPTIONS.find((o) => o.value === captureMode) ?? SOURCE_OPTIONS[0];
  const micActive = levels.micRms > 0.03;
  const remoteActive = levels.systemRms > 0.03;

  useEffect(() => {
    if (!open) return;
    const handlePointerDown = (event: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        setOpen(false);
        triggerRef.current?.focus();
      } else if (event.key === "ArrowDown") {
        event.preventDefault();
        setFocusedIndex((idx) => (idx + 1) % SOURCE_OPTIONS.length);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        setFocusedIndex((idx) => (idx - 1 + SOURCE_OPTIONS.length) % SOURCE_OPTIONS.length);
      } else if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        const option = SOURCE_OPTIONS[focusedIndex];
        if (!option) return;
        if (!isRecording) {
          onCaptureModeChange(option.value);
          setOpen(false);
          triggerRef.current?.focus();
        }
      }
    };
    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [focusedIndex, isRecording, onCaptureModeChange, open]);

  const handleToggle = () => {
    if (!open) {
      const activeIdx = SOURCE_OPTIONS.findIndex((o) => o.value === captureMode);
      setFocusedIndex(activeIdx >= 0 ? activeIdx : 0);
    }
    setOpen((prev) => !prev);
  };

  const handleSelect = (mode: CaptureMode) => {
    if (isRecording && mode !== captureMode) return;
    onCaptureModeChange(mode);
    setOpen(false);
    triggerRef.current?.focus();
  };

  return (
    <div className="khairn-source-wrap" ref={wrapRef}>
      <button
        ref={triggerRef}
        type="button"
        className="khairn-source-chip"
        aria-label="Audio source"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listboxId : undefined}
        onClick={handleToggle}
      >
        <span className="khairn-sage-dot" aria-hidden="true" />
        <span>{currentOption?.label ?? "Mic + System"}</span>
        <ChevronDownIcon />
      </button>

      {open && (
        <div
          id={listboxId}
          role="listbox"
          aria-label="Select audio source"
          className="khairn-source-popover"
        >
          {SOURCE_OPTIONS.map((option, index) => {
            const selected = option.value === captureMode;
            const disabled = isRecording && !selected;
            return (
              <button
                key={option.value}
                type="button"
                role="option"
                aria-selected={selected}
                aria-disabled={disabled}
                data-focused={focusedIndex === index ? "true" : undefined}
                className="khairn-source-option"
                onClick={() => handleSelect(option.value)}
                onMouseEnter={() => setFocusedIndex(index)}
              >
                <span style={{ display: "grid", gap: "1px", minWidth: 0 }}>
                  <span style={{ fontWeight: selected ? 600 : 500 }}>{option.label}</span>
                  <span style={{ fontSize: "var(--text-xs)", color: "var(--text-muted)" }}>
                    {option.description}
                  </span>
                </span>
                {selected && (
                  <span style={{ color: "var(--accent-sage-text)", display: "inline-flex", flexShrink: 0 }}>
                    <CheckIcon />
                  </span>
                )}
              </button>
            );
          })}

          {isRecording && (
            <div className="khairn-source-meta">
              <div style={{ display: "flex", alignItems: "center", gap: "var(--space-3)" }}>
                <span
                  style={{
                    display: "inline-flex",
                    alignItems: "center",
                    gap: "5px",
                    color: micActive ? "var(--accent-sage-text)" : "var(--text-muted)",
                  }}
                >
                  <span aria-hidden="true">{micActive ? "●" : "○"}</span>
                  <span>Self</span>
                </span>
                {captureMode !== "micOnly" && (
                  <span
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: "5px",
                      color: remoteActive ? "var(--accent-sage-text)" : "var(--text-muted)",
                    }}
                  >
                    <span aria-hidden="true">{remoteActive ? "●" : "○"}</span>
                    <span>Remote</span>
                  </span>
                )}
              </div>
              <span>Stop recording to change source</span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

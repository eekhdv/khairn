import { useEffect, useRef, useState } from "react";
import type { Speaker } from "@/shared/api/types";

interface SpeakerLabelChipProps {
  speaker: Speaker;
  speakerId?: string | null;
  speakerLabel?: string | null;
  calendarAttendees?: string[];
  existingLabels?: string[];
  minWidth?: string;
  onRename?: (speakerId: string, nextLabel: string) => void;
}

export function SpeakerLabelChip({
  speaker,
  speakerId = null,
  speakerLabel = null,
  calendarAttendees = [],
  existingLabels = [],
  minWidth = "64px",
  onRename,
}: SpeakerLabelChipProps) {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState("");
  const wrapRef = useRef<HTMLSpanElement | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const isSelf = speaker === "selfUser";
  const displayLabel = isSelf
    ? "You"
    : speakerLabel?.trim() || "Remote";
  const canRename = !isSelf && Boolean(speakerId) && Boolean(onRename);

  useEffect(() => {
    if (!open) return;
    inputRef.current?.focus();
    inputRef.current?.select();
    const onPointerDown = (event: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  if (!canRename || !speakerId || !onRename) {
    return (
      <span
        style={{
          color: isSelf ? "var(--periwinkle)" : "var(--ink-secondary)",
          fontWeight: 500,
          minWidth,
          flexShrink: 0,
        }}
      >
        {displayLabel}
      </span>
    );
  }

  const normalizedExisting = new Set(existingLabels.map((l) => l.trim().toLowerCase()));
  const suggestions = calendarAttendees
    .map((name) => name.trim())
    .filter(
      (name) =>
        name.length > 0 &&
        name.toLowerCase() !== displayLabel.toLowerCase() &&
        !normalizedExisting.has(name.toLowerCase()),
    )
    .slice(0, 6);

  const commit = (raw: string) => {
    const clean = raw.trim();
    if (clean.length > 0 && clean !== displayLabel) {
      onRename(speakerId, clean);
    }
    setOpen(false);
  };

  return (
    <span
      ref={wrapRef}
      style={{ position: "relative", display: "inline-flex", minWidth, flexShrink: 0 }}
    >
      <button
        type="button"
        className="khairn-speaker-chip"
        aria-expanded={open}
        aria-label={`Rename ${displayLabel}`}
        title="Click to rename speaker"
        onClick={() => {
          setDraft(displayLabel);
          setOpen((v) => !v);
        }}
      >
        {displayLabel}
      </button>

      {open && (
        <div
          className="khairn-popover khairn-speaker-popover"
          role="dialog"
          aria-label={`Rename ${displayLabel}`}
        >
          <div style={{ padding: "8px", display: "grid", gap: "6px" }}>
            <input
              ref={inputRef}
              className="khairn-input"
              aria-label="Speaker name"
              value={draft}
              placeholder="Name this speaker"
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  commit(draft);
                } else if (e.key === "Escape") {
                  e.preventDefault();
                  setOpen(false);
                }
              }}
            />
            {suggestions.length > 0 && (
              <div style={{ display: "flex", flexWrap: "wrap", gap: "4px" }}>
                {suggestions.map((name) => (
                  <button
                    key={name}
                    type="button"
                    className="khairn-attendee-pill"
                    onClick={() => commit(name)}
                  >
                    {name}
                  </button>
                ))}
              </div>
            )}
            <div style={{ display: "flex", justifyContent: "flex-end", gap: "6px" }}>
              <button
                type="button"
                className="khairn-btn khairn-btn-quiet"
                style={{ minHeight: 26, padding: "2px 8px", fontSize: "11.5px" }}
                onClick={() => setOpen(false)}
              >
                Cancel
              </button>
              <button
                type="button"
                className="khairn-btn khairn-btn-primary"
                style={{ minHeight: 26, padding: "2px 10px", fontSize: "11.5px" }}
                onClick={() => commit(draft)}
              >
                Save
              </button>
            </div>
          </div>
        </div>
      )}
    </span>
  );
}

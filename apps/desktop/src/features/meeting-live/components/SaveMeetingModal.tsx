import { useEffect, useRef, useState } from "react";
import { Button } from "@/shared/ui/Button";

interface SaveMeetingModalProps {
  defaultTitle: string;
  onSave: (title: string) => void;
  onSkip: () => void;
}

export function SaveMeetingModal({ defaultTitle, onSave, onSkip }: SaveMeetingModalProps) {
  const [draft, setDraft] = useState(defaultTitle);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    setDraft(defaultTitle);
  }, [defaultTitle]);

  useEffect(() => {
    const el = inputRef.current;
    if (el) {
      el.focus();
      el.select();
    }
  }, []);

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault();
    const trimmed = draft.trim();
    onSave(trimmed || defaultTitle);
  };

  return (
    <div className="khairn-modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="save-meeting-title">
      <form className="khairn-modal" onSubmit={handleSubmit}>
        <h2 id="save-meeting-title" style={{ fontSize: 18, fontWeight: 600, margin: "0 0 var(--space-1)" }}>
          Name this meeting
        </h2>
        <p style={{ fontSize: 13, color: "var(--ink-secondary)", margin: "0 0 var(--space-4)" }}>
          Press Enter to save with the default timestamped title or type a custom name.
        </p>
        <input
          ref={inputRef}
          className="khairn-input"
          aria-label="Meeting name"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.preventDefault();
              onSkip();
            }
          }}
        />
        <div
          style={{
            display: "flex",
            justifyContent: "flex-end",
            gap: "var(--space-2)",
            marginTop: "var(--space-5)",
          }}
        >
          <Button type="button" variant="quiet" onClick={onSkip}>
            Skip
          </Button>
          <Button type="submit" variant="primary">
            Save
          </Button>
        </div>
      </form>
    </div>
  );
}

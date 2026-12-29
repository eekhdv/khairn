import { useEffect, useId, useRef, useState } from "react";
import { Button } from "@/shared/ui/Button";
import { ModalDialog } from "@/shared/ui/ModalDialog";

interface SaveMeetingModalProps {
  defaultTitle: string;
  onSave: (title: string) => void;
  onSkip: () => void;
}

export function SaveMeetingModal({ defaultTitle, onSave, onSkip }: SaveMeetingModalProps) {
  const [draft, setDraft] = useState(defaultTitle);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const titleId = useId();
  const inputId = useId();

  useEffect(() => {
    setDraft(defaultTitle);
  }, [defaultTitle]);

  useEffect(() => {
    const el = inputRef.current;
    if (el) {
      el.select();
    }
  }, []);

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault();
    const trimmed = draft.trim();
    onSave(trimmed || defaultTitle);
  };

  return (
    <ModalDialog ariaLabelledBy={titleId} onClose={onSkip}>
      <form className="khairn-modal-body" onSubmit={handleSubmit}>
        <h2
          id={titleId}
          style={{ fontSize: "var(--text-lg)", fontWeight: 600, margin: "0 0 var(--space-1)" }}
        >
          Name this meeting
        </h2>
        <p style={{ fontSize: "var(--text-sm)", color: "var(--ink-secondary)", margin: "0 0 var(--space-4)" }}>
          Press Enter to save with the default timestamped title or type a custom name.
        </p>
        <label htmlFor={inputId} className="sr-only">
          Meeting name
        </label>
        <input
          ref={inputRef}
          id={inputId}
          data-autofocus
          className="khairn-input"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
        <div
          style={{
            display: "flex",
            justifyContent: "flex-end",
            flexWrap: "wrap",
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
    </ModalDialog>
  );
}

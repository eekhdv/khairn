import { useState } from "react";
import type { QaAnswer, QaScope } from "@/shared/api/types";
import { Button } from "@/shared/ui/Button";

interface LiveQaPanelProps {
  activeAnswer: QaAnswer | null;
  streamingText?: string;
  isLoading?: boolean;
  errorMessage?: string | null;
  onAsk: (question: string, scope: QaScope) => void;
  onCancel: () => void;
  onClose: () => void;
}

const SCOPE_OPTIONS: { value: QaScope; label: string }[] = [
  { value: "currentMeeting", label: "Current meeting" },
  { value: "knowledgeBase", label: "Knowledge" },
  { value: "all", label: "All" },
];

export function LiveQaPanel({
  activeAnswer,
  streamingText,
  isLoading = false,
  errorMessage,
  onAsk,
  onCancel,
  onClose,
}: LiveQaPanelProps) {
  const [question, setQuestion] = useState("");
  const [scope, setScope] = useState<QaScope>("all");

  const handleSubmit = () => {
    const trimmed = question.trim();
    if (!trimmed) return;
    onAsk(trimmed, scope);
  };

  return (
    <div style={{ display: "grid", gap: "var(--space-3)" }}>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <span style={{ fontSize: 13, fontWeight: 600 }}>Ask locally</span>
        <Button variant="quiet" aria-label="Close Q&A" onClick={onClose}>
          ×
        </Button>
      </div>

      <div role="group" aria-label="Q&A scope" style={{ display: "flex", gap: "var(--space-1)" }}>
        {SCOPE_OPTIONS.map((opt) => (
          <Button
            key={opt.value}
            variant="quiet"
            aria-pressed={scope === opt.value}
            onClick={() => setScope(opt.value)}
            style={{
              fontSize: 12,
              fontWeight: scope === opt.value ? 600 : 400,
              color: scope === opt.value ? "var(--ink-primary)" : "var(--ink-muted)",
            }}
          >
            {opt.label}
          </Button>
        ))}
      </div>

      <div style={{ display: "flex", gap: "var(--space-2)" }}>
        <input
          className="khairn-input"
          aria-label="Ask a question"
          placeholder="Ask about this meeting or docs..."
          value={question}
          onChange={(e) => setQuestion(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") handleSubmit();
          }}
          style={{ flex: 1 }}
        />
        {isLoading ? (
          <Button variant="quiet" onClick={onCancel}>
            Cancel
          </Button>
        ) : (
          <Button variant="primary" onClick={handleSubmit}>
            Ask
          </Button>
        )}
      </div>

      {errorMessage && (
        <p role="alert" style={{ fontSize: 12, color: "var(--ink-secondary)", margin: 0 }}>
          {errorMessage}
        </p>
      )}

      {isLoading && streamingText && (
        <p style={{ fontSize: 13, color: "var(--ink-secondary)", margin: 0 }}>{streamingText}</p>
      )}

      {activeAnswer && (
        <div
          data-grounded={activeAnswer.grounded ? "true" : "false"}
          style={{ display: "grid", gap: "var(--space-2)" }}
        >
          <p style={{ fontSize: 13, color: "var(--ink-secondary)", margin: 0 }}>
            {activeAnswer.answer}
          </p>
          {activeAnswer.citations.length > 0 && (
            <div style={{ display: "flex", flexWrap: "wrap", gap: "var(--space-1)" }}>
              {activeAnswer.citations.map((c) => (
                <span
                  key={c.id}
                  title={c.quoteExcerpt}
                  style={{
                    fontSize: 11,
                    color: "var(--ink-muted)",
                    border: "1px solid var(--border-hairline)",
                    borderRadius: "var(--radius-sm)",
                    padding: "1px 6px",
                  }}
                >
                  {c.span}
                </span>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

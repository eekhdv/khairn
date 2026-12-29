import { useId, useState } from "react";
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
  const [expandedCitationId, setExpandedCitationId] = useState<string | null>(null);
  const inputId = useId();

  const handleSubmit = () => {
    const trimmed = question.trim();
    if (!trimmed) return;
    onAsk(trimmed, scope);
  };

  const activeCitation = activeAnswer?.citations.find((c) => c.id === expandedCitationId) ?? null;

  return (
    <div style={{ display: "grid", gap: "var(--space-3)" }}>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <span style={{ fontSize: "var(--text-sm)", fontWeight: 600 }}>Ask locally</span>
        <Button variant="quiet" aria-label="Close Q&A" onClick={onClose}>
          ×
        </Button>
      </div>

      <div
        role="group"
        aria-label="Q&A scope"
        style={{ display: "flex", flexWrap: "wrap", gap: "var(--space-1)" }}
      >
        {SCOPE_OPTIONS.map((opt) => {
          const isSelected = scope === opt.value;
          return (
            <Button
              key={opt.value}
              variant="quiet"
              aria-pressed={isSelected}
              onClick={() => setScope(opt.value)}
              style={{
                fontSize: "var(--text-xs)",
                fontWeight: isSelected ? 600 : 400,
                background: isSelected ? "var(--accent-cairn-soft)" : "transparent",
                color: isSelected ? "var(--ink-primary)" : "var(--ink-muted)",
                minHeight: 30,
                padding: "4px 10px",
              }}
            >
              {opt.label}
            </Button>
          );
        })}
      </div>

      <div style={{ display: "flex", gap: "var(--space-2)" }}>
        <label htmlFor={inputId} className="sr-only">
          Ask a question
        </label>
        <input
          id={inputId}
          className="khairn-input"
          placeholder="Ask about this meeting or docs…"
          value={question}
          onChange={(e) => setQuestion(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") handleSubmit();
          }}
          style={{ flex: 1, minWidth: 0 }}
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
        <p role="alert" style={{ fontSize: "var(--text-xs)", color: "var(--signal-error)", margin: 0 }}>
          {errorMessage}
        </p>
      )}

      {isLoading && streamingText && (
        <p
          style={{
            fontSize: "var(--text-sm)",
            color: "var(--ink-secondary)",
            margin: 0,
            overflowWrap: "break-word",
          }}
        >
          {streamingText}
        </p>
      )}

      {activeAnswer && (
        <div
          data-grounded={activeAnswer.grounded ? "true" : "false"}
          style={{ display: "grid", gap: "var(--space-2)" }}
        >
          <p
            style={{
              fontSize: "var(--text-sm)",
              color: "var(--ink-secondary)",
              margin: 0,
              overflowWrap: "break-word",
            }}
          >
            {activeAnswer.answer}
          </p>
          {activeAnswer.citations.length > 0 && (
            <>
              <div style={{ display: "flex", flexWrap: "wrap", gap: "var(--space-1)" }}>
                {activeAnswer.citations.map((c) => {
                  const isExpanded = expandedCitationId === c.id;
                  return (
                    <button
                      key={c.id}
                      type="button"
                      className="khairn-citation-chip"
                      aria-expanded={isExpanded}
                      onClick={() => setExpandedCitationId(isExpanded ? null : c.id)}
                    >
                      <span>{c.span}</span>
                      <span aria-hidden="true">{isExpanded ? "▾" : "▸"}</span>
                    </button>
                  );
                })}
              </div>
              {activeCitation && (
                <blockquote className="khairn-citation-excerpt">
                  {activeCitation.quoteExcerpt}
                </blockquote>
              )}
            </>
          )}
        </div>
      )}
    </div>
  );
}

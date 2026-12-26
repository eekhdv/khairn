import { useState } from "react";
import { Button } from "@/shared/ui/Button";

interface LiveQaPanelProps {
  onClose: () => void;
}

export function LiveQaPanel({ onClose }: LiveQaPanelProps) {
  const [question, setQuestion] = useState("");
  const [answer, setAnswer] = useState<string | null>(null);

  const handleAsk = () => {
    if (!question.trim()) return;
    setAnswer("Not found in the current transcript or linked sources yet (Phase 4 local RAG).");
  };

  return (
    <div style={{ display: "grid", gap: "var(--space-3)" }}>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <span style={{ fontSize: 13, fontWeight: 600 }}>Ask locally</span>
        <Button variant="quiet" aria-label="Close Q&A" onClick={onClose}>
          ×
        </Button>
      </div>
      <input
        className="khairn-input"
        aria-label="Ask a question"
        placeholder="Ask about this meeting or docs..."
        value={question}
        onChange={(e) => setQuestion(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") handleAsk();
        }}
      />
      {answer && (
        <p style={{ fontSize: 13, color: "var(--ink-secondary)", margin: 0 }}>{answer}</p>
      )}
    </div>
  );
}

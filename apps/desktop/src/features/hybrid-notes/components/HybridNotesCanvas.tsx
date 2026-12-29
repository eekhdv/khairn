import { useState } from "react";
import type { EnhancedBlock, ShorthandBlock } from "@/entities/note";
import { Button } from "@/shared/ui/Button";
import { DiffSpan } from "@/shared/ui/DiffSpan";

interface HybridNotesCanvasProps {
  shorthand: ShorthandBlock[];
  enhanced: EnhancedBlock[];
  summary?: string | null;
  isSummarizing?: boolean;
  isEnhancing?: boolean;
  onAddShorthand: (text: string) => void;
  onDeleteShorthand?: (blockId: string) => void;
  onEnhanceNow: () => void;
  onExportMarkdown: () => void;
}

export function HybridNotesCanvas({
  shorthand,
  enhanced,
  summary = null,
  isSummarizing = false,
  isEnhancing = false,
  onAddShorthand,
  onDeleteShorthand,
  onEnhanceNow,
  onExportMarkdown,
}: HybridNotesCanvasProps) {
  const [draft, setDraft] = useState("");

  const latestByAnchor = new Map<string, EnhancedBlock>();
  for (const item of enhanced) {
    const existing = latestByAnchor.get(item.shorthandBlockId);
    if (!existing || item.revision >= existing.revision) {
      latestByAnchor.set(item.shorthandBlockId, item);
    }
  }

  const handleSubmit = () => {
    const trimmed = draft.trim();
    if (!trimmed) return;
    onAddShorthand(trimmed);
    setDraft("");
  };

  return (
    <section className="khairn-sanctuary-inner" aria-label="Hybrid notes">
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          flexWrap: "wrap",
          gap: "var(--space-2)",
          marginBottom: "var(--space-6)",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: "var(--space-3)" }}>
          <span style={{ color: "var(--ink-muted)", fontSize: "var(--text-sm)" }}>Notes</span>
          {isEnhancing && (
            <span style={{ color: "var(--accent-cairn)", fontSize: "var(--text-xs)" }}>
              Enhancing…
            </span>
          )}
        </div>
        <div style={{ display: "flex", gap: "var(--space-2)" }}>
          <Button variant="quiet" onClick={onEnhanceNow}>
            Enhance
          </Button>
          <Button variant="quiet" onClick={onExportMarkdown}>
            Export .md
          </Button>
        </div>
      </div>

      {(isSummarizing || (summary && summary.trim().length > 0)) && (
        <section
          aria-label="Meeting summary"
          style={{
            padding: "var(--space-4)",
            marginBottom: "var(--space-6)",
            borderRadius: "var(--radius-md)",
            border: "1px solid var(--border-hairline)",
            background: "var(--bg-elevated)",
          }}
        >
          <div
            style={{
              fontSize: "var(--text-xs)",
              fontWeight: 500,
              color: "var(--ink-muted)",
              marginBottom: "var(--space-2)",
            }}
          >
            Summary
          </div>
          {isSummarizing ? (
            <p style={{ margin: 0, fontSize: "var(--text-md)", color: "var(--ink-secondary)" }}>
              Writing summary…
            </p>
          ) : (
            <div
              style={{
                margin: 0,
                fontSize: "var(--text-md)",
                color: "var(--ink-primary)",
                whiteSpace: "pre-wrap",
                overflowWrap: "break-word",
                lineHeight: 1.6,
              }}
            >
              {summary}
            </div>
          )}
        </section>
      )}

      <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: "var(--space-4)" }}>
        {shorthand.map((block) => {
          const exp = latestByAnchor.get(block.id);
          return (
            <li key={block.id}>
              <div
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "baseline",
                  gap: "var(--space-3)",
                }}
              >
                <div
                  data-testid="layer0-shorthand"
                  style={{
                    color: "var(--ink-primary)",
                    fontWeight: 500,
                    minWidth: 0,
                    overflowWrap: "break-word",
                  }}
                >
                  {block.text}
                </div>
                {onDeleteShorthand && (
                  <Button
                    variant="quiet"
                    aria-label="Remove bullet"
                    style={{
                      fontSize: "var(--text-xs)",
                      padding: "2px 6px",
                      color: "var(--ink-muted)",
                      flexShrink: 0,
                    }}
                    onClick={() => onDeleteShorthand(block.id)}
                  >
                    ×
                  </Button>
                )}
              </div>
              {exp && (
                <div
                  data-testid="layer1-enhanced"
                  data-revision={exp.revision}
                  style={{
                    color: "var(--ink-secondary)",
                    fontSize: "var(--text-md)",
                    marginTop: "var(--space-1)",
                    paddingInlineStart: "var(--space-3)",
                    borderInlineStart: "2px solid var(--border-hairline)",
                    overflowWrap: "break-word",
                  }}
                >
                  <DiffSpan ops={exp.diffOps} />
                </div>
              )}
            </li>
          );
        })}
      </ul>

      <div style={{ marginTop: "var(--space-6)" }}>
        <input
          className="khairn-input"
          aria-label="Add shorthand note"
          placeholder="Jot a quick bullet and press Enter…"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              handleSubmit();
            }
          }}
        />
      </div>
    </section>
  );
}

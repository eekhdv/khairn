import { useState } from "react";
import type { EnhancedBlock, ShorthandBlock } from "@/entities/note";
import { Button } from "@/shared/ui/Button";
import { DiffSpan } from "@/shared/ui/DiffSpan";

interface HybridNotesCanvasProps {
  shorthand: ShorthandBlock[];
  enhanced: EnhancedBlock[];
  onAddShorthand: (text: string) => void;
  onEnhanceNow: () => void;
  onExportMarkdown: () => void;
}

export function HybridNotesCanvas({
  shorthand,
  enhanced,
  onAddShorthand,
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
          marginBottom: "var(--space-6)",
        }}
      >
        <span style={{ color: "var(--ink-muted)", fontSize: 13 }}>Notes</span>
        <div style={{ display: "flex", gap: "var(--space-2)" }}>
          <Button variant="quiet" onClick={onEnhanceNow}>
            Enhance
          </Button>
          <Button variant="quiet" onClick={onExportMarkdown}>
            Export .md
          </Button>
        </div>
      </div>

      <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: "var(--space-4)" }}>
        {shorthand.map((block) => {
          const exp = latestByAnchor.get(block.id);
          return (
            <li key={block.id}>
              <div
                data-testid="layer0-shorthand"
                style={{ color: "var(--ink-primary)", fontWeight: 500 }}
              >
                {block.text}
              </div>
              {exp && (
                <div
                  data-testid="layer1-enhanced"
                  style={{
                    color: "var(--ink-secondary)",
                    fontSize: 14,
                    marginTop: "var(--space-1)",
                    paddingLeft: "var(--space-3)",
                    borderLeft: "2px solid var(--border-hairline)",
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
          placeholder="Jot a quick bullet and press Enter..."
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

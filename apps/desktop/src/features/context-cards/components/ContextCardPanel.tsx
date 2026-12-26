import type { ContextCard } from "@/entities/citation";
import { Button } from "@/shared/ui/Button";

interface ContextCardPanelProps {
  cards: ContextCard[];
  onDismiss: (cardId: string) => void;
}

/**
 * Calm on-demand context cards. Returns null when idle so empty placeholder boxes
 * never compete for attention during live meetings (docs/DESIGN_SYSTEM.md).
 */
export function ContextCardPanel({ cards, onDismiss }: ContextCardPanelProps) {
  const visible = cards.filter((c) => !c.dismissed && c.citations.length > 0);
  if (visible.length === 0) {
    return null;
  }

  return (
    <div aria-live="polite" style={{ display: "grid", gap: "var(--space-3)" }}>
      {visible.map((card) => (
        <article
          key={card.id}
          style={{
            padding: "var(--space-3)",
            border: "1px solid var(--border-hairline)",
            borderRadius: "var(--radius-md)",
            background: "var(--bg-canvas)",
          }}
        >
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <strong style={{ fontSize: 13 }}>{card.title}</strong>
            <Button variant="quiet" aria-label="Dismiss card" onClick={() => onDismiss(card.id)}>
              ×
            </Button>
          </div>
          <p style={{ fontSize: 13, color: "var(--ink-secondary)", margin: "6px 0" }}>
            {card.summary}
          </p>
          <div style={{ fontSize: 12, color: "var(--ink-muted)" }}>
            {card.citations.map((c) => c.span).join(" · ")}
          </div>
        </article>
      ))}
    </div>
  );
}

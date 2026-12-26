import type { ContextCard } from "@/entities/citation";
import { Button } from "@/shared/ui/Button";

interface ContextCardPanelProps {
  cards: ContextCard[];
  onDismiss: (cardId: string) => void;
  onPin?: (cardId: string, pinned: boolean) => void;
}

/**
 * Calm on-demand context cards. Returns null when idle so empty placeholder boxes
 * never compete for attention during live meetings (docs/DESIGN_SYSTEM.md).
 */
export function ContextCardPanel({ cards, onDismiss, onPin }: ContextCardPanelProps) {
  const visible = cards.filter((c) => !c.dismissed && c.citations.length > 0);
  if (visible.length === 0) {
    return null;
  }

  return (
    <div aria-live="polite" style={{ display: "grid", gap: "var(--space-3)" }}>
      {visible.map((card) => (
        <article
          key={card.id}
          data-pinned={card.pinned ? "true" : "false"}
          style={{
            padding: "var(--space-3)",
            border: "1px solid var(--border-hairline)",
            borderRadius: "var(--radius-md)",
            background: "var(--bg-canvas)",
          }}
        >
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <strong style={{ fontSize: 13 }}>{card.title}</strong>
            <div style={{ display: "flex", alignItems: "center", gap: "var(--space-1)" }}>
              {onPin && (
                <Button
                  variant="quiet"
                  aria-label={card.pinned ? "Unpin card" : "Pin card"}
                  aria-pressed={card.pinned}
                  onClick={() => onPin(card.id, !card.pinned)}
                >
                  {card.pinned ? "Pinned" : "Pin"}
                </Button>
              )}
              <Button variant="quiet" aria-label="Dismiss card" onClick={() => onDismiss(card.id)}>
                ×
              </Button>
            </div>
          </div>
          <p style={{ fontSize: 13, color: "var(--ink-secondary)", margin: "6px 0" }}>
            {card.summary}
          </p>
          <div style={{ display: "flex", flexWrap: "wrap", gap: "var(--space-1)" }}>
            {card.citations.map((c) => (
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
        </article>
      ))}
    </div>
  );
}

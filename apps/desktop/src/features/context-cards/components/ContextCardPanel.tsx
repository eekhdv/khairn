import { useState } from "react";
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
  const [expandedCitationKey, setExpandedCitationKey] = useState<string | null>(null);

  const visible = cards.filter((c) => !c.dismissed && c.citations.length > 0);
  if (visible.length === 0) {
    return null;
  }

  return (
    <div aria-live="polite" style={{ display: "grid", gap: "var(--space-3)" }}>
      {visible.map((card) => {
        const activeCitation = card.citations.find(
          (c) => `${card.id}:${c.id}` === expandedCitationKey,
        );
        return (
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
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: "var(--space-2)" }}>
              <strong style={{ fontSize: "var(--text-sm)", minWidth: 0, overflowWrap: "break-word" }}>
                {card.title}
              </strong>
              <div style={{ display: "flex", alignItems: "center", gap: "var(--space-2)", flexShrink: 0 }}>
                {onPin && (
                  <Button
                    variant="quiet"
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
            <p
              style={{
                fontSize: "var(--text-sm)",
                color: "var(--ink-secondary)",
                margin: "6px 0",
                overflowWrap: "break-word",
              }}
            >
              {card.summary}
            </p>
            <div style={{ display: "flex", flexWrap: "wrap", gap: "var(--space-1)" }}>
              {card.citations.map((c) => {
                const key = `${card.id}:${c.id}`;
                const isExpanded = expandedCitationKey === key;
                return (
                  <button
                    key={c.id}
                    type="button"
                    className="khairn-citation-chip"
                    aria-expanded={isExpanded}
                    onClick={() => setExpandedCitationKey(isExpanded ? null : key)}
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
          </article>
        );
      })}
    </div>
  );
}

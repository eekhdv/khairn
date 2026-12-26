import { useState } from "react";
import type { KnowledgeSource, RankedChunkHit } from "@/shared/api/types";
import { Button } from "@/shared/ui/Button";

interface KnowledgeBaseViewProps {
  sources: KnowledgeSource[];
  searchHits: RankedChunkHit[];
  errorMessage?: string | null;
  onAddSource: (path: string, label?: string) => void;
  onReindexSource: (sourceId: string) => void;
  onRemoveSource: (sourceId: string) => void;
  onSearch: (query: string) => void;
}

export function KnowledgeBaseView({
  sources,
  searchHits,
  errorMessage,
  onAddSource,
  onReindexSource,
  onRemoveSource,
  onSearch,
}: KnowledgeBaseViewProps) {
  const [pathInput, setPathInput] = useState("");
  const [labelInput, setLabelInput] = useState("");
  const [queryInput, setQueryInput] = useState("");
  const [validationError, setValidationError] = useState<string | null>(null);

  const handleLink = () => {
    const trimmed = pathInput.trim();
    if (!trimmed) {
      setValidationError("Enter a local file or folder path.");
      return;
    }
    setValidationError(null);
    onAddSource(trimmed, labelInput.trim() || undefined);
    setPathInput("");
    setLabelInput("");
  };

  return (
    <section className="khairn-sanctuary-inner" aria-label="Knowledge base">
      <h1 style={{ fontSize: 20, fontWeight: 600, marginTop: 0 }}>Knowledge</h1>
      <p style={{ color: "var(--ink-secondary)", fontSize: 14 }}>
        Link local folders, documents (Markdown, TXT, PDF, DOCX, HTML, ICS), slides (PPTX, ODP),
        and images (PNG, JPEG, WEBP, SVG) to ground Context Cards and Q&amp;A entirely on-device.
      </p>

      <div style={{ display: "grid", gap: "var(--space-2)", marginBottom: "var(--space-5)" }}>
        <div style={{ display: "flex", gap: "var(--space-2)", flexWrap: "wrap" }}>
          <input
            className="khairn-input"
            aria-label="Local source path"
            placeholder="/home/you/Documents/notes"
            value={pathInput}
            onChange={(e) => setPathInput(e.target.value)}
            style={{ flex: 2, minWidth: 220 }}
          />
          <input
            className="khairn-input"
            aria-label="Source label"
            placeholder="Label (optional)"
            value={labelInput}
            onChange={(e) => setLabelInput(e.target.value)}
            style={{ flex: 1, minWidth: 140 }}
          />
          <Button variant="primary" onClick={handleLink}>
            Link source
          </Button>
        </div>
        {(validationError || errorMessage) && (
          <p role="alert" style={{ fontSize: 12, color: "var(--ink-secondary)", margin: 0 }}>
            {validationError ?? errorMessage}
          </p>
        )}
      </div>

      <div style={{ display: "grid", gap: "var(--space-2)", marginBottom: "var(--space-5)" }}>
        <input
          className="khairn-input"
          aria-label="Search knowledge"
          placeholder="Search indexed knowledge..."
          value={queryInput}
          onChange={(e) => {
            const next = e.target.value;
            setQueryInput(next);
            onSearch(next);
          }}
        />
        {searchHits.length > 0 && (
          <ul
            aria-label="Knowledge search results"
            style={{ listStyle: "none", padding: 0, margin: 0, display: "grid", gap: "var(--space-2)" }}
          >
            {searchHits.map((hit) => (
              <li
                key={hit.chunkId}
                style={{
                  padding: "var(--space-2) var(--space-3)",
                  border: "1px solid var(--border-hairline)",
                  borderRadius: "var(--radius-md)",
                  background: "var(--bg-canvas)",
                  fontSize: 13,
                }}
              >
                <div style={{ color: "var(--ink-primary)" }}>{hit.snippet}</div>
              </li>
            ))}
          </ul>
        )}
      </div>

      {sources.length === 0 ? (
        <p style={{ color: "var(--ink-muted)", fontSize: 14 }}>
          No local sources linked yet.
        </p>
      ) : (
        <ul style={{ listStyle: "none", padding: 0, display: "grid", gap: "var(--space-3)" }}>
          {sources.map((src) => (
            <li
              key={src.id}
              style={{
                display: "flex",
                justifyContent: "space-between",
                alignItems: "flex-start",
                gap: "var(--space-3)",
                paddingBottom: "var(--space-3)",
                borderBottom: "1px solid var(--border-hairline)",
              }}
            >
              <div>
                <div style={{ fontWeight: 500 }}>{src.label}</div>
                <div style={{ fontSize: 12, color: "var(--ink-muted)" }}>{src.path}</div>
                {src.errorMessage && (
                  <div style={{ fontSize: 12, color: "var(--ink-secondary)", marginTop: 4 }}>
                    {src.errorMessage}
                  </div>
                )}
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: "var(--space-2)" }}>
                <span style={{ fontSize: 12, color: "var(--ink-secondary)" }}>{src.status}</span>
                <Button variant="quiet" onClick={() => onReindexSource(src.id)}>
                  Reindex
                </Button>
                <Button variant="quiet" onClick={() => onRemoveSource(src.id)}>
                  Remove
                </Button>
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

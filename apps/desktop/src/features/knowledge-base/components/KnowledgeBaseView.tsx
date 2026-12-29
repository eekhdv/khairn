import { useEffect, useId, useRef, useState } from "react";
import type { KnowledgeSource, RankedChunkHit } from "@/shared/api/types";
import { Button } from "@/shared/ui/Button";
import { ConfirmDialog } from "@/shared/ui/ConfirmDialog";

interface KnowledgeBaseViewProps {
  sources: KnowledgeSource[];
  searchHits: RankedChunkHit[];
  errorMessage?: string | null;
  onAddSource: (path: string, label?: string) => void;
  onBrowsePath?: () => Promise<string | null>;
  onReindexSource: (sourceId: string) => void;
  onRemoveSource: (sourceId: string) => void;
  onSearch: (query: string) => void;
}

const SOURCE_STATUS_LABELS: Record<KnowledgeSource["status"], string> = {
  pending: "Indexing…",
  indexed: "Indexed",
  error: "Index error",
};

export function KnowledgeBaseView({
  sources,
  searchHits,
  errorMessage,
  onAddSource,
  onBrowsePath,
  onReindexSource,
  onRemoveSource,
  onSearch,
}: KnowledgeBaseViewProps) {
  const [pathInput, setPathInput] = useState("");
  const [labelInput, setLabelInput] = useState("");
  const [queryInput, setQueryInput] = useState("");
  const [validationError, setValidationError] = useState<string | null>(null);
  const [pendingRemove, setPendingRemove] = useState<KnowledgeSource | null>(null);
  const searchTimerRef = useRef<number | null>(null);
  const pathInputRef = useRef<HTMLInputElement | null>(null);

  const pathId = useId();
  const labelId = useId();
  const errorId = useId();
  const searchId = useId();

  useEffect(() => {
    return () => {
      if (searchTimerRef.current !== null) {
        window.clearTimeout(searchTimerRef.current);
      }
    };
  }, []);

  const handleLink = () => {
    const trimmed = pathInput.trim();
    if (!trimmed) {
      setValidationError("Enter a local file or folder path, or click Browse…");
      pathInputRef.current?.focus();
      return;
    }
    setValidationError(null);
    onAddSource(trimmed, labelInput.trim() || undefined);
    setPathInput("");
    setLabelInput("");
  };

  const handleBrowse = async () => {
    if (!onBrowsePath) return;
    const picked = await onBrowsePath();
    if (picked) {
      setPathInput(picked);
      setValidationError(null);
    }
  };

  const handleSearchChange = (next: string) => {
    setQueryInput(next);
    if (searchTimerRef.current !== null) {
      window.clearTimeout(searchTimerRef.current);
    }
    searchTimerRef.current = window.setTimeout(() => {
      searchTimerRef.current = null;
      onSearch(next);
    }, 200);
  };

  const displayedError = validationError ?? errorMessage;

  return (
    <section className="khairn-sanctuary-inner" aria-label="Knowledge base">
      <h1 style={{ fontSize: "var(--text-xl)", fontWeight: 600, marginTop: 0 }}>Knowledge</h1>
      <p style={{ color: "var(--ink-secondary)", fontSize: "var(--text-md)", marginBottom: "var(--space-6)" }}>
        Link local folders, documents (Markdown, TXT, PDF, DOCX, HTML, ICS), slides (PPTX, ODP),
        and images (PNG, JPEG, WEBP, SVG) to ground Context Cards and Q&amp;A entirely on-device.
      </p>

      <div
        style={{
          display: "grid",
          gap: "var(--space-3)",
          paddingBottom: "var(--space-6)",
          marginBottom: "var(--space-6)",
          borderBottom: "1px solid var(--border-hairline)",
        }}
      >
        <div style={{ fontSize: "var(--text-sm)", fontWeight: 500, color: "var(--ink-secondary)" }}>
          Link a local source
        </div>
        <div style={{ display: "flex", gap: "var(--space-2)", flexWrap: "wrap", alignItems: "flex-end" }}>
          <div style={{ flex: "2 1 12.5rem", minWidth: 0, display: "grid", gap: "4px" }}>
            <label htmlFor={pathId} className="sr-only">
              Local source path
            </label>
            <input
              ref={pathInputRef}
              id={pathId}
              className="khairn-input"
              placeholder="~/Documents/notes"
              value={pathInput}
              aria-invalid={Boolean(validationError)}
              aria-describedby={displayedError ? errorId : undefined}
              onChange={(e) => {
                setPathInput(e.target.value);
                if (validationError) setValidationError(null);
              }}
            />
          </div>
          {onBrowsePath && (
            <Button onClick={() => void handleBrowse()}>Browse…</Button>
          )}
          <div style={{ flex: "1 1 8.75rem", minWidth: 0, display: "grid", gap: "4px" }}>
            <label htmlFor={labelId} className="sr-only">
              Source label
            </label>
            <input
              id={labelId}
              className="khairn-input"
              placeholder="Label (optional)"
              value={labelInput}
              onChange={(e) => setLabelInput(e.target.value)}
            />
          </div>
          <Button variant="primary" onClick={handleLink}>
            Link source
          </Button>
        </div>
        {displayedError && (
          <p id={errorId} role="alert" style={{ fontSize: "var(--text-xs)", color: "var(--signal-error)", margin: 0 }}>
            {displayedError}
          </p>
        )}
      </div>

      <div style={{ display: "grid", gap: "var(--space-3)", marginBottom: "var(--space-6)" }}>
        <label
          htmlFor={searchId}
          style={{ fontSize: "var(--text-sm)", fontWeight: 500, color: "var(--ink-secondary)" }}
        >
          Search indexed knowledge
        </label>
        <input
          id={searchId}
          className="khairn-input"
          placeholder="Search indexed knowledge…"
          value={queryInput}
          onChange={(e) => handleSearchChange(e.target.value)}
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
                  fontSize: "var(--text-sm)",
                  overflowWrap: "break-word",
                }}
              >
                <div style={{ color: "var(--ink-primary)" }}>{hit.snippet}</div>
              </li>
            ))}
          </ul>
        )}
      </div>

      {sources.length === 0 ? (
        <p style={{ color: "var(--ink-muted)", fontSize: "var(--text-md)" }}>
          No local sources linked yet. Add a folder or document above to enable grounded Context Cards and Q&amp;A.
        </p>
      ) : (
        <ul style={{ listStyle: "none", padding: 0, display: "grid", gap: "var(--space-3)" }}>
          {sources.map((src) => (
            <li
              key={src.id}
              style={{
                display: "flex",
                flexWrap: "wrap",
                justifyContent: "space-between",
                alignItems: "flex-start",
                gap: "var(--space-3)",
                paddingBottom: "var(--space-3)",
                borderBottom: "1px solid var(--border-hairline)",
              }}
            >
              <div style={{ minWidth: 0, flex: "1 1 14rem" }}>
                <div style={{ fontWeight: 500, overflowWrap: "break-word" }}>{src.label}</div>
                <div style={{ fontSize: "var(--text-xs)", color: "var(--ink-muted)", overflowWrap: "break-word" }}>
                  {src.path}
                </div>
                {src.errorMessage && (
                  <div style={{ fontSize: "var(--text-xs)", color: "var(--signal-error)", marginTop: 4, overflowWrap: "break-word" }}>
                    {src.errorMessage}
                  </div>
                )}
              </div>
              <div style={{ display: "flex", alignItems: "center", gap: "var(--space-2)", flexShrink: 0, flexWrap: "wrap" }}>
                <span style={{ fontSize: "var(--text-xs)", color: "var(--ink-secondary)" }}>
                  {SOURCE_STATUS_LABELS[src.status]}
                </span>
                <Button variant="quiet" onClick={() => onReindexSource(src.id)}>
                  Reindex
                </Button>
                <Button variant="danger-quiet" onClick={() => setPendingRemove(src)}>
                  Remove
                </Button>
              </div>
            </li>
          ))}
        </ul>
      )}

      {pendingRemove && (
        <ConfirmDialog
          title={`Remove "${pendingRemove.label}" from Knowledge?`}
          body="Your original files on disk stay untouched. Only Khairn's local search index entries for this source will be removed."
          confirmLabel="Remove source"
          destructive={true}
          onCancel={() => setPendingRemove(null)}
          onConfirm={() => {
            const targetId = pendingRemove.id;
            setPendingRemove(null);
            onRemoveSource(targetId);
          }}
        />
      )}
    </section>
  );
}

import type { KnowledgeSource } from "@/shared/api/types";

interface KnowledgeBaseViewProps {
  sources: KnowledgeSource[];
}

export function KnowledgeBaseView({ sources }: KnowledgeBaseViewProps) {
  return (
    <section className="khairn-sanctuary-inner" aria-label="Knowledge base">
      <h1 style={{ fontSize: 20, fontWeight: 600, marginTop: 0 }}>Knowledge</h1>
      <p style={{ color: "var(--ink-secondary)", fontSize: 14 }}>
        Link local folders and documents to ground Context Cards and Q&A entirely on-device.
        Image and slide indexing is scheduled on the Phase 5 roadmap.
      </p>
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
                paddingBottom: "var(--space-3)",
                borderBottom: "1px solid var(--border-hairline)",
              }}
            >
              <div>
                <div style={{ fontWeight: 500 }}>{src.label}</div>
                <div style={{ fontSize: 12, color: "var(--ink-muted)" }}>{src.path}</div>
              </div>
              <span style={{ fontSize: 12, color: "var(--ink-secondary)" }}>{src.status}</span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

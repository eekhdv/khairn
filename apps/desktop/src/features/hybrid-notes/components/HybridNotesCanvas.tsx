import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from "react";
import type { EnhancedBlock, ShorthandBlock } from "@/entities/note";
import { DiffSpan } from "@/shared/ui/DiffSpan";

interface HybridNotesCanvasProps {
  title: string;
  shorthand: ShorthandBlock[];
  enhanced: EnhancedBlock[];
  metaDateLabel?: string;
  statusLabel?: string;
  isEnhancing?: boolean;
  footer?: ReactNode | null;
  onTitleChange: (title: string) => void;
  onTitleBlur?: () => void;
  onSyncLines: (lines: string[]) => void;
}

function parseShorthandLines(raw: string): string[] {
  return raw
    .split(/\r?\n/)
    .map((line) => line.replace(/^\s*(?:[•*-]\s+)/, "").trim())
    .filter((line) => line.length > 0);
}

function formatShorthandBlocks(blocks: ShorthandBlock[]): string {
  if (blocks.length === 0) return "";
  return blocks.map((block) => `• ${block.text}`).join("\n");
}

function autoResizeTextarea(el: HTMLTextAreaElement | null) {
  if (!el) return;
  el.style.height = "auto";
  el.style.height = `${Math.max(260, el.scrollHeight)}px`;
}

export function HybridNotesCanvas({
  title,
  shorthand,
  enhanced,
  metaDateLabel,
  statusLabel = "Ready",
  isEnhancing = false,
  footer = null,
  onTitleChange,
  onTitleBlur,
  onSyncLines,
}: HybridNotesCanvasProps) {
  const [editorText, setEditorText] = useState(() => formatShorthandBlocks(shorthand));
  const isFocusedRef = useRef(false);
  const lastSyncedSignatureRef = useRef(shorthand.map((b) => b.text).join("\n"));
  const syncTimerRef = useRef<number | null>(null);
  const latestTextRef = useRef(editorText);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const onSyncLinesRef = useRef(onSyncLines);

  useEffect(() => {
    onSyncLinesRef.current = onSyncLines;
  }, [onSyncLines]);

  useEffect(() => {
    latestTextRef.current = editorText;
    autoResizeTextarea(textareaRef.current);
  }, [editorText]);

  useEffect(() => {
    const incomingSignature = shorthand.map((b) => b.text).join("\n");
    const isResetToEmpty = shorthand.length === 0 && lastSyncedSignatureRef.current.length > 0;
    if (isResetToEmpty || (!isFocusedRef.current && incomingSignature !== lastSyncedSignatureRef.current)) {
      lastSyncedSignatureRef.current = incomingSignature;
      const formatted = formatShorthandBlocks(shorthand);
      latestTextRef.current = formatted;
      setEditorText(formatted);
    }
  }, [shorthand]);

  useEffect(() => {
    return () => {
      if (syncTimerRef.current !== null) {
        window.clearTimeout(syncTimerRef.current);
      }
    };
  }, []);

  const flushSync = (text: string) => {
    if (syncTimerRef.current !== null) {
      window.clearTimeout(syncTimerRef.current);
      syncTimerRef.current = null;
    }
    const lines = parseShorthandLines(text);
    const nextSignature = lines.join("\n");
    if (nextSignature === lastSyncedSignatureRef.current) return;
    lastSyncedSignatureRef.current = nextSignature;
    onSyncLinesRef.current(lines);
  };

  const scheduleSync = (nextText: string) => {
    if (syncTimerRef.current !== null) {
      window.clearTimeout(syncTimerRef.current);
    }
    syncTimerRef.current = window.setTimeout(() => {
      syncTimerRef.current = null;
      flushSync(nextText);
    }, 350);
  };

  const handleChange = (nextText: string) => {
    latestTextRef.current = nextText;
    setEditorText(nextText);
    scheduleSync(nextText);
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key !== "Enter" || event.shiftKey || event.metaKey || event.ctrlKey) return;
    const el = event.currentTarget;
    const start = el.selectionStart ?? editorText.length;
    const end = el.selectionEnd ?? editorText.length;
    const lineStart = editorText.lastIndexOf("\n", Math.max(0, start - 1)) + 1;
    const currentLine = editorText.slice(lineStart, start);
    const bulletMatch = currentLine.match(/^(\s*(?:•|-)\s+)/);
    if (!bulletMatch) return;

    const prefix = bulletMatch[1] ?? "• ";
    const afterPrefix = currentLine.slice(prefix.length);
    event.preventDefault();

    let nextValue: string;
    let nextCursor: number;
    if (afterPrefix.trim().length === 0) {
      nextValue = editorText.slice(0, lineStart) + editorText.slice(end);
      nextCursor = lineStart;
    } else {
      const insert = `\n${prefix}`;
      nextValue = editorText.slice(0, start) + insert + editorText.slice(end);
      nextCursor = start + insert.length;
    }

    handleChange(nextValue);
    requestAnimationFrame(() => {
      textareaRef.current?.setSelectionRange(nextCursor, nextCursor);
    });
  };

  const latestByAnchor = new Map<string, EnhancedBlock>();
  for (const item of enhanced) {
    const existing = latestByAnchor.get(item.shorthandBlockId);
    if (!existing || item.revision >= existing.revision) {
      latestByAnchor.set(item.shorthandBlockId, item);
    }
  }
  const expandedBlocks = shorthand.filter((block) => latestByAnchor.has(block.id));

  return (
    <section className="khairn-meeting-sheet" aria-label="Meeting notes">
      {metaDateLabel && (
        <div className="khairn-meeting-meta mono">
          <span>{metaDateLabel}</span>
          <span className="khairn-meta-dot" aria-hidden="true" />
          <span>{statusLabel}</span>
        </div>
      )}

      <input
        className="khairn-meeting-sheet-title"
        aria-label="Meeting title"
        placeholder="Untitled Meeting"
        value={title}
        onChange={(e) => onTitleChange(e.target.value)}
        onBlur={onTitleBlur}
      />

      <hr className="khairn-sheet-hairline" />

      <textarea
        ref={textareaRef}
        className="khairn-meeting-sheet-notes"
        aria-label="Meeting agenda and notes"
        placeholder="Jot agenda bullets before starting..."
        rows={8}
        value={editorText}
        onFocus={() => {
          isFocusedRef.current = true;
        }}
        onBlur={() => {
          isFocusedRef.current = false;
          flushSync(latestTextRef.current);
        }}
        onChange={(e) => handleChange(e.target.value)}
        onKeyDown={handleKeyDown}
      />

      {(isEnhancing || expandedBlocks.length > 0) && (
        <div
          style={{
            marginTop: "12px",
            paddingTop: "12px",
            borderTop: "1px solid var(--hairline)",
            display: "grid",
            gap: "12px",
          }}
        >
          {isEnhancing && (
            <span style={{ color: "var(--sage-text)", fontSize: "var(--text-xs)" }}>
              Enhancing…
            </span>
          )}
          {expandedBlocks.map((block) => {
            const exp = latestByAnchor.get(block.id);
            if (!exp) return null;
            return (
              <div key={block.id} style={{ display: "grid", gap: "2px" }}>
                <div
                  data-testid="layer0-shorthand"
                  style={{
                    fontSize: "var(--text-xs)",
                    fontWeight: 600,
                    color: "var(--ink-primary)",
                    overflowWrap: "break-word",
                  }}
                >
                  {block.text}
                </div>
                <div
                  data-testid="layer1-enhanced"
                  data-revision={exp.revision}
                  style={{
                    color: "var(--ink-secondary)",
                    fontSize: "var(--text-sm)",
                    paddingInlineStart: "12px",
                    borderInlineStart: "2px solid var(--hairline)",
                    overflowWrap: "break-word",
                  }}
                >
                  <DiffSpan ops={exp.diffOps} />
                </div>
              </div>
            );
          })}
        </div>
      )}

      {footer}
    </section>
  );
}

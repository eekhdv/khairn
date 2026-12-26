import type { DiffOp } from "@/shared/api/types";

interface DiffSpanProps {
  ops: DiffOp[];
}

export function DiffSpan({ ops }: DiffSpanProps) {
  return (
    <span>
      {ops.map((op, index) => {
        const key = `${op.kind}-${index}-${op.text.slice(0, 8)}`;
        return op.kind === "insert" ? (
          <span key={key} className="khairn-diff-insert">
            {op.text}
          </span>
        ) : (
          <span key={key}>{op.text}</span>
        );
      })}
    </span>
  );
}

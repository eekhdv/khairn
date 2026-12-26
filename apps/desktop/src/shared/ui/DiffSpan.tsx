import type { DiffOp } from "@/shared/api/types";

interface DiffSpanProps {
  ops: DiffOp[];
}

export function DiffSpan({ ops }: DiffSpanProps) {
  return (
    <span>
      {ops.map((op, index) =>
        op.kind === "insert" ? (
          <span key={index} className="khairn-diff-insert">
            {op.text}
          </span>
        ) : (
          <span key={index}>{op.text}</span>
        ),
      )}
    </span>
  );
}

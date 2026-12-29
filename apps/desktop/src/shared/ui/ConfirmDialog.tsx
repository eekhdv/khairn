import { useId } from "react";
import { Button } from "./Button";
import { ModalDialog } from "./ModalDialog";

interface ConfirmDialogProps {
  title: string;
  body: string;
  confirmLabel: string;
  cancelLabel?: string;
  destructive?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmDialog({
  title,
  body,
  confirmLabel,
  cancelLabel = "Cancel",
  destructive = false,
  onConfirm,
  onCancel,
}: ConfirmDialogProps) {
  const titleId = useId();
  const bodyId = useId();

  return (
    <ModalDialog ariaLabelledBy={titleId} onClose={onCancel}>
      <div className="khairn-modal-body" aria-describedby={bodyId}>
        <h2
          id={titleId}
          style={{ fontSize: "var(--text-lg)", fontWeight: 600, margin: "0 0 var(--space-2)" }}
        >
          {title}
        </h2>
        <p
          id={bodyId}
          style={{ fontSize: "var(--text-sm)", color: "var(--ink-secondary)", margin: 0, lineHeight: 1.55 }}
        >
          {body}
        </p>
        <div
          style={{
            display: "flex",
            justifyContent: "flex-end",
            flexWrap: "wrap",
            gap: "var(--space-2)",
            marginTop: "var(--space-5)",
          }}
        >
          <Button variant="quiet" data-autofocus onClick={onCancel}>
            {cancelLabel}
          </Button>
          <Button variant={destructive ? "danger" : "primary"} onClick={onConfirm}>
            {confirmLabel}
          </Button>
        </div>
      </div>
    </ModalDialog>
  );
}

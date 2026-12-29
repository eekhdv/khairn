import { useEffect, useRef, type ReactNode } from "react";

interface ModalDialogProps {
  ariaLabel?: string;
  ariaLabelledBy?: string;
  size?: "default" | "wide";
  onClose: () => void;
  children: ReactNode;
}

const FOCUSABLE_SELECTOR =
  "[data-autofocus], button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex='-1'])";

export function ModalDialog({
  ariaLabel,
  ariaLabelledBy,
  size = "default",
  onClose,
  children,
}: ModalDialogProps) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const triggerRef = useRef<HTMLElement | null>(null);
  const onCloseRef = useRef(onClose);

  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  useEffect(() => {
    triggerRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const dialog = dialogRef.current;
    if (dialog && !dialog.open) {
      dialog.showModal();
    }
    const autofocusTarget = dialog?.querySelector<HTMLElement>("[data-autofocus]");
    const firstFocusable = autofocusTarget ?? dialog?.querySelector<HTMLElement>(FOCUSABLE_SELECTOR);
    if (firstFocusable) {
      firstFocusable.focus();
    }
    const handleCancel = (event: Event) => {
      event.preventDefault();
      onCloseRef.current();
    };
    dialog?.addEventListener("cancel", handleCancel);
    return () => {
      dialog?.removeEventListener("cancel", handleCancel);
      if (dialog && dialog.open) {
        dialog.close();
      }
      if (triggerRef.current && triggerRef.current.isConnected) {
        triggerRef.current.focus();
      }
    };
  }, []);

  const className = size === "wide" ? "khairn-dialog khairn-dialog-wide" : "khairn-dialog";

  return (
    <dialog
      ref={dialogRef}
      className={className}
      aria-label={ariaLabelledBy ? undefined : ariaLabel}
      aria-labelledby={ariaLabelledBy}
      onClick={(event) => {
        if (event.target === dialogRef.current) {
          onCloseRef.current();
        }
      }}
    >
      {children}
    </dialog>
  );
}

import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { ModalDialog } from "./ModalDialog";

describe("ModalDialog", () => {
  it("opens via showModal, focuses inside, closes on Escape, and restores trigger focus", () => {
    function Harness() {
      const [open, setOpen] = useState(false);
      return (
        <div>
          <button type="button" onClick={() => setOpen(true)}>
            Open dialog
          </button>
          {open && (
            <ModalDialog ariaLabel="Sample modal" onClose={() => setOpen(false)}>
              <button type="button" data-autofocus>
                Inside action
              </button>
            </ModalDialog>
          )}
        </div>
      );
    }

    render(<Harness />);
    const trigger = screen.getByRole("button", { name: "Open dialog" });
    trigger.focus();
    fireEvent.click(trigger);

    const dialog = screen.getByRole("dialog", { name: "Sample modal" });
    expect(dialog).toHaveAttribute("open");
    expect(screen.getByRole("button", { name: "Inside action" })).toHaveFocus();

    const cancelEvent = new Event("cancel", { bubbles: false, cancelable: true });
    act(() => {
      dialog.dispatchEvent(cancelEvent);
    });
    expect(screen.queryByRole("dialog", { name: "Sample modal" })).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
  });

  it("calls onClose when clicking the dialog backdrop", () => {
    const onClose = vi.fn();
    render(
      <ModalDialog ariaLabel="Backdrop modal" onClose={onClose}>
        <div>Content</div>
      </ModalDialog>,
    );

    const dialog = screen.getByRole("dialog", { name: "Backdrop modal" });
    fireEvent.click(screen.getByText("Content"));
    expect(onClose).not.toHaveBeenCalled();

    fireEvent.click(dialog);
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});

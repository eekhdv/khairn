import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { SaveMeetingModal } from "./SaveMeetingModal";

describe("SaveMeetingModal", () => {
  it("saves a custom title or falls back to the timestamped default on Skip", () => {
    const onSave = vi.fn();
    const onSkip = vi.fn();

    render(
      <SaveMeetingModal
        defaultTitle="Meeting · Dec 27, 14:15"
        onSave={onSave}
        onSkip={onSkip}
      />,
    );

    const input = screen.getByLabelText("Meeting name");
    expect(input).toHaveValue("Meeting · Dec 27, 14:15");

    fireEvent.change(input, { target: { value: "Design Review" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(onSave).toHaveBeenCalledWith("Design Review");

    fireEvent.click(screen.getByRole("button", { name: "Skip" }));
    expect(onSkip).toHaveBeenCalledTimes(1);
  });

  it("saves default title when submitted blank", () => {
    const onSave = vi.fn();
    render(
      <SaveMeetingModal
        defaultTitle="Meeting · Dec 27, 14:15"
        onSave={onSave}
        onSkip={vi.fn()}
      />,
    );

    fireEvent.change(screen.getByLabelText("Meeting name"), { target: { value: "   " } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(onSave).toHaveBeenCalledWith("Meeting · Dec 27, 14:15");
  });
});

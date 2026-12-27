import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { MeetingHeaderControls } from "./MeetingHeaderControls";

describe("MeetingHeaderControls", () => {
  it("switches capture mode and triggers start and stop", () => {
    const onCaptureModeChange = vi.fn();
    const onStart = vi.fn();
    const onStop = vi.fn();

    const { rerender } = render(
      <MeetingHeaderControls
        title="Weekly Sync"
        isRecording={false}
        elapsedMs={0}
        captureMode="dual"
        onCaptureModeChange={onCaptureModeChange}
        onTitleChange={vi.fn()}
        onStart={onStart}
        onStop={onStop}
        onToggleSidebar={vi.fn()}
      />,
    );

    const select = screen.getByLabelText("Capture mode");
    fireEvent.change(select, { target: { value: "micOnly" } });
    expect(onCaptureModeChange).toHaveBeenCalledWith("micOnly");

    fireEvent.click(screen.getByRole("button", { name: "Start" }));
    expect(onStart).toHaveBeenCalledTimes(1);

    rerender(
      <MeetingHeaderControls
        title="Weekly Sync"
        isRecording={true}
        elapsedMs={12_000}
        captureMode="micOnly"
        onCaptureModeChange={onCaptureModeChange}
        onTitleChange={vi.fn()}
        onStart={onStart}
        onStop={onStop}
        onToggleSidebar={vi.fn()}
      />,
    );

    expect(screen.getByLabelText("Capture mode")).toBeDisabled();
    fireEvent.click(screen.getByRole("button", { name: /Stop/ }));
    expect(onStop).toHaveBeenCalledTimes(1);
  });
});

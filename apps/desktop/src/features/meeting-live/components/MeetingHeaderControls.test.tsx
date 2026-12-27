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
        activeSection="live"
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
        activeSection="live"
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

  it("shows section title instead of meeting title on Settings and wires warning + Ask buttons", () => {
    const onOpenModelsSettings = vi.fn();
    const onToggleQa = vi.fn();

    render(
      <MeetingHeaderControls
        title="Meeting number 3"
        activeSection="settings"
        isRecording={false}
        elapsedMs={0}
        captureMode="dual"
        showModelWarning={true}
        onCaptureModeChange={vi.fn()}
        onTitleChange={vi.fn()}
        onStart={vi.fn()}
        onStop={vi.fn()}
        onToggleSidebar={vi.fn()}
        onOpenModelsSettings={onOpenModelsSettings}
        onToggleQa={onToggleQa}
      />,
    );

    expect(screen.queryByDisplayValue("Meeting number 3")).not.toBeInTheDocument();
    expect(screen.getByText("Settings")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Start" })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Local model setup needed" }));
    expect(onOpenModelsSettings).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Ask" }));
    expect(onToggleQa).toHaveBeenCalledTimes(1);
  });
});

import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { MeetingHeaderControls } from "./MeetingHeaderControls";

describe("MeetingHeaderControls", () => {
  it("keeps top bar quiet on Meeting tab even while recording, and shows Stop pill on other tabs", () => {
    const onStop = vi.fn();

    const { rerender } = render(
      <MeetingHeaderControls
        title="Weekly Sync"
        activeSection="live"
        sidebarOpen={true}
        isRecording={false}
        elapsedMs={0}
        onStop={onStop}
        onToggleSidebar={vi.fn()}
      />,
    );

    expect(screen.queryByTestId("sidebar-toggle-divider")).not.toBeInTheDocument();
    expect(screen.getByText("Meeting")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Stop/ })).not.toBeInTheDocument();

    rerender(
      <MeetingHeaderControls
        title="Weekly Sync"
        activeSection="live"
        sidebarOpen={true}
        isRecording={true}
        elapsedMs={12_000}
        onStop={onStop}
        onToggleSidebar={vi.fn()}
      />,
    );

    expect(screen.getByText("Meeting")).toBeInTheDocument();
    expect(screen.queryByDisplayValue("Weekly Sync")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Stop/ })).not.toBeInTheDocument();

    rerender(
      <MeetingHeaderControls
        title="Weekly Sync"
        activeSection="history"
        sidebarOpen={false}
        isRecording={true}
        elapsedMs={12_000}
        onStop={onStop}
        onToggleSidebar={vi.fn()}
      />,
    );

    expect(screen.getByTestId("sidebar-toggle-divider")).toBeInTheDocument();
    expect(screen.getByText("History")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Stop/ }));
    expect(onStop).toHaveBeenCalledTimes(1);
  });

  it("shows section title on History and wires warning + Settings + Ask buttons with Linux tooltips", () => {
    const onOpenModelsSettings = vi.fn();
    const onToggleQa = vi.fn();

    render(
      <MeetingHeaderControls
        title="Meeting number 3"
        activeSection="history"
        sidebarOpen={false}
        isRecording={false}
        isMac={false}
        elapsedMs={0}
        showModelWarning={true}
        onStop={vi.fn()}
        onToggleSidebar={vi.fn()}
        onOpenModelsSettings={onOpenModelsSettings}
        onToggleQa={onToggleQa}
      />,
    );

    expect(screen.queryByDisplayValue("Meeting number 3")).not.toBeInTheDocument();
    expect(screen.getByText("History")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Expand sidebar" })).toHaveAttribute(
      "title",
      "Expand sidebar (Ctrl+\\)",
    );

    fireEvent.click(screen.getByRole("button", { name: "Local model setup needed" }));
    expect(onOpenModelsSettings).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(onOpenModelsSettings).toHaveBeenCalledTimes(2);

    fireEvent.click(screen.getByRole("button", { name: "Ask" }));
    expect(onToggleQa).toHaveBeenCalledTimes(1);
  });
});

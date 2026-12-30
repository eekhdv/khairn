import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WorkspaceLayout } from "./WorkspaceLayout";

describe("WorkspaceLayout", () => {
  it("hides the right context rail when idle and selects Settings inline", () => {
    const onSelectSection = vi.fn();

    render(
      <WorkspaceLayout
        activeSection="live"
        sidebarExpanded={false}
        isRecording={false}
        isArmed={false}
        rightRailContent={null}
        topBar={<div>Top</div>}
        floatingOverlay={<div>Dock</div>}
        onSelectSection={onSelectSection}
      >
        <div>Notes sanctuary</div>
      </WorkspaceLayout>,
    );

    expect(screen.queryByLabelText("Context rail")).not.toBeInTheDocument();
    expect(screen.queryByTestId("sidebar-recording-dot")).not.toBeInTheDocument();
    expect(screen.queryByTestId("sidebar-armed-dot")).not.toBeInTheDocument();
    expect(screen.getByText("Notes sanctuary")).toBeInTheDocument();
    expect(screen.getByText("Dock")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(onSelectSection).toHaveBeenCalledWith("settings");
  });

  it("shows sage armed LED when watching and coral LED when recording", () => {
    const { rerender } = render(
      <WorkspaceLayout
        activeSection="live"
        sidebarExpanded={true}
        isRecording={false}
        isArmed={true}
        rightRailContent={null}
        topBar={<div>Top</div>}
        onSelectSection={vi.fn()}
      >
        <div>Notes</div>
      </WorkspaceLayout>,
    );

    expect(screen.getByTestId("sidebar-armed-dot")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Meeting.*watching/i })).toBeInTheDocument();

    rerender(
      <WorkspaceLayout
        activeSection="live"
        sidebarExpanded={true}
        isRecording={true}
        isArmed={true}
        rightRailContent={null}
        topBar={<div>Top</div>}
        onSelectSection={vi.fn()}
      >
        <div>Notes</div>
      </WorkspaceLayout>,
    );

    expect(screen.getByTestId("sidebar-recording-dot")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Meeting.*recording/i })).toBeInTheDocument();
  });

  it("renders the right rail when context cards or Ask are active", () => {
    render(
      <WorkspaceLayout
        activeSection="live"
        sidebarExpanded={false}
        rightRailContent={<div>Active Card</div>}
        topBar={<div>Top</div>}
        onSelectSection={vi.fn()}
      >
        <div>Notes sanctuary</div>
      </WorkspaceLayout>,
    );

    expect(screen.getByLabelText("Context rail")).toBeInTheDocument();
  });
});

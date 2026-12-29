import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WorkspaceLayout } from "./WorkspaceLayout";

describe("WorkspaceLayout", () => {
  it("hides the right context rail completely when idle and pins Settings at the bottom", () => {
    const onOpenSettings = vi.fn();

    render(
      <WorkspaceLayout
        activeSection="live"
        sidebarOpen={true}
        settingsOpen={false}
        isRecording={false}
        rightRailContent={null}
        topBar={<div>Top</div>}
        bottomBar={null}
        onSelectSection={vi.fn()}
        onOpenSettings={onOpenSettings}
      >
        <div>Notes sanctuary</div>
      </WorkspaceLayout>,
    );

    expect(screen.queryByLabelText("Context rail")).not.toBeInTheDocument();
    expect(screen.queryByTestId("sidebar-recording-dot")).not.toBeInTheDocument();
    expect(screen.getByText("Notes sanctuary")).toBeInTheDocument();

    const settingsBtn = screen.getByRole("button", { name: "Settings" });
    expect(settingsBtn).toBeInTheDocument();
    fireEvent.click(settingsBtn);
    expect(onOpenSettings).toHaveBeenCalledTimes(1);
  });

  it("shows coral-rose recording dot on Meeting item when recording is active", () => {
    render(
      <WorkspaceLayout
        activeSection="live"
        sidebarOpen={true}
        isRecording={true}
        rightRailContent={null}
        topBar={<div>Top</div>}
        onSelectSection={vi.fn()}
      >
        <div>Notes sanctuary</div>
      </WorkspaceLayout>,
    );

    expect(screen.getByTestId("sidebar-recording-dot")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Meeting.*recording/i })).toBeInTheDocument();
  });

  it("renders the right rail when context cards or Q&A are active", () => {
    render(
      <WorkspaceLayout
        activeSection="live"
        sidebarOpen={false}
        rightRailContent={<div>Active Card</div>}
        topBar={<div>Top</div>}
        bottomBar={<div>Bottom</div>}
        onSelectSection={vi.fn()}
      >
        <div>Notes sanctuary</div>
      </WorkspaceLayout>,
    );

    expect(screen.getByLabelText("Context rail")).toBeInTheDocument();
    expect(screen.queryByLabelText("Workspace navigation")).not.toBeInTheDocument();
  });
});

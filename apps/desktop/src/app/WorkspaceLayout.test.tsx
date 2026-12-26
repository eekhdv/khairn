import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WorkspaceLayout } from "./WorkspaceLayout";

describe("WorkspaceLayout", () => {
  it("hides the right context rail completely when idle", () => {
    render(
      <WorkspaceLayout
        activeSection="live"
        sidebarOpen={true}
        rightRailContent={null}
        topBar={<div>Top</div>}
        bottomBar={<div>Bottom</div>}
        onSelectSection={vi.fn()}
      >
        <div>Notes sanctuary</div>
      </WorkspaceLayout>,
    );

    expect(screen.queryByLabelText("Context rail")).not.toBeInTheDocument();
    expect(screen.getByText("Notes sanctuary")).toBeInTheDocument();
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

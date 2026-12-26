import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { HybridNotesCanvas } from "./HybridNotesCanvas";

describe("HybridNotesCanvas", () => {
  it("keeps Layer 0 shorthand text intact alongside Layer 1 AI expansion and revision", () => {
    const onDeleteShorthand = vi.fn();
    render(
      <HybridNotesCanvas
        shorthand={[
          {
            id: "sh-1",
            meetingId: "m-1",
            orderIndex: 0,
            text: "launch date",
            createdAtMs: 1,
            updatedAtMs: 1,
          },
        ]}
        enhanced={[
          {
            id: "en-1",
            shorthandBlockId: "sh-1",
            meetingId: "m-1",
            revision: 2,
            content: "launch date — confirmed June 15",
            diffOps: [
              { kind: "equal", text: "launch date" },
              { kind: "insert", text: " — confirmed June 15" },
            ],
            sourceSegmentIds: ["seg-1"],
            modelId: "gemma4:e4b",
            createdAtMs: 2,
          },
        ]}
        isEnhancing={true}
        onAddShorthand={vi.fn()}
        onDeleteShorthand={onDeleteShorthand}
        onEnhanceNow={vi.fn()}
        onExportMarkdown={vi.fn()}
      />,
    );

    expect(screen.getByTestId("layer0-shorthand")).toHaveTextContent("launch date");
    const enhanced = screen.getByTestId("layer1-enhanced");
    expect(enhanced).toHaveTextContent("confirmed June 15");
    expect(enhanced).toHaveAttribute("data-revision", "2");
    expect(screen.getByText("Enhancing…")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Remove bullet" }));
    expect(onDeleteShorthand).toHaveBeenCalledWith("sh-1");
  });
});
